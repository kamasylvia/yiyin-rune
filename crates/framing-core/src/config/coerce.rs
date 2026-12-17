//! 配置数值字段的宽松转换与告警收集。

use serde_json::{Map, Value};

use crate::jsnum::unary_plus;

/// 配置转换告警，表示某个字段无法按预期类型读取，已回退默认值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigWarning {
    /// 字段路径，例如 `options.radius` 或 `tempFields[0].font.size`。
    pub field: String,
    /// 中文说明。
    pub message: String,
}

fn warn(warnings: &mut Vec<ConfigWarning>, field: &str) {
    warnings.push(ConfigWarning {
        field: field.to_string(),
        message: format!("字段 {field} 不是合法数值，已使用默认值"),
    });
}

/// 从可选对象中取键。
pub(crate) fn map_get<'a>(map: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a Value> {
    map.and_then(|m| m.get(key))
}

/// 读取字符串；非字符串或缺失时回退默认值。
pub(crate) fn string_value(value: Option<&Value>, default: &str) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        _ => default.to_string(),
    }
}

/// 读取布尔值；非布尔或缺失时回退默认值。
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "内部辅助函数，默认值作为参数传入避免重复分支"
)]
pub(crate) fn bool_value(value: Option<&Value>, default: bool) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        _ => default,
    }
}

/// 读取数值；数字直接用，合法数值字符串转换后用，其余回退默认值并告警。
pub(crate) fn number_value(
    value: Option<&Value>,
    default: f64,
    field: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> f64 {
    match value {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(default),
        Some(Value::String(text)) => match unary_plus(text) {
            Some(parsed) if parsed.is_finite() => parsed,
            _ => {
                warn(warnings, field);
                default
            }
        },
        Some(_) => {
            warn(warnings, field);
            default
        }
        None => default,
    }
}

/// 读取可为 `null` 的数值（用于模版位置字段）。
pub(crate) fn optional_number_value(
    value: Option<&Value>,
    field: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<f64> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => match unary_plus(text) {
            Some(parsed) if parsed.is_finite() => Some(parsed),
            _ => {
                warn(warnings, field);
                None
            }
        },
        Some(_) => {
            warn(warnings, field);
            None
        }
    }
}
