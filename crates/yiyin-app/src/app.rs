//! 应用状态：当前页、设置子页/对话框、文件队列、参数、任务列表与自动导入草稿/运行态。

use std::path::PathBuf;
use std::sync::Arc;

use framing_core::config::{Config, OutputConflict};
use framing_core::pipeline::OutputFormat;
use rune::{AppHandle, Pixels, TextEdit, WindowHandle};
use rune_kit::{ComboboxState, Kit};

use crate::config_store::Startup;
use crate::drafts::{DialogState, SettingsTab};
use crate::model::{TaskItem, TaskSource, TaskStatus, validate_color};
use crate::theme;
use crate::worker::{self, WorkerShared};

/// 自动导入模块是否开放。暂时屏蔽设置页入口与后台 worker，已有配置和台账保留。
pub const AUTO_IMPORT_ENABLED: bool = false;

/// 设置页「字体」子页是否开放。暂时屏蔽；用户字体文件不再提供添加/删除入口。
pub const FONT_SETTINGS_ENABLED: bool = false;

/// 当前视图（同窗口切换）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Home：参数栏 + 图片任务列表 + 底部按钮行。
    Home,
    /// 设置页：左子导航 + 右侧子页内容。
    Settings,
}

/// 全部界面状态。只在 UI 线程上被读写；后台线程通过 `AppHandle::update_if` 排队修改。
pub struct State {
    /// 当前产品主题（浅色）。
    pub kit: Kit,
    /// 写回状态的线程安全句柄（交给后台 worker）。
    pub handle: AppHandle<State>,
    /// 与后台线程共享的控制块。
    pub shared: Arc<WorkerShared>,
    /// 配置文件路径（保存用）。
    pub config_path: Option<PathBuf>,
    /// 与 `yiyin-cli` 共用的台账文件路径。
    pub ledger_path: PathBuf,
    /// 用户字体目录（`<config_dir>/font`）。
    pub font_dir: PathBuf,
    /// 字段素材目录（`<config_dir>/static`）。
    pub static_dir: PathBuf,
    /// 内置 Logo 目录。
    pub logos_dir: PathBuf,
    /// 内置 Logo 文件名列表（供素材选择网格）。
    pub logo_files: Vec<String>,
    /// 启动时加载的配置（界面里的修改先构造成候选配置再写盘）。
    pub config: Config,
    /// 启动配置告警（一次性展示）。
    pub config_warnings: Vec<String>,
    /// 最近一次配置读写错误（界面可见）。
    pub config_error: Option<String>,
    /// 当前页。
    pub page: Page,
    /// 设置页当前子导航项（也是下次进入设置页的默认子页）。
    pub settings_tab: SettingsTab,
    /// 当前打开的对话框。
    pub dialog: Option<DialogState>,
    /// 当前展开的下拉选择器 id（同一时刻只展开一个）。
    pub open_select: Option<String>,
    /// 首页字体选择器（可搜索下拉）状态。
    pub font_combo: ComboboxState,
    /// 设置页「默认字体」选择器状态。
    pub default_font_combo: ComboboxState,
    /// 模板对话框「字体」选择器状态。
    pub template_font_combo: ComboboxState,
    /// 字段对话框「字体」选择器状态。
    pub field_font_combo: ComboboxState,
    /// 系统字体族名（启动后后台扫描；`None` = 尚未就绪）。
    pub system_fonts: Option<Vec<String>>,
    /// 单图预览选中的输入文件路径（`None` = 未打开预览）。
    pub preview_path: Option<PathBuf>,
    /// 独立预览弹窗的窗口句柄（`None` = 弹窗未打开）。
    pub preview_window: Option<WindowHandle>,
    /// 预览请求号：只有与当前值相同的结果才写回（丢弃过期渲染）。
    pub preview_request: u64,
    /// 当前预览图（已渲染的 RGBA 像素）。
    pub preview_pixels: Option<Pixels>,
    /// 预览是否在后台生成中。
    pub preview_loading: bool,
    /// 预览失败信息。
    pub preview_error: Option<String>,
    /// 右侧区域是否正在接收文件拖入（高亮用）。
    pub drop_hover: bool,

    /// 当前待处理文件队列（绝对路径）。
    pub files: Vec<PathBuf>,
    /// 文件区提示（添加/跳过/移除后的反馈）。
    pub files_note: String,

