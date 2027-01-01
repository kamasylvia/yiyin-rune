//! 归一化 JSON 值到类型化配置的转换，含数值宽松转换。

use indexmap::IndexMap;
use serde_json::Value;

use super::coerce::{ConfigWarning, bool_value, map_get, number_value, string_value};
use super::model::{
    AutoImportConfig, BgRate, Config, FontConfig, Options, OutputConflict, VersionUpdateInfo,
};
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

/// 输出大小上限：非正数或非有限值一律视为未启用（0）。
fn normalize_max_size_mb(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn auto_import_warning(warnings: &mut Vec<ConfigWarning>, field: &str, message: String) {
    warnings.push(ConfigWarning {
        field: field.to_string(),
        message,
    });
}

fn string_list(
    value: Option<&Value>,
    field: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Value::Array(items) = value else {
        auto_import_warning(
            warnings,
            field,
            format!("字段 {field} 不是字符串数组，已忽略"),
        );
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    let mut dropped = 0usize;
    for item in items {
        match item.as_str() {
            Some(text) => out.push(text.to_string()),
            None => dropped += 1,
        }
    }
    if dropped > 0 {
        auto_import_warning(
            warnings,
            field,
            format!("字段 {field} 含 {dropped} 个非字符串项，已丢弃"),
        );
    }
    out
}

fn auto_import_from(
    value: Option<&Value>,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<AutoImportConfig> {
    let map = value?.as_object()?;
    let since = match map_get(Some(map), "since") {
        None | Some(Value::Null) => None,
        Some(Value::Number(number)) => number.as_f64(),
        Some(_) => {
            auto_import_warning(
                warnings,
                "autoImport.since",
                "字段 autoImport.since 不是数值或 null，已忽略".to_string(),
            );
            None
        }
    };
    Some(AutoImportConfig {
        enabled: bool_value(map_get(Some(map), "enabled"), false),
        root: string_value(map_get(Some(map), "root"), ""),
        includes: string_list(map.get("includes"), "autoImport.includes", warnings),
        since,
        excludes: string_list(map.get("excludes"), "autoImport.excludes", warnings),
    })
}

fn options_from(value: Option<&Value>, warnings: &mut Vec<ConfigWarning>) -> Options {
    let default = Options::default();
    let map = value.and_then(Value::as_object);
    let bg_default = BgRate::default();
    let bg_map = map_get(map, "bg_rate").and_then(Value::as_object);
    let raw_format = string_value(map_get(map, "output_format"), &default.output_format);
    let output_format = match raw_format.as_str() {
        "webp" => "webp",
        "heic" | "heif" => "heic",
        _ => "jpeg",
    }
    .to_string();
    let raw_conflict = string_value(
        map_get(map, "output_conflict"),
        default.output_conflict.as_str(),
    );
    let output_conflict = OutputConflict::from_config(&raw_conflict);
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
        max_size_mb: normalize_max_size_mb(read_number(
            map,
            "max_size_mb",
            default.max_size_mb,
            "options",
            warnings,
        )),
        lossless: bool_value(map_get(map, "lossless"), default.lossless),
        output_format,
        output_conflict,
        mini_top_bottom_margin: read_number(
            map,
            "mini_top_bottom_margin",
            default.mini_top_bottom_margin,
            "options",
            warnings,
        ),
        bg_blur: read_number(map, "bg_blur", default.bg_blur, "options", warnings),
        text_bottom_offset: read_number(
            map,
            "text_bottom_offset",
            default.text_bottom_offset,
            "options",
            warnings,
        ),
        dim_blurred_backdrop: bool_value(
            map_get(map, "dim_blurred_backdrop"),
            default.dim_blurred_backdrop,
        ),
        gpu_accel: bool_value(map_get(map, "gpu_accel"), default.gpu_accel),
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
/// `output_format` 只接受 `jpeg`、`webp` 与 `heic`（`heif` 视为 `heic`），其余归一化为 `jpeg`。缺失或类型不符的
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
        auto_import: auto_import_from(map_get(map, "autoImport"), warnings),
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
