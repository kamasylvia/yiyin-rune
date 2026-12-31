//! 后台 worker：手动导出线程与自动导入线程。
//!
//! 所有渲染/扫描/台账操作都在后台线程里做，界面线程只收 `AppHandle::update_if`
//! 排队的状态更新，不会阻塞拖动、滚动或点击。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use framing_core::codec::{Limits, decode, probe};
use framing_core::config::{AutoImportConfig, Config, OutputConflict};
use framing_core::font::FontBook;
use framing_core::naming::{format_ext, output_file_name, output_target_name};
use framing_core::pipeline::{
    GeometryInput, RenderInput, RenderOptions, encode_with_report, render_with_decoded,
};
use framing_core::render::image::RgbImage;
use rune::AppHandle;
use yiyin_cli::task::{encode_options_for, write_file_atomic};
use yiyin_inbox::{Inbox, InboxError, Ledger, Rules, ScanError, SqliteLedger, suggest_output_dir};

use crate::app::State;
use crate::assets::AssetPaths;
use crate::fonts::Fonts;
use crate::model::{TaskStatus, now_ms};

/// 界面 worker 认领台账时写入的 owner 标记。
pub const OWNER: &str = "yiyin-app";

/// 默认扫描间隔（5 秒）。
const DEFAULT_INTERVAL_MS: u64 = 5_000;

/// 渲染时允许的解码像素上限（与 `yiyin-cli run` 缺省的 512 MP 一致）。
const MAX_PIXELS: u64 = 512_000_000;

struct WorkerControl {
    stop: bool,
    revision: u64,
    auto: Option<AutoImportConfig>,
    render: Config,
}

/// 界面与后台线程共享的控制块：停止标志、自动导入配置、当前渲染配置与字体缓存。
pub struct WorkerShared {
    control: Mutex<WorkerControl>,
    wake: Condvar,
    ledger_path: PathBuf,
    fonts: Fonts,
    assets: AssetPaths,
}

impl WorkerShared {
    /// 新建共享控制块（初始 revision 为 1）。
    pub fn new(
        ledger_path: PathBuf,
        fonts: Fonts,
        assets: AssetPaths,
        auto: Option<AutoImportConfig>,
        render: Config,
    ) -> Arc<Self> {
        Arc::new(Self {
            control: Mutex::new(WorkerControl {
                stop: false,
                revision: 1,
                auto,
                render,
            }),
            wake: Condvar::new(),
            ledger_path,
            fonts,
            assets,
        })
    }

    /// 更新用户字体映射（字体增删后调用）。
    pub fn set_user_fonts(&self, extra: Vec<(String, String)>) {
        self.fonts.set_user_fonts(extra);
    }

    /// 与 `yiyin-cli` 共用的台账路径。
    pub fn ledger_path(&self) -> &Path {
        &self.ledger_path
    }

    fn lock(&self) -> MutexGuard<'_, WorkerControl> {
        self.control
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn wait_timeout<'a>(
        &self,
        guard: MutexGuard<'a, WorkerControl>,
        timeout: Duration,
    ) -> MutexGuard<'a, WorkerControl> {
        match self.wake.wait_timeout(guard, timeout) {
            Ok((guard, _)) => guard,
            Err(poison) => poison.into_inner().0,
        }
    }

    /// 通知所有后台线程停止并唤醒等待中的自动导入线程。
    pub fn stop(&self) {
        self.lock().stop = true;
        self.wake.notify_all();
    }

    /// 后台线程是否已被要求停止。
    pub fn is_stopped(&self) -> bool {
        self.lock().stop
    }

    /// 更新当前渲染配置快照（不触发自动导入重新扫描）。
    pub fn publish_render(&self, render: Config) {
        self.lock().render = render;
    }

    /// 保存自动导入设置后发布新配置并唤醒 worker；返回新的 revision。
    pub fn publish_auto(&self, auto: AutoImportConfig, render: Config) -> u64 {
        let revision = {
            let mut control = self.lock();
            control.auto = Some(auto);
            control.render = render;
            control.revision += 1;
            control.revision
        };
        self.wake.notify_all();
        revision
    }
}

