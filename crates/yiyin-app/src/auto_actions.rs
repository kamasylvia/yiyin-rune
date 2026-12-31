//! `State` 的自动导入草稿/预览/保存动作（保持 T9b 语义：只替换 `autoImport` 节点）。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use framing_core::config::AutoImportConfig;
use rune::TextEdit;
use yiyin_inbox::{Inbox, Ledger, Rules, ScanProgress, SqliteLedger};

use crate::app::State;
use crate::model::now_ms;

fn relative_text(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

impl State {
    /// 原生「选择文件夹」返回的自动导入根目录。
    pub fn set_auto_root(&mut self, path: &Path) {
        self.auto_root_edit = TextEdit::new(path.to_string_lossy().into_owned());
        self.clear_auto_preview();
        self.auto_msg.clear();
        self.auto_msg_is_error = false;
    }

    /// 切换「启用自动导入」草稿；首次打开且尚无 since 时设为当前时刻。
    pub fn toggle_auto_draft(&mut self) {
        self.auto_enabled = !self.auto_enabled;
        if self.auto_enabled && self.auto_since.is_none() {
            let mut config = AutoImportConfig::default();
            config.enable(now_ms() as f64);
            self.auto_since = config.since;
        }
        self.clear_auto_preview();
        self.auto_msg.clear();
        self.auto_msg_is_error = false;
    }

    /// 添加包含规则草稿。
    pub fn add_include(&mut self) {
        let text = self.auto_include_edit.text.trim().to_string();
        if text.is_empty() {
            self.auto_msg = "请输入包含规则（相对根目录的 glob，如 TIFF-PC/*.tif）".to_string();
            self.auto_msg_is_error = true;
            return;
        }
        if !self.auto_includes.contains(&text) {
            self.auto_includes.push(text);
        }
        self.auto_include_edit = TextEdit::new("");
        self.clear_auto_preview();
        self.auto_msg.clear();
        self.auto_msg_is_error = false;
    }

    /// 删除第 `index` 条包含规则草稿。
    pub fn remove_include(&mut self, index: usize) {
        if index < self.auto_includes.len() {
            self.auto_includes.remove(index);
            self.clear_auto_preview();
            self.auto_msg.clear();
            self.auto_msg_is_error = false;
        }
    }

    /// 添加排除路径草稿。
    pub fn add_exclude(&mut self) {
        let text = self.auto_exclude_edit.text.trim().to_string();
        if text.is_empty() {
            self.auto_msg = "请输入排除路径（相对根目录的文件或文件夹）".to_string();
            self.auto_msg_is_error = true;
            return;
        }
        if !self.auto_excludes.contains(&text) {
            self.auto_excludes.push(text);
        }
        self.auto_exclude_edit = TextEdit::new("");
        self.clear_auto_preview();
        self.auto_msg.clear();
        self.auto_msg_is_error = false;
    }

    /// 删除第 `index` 条排除路径草稿。
    pub fn remove_exclude(&mut self, index: usize) {
        if index < self.auto_excludes.len() {
            self.auto_excludes.remove(index);
            self.clear_auto_preview();
            self.auto_msg.clear();
            self.auto_msg_is_error = false;
        }
    }

    /// 清掉预览结果并作废在途扫描（草稿任何改动后调用）。
    pub fn clear_auto_preview(&mut self) {
        self.auto_preview = None;
        self.auto_preview_scanning = false;
        self.auto_scan_progress = None;
        self.auto_preview_request = self.auto_preview_request.wrapping_add(1);
    }

    /// 对当前草稿做只读两轮扫描预览；扫描在后台线程，结果按请求号回写（草稿一改就作废）。
    /// 不创建也不写台账。
    pub fn preview_auto(&mut self) {
        if self.auto_preview_scanning {
            return;
        }
        let root_text = self.auto_root_edit.text.trim().to_string();
        let includes = self.auto_includes.clone();
        let excludes = self.auto_excludes.clone();
        let since = self.auto_since;
        let ledger_path = self.ledger_path.clone();
        self.auto_preview_request = self.auto_preview_request.wrapping_add(1);
        let request = self.auto_preview_request;
        self.auto_preview_scanning = true;
        self.auto_scan_progress = None;
        self.auto_msg = "正在扫描…".to_string();
        self.auto_msg_is_error = false;
        let handle = self.handle.clone();
        let spawned = std::thread::Builder::new()
            .name("yiyin-auto-preview".into())
            .spawn(move || {
                // 进度回调很密（每 1024 个文件或 256 个目录一次），按 120ms 节流回写界面线程。
                let progress_handle = handle.clone();
                let mut last_post = Instant::now();
                let mut on_progress = move |progress: ScanProgress| {
                    if !progress.done && last_post.elapsed() < Duration::from_millis(120) {
                        return;
                    }
                    last_post = Instant::now();
                    let files = progress.files_seen;
                    let dirs = progress.dirs_seen;
                    progress_handle.update_if(move |state, _tx| {
                        if state.auto_preview_request != request {
                            return false;
                        }
                        state.auto_scan_progress = Some((files, dirs));
                        true
                    });
                };
                let result = preview_candidates(
                    &root_text,
                    &includes,
                    &excludes,
                    since,
                    &ledger_path,
                    &mut on_progress,
                );
                handle.update_if(move |state, _tx| {
                    if state.auto_preview_request != request {
                        return false;
                    }
                    state.auto_preview_scanning = false;
                    state.auto_scan_progress = None;
                    match result {
                        Ok(items) => {
                            state.auto_msg = format!("将导入 {} 个文件", items.len());
                            state.auto_msg_is_error = false;
                            state.auto_preview = Some(items);
                        }
                        Err(error) => {
                            state.auto_msg = error;
                            state.auto_msg_is_error = true;
                            state.auto_preview = None;
                        }
                    }
                    true
                });
            });
        if let Err(error) = spawned {
            self.auto_preview_scanning = false;
            self.auto_scan_progress = None;
            self.auto_msg = format!("预览线程启动失败：{error}");
            self.auto_msg_is_error = true;
        }
    }

    fn build_auto_draft(&self) -> Result<AutoImportConfig, String> {
        let root_text = self.auto_root_edit.text.trim().to_string();
        let includes = self.auto_includes.clone();
        let excludes = self.auto_excludes.clone();
        let has_any_rule = !root_text.is_empty() || !includes.is_empty() || !excludes.is_empty();
        let mut since = self.auto_since;
        if self.auto_enabled || has_any_rule {
            if root_text.is_empty() {
                return Err("自动导入根目录为空".to_string());
            }
            let root = PathBuf::from(&root_text);
            if !root.is_absolute() {
                return Err(format!("自动导入根目录必须是绝对路径：{root_text}"));
            }
            if self.auto_enabled && !root.is_dir() {
                return Err(format!("根目录不可用：{root_text}"));
            }
            Rules::new(&root, &includes, &excludes).map_err(|error| error.to_string())?;
        }
        if self.auto_enabled && since.is_none() {
            let mut enabled = AutoImportConfig::default();
            enabled.enable(now_ms() as f64);
            since = enabled.since;
        }
        Ok(AutoImportConfig {
            enabled: self.auto_enabled,
            root: root_text,
            includes,
            since,
            excludes,
        })
    }

    /// 校验并保存 `autoImport` 节；成功后通知自动导入 worker 重新加载。
    pub fn save_auto(&mut self) {
        let auto = match self.build_auto_draft() {
            Ok(auto) => auto,
            Err(error) => {
                self.auto_msg = format!("无法保存：{error}");
                self.auto_msg_is_error = true;
                return;
            }
        };
        let Some(path) = self.config_path.clone() else {
            self.auto_msg = "无法保存：未确定配置文件路径（请设置 YIYIN_CONFIG）".to_string();
            self.auto_msg_is_error = true;
            return;
        };
        match crate::config_store::save_auto_import(&path, &auto, &self.config.version) {
            Ok(()) => {
                self.auto_since = auto.since;
                self.config.auto_import = Some(auto.clone());
                self.clear_auto_preview();
                self.auto_msg = "已保存".to_string();
                self.auto_msg_is_error = false;
                self.auto_worker_error = None;
                self.auto_running = auto.enabled;
                self.auto_sync_pending = auto.enabled;
                self.auto_revision = self.shared.publish_auto(auto, self.effective_config());
            }
            Err(error) => {
                self.auto_msg = format!("保存失败：{error}");
                self.auto_msg_is_error = true;
            }
        }
    }
}

/// 只读两轮扫描：首轮建基线、次轮给候选；台账只读打开，缺台账用内存库。
/// 供 `State::preview_auto` 的后台线程调用（不碰界面状态）。
fn preview_candidates(
    root_text: &str,
    includes: &[String],
    excludes: &[String],
    since: Option<f64>,
    ledger_path: &Path,
    progress: &mut dyn FnMut(ScanProgress),
) -> Result<Vec<String>, String> {
    let root = PathBuf::from(root_text);
    let rules = Rules::new(&root, includes, excludes).map_err(|error| error.to_string())?;
    if !root.is_dir() {
        return Err(format!("根目录不可用：{}", root.display()));
    }
    let ledger: Box<dyn Ledger> = if ledger_path.is_file() {
        Box::new(
            SqliteLedger::open_read_only(ledger_path)
                .map_err(|error| format!("打开台账失败：{error}"))?,
        )
    } else {
        Box::new(
            SqliteLedger::open(Path::new(":memory:"))
                .map_err(|error| format!("打开只读台账失败：{error}"))?,
        )
    };
    let mut inbox = Inbox::new(rules).with_since(since);
    let now = now_ms();
    inbox
        .preview_with_progress(ledger.as_ref(), now, false, progress)
        .map_err(|error| error.to_string())?;
    let outcome = inbox
        .preview_with_progress(ledger.as_ref(), now, false, progress)
        .map_err(|error| error.to_string())?;
    Ok(outcome
        .candidates
        .iter()
        .map(|candidate| relative_text(&candidate.path, &root))
        .collect())
}
