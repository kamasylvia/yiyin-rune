//! Rust port of `exif-format-entry.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use yiyin_core::exif::format::{ExifFormat, FieldValue, RawValue};
use yiyin_core::jsnum::number_to_string;

const FIELD_KEYS: [&str; 14] = [
    "Make",
    "Model",
    "LensMake",
    "LensModel",
    "FNumber",
    "ISO",
    "FocalLength",
    "FocalLengthIn35mmFormat",
    "ExposureTime",
    "DateTimeOriginal",
    "ExposureCompensation",
    "WhiteBalance",
    "ExposureProgram",
    "MeteringMode",
];

fn number_from_marker(text: &str) -> Option<f64> {
    match text {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        "-0" => Some(-0.0),
        other => other.parse::<f64>().ok(),
    }
}

fn field_value(key: &str, value: Option<&Value>) -> Result<RawValue, String> {
    match value {
        None => Ok(RawValue::Undefined),
        Some(Value::Null) => Ok(RawValue::Null),
        Some(Value::Bool(flag)) => Ok(RawValue::Bool(*flag)),
        Some(Value::Number(number)) => Ok(RawValue::Number(
            number.as_f64().unwrap_or(f64::NAN),
        )),
        Some(Value::String(text)) => Ok(RawValue::String(text.clone())),
        Some(Value::Object(map)) => {
            if map.len() == 1 && map.get("$undefined") == Some(&Value::Bool(true)) {
                Ok(RawValue::Undefined)
            } else if let Some(text) = map.get("$num").and_then(Value::as_str) {
                number_from_marker(text)
                    .map(RawValue::Number)
                    .ok_or_else(|| format!("EXIF 字段 {key} 的数值标记无效：{text}"))
            } else {
                Err(format!("EXIF 字段 {key} 的值类型不受支持：{value:?}"))
            }
        }
        Some(Value::Array(_)) => Err(format!("EXIF 字段 {key} 的值类型不受支持：{value:?}")),
    }
}

fn top_level_fields(value: &Value) -> Result<Vec<(String, RawValue)>, String> {
    let map = match value {
        Value::Object(map) => map,
        Value::Null | Value::Array(_) => return Ok(Vec::new()),
        Value::Bool(false) => return Ok(Vec::new()),
        Value::Bool(true) => {
            return Err(
                "TypeError: Cannot create property 'Make' on boolean 'true'".to_string(),
            );
        }
        Value::Number(number) => {
            let x = number.as_f64().unwrap_or(f64::NAN);
            if x == 0.0 || x.is_nan() {
                return Ok(Vec::new());
            }
            return Err(format!(
                "TypeError: Cannot create property 'Make' on number '{}'",
                number_to_string(x)
            ));
        }
        Value::String(text) => {
            if text.is_empty() {
                return Ok(Vec::new());
            }
            return Err(format!(
                "TypeError: Cannot create property 'Make' on string '{text}'"
            ));
        }
    };
    if map.len() == 1 && map.get("$undefined") == Some(&Value::Bool(true)) {
        return Ok(Vec::new());
    }
    if map.len() == 1
        && let Some(text) = map.get("$num").and_then(Value::as_str)
        && let Some(x) = number_from_marker(text)
    {
        if x == 0.0 || x.is_nan() {
            return Ok(Vec::new());
        }
        return Err(format!(
            "TypeError: Cannot create property 'Make' on number '{}'",
            number_to_string(x)
        ));
    }
    let mut fields = Vec::with_capacity(FIELD_KEYS.len());
    for key in FIELD_KEYS {
        fields.push((key.to_string(), field_value(key, map.get(key))?));
    }
    Ok(fields)
}

fn field_value_to_json(value: FieldValue) -> Value {
    match value {
        FieldValue::Undefined => crate::js::undefined(),
        FieldValue::Null => Value::Null,
        FieldValue::Bool(flag) => Value::Bool(flag),
        FieldValue::Number(number) => crate::js::number(number),
        FieldValue::String(text) => Value::String(text),
    }
}

fn format_from_value(exif: &Value) -> Result<ExifFormat, String> {
    let fields = top_level_fields(exif)?;
    ExifFormat::new(fields).map_err(|error| format!("TypeError: {error}"))
}

/// Port of `formatField` (`exif-format-entry.ts:51`).
///
/// 把录制的 `serde_json::Value`（含 `{"$undefined":true}`、`{"$num":"NaN"}` 标记）
/// 翻译成核心库的 [`RawValue`] 后交给 `yiyin-core` 格式化。
pub fn format_field(exif: serde_json::Value, key: String) -> Result<serde_json::Value, String> {
    let format = format_from_value(&exif)?;
    let value = format
        .format_field(&key)
        .map_err(|error| format!("TypeError: {error}"))?;
    Ok(field_value_to_json(value))
}

/// Port of `formatAll` (`exif-format-entry.ts:69`).
///
/// 与 `format_field` 相同地翻译输入；返回对象的键顺序与遗留 `FORMAT_KEYS` 一致。
pub fn format_all(exif: serde_json::Value) -> Result<serde_json::Value, String> {
    let format = format_from_value(&exif)?;
    let values = format
        .format_all()
        .map_err(|error| format!("TypeError: {error}"))?;
    let mut out = Map::new();
    for (key, value) in values {
        out.insert(key, field_value_to_json(value));
    }
    Ok(Value::Object(out))
}
