//! 单个文件的处理与 panic 隔离。
//!
//! 每个输入文件的任务体由 [`run_guarded`] 用 `catch_unwind` 包住：panic 记成该
//! 文件的失败（状态 `panic`，文案带「内部错误」），队列里的其它文件继续处理。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use framing_core::codec::{ChromaSubsampling, Limits, decode, probe};
use framing_core::config::{Config, OutputConflict};
use framing_core::error::Error;
use framing_core::font::FontBook;
use framing_core::pipeline::{
    EncodeOptions, GeometryInput, OutputFormat, RenderInput, RenderOptions, encode_with_report,
    render_with_decoded, size_limit_bytes,
};
use framing_core::render::image::RgbImage;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 一个要处理的输入文件。
#[derive(Debug, Clone)]
pub struct TaskSpec {
    /// 输入图片路径。
    pub input: PathBuf,
    /// 输出目录里的成品文件名（已由 [`prepare_names`] 前的命名步骤去重）。
    pub output_name: String,
    /// `timing.json` 里展示的名字（输入文件名）。
    pub name: String,
}

/// 同一批任务共享的只读上下文。
#[derive(Debug)]
pub struct TaskContext<'a> {
    /// 生效配置。
    pub config: &'a Config,
    /// 字体簿。
    pub book: &'a FontBook,
    /// 品牌图标目录。
    pub logos: &'a Path,
    /// 输出根目录。
    pub out_dir: &'a Path,
    /// 解码像素上限。
    pub limits: Limits,
}

/// 单个文件在 `timing.json` 中的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// 成功。
    Ok,
    /// 输出目录已有同名文件，按「跳过」策略未处理。
    Skipped,
    /// 处理失败（输入、管线或写入错误）。
    Error,
    /// 任务体 panic，已被隔离。
    Panic,
}

impl TaskStatus {
    /// 返回 JSON 里的状态字符串：`"ok"`、`"skipped"`、`"error"` 或 `"panic"`。
    ///
    /// ```
    /// use yiyin_cli::task::TaskStatus;
    /// assert_eq!(TaskStatus::Panic.as_str(), "panic");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Skipped => "skipped",
            Self::Error => "error",
            Self::Panic => "panic",
        }
    }
}

/// 单个文件处理完后的去向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskDisposition {
    /// 已渲染并写出成品。
    Done,
    /// 输出目录已有同名文件，按「跳过」策略未处理。
    Skipped,
}

/// 一个文件的处理结果（写进 `timing.json` 的任务数组）。
#[derive(Debug, Clone)]
pub struct TaskOutcome {
    /// 输入文件名。
    pub name: String,
    /// 耗时（毫秒）。
    pub ms: u64,
    /// 状态。
    pub status: TaskStatus,
    /// 失败或 panic 的说明；成功时为 `None`。
    pub error: Option<String>,
}

/// 任务体失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskFailure {
    /// 任务体返回错误。
    Error(String),
    /// 任务体 panic。
    Panic(String),
}

fn data_error(message: impl Into<String>) -> Error {
    Error::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        message.into(),
    ))
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "未知 panic 载荷".to_string()
    }
}

/// 用 `catch_unwind` 包住一个文件的任务体。
///
/// 正常返回 `Ok(())`；任务体返回错误得到 [`TaskFailure::Error`]；panic 被捕获并
/// 得到文案带「内部错误」的 [`TaskFailure::Panic`]，不会传到工人线程之外。
///
/// ```
/// use yiyin_cli::task::{TaskFailure, run_guarded};
/// let outcome = run_guarded(|| panic!("合成步骤崩溃"));
/// match outcome {
///     Err(TaskFailure::Panic(message)) => assert!(message.contains("内部错误")),
///     other => panic!("预期 panic，得到 {other:?}"),
/// }
/// ```
pub fn run_guarded<F>(body: F) -> Result<(), TaskFailure>
where
    F: FnOnce() -> Result<(), Error> + std::panic::UnwindSafe,
{
    match std::panic::catch_unwind(body) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(TaskFailure::Error(error.to_string())),
        Err(payload) => Err(TaskFailure::Panic(format!(
            "内部错误：{}",
            panic_message(payload.as_ref())
        ))),
    }
}

