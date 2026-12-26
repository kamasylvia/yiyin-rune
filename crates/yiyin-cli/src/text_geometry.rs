//! `text-geometry` 子命令：读入黄金几何尺寸、生效配置与 EXIF，输出文字图层几何 JSON。

use std::path::Path;

use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::exif::model::Exif;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::layers::{LayerGeometry, build_layers};
use serde_json::{Map, Number, Value, json};

use super::{data_error, object_u32, read_json};

fn exif_field(object: &Map<String, Value>, key: &str) -> Result<String, framing_core::Error> {
    match object.get(key) {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(data_error(format!("exif.json 的 {key} 不是字符串"))),
    }
}

pub(crate) fn read_exif(path: &Path) -> Result<Exif, framing_core::Error> {
    let value = read_json(path)?;
    if value.is_null() {
        return Ok(Exif::default());
    }
    let object = value
        .as_object()
        .ok_or_else(|| data_error("exif.json 不是对象"))?;
    Ok(Exif {
        make: exif_field(object, "Make")?,
        model: exif_field(object, "Model")?,
        lens_make: exif_field(object, "LensMake")?,
        lens_model: exif_field(object, "LensModel")?,
        exposure_time: exif_field(object, "ExposureTime")?,
        f_number: exif_field(object, "FNumber")?,
        iso: exif_field(object, "ISO")?,
        focal_length: exif_field(object, "FocalLength")?,
        equivalent_focal_length: exif_field(object, "FocalLengthIn35mmFormat")?,
        exposure_program: exif_field(object, "ExposureProgram")?,
        date_time_original: exif_field(object, "DateTimeOriginal")?,
        exposure_compensation: exif_field(object, "ExposureCompensation")?,
        metering_mode: exif_field(object, "MeteringMode")?,
        white_balance: exif_field(object, "WhiteBalance")?,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "已限定在可精确表示为 i64 的有限整数范围内"
)]
pub(crate) fn json_number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        Value::Number(Number::from(value as i64))
    } else {
        Number::from_f64(value)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

pub(crate) fn segment_json(segment: &framing_core::text::layout::TextSegment) -> Value {
    json!({
        "type": segment.kind.as_str(),
        "value": segment.value,
        "src": segment.src,
        "x": json_number(segment.x),
        "y": json_number(segment.y),
        "w": json_number(segment.w),
        "h": json_number(segment.h),
        "font": segment.font,
        "color": segment.color,
    })
}

pub(crate) fn layer_json(layer: &LayerGeometry) -> Value {
    json!({
        "left": layer.left,
        "top": layer.top,
        "w": layer.w,
        "h": json_number(layer.h),
        "segments": layer.segments.iter().map(segment_json).collect::<Vec<_>>(),
    })
}

/// 执行 `text-geometry` 子命令，返回与 `geometry.json` 的 `texts` 同形的 JSON。
///
/// `geometry` 只读取 `input.orientedWidth` 与 `input.orientedHeight`；`config` 按遗留
/// 规则解析为生效配置；`exif` 是 14 个字符串字段的对象，缺的字段当空串，值不是字符串
/// 时报错。`logo_dir` 拼出图标地址 `<logo_dir>/<厂商小写>-w.svg`（经 `file://` 前缀）。
pub(crate) fn run(
    geometry: &Path,
    config_path: &Path,
    exif_path: &Path,
    font_dir: &Path,
    logo_dir: &Path,
) -> Result<Value, framing_core::Error> {
    let geometry_value = read_json(geometry)?;
    let input = geometry_value
        .get("input")
        .ok_or_else(|| data_error("geometry.json 缺少 input"))?;
    let width = object_u32(input, "orientedWidth", "input")?;
    let height = object_u32(input, "orientedHeight", "input")?;

    let config_text = std::fs::read_to_string(config_path)?;
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let (config, _warnings) = parse_config(Some(&config_text), &defaults);
    let exif = read_exif(exif_path)?;
    let system = SystemFonts::scan();
    let book = FontBook::load(font_dir, &system);

    let logo_path = logo_dir.to_string_lossy().into_owned();
    let logo_exists = |url: &str| {
        url.strip_prefix("file://")
            .is_some_and(|path| Path::new(path).is_file())
    };
    let read_logo = |url: &str| -> Option<String> {
        let path = url.strip_prefix("file://")?;
        std::fs::read_to_string(path).ok()
    };

    let layers = build_layers(
        &config,
        &exif,
        width,
        height,
        &book,
        &logo_path,
        &logo_exists,
        &read_logo,
    )?;
    let texts: Vec<Value> = layers.iter().map(layer_json).collect();
    Ok(json!({ "texts": texts }))
}
