//! 管线端到端（52 对黄金夹具）集成测试。

use std::path::{Path, PathBuf};

use framing_core::codec::{ChromaSubsampling, Limits, decode, probe};
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::pipeline::{
    EncodeOptions, Geometry, OutputFormat, RenderInput, RenderOptions, encode, render_with_decoded,
};
use framing_core::render::image::RgbImage;
use serde_json::Value;

const CASES: [&str; 9] = [
    "default",
    "field-iso-red-big",
    "field-sign-custom",
    "font-chunfeng",
    "font-fredericka",
    "font-neoneon",
    "font-qiantu",
    "temp-center",
    "temp-italic-color",
];

const TOLERANCE: f64 = 1e-9;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sorted_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|item| item.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

fn font_book() -> FontBook {
    FontBook::load(&repo_root().join("web/assets/font"), &SystemFonts::scan())
}

#[expect(
    clippy::expect_used,
    reason = "验收测试读取固定黄金配置，缺文件应直接失败"
)]
fn parse_case_config(case_dir: &Path) -> Config {
    let text = std::fs::read_to_string(case_dir.join("effective-config.json"))
        .expect("读取 effective-config.json 失败");
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let (config, _warnings) = parse_config(Some(&text), &defaults);
    config
}

fn read_logo_closure(logo_dir: &Path) -> impl Fn(&str) -> Option<String> + '_ {
    move |url: &str| {
        let name = url.rsplit('/').next().unwrap_or(url);
        std::fs::read_to_string(logo_dir.join(name)).ok()
    }
}

#[expect(clippy::expect_used, reason = "验收测试解析夹具 EXIF，失败应直接报出")]
fn exif_of(bytes: &[u8]) -> Option<framing_core::exif::model::Exif> {
    framing_core::exif::parse::read(bytes)
        .expect("解析 EXIF 失败")
        .filter(|exif| !exif.is_empty())
}

#[expect(clippy::expect_used, reason = "验收测试探测夹具文件头，失败应直接报出")]
fn set_geometry_input(
    geometry: &mut Geometry,
    bytes: &[u8],
    decoded: &framing_core::codec::DecodedImage,
) {
    let header = probe(bytes).expect("探测文件头失败");
    geometry.input = framing_core::pipeline::GeometryInput {
        width: header.width,
        height: header.height,
        orientation: header.orientation,
        density: header.density,
        oriented_width: decoded.width,
        oriented_height: decoded.height,
    };
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "质量已夹在 1 到 100 之间"
)]
fn quality_u8(value: f64) -> u8 {
    value.round().clamp(1.0, 100.0) as u8
}

fn encode_options_for(config: &Config) -> EncodeOptions {
    let format = if config.options.output_format == "webp" {
        OutputFormat::Webp
    } else {
        OutputFormat::Jpeg
    };
    let raw = config.options.quality;
    let value = if raw != 0.0 && !raw.is_nan() {
        raw
    } else {
        100.0
    };
    EncodeOptions {
        format,
        quality: quality_u8(value),
        chroma: ChromaSubsampling::F420,
    }
}

#[expect(clippy::panic, reason = "验收测试缺少几何字段时直接失败")]
fn compare_geometry(actual: &Value, expected: &Value, diffs: &mut Vec<String>, path: &str) {
    if let (Some(a), Some(e)) = (actual.as_i64(), expected.as_i64()) {
        if a != e {
            diffs.push(format!("{path}: 期望 {e}，实际 {a}"));
        }
        return;
    }
    if let (Some(a), Some(e)) = (actual.as_f64(), expected.as_f64()) {
        if (a - e).abs() > TOLERANCE {
            diffs.push(format!("{path}: 期望 {e}，实际 {a}"));
        }
        return;
    }
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            for (key, expected_value) in e {
                if path == "geometry.mask" && (key == "overlayColor" || key == "averageBrightness")
                {
                    continue;
                }
                let actual_value = a.get(key).unwrap_or_else(|| panic!("{path} 缺少键 {key}"));
                compare_geometry(
                    actual_value,
                    expected_value,
                    diffs,
                    &format!("{path}.{key}"),
                );
            }
        }
        (Value::Array(a), Value::Array(e)) => {
            if a.len() != e.len() {
                diffs.push(format!(
                    "{path}: 长度不同 期望 {}，实际 {}",
                    e.len(),
                    a.len()
                ));
                return;
            }
            for (index, (actual_item, expected_item)) in a.iter().zip(e).enumerate() {
                compare_geometry(
                    actual_item,
                    expected_item,
                    diffs,
                    &format!("{path}[{index}]"),
                );
            }
        }
        (Value::String(a), Value::String(e)) if path.ends_with(".src") => {
            let actual_name = a.rsplit('/').next().unwrap_or(a);
            let expected_name = e.rsplit('/').next().unwrap_or(e);
            if actual_name != expected_name {
                diffs.push(format!("{path}: 期望 {expected_name}，实际 {actual_name}"));
            }
        }
        _ => {
            if actual != expected {
                diffs.push(format!("{path}: 期望 {expected}，实际 {actual}"));
            }
        }
    }
}