/// 一次手动导出的后台任务描述。
pub struct ManualJob {
    /// 生效配置（已应用当前预设/参数）。
    pub config: Config,
    /// 待处理输入文件。
    pub files: Vec<PathBuf>,
    /// 与 `files` 一一对应的界面任务 id。
    pub ids: Vec<u64>,
    /// 输出目录。
    pub out_dir: PathBuf,
}

/// 启动自动导入后台线程（分离线程；停止由 [`WorkerShared::stop`] 通知）。
pub fn spawn_auto_worker(
    handle: AppHandle<State>,
    shared: Arc<WorkerShared>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("yiyin-auto-import".to_string())
        .spawn(move || auto_worker_loop(handle, shared))
        .map(|_| ())
}

fn watch_interval() -> Duration {
    let millis = std::env::var("YIYIN_WATCH_INTERVAL_MS")
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .unwrap_or(DEFAULT_INTERVAL_MS)
        .clamp(1, 3_600_000);
    Duration::from_millis(millis)
}

fn auto_worker_loop(handle: AppHandle<State>, shared: Arc<WorkerShared>) {
    let interval = watch_interval();
    let mut seen_revision = u64::MAX;
    let mut current_auto: Option<AutoImportConfig> = None;
    let mut last_round: Option<Instant> = None;
    let mut full_refresh = true;
    loop {
        let mut guard = shared.lock();
        if guard.stop {
            break;
        }
        if guard.revision != seen_revision {
            seen_revision = guard.revision;
            current_auto = guard.auto.clone();
            if let Some(auto) = current_auto.as_mut()
                && auto.enabled
                && auto.since.is_none()
            {
                auto.since = Some(now_ms() as f64);
            }
            last_round = None;
            full_refresh = true;
        }
        let enabled = current_auto.as_ref().is_some_and(|auto| auto.enabled);
        if !enabled {
            guard = shared.wait_timeout(guard, Duration::from_millis(200));
            drop(guard);
            continue;
        }
        let now = Instant::now();
        let due = last_round.map_or(now, |at| at + interval);
        if now < due {
            let wait = due.saturating_duration_since(now);
            guard = shared.wait_timeout(guard, wait);
            drop(guard);
            continue;
        }
        let auto = current_auto.clone();
        let render = guard.render.clone();
        let revision = seen_revision;
        drop(guard);
        last_round = Some(now);
        run_auto_round(
            &handle,
            &shared,
            revision,
            auto.as_ref(),
            &render,
            full_refresh,
        );
        full_refresh = false;
    }
}

fn send_round(handle: &AppHandle<State>, revision: u64, error: Option<String>) {
    handle.update_if(move |state, _tx| {
        state.apply_auto_round(revision, error);
        true
    });
}

fn run_auto_round(
    handle: &AppHandle<State>,
    shared: &Arc<WorkerShared>,
    revision: u64,
    auto: Option<&AutoImportConfig>,
    render: &Config,
    full_refresh: bool,
) {
    let Some(auto) = auto else {
        send_round(handle, revision, None);
        return;
    };
    if !auto.enabled {
        send_round(handle, revision, None);
        return;
    }
    let root_text = auto.root.trim();
    if root_text.is_empty() {
        send_round(
            handle,
            revision,
            Some("根目录不可用：未设置根目录".to_string()),
        );
        return;
    }
    let root = PathBuf::from(root_text);
    if !root.is_dir() {
        send_round(
            handle,
            revision,
            Some(format!("根目录不可用：{}", root.display())),
        );
        return;
    }
    let rules = match Rules::new(&root, &auto.includes, &auto.excludes) {
        Ok(rules) => rules,
        Err(error) => {
            send_round(handle, revision, Some(format!("自动导入规则无效：{error}")));
            return;
        }
    };
    let mut ledger = match SqliteLedger::open(shared.ledger_path()) {
        Ok(ledger) => ledger,
        Err(error) => {
            send_round(handle, revision, Some(format!("打开台账失败：{error}")));
            return;
        }
    };
    let mut inbox = Inbox::new(rules).with_since(auto.since);
    let now = now_ms();
    if let Err(error) = inbox.apply(&mut ledger, now, full_refresh) {
        let message = match error {
            InboxError::Scan(ScanError::RootUnavailable { root, reason }) => {
                format!("根目录不可用：{}（{reason}）", root.display())
            }
            other => format!("自动导入扫描失败：{other}"),
        };
        send_round(handle, revision, Some(message));
        return;
    }
    let claimed = match ledger.claim_next(OWNER, now) {
        Ok(record) => record,
        Err(error) => {
            send_round(handle, revision, Some(format!("认领任务失败：{error}")));
            return;
        }
    };
    if let Some(record) = claimed {
        let key = record.path.to_string_lossy().into_owned();
        let name = record
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| key.clone());
        {
            let key = key.clone();
            handle.update_if(move |state, _tx| {
                state.apply_auto_started(key.clone(), name.clone());
                true
            });
        }
        let result = process_claimed(shared, render, &root, &record.path, &mut ledger, &mut inbox);
        handle.update_if(move |state, _tx| {
            state.apply_auto_finished(&key, result);
            true
        });
    }
    send_round(handle, revision, None);
}

