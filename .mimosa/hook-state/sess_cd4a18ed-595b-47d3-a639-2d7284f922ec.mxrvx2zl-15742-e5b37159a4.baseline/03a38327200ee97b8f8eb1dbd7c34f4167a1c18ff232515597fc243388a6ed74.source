//! Rust port of `common/utils/temp.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use yiyin_core::jsnum::number_to_string;
use yiyin_core::template::{
    FieldMatch, Matcher, match_any_str_fields as core_match_any, match_fields_with,
};

fn matches_to_value<I>(fields: Option<I>) -> Value
where
    I: IntoIterator<Item = (String, FieldMatch)>,
{
    match fields {
        None => Value::Null,
        Some(fields) => {
            let mut out = Map::new();
            for (key, item) in fields {
                let mut entry = Map::new();
                entry.insert("temp".to_string(), Value::String(item.temp));
                entry.insert("field".to_string(), Value::String(item.field));
                out.insert(key, Value::Object(entry));
            }
            Value::Object(out)
        }
    }
}

fn number_marker(value: &str) -> Option<f64> {
    match value {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        "-0" => Some(-0.0),
        _ => None,
    }
}

fn array_string(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| match item {
            Value::Null => String::new(),
            other => js_string(other),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(items) => array_string(items),
        Value::Object(map) => {
            if let Some(Value::Bool(true)) = map.get("$undefined") {
                return String::new();
            }
            if let Some(number) = map.get("$num").and_then(Value::as_str) {
                return number_marker(number)
                    .map(number_to_string)
                    .unwrap_or_default();
            }
            "[object Object]".to_string()
        }
    }
}

fn matcher_from(value: Option<Value>) -> Matcher {
    match value {
        None => Matcher::Default,
        Some(Value::String(text)) => {
            if text.is_empty() {
                Matcher::Empty
            } else {
                Matcher::Literal(text)
            }
        }
        Some(Value::Number(number)) => {
            Matcher::Literal(number_to_string(number.as_f64().unwrap_or(f64::NAN)))
        }
        Some(Value::Bool(flag)) => Matcher::Literal(flag.to_string()),
        Some(Value::Null) => Matcher::Literal("null".to_string()),
        Some(Value::Array(items)) => {
            let text = array_string(&items);
            if text.is_empty() {
                Matcher::Empty
            } else {
                Matcher::Literal(text)
            }
        }
        Some(Value::Object(map)) => {
            if map.contains_key("$object") {
                Matcher::Literal("[object Object]".to_string())
            } else if map.contains_key("$undefined") {
                Matcher::Literal("undefined".to_string())
            } else if let Some(number) = map.get("$num").and_then(Value::as_str) {
                Matcher::Literal(number_marker(number).map(number_to_string).unwrap_or_default())
            } else {
                Matcher::CharClass("object Object".chars().collect())
            }
        }
    }
}

/// Port of `matchFields` (`common/utils/temp.ts:1`).
pub fn match_fields(str: String, matcher: Option<Value>) -> Result<Value, String> {
    let matcher = matcher_from(matcher);
    Ok(matches_to_value(match_fields_with(&str, &matcher)))
}

/// Port of `matchAnyStrFields` (`common/utils/temp.ts:25`).
pub fn match_any_str_fields(str: String) -> Result<Value, String> {
    Ok(matches_to_value(core_match_any(&str)))
}