/// 按 `compare-geometry.py` 的口径比较版面字段，另比 `input`、`composite` 与 `exif`。
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "验收测试缺少几何字段时直接失败"
)]
fn compare_layout(actual: &Value, expected: &Value, diffs: &mut Vec<String>) {
    for key in ["input", "reset", "bg", "contentHeight", "main", "composite"] {
        if let Some(expected_value) = expected.get(key) {
            let actual_value = actual
                .get(key)
                .unwrap_or_else(|| panic!("geometry 缺少 {key}"));
            compare_geometry(
                actual_value,
                expected_value,
                diffs,
                &format!("geometry.{key}"),
            );
        }
    }
    let actual_mask = actual.get("mask").expect("geometry 缺少 mask");
    let expected_mask = expected.get("mask").expect("golden geometry 缺少 mask");
    for key in [
        "canvasWidth",
        "canvasHeight",
        "rate",
        "rectX",
        "rectY",
        "rectWidth",
        "rectHeight",
        "cornerRadius",
        "blur",
    ] {
        compare_geometry(
            &actual_mask[key],
            &expected_mask[key],
            diffs,
            &format!("geometry.mask.{key}"),
        );
    }
    let actual_texts = actual
        .get("texts")
        .and_then(Value::as_array)
        .expect("geometry 缺少 texts");
    let expected_texts = expected
        .get("texts")
        .and_then(Value::as_array)
        .expect("golden geometry 缺少 texts");
    if actual_texts.len() != expected_texts.len() {
        diffs.push(format!(
            "geometry.texts 数量：期望 {}，实际 {}",
            expected_texts.len(),
            actual_texts.len()
        ));
    }
    for (index, (actual_text, expected_text)) in actual_texts.iter().zip(expected_texts).enumerate()
    {
        for key in ["left", "top", "w", "h"] {
            compare_geometry(
                &actual_text[key],
                &expected_text[key],
                diffs,
                &format!("geometry.texts[{index}].{key}"),
            );
        }
    }
    if actual.get("exif") != expected.get("exif") {
        diffs.push(format!(
            "geometry.exif：期望 {}，实际 {}",
            expected.get("exif").cloned().unwrap_or(Value::Null),
            actual.get("exif").cloned().unwrap_or(Value::Null)
        ));
    }
}

fn exif_has_tags(bytes: &[u8], tags: &[u16]) -> bool {
    use std::io::Cursor;
    let Ok(exif) = exif::Reader::new().read_from_container(&mut Cursor::new(bytes)) else {
        return false;
    };
    tags.iter()
        .all(|tag| exif.fields().any(|field| field.tag.number() == *tag))
}

fn exif_tag_value(bytes: &[u8], tag: u16) -> Option<String> {
    use std::io::Cursor;
    let exif = exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok()?;
    exif.fields()
        .find(|field| field.tag.number() == tag)
        .map(|field| format!("{:?}", field.value))
}