    /// 格式下拉是否展开。
    pub format_open: bool,
    /// 压缩模式下拉（输出质量 / 最大体积 / 无损）是否展开。
    pub mode_open: bool,
    /// 「同名文件」下拉（跳过 / 重命名 / 覆盖）是否展开。
    pub conflict_open: bool,
    /// 输出目录里已存在同名输出文件时的行为。
    pub conflict: OutputConflict,
    /// 圆角（`options.radius`，0–50）。
    pub radius: f64,
    /// 是否启用圆角（`options.radius_show`）。
    pub radius_show: bool,
    /// 阴影（`options.shadow`，0–50）。
    pub shadow: f64,
    /// 是否启用阴影（`options.shadow_show`）。
    pub shadow_show: bool,
    /// 背景模糊（`options.bg_blur`，0–100 整数）。
    pub bg_blur: f64,
    /// 输出质量（`options.quality`，1–100 整数）。
    pub quality: f64,
    /// 是否按「输出不大于 X MB」限制（开启时输出质量不生效，二选一）。
    pub size_limit: bool,
    /// 无损输出（仅 WebP / HEIC；开启时质量与体积上限均不生效）。
    pub lossless: bool,
    /// 输出大小上限（MB，0.1–1000，一位小数）。
    pub max_size_mb: f64,
    /// 纯色背景开关（`options.solid_bg`）。
    pub solid_bg: bool,
    /// wgpu GPU 合成开关（`options.gpu_accel`）。
    pub gpu_accel: bool,
    /// 纯色背景颜色输入。
    pub color_edit: TextEdit,
    /// 输出格式（JPEG / WebP / HEIC）。
    pub format: OutputFormat,
    /// 输出目录输入。
    pub output_edit: TextEdit,
    /// 生成按钮旁/下方的状态或校验提示。
    pub export_note: String,
    /// `export_note` 是否为错误（红色显示）。
    pub export_note_is_error: bool,

    /// 圆角数值输入框。
    pub radius_edit: TextEdit,
    /// 阴影数值输入框。
    pub shadow_edit: TextEdit,
    /// 背景模糊数值输入框。
    pub blur_edit: TextEdit,
    /// 输出质量数值输入框。
    pub quality_edit: TextEdit,
    /// 输出大小上限数值输入框。
    pub max_size_edit: TextEdit,
    /// 输出大小上限输入错误。
    pub max_size_error: Option<String>,
    /// 圆角输入错误（就地显示）。
    pub radius_error: Option<String>,
    /// 阴影输入错误。
    pub shadow_error: Option<String>,
    /// 背景模糊输入错误。
    pub blur_error: Option<String>,
    /// 输出质量输入错误。
    pub quality_error: Option<String>,

    /// 任务列表（手动导出 + 自动导入）。
    pub tasks: Vec<TaskItem>,
    /// 下一个任务 id。
    pub next_task_id: u64,

    /// 自动导入草稿：启用开关。
    pub auto_enabled: bool,
    /// 后台 worker 当前实际按启用状态运行（来自最近一次已保存配置）。
    pub auto_running: bool,
    /// 自动导入草稿：根目录输入。
    pub auto_root_edit: TextEdit,
    /// 自动导入草稿：include 规则。
    pub auto_includes: Vec<String>,
    /// 新增 include 的输入框。
    pub auto_include_edit: TextEdit,
    /// 自动导入草稿：exclude 路径。
    pub auto_excludes: Vec<String>,
    /// 新增 exclude 的输入框。
    pub auto_exclude_edit: TextEdit,
    /// 自动导入草稿：生效起点（Unix epoch 毫秒）。
    pub auto_since: Option<f64>,
    /// 预览/保存反馈文案。
    pub auto_msg: String,
    /// `auto_msg` 是否为错误（用于红色显示）。
    pub auto_msg_is_error: bool,
    /// 预览候选相对路径；`None` 表示尚未预览/预览失败。
    pub auto_preview: Option<Vec<String>>,
    /// 预览扫描请求号（草稿一改就作废在途结果）。
    pub auto_preview_request: u64,
    /// 预览是否正在后台扫描（期间按钮禁用，`--settle` 等待）。
    pub auto_preview_scanning: bool,
    /// 预览扫描进度：`(已看文件数, 已看目录数)`；扫描结束后清空。
    pub auto_scan_progress: Option<(usize, usize)>,
    /// 自动导入 worker 报告的异常（如「根目录不可用」）；`None` 表示正常监听。
    pub auto_worker_error: Option<String>,
    /// 自动导入 worker 是否还在等待当前 revision 的首轮扫描完成（`--settle` 用）。
    pub auto_sync_pending: bool,
    /// 当前下发给自动导入 worker 的配置 revision。
    pub auto_revision: u64,
}

/// 控件值域有限，f64 到 f32 足够界面显示。
pub(crate) fn to_f32(value: f64) -> f32 {
    value as f32
}

