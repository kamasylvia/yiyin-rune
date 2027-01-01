//! 配置模型与默认值（`electron/src/config.ts`、`electron/src/interface.ts`）。

use indexmap::IndexMap;

use crate::fields::{FieldItem, default_fields};
use crate::template::{Template, builtin_templates};

/// 调用方提供的六个路径字段。
///
/// 核心库不计算任何操作系统路径；默认配置中的路径由调用方通过本结构传入。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigPaths {
    /// 配置文件路径（`dir`）。
    pub dir: String,
    /// 图片输出目录（`output`）。
    pub output: String,
    /// 缓存目录（`cacheDir`）。
    pub cache_dir: String,
    /// 静态资源目录（`staticDir`）。
    pub static_dir: String,
    /// 字体映射文件路径（`font.path`）。
    pub font_path: String,
    /// 字体目录（`font.dir`）。
    pub font_dir: String,
}

impl ConfigPaths {
    /// 显式构造六个路径字段。
    ///
    /// ```
    /// let paths = framing_core::config::ConfigPaths::new("d", "o", "c", "s", "fp", "fd");
    /// assert_eq!(paths.output, "o");
    /// ```
    pub fn new(
        dir: &str,
        output: &str,
        cache_dir: &str,
        static_dir: &str,
        font_path: &str,
        font_dir: &str,
    ) -> Self {
        Self {
            dir: dir.to_string(),
            output: output.to_string(),
            cache_dir: cache_dir.to_string(),
            static_dir: static_dir.to_string(),
            font_path: font_path.to_string(),
            font_dir: font_dir.to_string(),
        }
    }
}

/// 背景占比（`options.bg_rate`）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BgRate {
    /// 宽度占比，默认 `0`。
    pub w: f64,
    /// 高度占比，默认 `0`。
    pub h: f64,
}

/// 输出目录中已存在同名输出文件时的行为（`options.output_conflict`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputConflict {
    /// 跳过，不写出新文件。
    Skip,
    /// 在文件名后追加 `-1`、`-2` 等序号，避免覆盖（默认，保持原有行为）。
    #[default]
    Rename,
    /// 直接覆盖已有文件。
    Overwrite,
}

impl OutputConflict {
    /// 配置 JSON 中的取值：`skip`、`rename` 或 `overwrite`；未知值回退 `rename`。
    pub fn from_config(value: &str) -> Self {
        match value {
            "skip" => Self::Skip,
            "overwrite" => Self::Overwrite,
            _ => Self::Rename,
        }
    }

    /// 写入配置 JSON 的取值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Skip => "skip",
            Self::Rename => "rename",
            Self::Overwrite => "overwrite",
        }
    }

    /// 界面下拉框文案。
    pub fn label(self) -> &'static str {
        match self {
            Self::Skip => "跳过",
            Self::Rename => "重命名",
            Self::Overwrite => "覆盖",
        }
    }
}

/// 输出参数配置（`options`），键名保持遗留下划线命名。
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// 是否启用 IoT 模式。
    pub iot: bool,
    /// 是否横屏。
    pub landscape: bool,
    /// 是否使用纯色背景。
    pub solid_bg: bool,
    /// 纯色背景颜色。
    pub solid_color: String,
    /// 是否按原图宽高输出。
    pub origin_wh_output: bool,
    /// 圆角半径。
    pub radius: f64,
    /// 是否显示圆角设置。
    pub radius_show: bool,
    /// 阴影大小。
    pub shadow: f64,
    /// 是否显示阴影设置。
    pub shadow_show: bool,
    /// 是否显示背景占比设置。
    pub bg_rate_show: bool,
    /// 背景占比。
    pub bg_rate: BgRate,
    /// 字体名称。
    pub font: String,
    /// 主图宽度百分比。
    pub main_img_w_rate: f64,
    /// 文本边距。
    pub text_margin: f64,
    /// 输出质量。
    pub quality: f64,
    /// 输出大小上限（MB，1 MB = 1 000 000 字节；0 表示不启用）。
    /// 大于 0 时按大小目标选质量，`quality` 不再生效。
    pub max_size_mb: f64,
    /// 无损输出（仅 WebP / HEIC 支持；开启时忽略 `quality` 与 `max_size_mb`）。
    /// 非无损输出一律 8 位色深；无损输出位深跟输入一致（管线目前只处理 8 位输入）。
    pub lossless: bool,
    /// 输出格式：只接受 `jpeg`、`webp` 或 `heic`。
    pub output_format: String,
    /// 输出目录中已存在同名输出文件时的行为。
    pub output_conflict: OutputConflict,
    /// 迷你图上下边距。
    pub mini_top_bottom_margin: f64,
    /// 背景模糊程度。
    pub bg_blur: f64,
    /// 底部信息行给画布底边留的比例（占画布高度）。
    pub text_bottom_offset: f64,
    /// 模糊背景是否按亮度分档叠加提亮/压暗层；关掉后背景保持原样。
    pub dim_blurred_backdrop: bool,
    /// 是否使用 wgpu GPU 合成；默认关闭，失败时回退 CPU。
    pub gpu_accel: bool,
    /// 是否显示预览。
    pub preview_show: bool,
    /// 预览面板宽度比例。
    pub preview_pane_width_ratio: f64,
    /// 预览面板高度比例。
    pub preview_pane_height_ratio: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            iot: false,
            landscape: false,
            solid_bg: false,
            solid_color: "#fff".to_string(),
            origin_wh_output: false,
            radius: 2.1,
            radius_show: true,
            shadow: 6.0,
            shadow_show: true,
            bg_rate_show: false,
            bg_rate: BgRate::default(),
            font: "PingFang SC".to_string(),
            main_img_w_rate: 90.0,
            text_margin: 0.4,
            quality: 100.0,
            max_size_mb: 0.0,
            lossless: false,
            output_format: "jpeg".to_string(),
            output_conflict: OutputConflict::Rename,
            mini_top_bottom_margin: 0.0,
            bg_blur: 100.0,
            text_bottom_offset: 0.027,
            dim_blurred_backdrop: true,
            gpu_accel: false,
            preview_show: false,
            preview_pane_width_ratio: 0.5,
            preview_pane_height_ratio: 0.85,
        }
    }
}

