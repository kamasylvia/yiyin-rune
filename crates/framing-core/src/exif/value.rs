//! EXIF 格式化的原始输入与返回类型。

use std::fmt;

use crate::jsnum::{number_to_string, unary_plus};

/// 输入字段的原始 JavaScript 标量值。
///
/// 用于保留 `undefined`、`null`、布尔、数值与字符串的区别；对象和数组字段值不受支持。
#[derive(Debug, Clone, PartialEq)]
pub enum RawValue {
    /// 缺省属性（`undefined`）。
    Undefined,
    /// 显式的 `null`。
    Null,
    /// 布尔值。
    Bool(bool),
    /// 数值，可为 `NaN`、正负无穷或 `-0`。
    Number(f64),
    /// 字符串。
    String(String),
}

impl RawValue {
    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(flag) => *flag,
            Self::Number(number) => *number != 0.0 && !number.is_nan(),
            Self::String(text) => !text.is_empty(),
        }
    }

    pub(crate) fn to_number(&self) -> f64 {
        match self {
            Self::Undefined => f64::NAN,
            Self::Null => 0.0,
            Self::Bool(flag) => f64::from(u8::from(*flag)),
            Self::Number(number) => *number,
            Self::String(text) => unary_plus(text).unwrap_or(f64::NAN),
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Undefined => "undefined".to_string(),
            Self::Null => "null".to_string(),
            Self::Bool(flag) => flag.to_string(),
            Self::Number(number) => number_to_string(*number),
            Self::String(text) => format!("{text:?}"),
        }
    }
}

/// EXIF 格式化方法的返回值，保留遗留 JavaScript 方法的原始返回类型。
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    /// `undefined`（缺失字段或方法无返回）。
    Undefined,
    /// `null`（原样返回的字段遇到 `null` 输入）。
    Null,
    /// 布尔值（原样返回的字段遇到布尔输入）。
    Bool(bool),
    /// 数值（如 `Math.round` 的结果，可能为 `NaN` 或无穷）。
    Number(f64),
    /// 字符串。
    String(String),
}

impl FieldValue {
    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(flag) => *flag,
            Self::Number(number) => *number != 0.0 && !number.is_nan(),
            Self::String(text) => !text.is_empty(),
        }
    }

    pub(crate) fn to_js_string(&self) -> String {
        match self {
            Self::Undefined => "undefined".to_string(),
            Self::Null => "null".to_string(),
            Self::Bool(flag) => if *flag { "true" } else { "false" }.to_string(),
            Self::Number(number) => number_to_string(*number),
            Self::String(text) => text.clone(),
        }
    }
}

/// EXIF 格式化错误，对应遗留实现会抛出 `TypeError` 的输入。
///
/// 错误信息包含出错字段与触发异常的原始输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    /// 触发出错的字段名。
    pub field: &'static str,
    /// 错误原因与输入值描述。
    pub detail: String,
}

impl FormatError {
    pub(crate) fn new(field: &'static str, value: &RawValue, reason: &str) -> Self {
        Self {
            field,
            detail: format!("{reason}；输入为 {}", value.describe()),
        }
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "字段 {} 格式化失败：{}", self.field, self.detail)
    }
}

impl std::error::Error for FormatError {}
