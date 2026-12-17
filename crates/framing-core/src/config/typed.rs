//! 归一化 JSON 值到类型化配置的转换，含数值宽松转换。

use indexmap::IndexMap;
use serde_json::Value;

use super::coerce::{ConfigWarning, bool_value, map_get, number_value, string_value};
use super::model::{BgRate, Config, FontConfig, Options, VersionUpdateInfo};
use super::typed_models::{field_list_from, template_list_from};

fn font_map_from(value: Option<&Value>) -> IndexMap<String, String> {
    let mut map = IndexMap::new();
    if let Some(Value::Object(entries)) = value {
        for (key, item) in entries {
            if let Some(text) = item.as_str() {
                map.insert(key.clone(), text.to_string());
            }
        }
    }
    map
}

fn read_number(
    map: Option<&serde_json::Map<String, Value>>,
    key: &str,
    fallback: f64,
    prefix: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> f64 {
    let field = format!("{prefix}.{key}");
    number_value(map_get(map, key), fallback, &field, warnings)
}

fn options_from(value: Option<&Value>, warnings: &mut Vec<ConfigWarning>) -> Options {
    let default = Options::default();
    let map = value.and_then(Value::as_object);
    let bg_default = BgRate::default();
    let bg_map = map_get(map, "bg_rate").and_then(Value::as_object);
    let raw_format = string_value(map_get(map, "output_format"), &default.output_format);
    let output_format = if raw_format == "webp" { "webp" } else { "jpeg" }.to_string();
    Options {
        iot: bool_value(map_get(map, "iot"), default.iot),
        landscape: bool_value(map_get(map, "landscape"), default.landscape),
        solid_bg: bool_value(map_get(map, "solid_bg"), default.solid_bg),
        solid_color: string_value(map_get(map, "solid_color"), &default.solid_color),
        origin_wh_output: bool_value(map_get(map, "origin_wh_output"), default.origin_wh_output),
        radius: read_number(map, "radius", default.radius, "options", warnings),
        radius_show: bool_value(map_get(map, "radius_show"), default.radius_show),
        shadow: read_number(map, "shadow", default.shadow, "options", warnings),
        shadow_show: bool_value(map_get(map, "shadow_show"), default.shadow_show),
        bg_rate_show: bool_value(map_get(map, "bg_rate_show"), default.bg_rate_show),
        bg_rate: BgRate {
            w: read_number(bg_map, "w", bg_default.w, "options.bg_rate", warnings),
            h: read_number(bg_map, "h", bg_default.h, "options.bg_rate", warnings),
        },
        font: string_value(map_get(map, "font"), &default.font),
        main_img_w_rate: read_number(
            map,
            "main_img_w_rate",
            default.main_img_w_rate,
            "options",
            warnings,
        ),
        text_margin: read_number(map, "text_margin", default.text_margin, "options", warnings),
        quality: read_number(map, "quality", default.quality, "options", warnings),
        output_format,
        mini_top_bottom_margin: read_number(
            map,
            "mini_top_bottom_margin",
            default.mini_top_bottom_margin,
            "options",
            warnings,
        ),
        bg_blur: read_number(map, "bg_blur", default.bg_blur, "options", warnings),
        preview_show: bool_value(map_get(map, "preview_show"), default.preview_show),
        preview_pane_width_ratio: read_number(
            map,
            "preview_pane_width_ratio",
            default.preview_pane_width_ratio,
            "options",
            warnings,
        ),
        preview_pane_height_ratio: read_number(
            map,
            "preview_pane_height_ratio",
            default.preview_pane_height_ratio,
            "options",
            warnings,
        ),
    }
}

fn version_update_from(
    value: Option<&Value>,
    warnings: &mut Vec<ConfigWarning>,
) -> VersionUpdateInfo {
    let default = VersionUpdateInfo::default();
    let map = value.and_then(Value::as_object);
    VersionUpdateInfo {
        version: string_value(map_get(map, "version"), &default.version),
        download_link: string_value(map_get(map, "downloadLink"), &default.download_link),
        check_date: number_value(
            map_get(map, "checkDate"),
            default.check_date,
            "versionUpdateInfo.checkDate",
            warnings,
        ),
    }
}

/// 把归一化后的配置值转成类型化 [`Config`]，宽松转换数值字段并收集告警。
///
/// `output_format` 只接受 `jpeg` 与 `webp`，其余归一化为 `jpeg`。缺失或类型不符的
/// 字符串／布尔字段取默认值；数值字段接受数字或合法数值字符串，其余取默认值并记录告警。
pub(crate) fn config_from_value(root: &Value, warnings: &mut Vec<ConfigWarning>) -> Config {
    let default = Config::default();
    let map = root.as_object();
    let font_map = map_get(map, "font").and_then(Value::as_object);
    Config {
        version: string_value(map_get(map, "version"), &default.version),
        dir: string_value(map_get(map, "dir"), &default.dir),
        output: string_value(map_get(map, "output"), &default.output),
        cache_dir: string_value(map_get(map, "cacheDir"), &default.cache_dir),
        static_dir: string_value(map_get(map, "staticDir"), &default.static_dir),
        font: FontConfig {
            path: string_value(map_get(font_map, "path"), &default.font.path),
            dir: string_value(map_get(font_map, "dir"), &default.font.dir),
            map: font_map_from(map_get(font_map, "map")),
        },
        options: options_from(map_get(map, "options"), warnings),
        temp_fields: field_list_from(map_get(map, "tempFields"), "tempFields", warnings),
        custom_temp_fields: field_list_from(
            map_get(map, "customTempFields"),
            "customTempFields",
            warnings,
        ),
        temps: template_list_from(map_get(map, "temps"), "temps", warnings),
        version_update_info: version_update_from(map_get(map, "versionUpdateInfo"), warnings),
    }
}

impl Config {
    /// 从 JSON 值转换配置，宽松转换数值字段并归一化 `output_format`。
    ///
    /// 期望输入是经过 [`normalize`](super::normalize) 的配置形状；缺失字段取默认值，
    /// 无效数值字段回退默认值并返回 [`ConfigWarning`]。
    ///
    /// ```
    /// use serde_json::json;
    /// use framing_core::config::Config;
    /// let value = json!({
    ///     "options": {"quality": "90", "output_format": "png", "radius": "bad"}
    /// });
    /// let (config, warnings) = Config::from_value(&value);
    /// assert_eq!(config.options.quality, 90.0);
    /// assert_eq!(config.options.output_format, "jpeg");
    /// assert_eq!(warnings.len(), 1);
    /// assert_eq!(warnings[0].field, "options.radius");
    /// ```
    pub fn from_value(value: &Value) -> (Self, Vec<ConfigWarning>) {
        let mut warnings = Vec::new();
        let config = config_from_value(value, &mut warnings);
        (config, warnings)
    }
}