impl State {
    /// 由启动上下文构造状态，发布初始配置并拉起自动导入 worker。
    pub fn new(handle: AppHandle<State>, startup: Startup, shared: Arc<WorkerShared>) -> Self {
        let Startup {
            font_dir,
            static_dir,
            logos_dir,
            config_path,
            ledger_path,
            config,
            warnings,
            ..
        } = startup;
        let auto = config.auto_import.clone().unwrap_or_default();
        let options = config.options.clone();
        let lossless = options.lossless
            && OutputFormat::from_config(&options.output_format).supports_lossless();
        let auto_sync_pending = AUTO_IMPORT_ENABLED && auto.enabled;
        let logo_files =
            crate::assets::AssetPaths::new(logos_dir.clone(), static_dir.clone()).logo_files();
        let config_warnings = warnings
            .iter()
            .map(|warning| format!("{}：{}", warning.field, warning.message))
            .collect();
        let mut state = Self {
            kit: theme::kit(),
            handle: handle.clone(),
            shared,
            config_path,
            ledger_path,
            font_dir,
            static_dir,
            logos_dir,
            logo_files,
            config_warnings,
            config_error: None,
            radius: options.radius,
            radius_show: options.radius_show,
            shadow: options.shadow,
            shadow_show: options.shadow_show,
            bg_blur: options.bg_blur,
            quality: options.quality.clamp(1.0, 100.0),
            size_limit: options.max_size_mb > 0.0 && !lossless,
            lossless,
            max_size_mb: if options.max_size_mb > 0.0 {
                options.max_size_mb
            } else {
                2.0
            },
            solid_bg: options.solid_bg,
            gpu_accel: options.gpu_accel,
            color_edit: TextEdit::new(&options.solid_color),
            format: OutputFormat::from_config(&options.output_format),
            conflict: options.output_conflict,
            conflict_open: false,
            output_edit: TextEdit::new(&config.output),
            export_note: String::new(),
            export_note_is_error: false,
            radius_edit: TextEdit::new(format!("{:.1}", options.radius)),
            shadow_edit: TextEdit::new(format!("{:.1}", options.shadow)),
            blur_edit: TextEdit::new(format!("{:.0}", options.bg_blur)),
            quality_edit: TextEdit::new(format!("{:.0}", options.quality.clamp(1.0, 100.0))),
            max_size_edit: TextEdit::new(format!(
                "{}",
                if options.max_size_mb > 0.0 {
                    options.max_size_mb
                } else {
                    2.0
                }
            )),
            radius_error: None,
            shadow_error: None,
            blur_error: None,
            quality_error: None,
            max_size_error: None,
            files: Vec::new(),
            files_note: String::new(),
            tasks: Vec::new(),
            next_task_id: 1,
            page: Page::Home,
            settings_tab: SettingsTab::Templates,
            dialog: None,
            open_select: None,
            font_combo: ComboboxState::default(),
            default_font_combo: ComboboxState::default(),
            template_font_combo: ComboboxState::default(),
            field_font_combo: ComboboxState::default(),
            system_fonts: None,
            preview_path: None,
            preview_window: None,
            preview_request: 0,
            preview_pixels: None,
            preview_loading: false,
            preview_error: None,
            drop_hover: false,
            format_open: false,
            mode_open: false,
            auto_enabled: auto.enabled,
            auto_running: auto.enabled,
            auto_root_edit: TextEdit::new(&auto.root),
            auto_includes: auto.includes.clone(),
            auto_include_edit: TextEdit::new(""),
            auto_excludes: auto.excludes.clone(),
            auto_exclude_edit: TextEdit::new(""),
            auto_since: auto.since,
            auto_msg: String::new(),
            auto_msg_is_error: false,
            auto_preview: None,
            auto_preview_request: 0,
            auto_preview_scanning: false,
            auto_scan_progress: None,
            auto_worker_error: None,
            auto_sync_pending,
            auto_revision: 1,
            config,
        };
        state.publish_render();
        let scan_handle = handle.clone();
        let _ = std::thread::Builder::new()
            .name("yiyin-system-fonts".into())
            .spawn(move || {
                let families = framing_core::font::SystemFonts::scan().families();
                scan_handle.update_if(move |state, _tx| {
                    state.system_fonts = Some(families);
                    true
                });
            });
        if AUTO_IMPORT_ENABLED
            && let Err(error) = worker::spawn_auto_worker(handle, state.shared.clone())
        {
            state.auto_worker_error = Some(format!("自动导入线程启动失败：{error}"));
            state.auto_sync_pending = false;
        }
        state
    }