/// 字体目录与字体映射（`font`）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FontConfig {
    /// 字体映射文件路径。
    pub path: String,
    /// 字体目录。
    pub dir: String,
    /// 字体名称到路径的映射，键序按文件原样保留。
    pub map: IndexMap<String, String>,
}

/// 版本更新信息（`versionUpdateInfo`）。
#[derive(Debug, Clone, PartialEq)]
pub struct VersionUpdateInfo {
    /// 版本号。
    pub version: String,
    /// 下载链接。
    pub download_link: String,
    /// 上次检查时间。
    pub check_date: f64,
}

impl Default for VersionUpdateInfo {
    fn default() -> Self {
        Self {
            version: String::new(),
            download_link: String::new(),
            check_date: 0.0,
        }
    }
}

/// 自动导入配置（`autoImport`）。
///
/// 默认配置不包含该节；只有用户在界面里保存过规则时才出现。`root` 是绝对目录，
/// `includes` 是相对 `root` 的 glob，`excludes` 是相对 `root` 的文件或目录路径，
/// `since` 是 Unix epoch 毫秒（JavaScript `Date.now()` 口径）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutoImportConfig {
    /// 是否启用自动导入。
    pub enabled: bool,
    /// 监视的根目录；空串表示未设置。
    pub root: String,
    /// 相对 `root` 的 glob 规则。
    pub includes: Vec<String>,
    /// 只处理修改时间不早于该时刻的文件；`None` 表示未设置。
    pub since: Option<f64>,
    /// 相对 `root` 的文件或目录路径，不是 glob。
    pub excludes: Vec<String>,
}

impl AutoImportConfig {
    /// 把自动导入标记为「从 `now_ms` 起生效」。
    ///
    /// `now_ms` 是 Unix epoch 毫秒。保存规则时调用，扫描时间就是开启的那一刻，
    /// 不会把此前已经存在的导出文件补导入。
    pub fn enable(&mut self, now_ms: f64) {
        self.enabled = true;
        self.since = Some(now_ms);
    }
}

/// 完整配置模型（对应遗留 `IConfig`）。
///
/// JSON 键序与 `DefaultConfig` 一致；`tempFields` 默认包含 15 个内置字段，
/// `temps` 默认包含 3 个内置模版，`customTempFields` 为空数组。
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// 配置版本号。
    pub version: String,
    /// 配置文件路径。
    pub dir: String,
    /// 图片输出目录。
    pub output: String,
    /// 缓存目录（`cacheDir`）。
    pub cache_dir: String,
    /// 静态资源目录（`staticDir`）。
    pub static_dir: String,
    /// 字体配置。
    pub font: FontConfig,
    /// 输出参数。
    pub options: Options,
    /// 模版字段列表。
    pub temp_fields: Vec<FieldItem>,
    /// 自定义模版字段列表。
    pub custom_temp_fields: Vec<FieldItem>,
    /// 文本模版列表。
    pub temps: Vec<Template>,
    /// 版本更新信息。
    pub version_update_info: VersionUpdateInfo,
    /// 自动导入规则；`None` 表示配置里没有这一节。
    pub auto_import: Option<AutoImportConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self::default_for("", ConfigPaths::default())
    }
}

impl Config {
    /// 生成默认配置（`getDefConf()`），路径由调用方传入。
    ///
    /// `version` 同时写入 `config.version` 与 `versionUpdateInfo.version`。
    ///
    /// ```
    /// use framing_core::config::{Config, ConfigPaths};
    /// let config = Config::default_for("1.7.1", ConfigPaths::default());
    /// assert_eq!(config.version, "1.7.1");
    /// assert_eq!(config.temp_fields.len(), 15);
    /// assert_eq!(config.temps.len(), 3);
    /// assert!(config.custom_temp_fields.is_empty());
    /// ```
    pub fn default_for(version: &str, paths: ConfigPaths) -> Self {
        Self {
            version: version.to_string(),
            dir: paths.dir,
            output: paths.output,
            cache_dir: paths.cache_dir,
            static_dir: paths.static_dir,
            font: FontConfig {
                path: paths.font_path,
                dir: paths.font_dir,
                map: IndexMap::new(),
            },
            options: Options::default(),
            temp_fields: default_fields(),
            custom_temp_fields: Vec::new(),
            temps: builtin_templates(),
            version_update_info: VersionUpdateInfo {
                version: version.to_string(),
                ..VersionUpdateInfo::default()
            },
            auto_import: None,
        }
    }
}
