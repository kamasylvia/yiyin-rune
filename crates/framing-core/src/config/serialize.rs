//! 配置模型到 JSON 的序列化，匹配 `JSON.stringify(config, null, 2)`。

use serde_json::{Map, Number, Value};

use crate::fields::FieldItem;
use crate::jsnum::number_to_string;
use crate::template::{Position, Template, TemplateFont};

use super::model::{AutoImportConfig, Config, FontConfig, Options, VersionUpdateInfo};

fn number(value: f64) -> Value {
    match Number::from_f64(value) {
        Some(number) => Value::Number(number),
        None => Value::Null,
    }
}

fn opt_number(value: Option<f64>) -> Value {
    match value {
        Some(inner) => number(inner),
        None => Value::Null,
    }
}

pub(crate) fn field_item_value(item: &FieldItem) -> Value {
    let mut font = Map::new();
    font.insert("use".to_string(), Value::Bool(item.font.use_flag));
    font.insert("bold".to_string(), Value::Bool(item.font.bold));
    font.insert("italic".to_string(), Value::Bool(item.font.italic));
    font.insert("size".to_string(), number(item.font.size));
    font.insert("font".to_string(), Value::String(item.font.font.clone()));
    font.insert(
        "caseType".to_string(),
        Value::String(item.font.case_type.as_str().to_string()),
    );
    font.insert("color".to_string(), Value::String(item.font.color.clone()));
    let mut map = Map::new();
    map.insert("key".to_string(), Value::String(item.key.clone()));
    map.insert("name".to_string(), Value::String(item.name.clone()));
    map.insert("show".to_string(), Value::Bool(item.show));
    map.insert("forceUse".to_string(), Value::Bool(item.force_use));
    map.insert("use".to_string(), Value::Bool(item.use_flag));
    map.insert("value".to_string(), Value::String(item.value.clone()));
    map.insert(
        "type".to_string(),
        Value::String(item.type_.as_str().to_string()),
    );
    map.insert("bImg".to_string(), Value::String(item.b_img.clone()));
    map.insert("wImg".to_string(), Value::String(item.w_img.clone()));
    map.insert("font".to_string(), Value::Object(font));
    Value::Object(map)
}

fn template_font_value(font: &TemplateFont) -> Value {
    let mut map = Map::new();
    map.insert("size".to_string(), number(font.size));
    map.insert("font".to_string(), Value::String(font.font.clone()));
    map.insert("bold".to_string(), Value::Bool(font.bold));
    map.insert("italic".to_string(), Value::Bool(font.italic));
    map.insert("color".to_string(), Value::String(font.color.clone()));
    map.insert(
        "caseType".to_string(),
        Value::String(font.case_type.as_str().to_string()),
    );
    Value::Object(map)
}

fn position_value(position: &Position) -> Value {
    let mut map = Map::new();
    map.insert("left".to_string(), opt_number(position.left));
    map.insert("right".to_string(), opt_number(position.right));
    map.insert("top".to_string(), opt_number(position.top));
    map.insert("bottom".to_string(), opt_number(position.bottom));
    Value::Object(map)
}

pub(crate) fn template_value(template: &Template) -> Value {
    let mut map = Map::new();
    map.insert("key".to_string(), Value::String(template.key.clone()));
    map.insert("name".to_string(), Value::String(template.name.clone()));
    map.insert("temp".to_string(), Value::String(template.temp.clone()));
    map.insert("use".to_string(), Value::Bool(template.use_flag));
    map.insert("type".to_string(), Value::String(template.type_.clone()));
    if let Some(height) = template.height {
        map.insert("height".to_string(), number(height));
    }
    map.insert(
        "verticalAlign".to_string(),
        Value::String(template.vertical_align.clone()),
    );
    map.insert("font".to_string(), template_font_value(&template.font));
    map.insert("position".to_string(), position_value(&template.position));
    Value::Object(map)
}

fn font_value(font: &FontConfig) -> Value {
    let mut map = Map::new();
    map.insert("path".to_string(), Value::String(font.path.clone()));
    map.insert("dir".to_string(), Value::String(font.dir.clone()));
    let mut entries = Map::new();
    for (key, value) in &font.map {
        entries.insert(key.clone(), Value::String(value.clone()));
    }
    map.insert("map".to_string(), Value::Object(entries));
    Value::Object(map)
}