    /// 当前参数 + 当前配置里所有 `use=true` 模板的生效配置。
    pub fn effective_config(&self) -> Config {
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

    /// 把当前渲染参数快照发给后台（不触发自动导入重新扫描）。
    pub fn publish_render(&self) {
        self.shared.publish_render(self.effective_config());
    }

    /// 写回候选配置；成功后替换当前配置并刷新渲染/字体来源，失败保留旧配置并记录可见错误。
    pub fn persist_candidate(&mut self, candidate: Config) -> Result<(), String> {
        let Some(path) = self.config_path.clone() else {
            let message = "无法保存：未确定配置文件路径（请设置 YIYIN_CONFIG）".to_string();
            self.config_error = Some(message.clone());
            return Err(message);
        };
        match crate::config_store::save_config(&path, &candidate) {
            Ok(()) => {
                self.config = candidate;
                self.config_error = None;
                self.refresh_fonts();
                self.publish_render();
                Ok(())
            }
            Err(error) => {
                let message = format!("保存失败：{error}");
                self.config_error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// 把当前 `font.map` 解析结果同步给共享字体缓存（下次渲染重建字体簿）。
    pub fn refresh_fonts(&self) {
        let mut resolved = Vec::new();
        for (family, file) in &self.config.font.map {
            let raw = PathBuf::from(file);
            let abs = if raw.is_absolute() {
                raw
            } else {
                self.font_dir.join(raw)
            };
            if abs.is_file() {
                resolved.push((family.clone(), abs.to_string_lossy().into_owned()));
            }
        }
        self.shared.set_user_fonts(resolved);
    }

    /// 打开对话框并收起任何下拉弹层。
    pub fn open_dialog(&mut self, dialog: DialogState) {
        self.dialog = Some(dialog);
        self.open_select = None;
        self.format_open = false;
        self.conflict_open = false;
        self.template_font_combo = ComboboxState::default();
        self.field_font_combo = ComboboxState::default();
    }

    /// 关闭当前对话框（不保存草稿）。
    pub fn close_dialog(&mut self) {
        self.dialog = None;
        self.open_select = None;
        self.template_font_combo = ComboboxState::default();
        self.field_font_combo = ComboboxState::default();
    }

    /// 纯色背景颜色是否非法（仅开启纯色时校验）；非法时界面显示错误并禁用生成。
    pub fn color_error(&self) -> Option<String> {
        if !self.solid_bg {
            return None;
        }
        validate_color(&self.color_edit.text).err()
    }

    /// 输出目录校验错误（空 / 非绝对路径 / 已存在的非目录）。
    pub fn output_error(&self) -> Option<String> {
        let text = self.output_edit.text.trim();
        if text.is_empty() {
            return Some("请选择输出目录".to_string());
        }
        let path = PathBuf::from(text);
        if !path.is_absolute() {
            return Some(format!("输出目录必须是绝对路径：{text}"));
        }
        if path.exists() && !path.is_dir() {
            return Some(format!("输出目录不是文件夹：{text}"));
        }
        None
    }

    /// 是否有任何参数/输入校验错误（颜色、数值、输出目录）。
    pub fn validation_error(&self) -> Option<String> {
        self.color_error()
            .or_else(|| self.radius_error.clone())
            .or_else(|| self.shadow_error.clone())
            .or_else(|| self.blur_error.clone())
            .or_else(|| {
                if self.lossless {
                    None
                } else if self.size_limit {
                    self.max_size_error.clone()
                } else {
                    self.quality_error.clone()
                }
            })
            .or_else(|| self.output_error())
    }

    /// 是否有手动导出任务仍在等待/处理中。
    pub fn manual_export_active(&self) -> bool {
        self.tasks
            .iter()
            .any(|task| task.source == TaskSource::Manual && task.status.is_active())
    }

    /// 自动导入状态短标签。
    pub fn auto_status_badge(&self) -> String {
        if !self.auto_running {
            return "已暂停".to_string();
        }
        match &self.auto_worker_error {
            Some(error) if error.contains("根目录不可用") => "根目录不可用".to_string(),
            Some(_) => "异常".to_string(),
            None => "监听中".to_string(),
        }
    }

    /// 起始时间行文案。
    pub fn auto_since_text(&self) -> String {
        match self.auto_since {
            Some(value) => format!(
                "起始时间：{}（since = {:.0}）",
                crate::model::format_epoch_ms(value as i64),
                value
            ),
            None => "起始时间：开启启用时自动设为当前时刻".to_string(),
        }
    }

    /// 是否没有进行中的任务，且 worker 已完成当前配置的首轮扫描（`--settle` 用）。
    pub fn is_settled(&self) -> bool {
        !self.auto_sync_pending
            && !self.auto_preview_scanning
            && !self
                .tasks
                .iter()
                .any(|task| matches!(task.status, TaskStatus::Waiting | TaskStatus::Processing))
    }

    /// 关闭/退出时通知后台线程停止。
    pub fn shutdown(&mut self) {
        self.shared.stop();
    }
}
