//! 文本模版模型与 3 个内置模版。

use crate::fields::CaseType;

/// 模版的四向位置，`None` 对应 JSON `null`。
///
/// JSON 键序按遗留 `getDefTemp` 为 `left`、`right`、`top`、`bottom`。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Position {
    /// 距左侧距离。
    pub left: Option<f64>,
    /// 距右侧距离。
    pub right: Option<f64>,
    /// 距顶部距离。
    pub top: Option<f64>,
    /// 距底部距离。
    pub bottom: Option<f64>,
}

/// 模版字体配置（不含字段项的 `use`）。
///
/// JSON 键序为 `size`、`font`、`bold`、`italic`、`color`、`caseType`。
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateFont {
    /// 字号百分比，默认 `2.2`。
    pub size: f64,
    /// 字体名称，空串表示默认字体。
    pub font: String,
    /// 是否加粗。
    pub bold: bool,
    /// 是否斜体。
    pub italic: bool,
    /// 颜色，空串表示默认颜色。
    pub color: String,
    /// 大小写变换。
    pub case_type: CaseType,
}

impl Default for TemplateFont {
    fn default() -> Self {
        Self {
            size: 2.2,
            font: String::new(),
            bold: false,
            italic: false,
            color: String::new(),
            case_type: CaseType::Default,
        }
    }
}

/// 文本模版。
///
/// 对应遗留 `ITemp`。JSON 键序为 `key`、`name`、`temp`、`use`、`type`、
/// `height`（仅 `Some` 时）、`verticalAlign`、`font`、`position`。
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    /// 模版键名。
    pub key: String,
    /// 模版显示名。
    pub name: String,
    /// 模版原文。
    pub temp: String,
    /// 是否启用。
    pub use_flag: bool,
    /// 模版类型（`system` 或 `custom`）。
    pub type_: String,
    /// 模版指定的画布高度（像素）；`None` 表示未指定。
    pub height: Option<f64>,
    /// 垂直对齐（`center` 或 `baseline`）。
    pub vertical_align: String,
    /// 字体配置。
    pub font: TemplateFont,
    /// 位置配置。
    pub position: Position,
}

impl Default for Template {
    fn default() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            temp: String::new(),
            use_flag: false,
            type_: "custom".to_string(),
            height: None,
            vertical_align: "baseline".to_string(),
            font: TemplateFont::default(),
            position: Position::default(),
        }
    }
}

/// 按 `getDefTemp(d)` 生成默认模版。
///
/// 未提供的字段取默认项：空键名、`type` 为 `custom`、`verticalAlign` 为
/// `baseline`、字体 `2.2`、位置四项均为 `None`。传入 `base` 时其所有字段覆盖默认值。
///
/// ```
/// let temp = framing_core::template::get_def_temp(None);
/// assert_eq!(temp.type_, "custom");
/// assert_eq!(temp.font.size, 2.2);
/// assert_eq!(temp.position.left, None);
/// ```
pub fn get_def_temp(base: Option<&Template>) -> Template {
    match base {
        Some(base) => base.clone(),
        None => Template::default(),
    }
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "内置模版构造辅助函数，两个布尔字段直接对应模版属性"
)]
fn template(key: &str, name: &str, temp: &str, use_flag: bool, size: f64, bold: bool) -> Template {
    Template {
        key: key.to_string(),
        name: name.to_string(),
        temp: temp.to_string(),
        use_flag,
        type_: "system".to_string(),
        height: None,
        vertical_align: "baseline".to_string(),
        font: TemplateFont {
            size,
            font: String::new(),
            bold,
            italic: false,
            color: String::new(),
            case_type: CaseType::Default,
        },
        position: Position::default(),
    }
}

/// 3 个内置模版（`common/const/def-temps.ts:15-64`，经 `getDefTemp` 补齐字段）。
///
/// ```
/// let temps = framing_core::template::builtin_templates();
/// assert_eq!(temps.len(), 3);
/// assert_eq!(temps[0].key, "make-model");
/// assert_eq!(temps[1].temp, "{FocalLengthIn35mmFormat}mm f/{FNumber} {ExposureTime}s ISO{ISO}");
/// ```
pub fn builtin_templates() -> Vec<Template> {
    vec![
        template(
            "make-model",
            "Logo型号模版",
            "{Make} {Model}",
            true,
            3.0,
            true,
        ),
        template(
            "exif-params",
            "参数模版 - 等效焦距",
            "{FocalLengthIn35mmFormat}mm f/{FNumber} {ExposureTime}s ISO{ISO}",
            true,
            2.2,
            true,
        ),
        template(
            "exif-params-1",
            "参数模版 - 原始焦距",
            "{FocalLength}mm f/{FNumber} {ExposureTime}s ISO{ISO}",
            false,
            2.2,
            true,
        ),
    ]
}