fn process_claimed(
    shared: &Arc<WorkerShared>,
    render: &Config,
    root: &Path,
    input: &Path,
    ledger: &mut SqliteLedger,
    inbox: &mut Inbox,
) -> Result<(TaskStatus, String), String> {
    let prepared = (|| -> Result<(PathBuf, bool), String> {
        let out_dir = suggest_output_dir(input, root).map_err(|error| error.to_string())?;
        let ext = format_ext(Some(render.options.output_format.as_str()));
        let existing = list_existing(&out_dir)?;
        let file_name = input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or_else(|| format!("输入没有文件名：{}", input.display()))?;
        match choose_output_name(render.options.output_conflict, &existing, &file_name, ext) {
            OutputChoice::Skip(name) => Ok((out_dir.join(name), true)),
            OutputChoice::Write(name) => {
                let out_path = out_dir.join(name);
                let book = shared.fonts.get()?;
                let _ = render_file(render, book.as_ref(), &shared.assets, input, &out_path)?;
                Ok((out_path, false))
            }
        }
    })();
    let now = now_ms();
    match prepared {
        Ok((out_path, skipped)) => {
            let ledger_result = (|| -> Result<(), String> {
                inbox
                    .record_self_output(ledger, &out_path, now)
                    .map_err(|error| format!("登记自产文件失败：{error}"))?;
                ledger
                    .mark_done(input, &out_path, now)
                    .map_err(|error| format!("更新台账失败：{error}"))?;
                Ok(())
            })();
            match ledger_result {
                Ok(()) => {
                    let status = if skipped {
                        TaskStatus::Skipped
                    } else {
                        TaskStatus::Done
                    };
                    Ok((status, out_path.display().to_string()))
                }
                Err(error) => {
                    let _ = ledger.mark_failed(input, &error, now);
                    Err(error)
                }
            }
        }
        Err(error) => {
            let outcome = match ledger.mark_failed(input, &error, now) {
                Ok(()) => error,
                Err(mark_error) => format!("{error}（回写失败状态也失败：{mark_error}）"),
            };
            Err(outcome)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum OutputChoice {
    Write(String),
    Skip(String),
}

fn choose_output_name(
    conflict: OutputConflict,
    existing: &[String],
    file_name: &str,
    ext: &str,
) -> OutputChoice {
    let target = output_target_name(file_name, ext);
    match conflict {
        OutputConflict::Skip if existing.iter().any(|name| name == &target) => {
            OutputChoice::Skip(target)
        }
        OutputConflict::Skip | OutputConflict::Overwrite => OutputChoice::Write(target),
        OutputConflict::Rename => OutputChoice::Write(output_file_name(existing, file_name, ext)),
    }
}

fn list_existing(dir: &Path) -> Result<Vec<String>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("读取输出目录失败：{}（{error}）", dir.display()))?;
    let mut names = Vec::new();
    for entry in entries.flatten() {
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// 手动导出：顺序处理任务文件，每个状态变化通过 `AppHandle::update_if` 回到界面。
pub fn run_manual_job(handle: AppHandle<State>, shared: Arc<WorkerShared>, job: ManualJob) {
    let mut existing = Vec::new();
    let mut prep_error: Option<String> = None;
    if let Err(error) = std::fs::create_dir_all(&job.out_dir) {
        prep_error = Some(format!(
            "创建输出目录失败：{}（{error}）",
            job.out_dir.display()
        ));
    } else {
        match list_existing(&job.out_dir) {
            Ok(names) => existing = names,
            Err(error) => prep_error = Some(error),
        }
    }
    let book_error = shared.fonts.get().err();
    for (index, (&id, input)) in job.ids.iter().zip(job.files.iter()).enumerate() {
        if shared.is_stopped() {
            break;
        }
        let fail = prep_error.clone().or_else(|| book_error.clone());
        if let Some(error) = fail {
            handle.update_if(move |state, _tx| {
                state.set_task_status(id, TaskStatus::Failed, error.clone());
                true
            });
            continue;
        }
        let Ok(book) = shared.fonts.get() else {
            continue;
        };
        handle.update_if(move |state, _tx| {
            state.set_task_status(id, TaskStatus::Processing, "正在渲染…".to_string());
            true
        });
        let ext = format_ext(Some(job.config.options.output_format.as_str()));
        let file_name = input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("output-{index}"));
        let output_path = match choose_output_name(
            job.config.options.output_conflict,
            &existing,
            &file_name,
            ext,
        ) {
            OutputChoice::Write(name) => {
                existing.push(name.clone());
                job.out_dir.join(name)
            }
            OutputChoice::Skip(name) => {
                let detail = job.out_dir.join(name).display().to_string();
                handle.update_if(move |state, _tx| {
                    state.set_task_status(id, TaskStatus::Skipped, detail.clone());
                    true
                });
                continue;
            }
        };
        let result = render_file(
            &job.config,
            book.as_ref(),
            &shared.assets,
            input,
            &output_path,
        );
        match result {
            Ok(warning) => {
                let detail = match warning {
                    Some(warning) => format!("{} · {warning}", output_path.display()),
                    None => output_path.display().to_string(),
                };
                handle.update_if(move |state, _tx| {
                    state.set_task_status(id, TaskStatus::Done, detail.clone());
                    true
                });
            }
            Err(error) => {
                handle.update_if(move |state, _tx| {
                    state.set_task_status(id, TaskStatus::Failed, error.clone());
                    true
                });
            }
        }
    }
}

/// 单个文件走与 `yiyin-cli run` 相同的管线并原子写出成品。
pub fn render_file(
    config: &Config,
    book: &FontBook,
    assets: &AssetPaths,
    input: &Path,
    output: &Path,
) -> Result<Option<String>, String> {
    let bytes = std::fs::read(input)
        .map_err(|error| format!("读取输入失败：{}（{error}）", input.display()))?;
    let limits = Limits {
        max_pixels: MAX_PIXELS,
    };
    let decoded = decode(&bytes, limits).map_err(|error| error.to_string())?;
    let header = probe(&bytes).map_err(|error| error.to_string())?;
    let exif = framing_core::exif::parse::read(&bytes)
        .map_err(|error| error.to_string())?
        .filter(|value| !value.is_empty());
    let image = RgbImage::from_decoded(&decoded).map_err(|error| error.to_string())?;
    let read_logo = |reference: &str| assets.read_logo(reference);
    let render_input = RenderInput {
        image: &image,
        full_width: decoded.width,
        full_height: decoded.height,
        exif,
        config,
        book,
        read_logo: &read_logo,
    };
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let mut rendered = render_with_decoded(&render_input, &options, Some(&decoded))
        .map_err(|error| error.to_string())?;
    rendered.geometry.input = GeometryInput {
        width: header.width,
        height: header.height,
        orientation: header.orientation,
        density: header.density,
        oriented_width: decoded.width,
        oriented_height: decoded.height,
    };
    let encode_options = encode_options_for(config).map_err(|error| error.to_string())?;
    let encoded =
        encode_with_report(&rendered, &encode_options).map_err(|error| error.to_string())?;
    let warning = (!encoded.limit_met).then(|| {
        format!(
            "未能压到 {} MB 以内，已按最低质量输出（{:.2} MB）",
            config.options.max_size_mb,
            encoded.bytes.len() as f64 / 1_000_000.0
        )
    });
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("创建输出目录失败：{}（{error}）", parent.display()))?;
    }
    write_file_atomic(output, &encoded.bytes).map_err(|error| error.to_string())?;
    Ok(warning)
}

