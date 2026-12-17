//! 配置字段模型与 15 个内置 EXIF 字段。

/// 字段的显示类型。
///
/// 对应遗留 `IFieldInfoItem.type`：`text` 为文本，`img` 为图片。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// 文本字段。
    Text,
    /// 图片字段（Logo）。
    Img,
}

impl FieldType {
    /// 转成 JSON 中的小写字符串。
    ///
    /// ```
    /// assert_eq!(framing_core::fields::FieldType::Img.as_str(), "img");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Img => "img",
        }
    }

    /// 从字符串解析；未知值回退为 [`FieldType::Text`]。
    ///
    /// ```
    /// assert_eq!(framing_core::fields::FieldType::parse("img"), framing_core::fields::FieldType::Img);
    /// ```
    pub fn parse(text: &str) -> Self {
        if text == "img" { Self::Img } else { Self::Text }
    }
}

/// 字体大小写变换类型。
///
/// 对应遗留 `caseType`：`default`、`lowcase`、`upcase`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseType {
    /// 不转换。
    Default,
    /// 全部小写。
    Lowcase,
    /// 全部大写。
    Upcase,
}

impl CaseType {
    /// 转成 JSON 中的字符串。
    ///
    /// ```
    /// assert_eq!(framing_core::fields::CaseType::Lowcase.as_str(), "lowcase");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Lowcase => "lowcase",
            Self::Upcase => "upcase",
        }
    }

    /// 从字符串解析；未知值回退为 [`CaseType::Default`]。
    ///
    /// ```
    /// assert_eq!(framing_core::fields::CaseType::parse("upcase"), framing_core::fields::CaseType::Upcase);
    /// ```
    pub fn parse(text: &str) -> Self {
        match text {
            "lowcase" => Self::Lowcase,
            "upcase" => Self::Upcase,
            _ => Self::Default,
        }
    }
}

/// 字段的字体参数。
///
/// 对应遗留 `IFontParam`，JSON 顺序为
/// `use`、`bold`、`italic`、`size`、`font`、`caseType`、`color`。
#[derive(Debug, Clone, PartialEq)]
pub struct FontParam {
    /// 是否使用自定义字体参数。
    pub use_flag: bool,
    /// 是否加粗。
    pub bold: bool,
    /// 是否斜体。
    pub italic: bool,
    /// 字号百分比；为 0 表示未配置。
    pub size: f64,
    /// 字体名称；空串表示使用默认字体。
    pub font: String,
    /// 大小写变换。
    pub case_type: CaseType,
    /// 颜色；空串表示使用默认颜色。
    pub color: String,
}

impl Default for FontParam {
    fn default() -> Self {
        Self {
            use_flag: false,
            bold: false,
            italic: false,
            size: 0.0,
            font: String::new(),
            case_type: CaseType::Default,
            color: String::new(),
        }
    }
}

/// 单个模版字段配置。
///
/// 对应遗留 `IFieldInfoItem`，JSON 顺序为
/// `key`、`name`、`show`、`forceUse`、`use`、`value`、`type`、`bImg`、`wImg`、`font`。
#[derive(Debug, Clone, PartialEq)]
pub struct FieldItem {
    /// 字段键名，例如 `Make`。
    pub key: String,
    /// 显示名称。
    pub name: String,
    /// 是否显示。
    pub show: bool,
    /// 是否强制使用自定义值。
    pub force_use: bool,
    /// 是否启用该字段的自定义配置。
    pub use_flag: bool,
    /// 自定义文本值。
    pub value: String,
    /// 字段类型。
    pub type_: FieldType,
    /// 亮色背景使用的图片（`bImg`）。
    pub b_img: String,
    /// 暗色背景使用的图片（`wImg`）。
    pub w_img: String,
    /// 字体参数。
    pub font: FontParam,
}

impl FieldItem {
    /// 按 `getDefOptionItem(defV, key, name)` 生成默认字段项。
    ///
    /// `show` 为 `true`，其余开关为 `false`，类型为文本，`value` 取传入值。
    ///
    /// ```
    /// let item = framing_core::fields::FieldItem::default_option("Make", "Logo", "");
    /// assert_eq!(item.key, "Make");
    /// assert!(item.show);
    /// ```
    pub fn default_option(key: &str, name: &str, value: &str) -> Self {
        Self {
            key: key.to_string(),
            name: name.to_string(),
            show: true,
            force_use: false,
            use_flag: false,
            value: value.to_string(),
            type_: FieldType::Text,
            b_img: String::new(),
            w_img: String::new(),
            font: FontParam::default(),
        }
    }
}

/// 内置字段定义（`common/const/def-fields.ts`）。
///
/// 元组顺序为 `(key, name, value)`；`value` 恒为空串。
pub type BuiltinField = (&'static str, &'static str, &'static str);

/// 15 个内置字段，顺序与遗留 `exifFields` 一致。
pub const BUILTIN_FIELDS: [BuiltinField; 15] = [
    ("PersonalSign", "个性签名", ""),
    ("Make", "Logo", ""),
    ("Model", "型号", ""),
    ("LensMake", "镜头Logo", ""),
    ("LensModel", "镜头型号", ""),
    ("ExposureTime", "快门", ""),
    ("FNumber", "光圈", ""),
    ("ISO", "ISO", ""),
    ("FocalLength", "焦距", ""),
    ("FocalLengthIn35mmFormat", "等效焦距", ""),
    ("ExposureProgram", "档位", ""),
    ("DateTimeOriginal", "拍摄日期", ""),
    ("ExposureCompensation", "曝光补偿", ""),
    ("MeteringMode", "测光模式", ""),
    ("WhiteBalance", "白平衡", ""),
];

/// 按内置字段定义生成默认字段项列表。
///
/// ```
/// let fields = framing_core::fields::default_fields();
/// assert_eq!(fields.len(), 15);
/// assert_eq!(fields[1].key, "Make");
/// ```
pub fn default_fields() -> Vec<FieldItem> {
    BUILTIN_FIELDS
        .iter()
        .map(|(key, name, value)| FieldItem::default_option(key, name, value))
        .collect()
}