/// 输入文件名去掉最后一个扩展名（与 Node `path.parse(base).name` 一致）。
///
/// ```
/// use std::path::Path;
/// use yiyin_cli::task::input_stem;
/// assert_eq!(input_stem(Path::new("dir/a.b.jpg")), "a.b");
/// assert_eq!(input_stem(Path::new(".hidden")), ".hidden");
/// ```
pub fn input_stem(input: &Path) -> String {
    let base = input
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if base == "." || base == ".." {
        return base;
    }
    match base.rfind('.') {
        Some(index) if index > 0 => base[..index].to_string(),
        _ => base,
    }
}

/// 按图标地址或文件名从品牌图标目录读取 SVG。
///
/// ```
/// use std::path::Path;
/// use yiyin_cli::task::read_logo_file;
/// assert!(read_logo_file(Path::new("/nonexistent"), "sony.svg").is_none());
/// ```
pub fn read_logo_file(logo_dir: &Path, reference: &str) -> Option<String> {
    let name = reference.rsplit('/').next().unwrap_or(reference);
    std::fs::read_to_string(logo_dir.join(name)).ok()
}

/// 由配置得出编码参数（JPEG 4:2:0；格式与质量取配置，质量 0 按 100）。
///
/// ```
/// use framing_core::config::Config;
/// use yiyin_cli::task::encode_options_for;
/// let options = encode_options_for(&Config::default()).unwrap();
/// assert_eq!(options.quality, 100);
/// ```
pub fn encode_options_for(config: &Config) -> Result<EncodeOptions, Error> {
    let format = OutputFormat::from_config(&config.options.output_format);
    let lossless = config.options.lossless;
    if lossless && !format.supports_lossless() {
        return Err(data_error(
            "JPEG 不支持无损输出，请改用 WebP 或 HEIC".to_string(),
        ));
    }
    let raw_quality = config.options.quality;
    let quality_value = if raw_quality != 0.0 && !raw_quality.is_nan() {
        raw_quality
    } else {
        100.0
    };
    if !quality_value.is_finite() || !(1.0..=100.0).contains(&quality_value) {
        return Err(data_error(format!(
            "输出质量超出 1 到 100：{quality_value}"
        )));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "质量已限定在 1..=100 的闭区间内"
    )]
    let quality = quality_value.round() as u8;
    Ok(EncodeOptions {
        format,
        quality,
        chroma: ChromaSubsampling::F420,
        max_size_bytes: if lossless {
            None
        } else {
            size_limit_bytes(config.options.max_size_mb)
        },
        lossless,
    })
}

/// 原子写文件：先写同目录临时文件，再改名到目标路径。
///
/// ```
/// let dir = std::env::temp_dir().join(format!("yiyin-cli-doc-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// let path = dir.join("sample.bin");
/// yiyin_cli::task::write_file_atomic(&path, b"hi").unwrap();
/// assert_eq!(std::fs::read(&path).unwrap(), b"hi");
/// let _ = std::fs::remove_dir_all(&dir);
/// ```
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "out".to_string());
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(".{name}.{}.{counter}.tmp", std::process::id()));
    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        if let Err(error) = file.write_all(bytes) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error.into());
        }
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}

/// 解析任务配置里的字面量 JSON 文本，失败时带上上下文。
fn pretty_json(value: &serde_json::Value) -> Result<String, Error> {
    serde_json::to_string_pretty(value)
        .map_err(|error| data_error(format!("转储 JSON 序列化失败：{error}")))
}