fn options_value(options: &Options) -> Value {
    let mut map = Map::new();
    map.insert("iot".to_string(), Value::Bool(options.iot));
    map.insert("landscape".to_string(), Value::Bool(options.landscape));
    map.insert("solid_bg".to_string(), Value::Bool(options.solid_bg));
    map.insert(
        "solid_color".to_string(),
        Value::String(options.solid_color.clone()),
    );
    map.insert(
        "origin_wh_output".to_string(),
        Value::Bool(options.origin_wh_output),
    );
    map.insert("radius".to_string(), number(options.radius));
    map.insert("radius_show".to_string(), Value::Bool(options.radius_show));
    map.insert("shadow".to_string(), number(options.shadow));
    map.insert("shadow_show".to_string(), Value::Bool(options.shadow_show));
    map.insert(
        "bg_rate_show".to_string(),
        Value::Bool(options.bg_rate_show),
    );
    let mut bg_rate = Map::new();
    bg_rate.insert("w".to_string(), number(options.bg_rate.w));
    bg_rate.insert("h".to_string(), number(options.bg_rate.h));
    map.insert("bg_rate".to_string(), Value::Object(bg_rate));
    map.insert("font".to_string(), Value::String(options.font.clone()));
    map.insert(
        "main_img_w_rate".to_string(),
        number(options.main_img_w_rate),
    );
    map.insert("text_margin".to_string(), number(options.text_margin));
    map.insert("quality".to_string(), number(options.quality));
    map.insert("max_size_mb".to_string(), number(options.max_size_mb));
    map.insert("lossless".to_string(), Value::Bool(options.lossless));
    map.insert(
        "output_format".to_string(),
        Value::String(options.output_format.clone()),
    );
    map.insert(
        "output_conflict".to_string(),
        Value::String(options.output_conflict.as_str().to_string()),
    );
    map.insert(
        "mini_top_bottom_margin".to_string(),
        number(options.mini_top_bottom_margin),
    );
    map.insert("bg_blur".to_string(), number(options.bg_blur));
    map.insert(
        "text_bottom_offset".to_string(),
        number(options.text_bottom_offset),
    );
    map.insert(
        "dim_blurred_backdrop".to_string(),
        Value::Bool(options.dim_blurred_backdrop),
    );
    map.insert("gpu_accel".to_string(), Value::Bool(options.gpu_accel));
    map.insert(
        "preview_show".to_string(),
        Value::Bool(options.preview_show),
    );
    map.insert(
        "preview_pane_width_ratio".to_string(),
        number(options.preview_pane_width_ratio),
    );
    map.insert(
        "preview_pane_height_ratio".to_string(),
        number(options.preview_pane_height_ratio),
    );
    Value::Object(map)
}

fn version_update_value(info: &VersionUpdateInfo) -> Value {
    let mut map = Map::new();
    map.insert("version".to_string(), Value::String(info.version.clone()));
    map.insert(
        "downloadLink".to_string(),
        Value::String(info.download_link.clone()),
    );
    map.insert("checkDate".to_string(), number(info.check_date));
    Value::Object(map)
}

fn auto_import_value(auto_import: &AutoImportConfig) -> Value {
    let mut map = Map::new();
    map.insert("enabled".to_string(), Value::Bool(auto_import.enabled));
    map.insert("root".to_string(), Value::String(auto_import.root.clone()));
    map.insert(
        "includes".to_string(),
        Value::Array(
            auto_import
                .includes
                .iter()
                .map(|item| Value::String(item.clone()))
                .collect(),
        ),
    );
    map.insert("since".to_string(), opt_number(auto_import.since));
    map.insert(
        "excludes".to_string(),
        Value::Array(
            auto_import
                .excludes
                .iter()
                .map(|item| Value::String(item.clone()))
                .collect(),
        ),
    );
    Value::Object(map)
}

fn config_value(config: &Config) -> Value {
    let mut map = Map::new();
    map.insert("version".to_string(), Value::String(config.version.clone()));
    map.insert("dir".to_string(), Value::String(config.dir.clone()));
    map.insert("output".to_string(), Value::String(config.output.clone()));
    map.insert(
        "cacheDir".to_string(),
        Value::String(config.cache_dir.clone()),
    );
    map.insert(
        "staticDir".to_string(),
        Value::String(config.static_dir.clone()),
    );
    map.insert("font".to_string(), font_value(&config.font));
    map.insert("options".to_string(), options_value(&config.options));
    map.insert(
        "tempFields".to_string(),
        Value::Array(config.temp_fields.iter().map(field_item_value).collect()),
    );
    map.insert(
        "customTempFields".to_string(),
        Value::Array(
            config
                .custom_temp_fields
                .iter()
                .map(field_item_value)
                .collect(),
        ),
    );
    map.insert(
        "temps".to_string(),
        Value::Array(config.temps.iter().map(template_value).collect()),
    );
    map.insert(
        "versionUpdateInfo".to_string(),
        version_update_value(&config.version_update_info),
    );
    if let Some(auto_import) = &config.auto_import {
        map.insert("autoImport".to_string(), auto_import_value(auto_import));
    }
    Value::Object(map)
}

fn write_escaped_string(text: &str, out: &mut String) {
    match serde_json::to_string(text) {
        Ok(escaped) => out.push_str(&escaped),
        Err(_) => out.push_str("\"\""),
    }
}

fn push_indent(out: &mut String, depth: usize) {
    out.extend(std::iter::repeat_n(' ', depth * 2));
}

fn write_pretty(value: &Value, depth: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number_to_string(n.as_f64().unwrap_or(0.0))),
        Value::String(text) => write_escaped_string(text, out),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_indent(out, depth + 1);
                write_pretty(item, depth + 1, out);
            }
            out.push('\n');
            push_indent(out, depth);
            out.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_indent(out, depth + 1);
                write_escaped_string(key, out);
                out.push_str(": ");
                write_pretty(item, depth + 1, out);
            }
            out.push('\n');
            push_indent(out, depth);
            out.push('}');
        }
    }
}

impl Config {
    /// 转成保持键序的 JSON 值。
    ///
    /// ```
    /// let config = framing_core::config::Config::default();
    /// let value = config.to_json_value();
    /// assert_eq!(value["options"]["radius"], 2.1);
    /// ```
    pub fn to_json_value(&self) -> Value {
        config_value(self)
    }

    /// 转成两空格缩进的 JSON 文本，数值按 JavaScript 规则打印。
    ///
    /// 不包含末尾换行；CLI 输出时再补一个换行。
    ///
    /// ```
    /// let config = framing_core::config::Config::default();
    /// let text = config.to_json_string();
    /// assert!(text.starts_with("{\n  \"version\": \"\""));
    /// ```
    pub fn to_json_string(&self) -> String {
        let value = config_value(self);
        let mut out = String::new();
        write_pretty(&value, 0, &mut out);
        out
    }
}
