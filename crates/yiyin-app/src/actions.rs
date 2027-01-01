//! `State` 的 Home 交互动作：页面切换、文件队列、参数（含持久化）、手动导出与任务状态。

use std::path::{Path, PathBuf};

use framing_core::config::OutputConflict;
use framing_core::pipeline::OutputFormat;
use rune::{TextEdit, Tx};

use crate::app::{Page, State};
use crate::drafts::SettingsTab;
use crate::model::{
    TaskItem, TaskSource, TaskStatus, collect_paths, describe_outcome, display_name,
    parse_decimal_in_range, parse_integer_in_range,
};
use crate::worker::{self, ManualJob};

fn quantize(value: f32, step: f64) -> f64 {
    (f64::from(value) / step).round() * step
}

impl State {
    /// 返回 Home（设置页的「← 返回」与 Header 设置切换都走这里）。
    pub fn go_home(&mut self) {
        self.page = Page::Home;
        self.format_open = false;
        self.mode_open = false;
        self.conflict_open = false;
        self.open_select = None;
        self.dialog = None;
    }

    /// 进入设置页（保留上次查看的子页；首次为模板设置）。
    pub fn go_settings(&mut self) {
        self.page = Page::Settings;
        self.format_open = false;
        self.conflict_open = false;
        self.open_select = None;
    }

    /// 进入设置页的指定子页（Home 底部参数设置/模板设置按钮使用）。
    pub fn open_settings_tab(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.go_settings();
    }

    /// Header「设置」按钮：Home ↔ 设置页。
    pub fn toggle_settings_page(&mut self) {
        if self.page == Page::Settings {
            self.go_home();
        } else {
            self.go_settings();
        }
    }

    /// 追加拖入/选择得到的路径（支持文件与递归文件夹）。
    pub fn add_paths(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let outcome = collect_paths(&self.files, paths);
        self.files.extend(outcome.added.iter().cloned());
        self.files_note = describe_outcome(&outcome);
        self.export_note.clear();
        self.export_note_is_error = false;
    }

    /// 从队列里移除第 `index` 个文件。
    pub fn remove_file(&mut self, index: usize) {
        if index < self.files.len() {
            let path = self.files.remove(index);
            self.files_note = format!("已移除 {}", display_name(&path));
            if self.preview_path.as_deref() == Some(path.as_path()) {
                self.close_preview();
            }
        }
    }

    /// 清空文件队列，并移除已完成/失败的任务行（进行中的任务保留）。
    pub fn clear_list(&mut self) {
        self.files.clear();
        self.tasks.retain(|task| task.status.is_active());
        self.close_preview();
        self.files_note = "已清空列表".to_string();
        self.export_note.clear();
        self.export_note_is_error = false;
    }

    /// 移除一条已完成/失败的任务行（进行中的不可移除）。
    pub fn remove_task(&mut self, id: u64) {
        if let Some(index) = self
            .tasks
            .iter()
            .position(|task| task.id == id && !task.status.is_active())
        {
            self.tasks.remove(index);
        }
    }

    /// 当前 Home 参数对应的候选配置（输出目录 + 8 个渲染参数；模板/字段/字体沿用已保存配置）。
    fn home_candidate(&self) -> framing_core::config::Config {
        let mut config = self.config.clone();
        config.output = self.output_edit.text.trim().to_string();
        config.options.radius = self.radius;
        config.options.radius_show = self.radius_show;
        config.options.shadow = self.shadow;
        config.options.shadow_show = self.shadow_show;
        config.options.solid_bg = self.solid_bg;
        config.options.solid_color = self.color_edit.text.trim().to_string();
        config.options.gpu_accel = self.gpu_accel;
        config.options.bg_blur = self.bg_blur;
        config.options.quality = self.quality;
        config.options.lossless = self.lossless && self.format.supports_lossless();
        config.options.max_size_mb = if self.size_limit && !self.lossless {
            self.max_size_mb
        } else {
            0.0
        };
        config.options.output_format = self.format.as_str().to_string();
        config.options.output_conflict = self.conflict;
        config
    }

    /// 参数/输出目录变化后刷新渲染快照；校验通过时写盘。
    fn home_changed(&mut self) {
        self.publish_render();
        if self.output_error().is_some() || self.color_error().is_some() {
            return;
        }
        let candidate = self.home_candidate();
        let _ = self.persist_candidate(candidate);
        self.refresh_preview();
    }

    /// 原生「选择目录」返回的输出目录（立即写盘）。
    pub fn set_output_dir(&mut self, path: &Path) {
        self.output_edit = TextEdit::new(path.to_string_lossy().into_owned());
        self.export_note.clear();
        self.export_note_is_error = false;
        self.home_changed();
    }