/// 处理一个输入文件：解码、整图画管线、编码并写出 `output/` 与 `dump/`。
///
/// 输出目录已有同名文件且配置为「跳过」时直接返回 [`TaskDisposition::Skipped`]，不读输入、
/// 不写成品和 dump。其余情况任一阶段失败都返回错误；只有全部渲染与编码成功后才开始写文件，成品经临时
/// 文件改名落盘，`dump/<输入文件名去扩展名>/` 下写 `geometry.json`、`exif.json`
/// （全空为 `null`）、`text_N.png`、`mask.png` 与 `composite.png`。
///
/// ```
/// use yiyin_cli::task::{TaskContext, TaskSpec, process_task};
/// use framing_core::config::Config;
/// use framing_core::font::FontBook;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let context = TaskContext {
///     config: &config,
///     book: &book,
///     logos: std::path::Path::new("."),
///     out_dir: std::path::Path::new("."),
///     limits: Default::default(),
/// };
/// let spec = TaskSpec {
///     input: std::path::PathBuf::from("missing-input.jpg"),
///     output_name: "missing-input.jpg".into(),
///     name: "missing-input.jpg".into(),
/// };
/// assert!(process_task(&spec, &context).is_err());
/// ```
pub fn process_task(spec: &TaskSpec, context: &TaskContext<'_>) -> Result<TaskDisposition, Error> {
    let output_dir = context.out_dir.join("output");
    let output_path = output_dir.join(&spec.output_name);
    if context.config.options.output_conflict == OutputConflict::Skip && output_path.exists() {
        return Ok(TaskDisposition::Skipped);
    }
    let bytes = std::fs::read(&spec.input)?;
    let decoded = decode(&bytes, context.limits)?;
    let header = probe(&bytes)?;
    let exif = framing_core::exif::parse::read(&bytes)?.filter(|value| !value.is_empty());
    let image = RgbImage::from_decoded(&decoded)?;
    let logos = context.logos;
    let read_logo = |reference: &str| read_logo_file(logos, reference);
    let render_input = RenderInput {
        image: &image,
        full_width: decoded.width,
        full_height: decoded.height,
        exif: exif.clone(),
        config: context.config,
        book: context.book,
        read_logo: &read_logo,
    };
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let mut rendered = render_with_decoded(&render_input, &options, Some(&decoded))?;
    rendered.geometry.input = GeometryInput {
        width: header.width,
        height: header.height,
        orientation: header.orientation,
        density: header.density,
        oriented_width: decoded.width,
        oriented_height: decoded.height,
    };
    let encode_options = encode_options_for(context.config)?;
    let encoded = encode_with_report(&rendered, &encode_options)?;
    if !encoded.limit_met {
        eprintln!(
            "警告：{} 无法压到 {} MB 以内，已按最低质量输出（{:.2} MB）",
            spec.input.display(),
            context.config.options.max_size_mb,
            encoded.bytes.len() as f64 / 1_000_000.0
        );
    }
    let encoded = encoded.bytes;

    let stem = input_stem(&spec.input);
    let dump_dir = context.out_dir.join("dump").join(stem);
    std::fs::create_dir_all(&dump_dir)?;
    std::fs::create_dir_all(&output_dir)?;

    let geometry_text = format!("{}\n", pretty_json(&rendered.geometry.to_json_value())?);
    write_file_atomic(&dump_dir.join("geometry.json"), geometry_text.as_bytes())?;

    let exif_text = match &rendered.exif {
        Some(exif) => {
            let value: serde_json::Value = serde_json::from_str(&exif.to_json_string())
                .map_err(|error| data_error(format!("EXIF JSON 解析失败：{error}")))?;
            format!("{}\n", pretty_json(&value)?)
        }
        None => "null\n".to_string(),
    };
    write_file_atomic(&dump_dir.join("exif.json"), exif_text.as_bytes())?;

    for (index, (_placement, layer)) in rendered.texts.iter().enumerate() {
        let png = layer.encode_png()?;
        write_file_atomic(&dump_dir.join(format!("text_{index}.png")), &png)?;
    }
    if let Some(mask) = &rendered.mask {
        let png = mask.image.encode_png()?;
        write_file_atomic(&dump_dir.join("mask.png"), &png)?;
    }
    let composite_png = rendered.composite.encode_png()?;
    write_file_atomic(&dump_dir.join("composite.png"), &composite_png)?;

    write_file_atomic(&output_path, &encoded)?;
    Ok(TaskDisposition::Done)
}