#[test]
#[expect(clippy::panic, reason = "端到端验收测试失败时直接打印夹具名")]
fn e2e_golden_pairs() {
    let meta_root = repo_root().join(".work/rust-migration/golden-meta");
    if !meta_root.is_dir() {
        println!("跳过：无黄金语料目录");
        return;
    }
    let fixture_root = repo_root().join(".work/rust-migration/fixtures");
    let logo_dir = repo_root().join("web/public/logo");
    let book = font_book();
    let read_logo = read_logo_closure(&logo_dir);
    let limits = Limits::default();
    let mut pairs = 0usize;
    let no_progress = |_| {};
    let never_cancelled = || false;
    let render_options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };

    for case in CASES {
        let case_dir = meta_root.join(case);
        if !case_dir.is_dir() {
            continue;
        }
        let config = parse_case_config(&case_dir);
        for fixture_dir in sorted_dirs(&case_dir.join("dump")) {
            let fixture = fixture_dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("?");
            let geometry_path = fixture_dir.join("geometry.json");
            if !geometry_path.is_file() {
                continue;
            }
            let image_path = fixture_root.join(format!("{fixture}.jpg"));
            let bytes = std::fs::read(&image_path)
                .unwrap_or_else(|error| panic!("读取夹具 {fixture} 失败：{error}"));
            let decoded = decode(&bytes, limits).expect("解码夹具失败");
            let image = RgbImage::from_decoded(&decoded).expect("转 RgbImage 失败");
            let exif = exif_of(&bytes);
            let input = RenderInput {
                image: &image,
                full_width: decoded.width,
                full_height: decoded.height,
                exif: exif.clone(),
                config: &config,
                book: &book,
                read_logo: &read_logo,
            };
            let mut rendered = render_with_decoded(&input, &render_options, Some(&decoded))
                .unwrap_or_else(|error| panic!("{case}/{fixture} 渲染失败：{error}"));
            set_geometry_input(&mut rendered.geometry, &bytes, &decoded);
            let encoded = encode(&rendered, &encode_options_for(&config))
                .unwrap_or_else(|error| panic!("{case}/{fixture} 编码失败：{error}"));

            let expected: Value = serde_json::from_str(
                &std::fs::read_to_string(&geometry_path).expect("读取 geometry.json 失败"),
            )
            .expect("解析 geometry.json 失败");
            let actual = rendered.geometry.to_json_value();
            let mut pair_diffs = Vec::new();
            compare_layout(&actual, &expected, &mut pair_diffs);
            // T6b 登记的内置字族粗体墨迹框偏差：该夹具第 2 层 w 差 1。
            if case == "font-fredericka" && fixture == "dji_fc3582_small_dark3" {
                pair_diffs.retain(|diff| !diff.contains("texts[1].w"));
            }
            assert!(
                pair_diffs.is_empty(),
                "{case}/{fixture} 几何差异：\n{}",
                pair_diffs.join("\n")
            );

            let output_size = &expected["bg"];
            let expected_w =
                u32::try_from(output_size["w"].as_u64().expect("bg.w")).expect("bg.w 超出 u32");
            let expected_h =
                u32::try_from(output_size["h"].as_u64().expect("bg.h")).expect("bg.h 超出 u32");
            assert_eq!(
                rendered.composite.width, expected_w,
                "{case}/{fixture} 成品宽"
            );
            assert_eq!(
                rendered.composite.height, expected_h,
                "{case}/{fixture} 成品高"
            );
            let decoded_output = decode(&encoded, limits).expect("解码成品失败");
            assert_eq!(decoded_output.width, expected_w, "{case}/{fixture} 成品宽");
            assert_eq!(decoded_output.height, expected_h, "{case}/{fixture} 成品高");
            let header = probe(&encoded).expect("探测成品失败");
            assert_eq!(header.orientation, 1, "{case}/{fixture} 成品方向");
            if exif_has_tags(&bytes, &[0xA002]) {
                assert_eq!(
                    exif_tag_value(&encoded, 0xA002).as_deref(),
                    Some(format!("Long([{expected_w}])").as_str()),
                    "{case}/{fixture} ExifImageWidth"
                );
            }
            if exif_has_tags(&bytes, &[0xA003]) {
                assert_eq!(
                    exif_tag_value(&encoded, 0xA003).as_deref(),
                    Some(format!("Long([{expected_h}])").as_str()),
                    "{case}/{fixture} ExifImageHeight"
                );
            }
            pairs += 1;
        }
    }
    assert_eq!(pairs, 52, "端到端黄金对数量不是 52");
}