    /// 提交输出目录输入框（失焦/回车）；非法路径保留错误提示且不写盘。
    pub fn commit_output_input(&mut self) {
        self.export_note.clear();
        self.export_note_is_error = false;
        if let Some(error) = self.output_error() {
            self.set_export_error(error);
            return;
        }
        self.home_changed();
    }

    // ── 参数：滑块与数值输入框 ────────────────────────────────────────
    /// 圆角滑块（0–50，步长 0.5）；拖动结束/键盘步进时写盘。
    pub fn set_radius(&mut self, value: f32) {
        if !self.radius_show {
            return;
        }
        self.radius = quantize(value, 0.5).clamp(0.0, 50.0);
        self.radius_edit = TextEdit::new(format!("{:.1}", self.radius));
        self.radius_error = None;
        self.home_changed();
    }

    /// 圆角滑块带完成标志的回调。
    pub fn set_radius_with_done(&mut self, value: f32, done: bool) {
        if !done {
            if !self.radius_show {
                return;
            }
            self.radius = quantize(value, 0.5).clamp(0.0, 50.0);
            self.radius_edit = TextEdit::new(format!("{:.1}", self.radius));
            self.radius_error = None;
            self.publish_render();
            return;
        }
        self.set_radius(value);
    }

    /// 提交圆角数值框（失焦 / 回车）。
    pub fn commit_radius_input(&mut self) {
        if !self.radius_show {
            return;
        }
        match parse_decimal_in_range(&self.radius_edit.text, 0.0, 50.0) {
            Ok(value) => {
                self.radius = value;
                self.radius_edit = TextEdit::new(format!("{value:.1}"));
                self.radius_error = None;
                self.home_changed();
            }
            Err(error) => self.radius_error = Some(error),
        }
    }

    /// 切换圆角启用（`options.radius_show`）。
    pub fn toggle_radius_show(&mut self) {
        self.radius_show = !self.radius_show;
        self.home_changed();
    }

    /// 阴影滑块（0–50，步长 0.5）。
    pub fn set_shadow(&mut self, value: f32) {
        if !self.shadow_show {
            return;
        }
        self.shadow = quantize(value, 0.5).clamp(0.0, 50.0);
        self.shadow_edit = TextEdit::new(format!("{:.1}", self.shadow));
        self.shadow_error = None;
        self.home_changed();
    }

    /// 阴影滑块带完成标志的回调。
    pub fn set_shadow_with_done(&mut self, value: f32, done: bool) {
        if !done {
            if !self.shadow_show {
                return;
            }
            self.shadow = quantize(value, 0.5).clamp(0.0, 50.0);
            self.shadow_edit = TextEdit::new(format!("{:.1}", self.shadow));
            self.shadow_error = None;
            self.publish_render();
            return;
        }
        self.set_shadow(value);
    }

    /// 提交阴影数值框（失焦 / 回车）。
    pub fn commit_shadow_input(&mut self) {
        if !self.shadow_show {
            return;
        }
        match parse_decimal_in_range(&self.shadow_edit.text, 0.0, 50.0) {
            Ok(value) => {
                self.shadow = value;
                self.shadow_edit = TextEdit::new(format!("{value:.1}"));
                self.shadow_error = None;
                self.home_changed();
            }
            Err(error) => self.shadow_error = Some(error),
        }
    }

    /// 切换阴影启用（`options.shadow_show`）。
    pub fn toggle_shadow_show(&mut self) {
        self.shadow_show = !self.shadow_show;
        self.home_changed();
    }

    /// 背景模糊滑块（0–100，整数）。
    pub fn set_bg_blur(&mut self, value: f32) {
        self.bg_blur = quantize(value, 1.0).clamp(0.0, 100.0);
        self.blur_edit = TextEdit::new(format!("{:.0}", self.bg_blur));
        self.blur_error = None;
        self.home_changed();
    }

    /// 背景模糊滑块带完成标志的回调。
    pub fn set_bg_blur_with_done(&mut self, value: f32, done: bool) {
        if !done {
            self.bg_blur = quantize(value, 1.0).clamp(0.0, 100.0);
            self.blur_edit = TextEdit::new(format!("{:.0}", self.bg_blur));
            self.blur_error = None;
            self.publish_render();
            return;
        }
        self.set_bg_blur(value);
    }

    /// 提交背景模糊数值框。
    pub fn commit_blur_input(&mut self) {
        match parse_integer_in_range(&self.blur_edit.text, 0, 100) {
            Ok(value) => {
                self.bg_blur = value as f64;
                self.blur_edit = TextEdit::new(format!("{value}"));
                self.blur_error = None;
                self.home_changed();
            }
            Err(error) => self.blur_error = Some(error),
        }
    }