/// 预览图最长边（像素）：够看清文字与边框，又不至于每帧上传大图。
const PREVIEW_MAX_EDGE: u32 = 900;

/// 在后台线程渲染所选图片的等比缩略预览；完成后回写 `State`（过期请求号的结果丢弃）。
pub fn spawn_preview(
    handle: AppHandle<State>,
    shared: Arc<WorkerShared>,
    path: PathBuf,
    config: Config,
    request: u64,
) {
    let _ = std::thread::Builder::new()
        .name("yiyin-preview".into())
        .spawn(move || {
            let result = render_preview(&shared, &path, &config);
            handle.update_if(move |state, _tx| {
                if state.preview_request != request {
                    return false;
                }
                state.preview_loading = false;
                match result {
                    Ok((width, height, rgba)) => {
                        state.preview_error = None;
                        state.preview_pixels = Some(rune::Pixels::from_rgba(width, height, rgba));
                    }
                    Err(error) => {
                        state.preview_pixels = None;
                        state.preview_error = Some(error);
                    }
                }
                true
            });
        });
}

/// 解码 → 等比缩到预览尺寸 → 走与导出相同的渲染管线（`full_width/full_height` 给原图尺寸，
/// 版面按比例缩）；返回 `(宽, 高, RGBA8)`。
fn render_preview(
    shared: &WorkerShared,
    path: &Path,
    config: &Config,
) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("读取失败：{error}"))?;
    let limits = Limits {
        max_pixels: MAX_PIXELS,
    };
    let decoded = decode(&bytes, limits).map_err(|error| error.to_string())?;
    let exif = framing_core::exif::parse::read(&bytes)
        .map_err(|error| error.to_string())?
        .filter(|value| !value.is_empty());
    let image = RgbImage::from_decoded(&decoded).map_err(|error| error.to_string())?;
    let long_edge = image.width.max(image.height);
    let (width, height) = if long_edge > PREVIEW_MAX_EDGE {
        let scale = |value: u32| -> u32 {
            let scaled = (u64::from(value) * u64::from(PREVIEW_MAX_EDGE)
                + u64::from(long_edge) / 2)
                / u64::from(long_edge);
            u32::try_from(scaled.max(1)).unwrap_or(1)
        };
        (scale(image.width), scale(image.height))
    } else {
        (image.width, image.height)
    };
    let image = if (width, height) != (image.width, image.height) {
        framing_core::render::resize::resize_rgb(&image, width, height)
            .map_err(|error| error.to_string())?
    } else {
        image
    };
    let book = shared.fonts.get()?;
    let read_logo = |reference: &str| shared.assets.read_logo(reference);
    let render_input = RenderInput {
        image: &image,
        full_width: decoded.width,
        full_height: decoded.height,
        exif,
        config,
        book: book.as_ref(),
        read_logo: &read_logo,
    };
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let rendered = render_with_decoded(&render_input, &options, Some(&decoded))
        .map_err(|error| error.to_string())?;
    let composite = &rendered.composite;
    let mut rgba = Vec::with_capacity(composite.pixels.len() / 3 * 4);
    for pixel in composite.pixels.as_chunks::<3>().0 {
        rgba.extend_from_slice(pixel);
        rgba.push(255);
    }
    Ok((composite.width, composite.height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn output_choice_follows_conflict_policy() {
        let existing = names(&["photo.jpg"]);
        assert_eq!(
            choose_output_name(OutputConflict::Rename, &existing, "photo.jpg", "jpg"),
            OutputChoice::Write("photo-1.jpg".to_string())
        );
        assert_eq!(
            choose_output_name(OutputConflict::Rename, &[], "photo.jpg", "jpg"),
            OutputChoice::Write("photo.jpg".to_string())
        );
        assert_eq!(
            choose_output_name(OutputConflict::Skip, &existing, "photo.jpg", "jpg"),
            OutputChoice::Skip("photo.jpg".to_string())
        );
        assert_eq!(
            choose_output_name(OutputConflict::Skip, &[], "photo.jpg", "jpg"),
            OutputChoice::Write("photo.jpg".to_string())
        );
        assert_eq!(
            choose_output_name(OutputConflict::Overwrite, &existing, "photo.jpg", "jpg"),
            OutputChoice::Write("photo.jpg".to_string())
        );
    }
}
