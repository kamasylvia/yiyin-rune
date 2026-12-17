//! 配置值归一化与深拷贝（`common/utils/object.ts`）。

use serde_json::{Map, Value};

/// 深拷贝一个 JSON 值，对应遗留 `cpObj` 的 JSON 往返语义。
///
/// ```
/// let value = serde_json::json!({"a": [1, 2]});
/// let copy = framing_core::config::cp_obj(&value);
/// assert_eq!(copy, value);
/// ```
pub fn cp_obj(obj: &Value) -> Value {
    obj.clone()
}

/// JS 真值判断（JSON 可表示的部分）。
pub(crate) fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// JS 对象的属性枚举顺序：整数索引键升序在前，其余保持插入顺序。
pub(crate) fn ordered_keys(map: &Map<String, Value>) -> Vec<String> {
    let mut ints: Vec<(u64, String)> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    for key in map.keys() {
        match crate::template::integer_index(key) {
            Some(index) => ints.push((index, key.clone())),
            None => others.push(key.clone()),
        }
    }
    ints.sort_by_key(|(index, _)| *index);
    let mut out: Vec<String> = ints.into_iter().map(|(_, key)| key).collect();
    out.extend(others);
    out
}

fn lookup(origin: Option<&Value>, key: &str) -> Option<Value> {
    match origin {
        Some(Value::Object(map)) => map.get(key).cloned(),
        Some(Value::Array(items)) => crate::template::integer_index(key)
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| items.get(index).cloned()),
        Some(Value::String(text)) => crate::template::integer_index(key)
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| text.chars().nth(index))
            .map(|ch| Value::String(ch.to_string())),
        _ => None,
    }
}

fn model_entries(model: &Value) -> Vec<(String, Value)> {
    match model {
        Value::Object(map) => ordered_keys(map)
            .into_iter()
            .map(|key| {
                let value = map.get(&key).cloned().unwrap_or(Value::Null);
                (key, value)
            })
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        Value::String(text) => text
            .chars()
            .enumerate()
            .map(|(index, ch)| (index.to_string(), Value::String(ch.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

fn normalize_inner(origin: Option<&Value>, model: &Value) -> Value {
    let origin_value = match origin {
        Some(value) if is_truthy(value) => Some(value),
        _ => None,
    };
    let mut out = Map::new();
    for (key, model_value) in model_entries(model) {
        let origin_item = lookup(origin_value, &key);
        let value = if model_value.as_object().is_some_and(|m| !m.is_empty()) {
            normalize_inner(origin_item.as_ref(), &model_value)
        } else if let Some(first) = model_value
            .as_array()
            .and_then(|items| items.first())
            .filter(|item| item.is_object())
        {
            let mut out_items = Vec::new();
            if let Some(Value::Array(items)) = &origin_item {
                for item in items {
                    if item.is_object() {
                        out_items.push(normalize_inner(Some(item), first));
                    }
                }
            }
            Value::Array(out_items)
        } else if let Some(value) = origin_item {
            value
        } else {
            model_value
        };
        out.insert(key, value);
    }
    Value::Object(out)
}

/// 按模型归一化配置值，对应遗留 `normalize(origin, model)`。
///
/// 规则：模型值是键非空的普通对象则递归；模型值是首元素为对象的数组则保留原数组中的
/// 对象元素并逐个按首元素归一化；原值缺失时取模型默认值；其余原值照用；模型里没有的
/// 键丢弃。对象键按 JavaScript 枚举顺序处理。模型不是对象时复刻 JavaScript `for...in`：
/// 字符串与数组按下标产出键，其余标量不产出键。
///
/// ```
/// use serde_json::json;
/// let model = json!({"a": 1, "b": {"c": 2}});
/// let origin = json!({"a": 9, "x": 1});
/// let out = framing_core::config::normalize(&origin, &model);
/// assert_eq!(out, json!({"a": 9, "b": {"c": 2}}));
/// ```
pub fn normalize(origin: &Value, model: &Value) -> Value {
    normalize_inner(Some(origin), model)
}