    /// 提交输出质量数值框。
    pub fn commit_quality_input(&mut self) {
        match parse_integer_in_range(&self.quality_edit.text, 1, 100) {
            Ok(value) => {
                self.quality = value as f64;
                self.quality_edit = TextEdit::new(format!("{value}"));
                self.quality_error = None;
                self.home_changed();
            }
            Err(error) => self.quality_error = Some(error),
        }
    }

    /// 压缩模式下拉回调（输出质量 / 最大体积 / 无损）。JPEG 没有无损模式。
    pub fn choose_compression_mode(&mut self, label: &str) {
        match label {
            "无损" => {
                if !self.format.supports_lossless() {
                    return;
                }
                self.lossless = true;
                self.size_limit = false;
            }
            "最大体积" => {
                self.lossless = false;
                self.size_limit = true;
            }
            _ => {
                self.lossless = false;
                self.size_limit = false;
            }
        }
        self.mode_open = false;
        self.home_changed();
    }

    /// 「同名文件」下拉回调：跳过 / 重命名 / 覆盖。
    pub fn choose_output_conflict(&mut self, label: &str) {
        self.conflict = match label {
            "跳过" => OutputConflict::Skip,
            "覆盖" => OutputConflict::Overwrite,
            _ => OutputConflict::Rename,
        };
        self.conflict_open = false;
        self.home_changed();
    }

    /// 提交输出大小上限数值框（MB，0.1–1000，一位小数）。
    pub fn commit_max_size_input(&mut self) {
        match parse_decimal_in_range(&self.max_size_edit.text, 0.1, 1000.0) {
            Ok(value) => {
                self.max_size_mb = value;
                self.max_size_edit = TextEdit::new(format!("{value}"));
                self.max_size_error = None;
                self.home_changed();
            }
            Err(error) => self.max_size_error = Some(error),
        }
    }

    /// 纯色背景开关。
    pub fn toggle_solid_bg(&mut self) {
        self.solid_bg = !self.solid_bg;
        self.home_changed();
    }

    /// wgpu GPU 合成开关。
    pub fn toggle_gpu_accel(&mut self) {
        self.gpu_accel = !self.gpu_accel;
        self.home_changed();
    }

    /// 颜色文本变化时刷新渲染快照（校验通过即写盘；错误在界面即时计算）。
    pub fn color_changed(&mut self) {
        self.home_changed();
    }

    /// 输出格式下拉回调（JPEG / WebP / HEIC）。切到不支持无损的格式时退出无损模式。
    pub fn choose_format(&mut self, label: &str) {
        self.format = OutputFormat::from_config(&label.to_ascii_lowercase());
        if !self.format.supports_lossless() {
            self.lossless = false;
        }
        self.format_open = false;
        self.mode_open = false;
        self.home_changed();
    }

    /// 首页字体下拉回调：写入 `options.font` 并落盘，随后刷新预览。
    pub fn choose_home_font(&mut self, label: &str) {
        let mut candidate = self.config.clone();
        candidate.options.font = label.to_string();
        let _ = self.persist_candidate(candidate);
        self.refresh_preview();
    }

    /// 点击图片行（队列行或任务行）：选中则打开单图预览，再点同一张则关闭。
    pub fn select_preview(&mut self, path: PathBuf, tx: &mut Tx) {
        if self.preview_path.as_deref() == Some(path.as_path()) {
            self.close_preview();
            return;
        }
        self.preview_path = Some(path);
        self.refresh_preview();
        self.open_preview_window(tx);
    }

    /// 打开独立预览弹窗；已开着就置前聚焦（共享 State 变更会自动刷新其内容）。
    fn open_preview_window(&mut self, tx: &mut Tx) {
        if let Some(handle) = &self.preview_window
            && !handle.is_closed()
        {
            handle.raise();
            handle.focus();
            return;
        }
        self.preview_window = Some(tx.open_shared_window(crate::ui::preview_window::spec()));
    }

    /// 关闭单图预览（含独立弹窗）并作废在途渲染。
    pub fn close_preview(&mut self) {
        self.preview_path = None;
        self.preview_pixels = None;
        self.preview_error = None;
        self.preview_loading = false;
        self.preview_request = self.preview_request.wrapping_add(1);
        if let Some(handle) = self.preview_window.take() {
            handle.close();
        }
    }

