//! 配置模型、默认值、文件合并、归一化与序列化。
//!
//! 对应遗留 `electron/src/config.ts`、`electron/src/interface.ts` 与
//! `common/utils/object.ts`。核心库不读文件、不计算操作系统路径。

mod coerce;
mod model;
mod normalize;
mod serialize;
mod typed;
mod typed_models;

use serde_json::{Map, Value};

use crate::fields::{BUILTIN_FIELDS, FieldItem};
use crate::template::{builtin_templates, get_def_temp};

pub use coerce::ConfigWarning;
pub use model::{
    AutoImportConfig, BgRate, Config, ConfigPaths, FontConfig, Options, OutputConflict,
    VersionUpdateInfo,
};
pub use normalize::{cp_obj, normalize};

/// 从配置文件文本生成配置（对应 `getConfig` 的纯逻辑部分）。
///
/// `content` 为 `None`、非法 JSON、不是对象或没有真值 `version` 时返回 `defaults` 的副本。
/// 否则合并 `output`、`options`、`versionUpdateInfo` 与三个数组字段，补齐缺失的内置字段
/// 与内置模版（追加到末尾），按默认模型归一化，再宽松转换数值字段并归一化
/// `output_format`。无效数值字段会取默认值并在返回的告警列表中说明。
///
/// ```
/// use framing_core::config::{Config, ConfigPaths, parse_config};
/// let defaults = Config::default_for("1.7.1", ConfigPaths::default());
/// let (config, warnings) = parse_config(Some("{\"version\":\"1.7.1\",\"options\":{\"quality\":\"90\"}}"), &defaults);
/// assert_eq!(config.options.quality, 90.0);
/// assert!(warnings.is_empty());
/// ```
pub fn parse_config(content: Option<&str>, defaults: &Config) -> (Config, Vec<ConfigWarning>) {
    let Some(text) = content else {
        return (defaults.clone(), Vec::new());
    };
    let Ok(file) = serde_json::from_str::<Value>(text) else {
        return (defaults.clone(), Vec::new());
    };
    let Some(file_map) = file.as_object() else {
        return (defaults.clone(), Vec::new());
    };
    if !file_map.get("version").is_some_and(normalize::is_truthy) {
        return (defaults.clone(), Vec::new());
    }
    let mut merged = match defaults.to_json_value() {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    if let Some(Value::String(output)) = file_map.get("output")
        && !output.is_empty()
    {
        merged.insert("output".to_string(), Value::String(output.clone()));
    }
    for key in ["options", "versionUpdateInfo"] {
        if let Some(Value::Object(file_value)) = file_map.get(key) {
            merged.insert(key.to_string(), Value::Object(file_value.clone()));
        }
    }
    for key in ["tempFields", "customTempFields", "temps"] {
        if let Some(value) = file_map.get(key)
            && normalize::is_truthy(value)
        {
            merged.insert(key.to_string(), value.clone());
        }
    }
    append_missing_fields(&mut merged, "tempFields");
    append_missing_templates(&mut merged);
    let model = config_model_value(defaults);
    let mut normalized = normalize::normalize(&Value::Object(merged), &model);
    // `autoImport` 是宿主侧扩展节，默认模型里没有它；归一化会按模型丢掉未知键，
    // 所以从原始文件对象里取出来，再交给类型化转换读取。
    if let Some(value) = file_map.get("autoImport")
        && let Value::Object(map) = &mut normalized
    {
        map.insert("autoImport".to_string(), value.clone());
    }
    let mut warnings = Vec::new();
    let config = typed::config_from_value(&normalized, &mut warnings);
    (config, warnings)
}

fn append_missing_fields(merged: &mut Map<String, Value>, key: &str) {
    let Some(Value::Array(items)) = merged.get_mut(key) else {
        return;
    };
    let present: Vec<String> = items
        .iter()
        .filter_map(|item| item.get("key").and_then(Value::as_str).map(String::from))
        .collect();
    for (field_key, name, value) in BUILTIN_FIELDS {
        if !present.iter().any(|existing| existing == field_key) {
            let field = FieldItem::default_option(field_key, name, value);
            items.push(serialize::field_item_value(&field));
        }
    }
}

fn append_missing_templates(merged: &mut Map<String, Value>) {
    let Some(Value::Array(items)) = merged.get_mut("temps") else {
        return;
    };
    let present: Vec<String> = items
        .iter()
        .filter_map(|item| item.get("key").and_then(Value::as_str).map(String::from))
        .collect();
    for template in builtin_templates() {
        if !present.iter().any(|existing| existing == &template.key) {
            items.push(serialize::template_value(&template));
        }
    }
}

fn config_model_value(defaults: &Config) -> Value {
    let mut config = defaults.clone();
    config.temp_fields = vec![FieldItem::default_option("", "", "")];
    config.custom_temp_fields = vec![FieldItem::default_option("", "", "")];
    config.temps = vec![get_def_temp(None)];
    let mut value = config.to_json_value();
    // 模版模型里补上 `height: null`，否则归一化会按模型丢弃用户配置的模版高度。
    if let Some(Value::Array(temps)) = value.get_mut("temps")
        && let Some(Value::Object(map)) = temps.first_mut()
    {
        map.insert("height".to_string(), Value::Null);
    }
    value
}