    /// 按当前选中项与当前参数重开一次后台预览渲染（参数提交后调用）。
    pub fn refresh_preview(&mut self) {
        self.preview_request = self.preview_request.wrapping_add(1);
        let request = self.preview_request;
        self.preview_pixels = None;
        self.preview_error = None;
        let Some(path) = self.preview_path.clone() else {
            self.preview_loading = false;
            return;
        };
        self.preview_loading = true;
        worker::spawn_preview(
            self.handle.clone(),
            self.shared.clone(),
            path,
            self.effective_config(),
            request,
        );
    }

    /// 点击「生成印框」：校验后把队列快照交给后台导出线程。
    pub fn start_export(&mut self) {
        if self.manual_export_active() {
            self.set_export_error("正在生成，请等待当前任务完成".to_string());
            return;
        }
        let error = self.validation_error().or_else(|| {
            self.files
                .is_empty()
                .then(|| "请先添加要处理的照片".to_string())
        });
        if let Some(error) = error {
            self.set_export_error(error);
            return;
        }
        let output_text = self.output_edit.text.trim().to_string();
        let out_dir = PathBuf::from(&output_text);
        let count = self.files.len();
        let first_id = self.next_task_id;
        let mut job = ManualJob {
            config: self.effective_config(),
            files: self.files.clone(),
            ids: Vec::with_capacity(count),
            out_dir,
        };
        for file in &self.files {
            let id = self.next_task_id;
            self.next_task_id += 1;
            job.ids.push(id);
            self.tasks.push(TaskItem {
                id,
                name: display_name(file),
                source: TaskSource::Manual,
                status: TaskStatus::Waiting,
                detail: "等待处理".to_string(),
                key: file.display().to_string(),
            });
        }
        let handle = self.handle.clone();
        let shared = self.shared.clone();
        let spawned = std::thread::Builder::new()
            .name("yiyin-export".to_string())
            .spawn(move || worker::run_manual_job(handle, shared, job));
        match spawned {
            Ok(_) => {
                self.files_note.clear();
                self.export_note = format!("已开始处理 {count} 个文件");
                self.export_note_is_error = false;
            }
            Err(error) => {
                let message = format!("无法启动导出线程：{error}");
                for task in self
                    .tasks
                    .iter_mut()
                    .filter(|task| task.source == TaskSource::Manual && task.id >= first_id)
                {
                    task.status = TaskStatus::Failed;
                    task.detail = message.clone();
                }
                self.set_export_error(message);
            }
        }
    }

    fn set_export_error(&mut self, message: String) {
        self.export_note = message;
        self.export_note_is_error = true;
    }

    /// 后台线程回报某个手动任务的新状态。
    pub fn set_task_status(&mut self, id: u64, status: TaskStatus, detail: String) {
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
            task.status = status;
            task.detail = detail;
        }
        if !self.manual_export_active() && self.export_note.starts_with("已开始处理") {
            self.export_note.clear();
            self.export_note_is_error = false;
        }
    }

    /// 自动导入 worker 认领到文件：新增或复用一行自动任务。
    pub fn apply_auto_started(&mut self, key: String, name: String) {
        if let Some(task) = self
            .tasks
            .iter_mut()
            .find(|task| task.source == TaskSource::Auto && task.key == key)
        {
            task.status = TaskStatus::Processing;
            task.detail = "正在渲染…".to_string();
            task.name = name;
            return;
        }
        let id = self.next_task_id;
        self.next_task_id += 1;
        self.tasks.push(TaskItem {
            id,
            name,
            source: TaskSource::Auto,
            status: TaskStatus::Processing,
            detail: "正在渲染…".to_string(),
            key,
        });
    }

    /// 自动导入 worker 处理完一个任务。
    pub fn apply_auto_finished(&mut self, key: &str, result: Result<(TaskStatus, String), String>) {
        let (status, detail) = match result {
            Ok((status, detail)) => (status, detail),
            Err(error) => (TaskStatus::Failed, error),
        };
        if let Some(task) = self
            .tasks
            .iter_mut()
            .find(|task| task.source == TaskSource::Auto && task.key == key)
        {
            task.status = status;
            task.detail = detail;
            return;
        }
        let id = self.next_task_id;
        self.next_task_id += 1;
        let name = Path::new(key)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| key.to_string());
        self.tasks.push(TaskItem {
            id,
            name,
            source: TaskSource::Auto,
            status,
            detail,
            key: key.to_string(),
        });
    }

    /// 自动导入 worker 一轮结束；只接受当前 revision 的结果。
    pub fn apply_auto_round(&mut self, revision: u64, error: Option<String>) {
        if revision == self.auto_revision {
            self.auto_worker_error = error;
            self.auto_sync_pending = false;
        }
    }
}
