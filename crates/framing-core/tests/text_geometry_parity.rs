use std::path::{Path, PathBuf};

use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::exif::model::Exif;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::layers::{LayerGeometry, build_layers};
use serde_json::Value;

const TOLERANCE: f64 = 1e-9;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sorted_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

#[expect(
    clippy::expect_used,
    reason = "对照测试辅助函数读取固定黄金语料，字段缺失或类型不符时应直接失败"
)]
fn read_exif(path: &Path) -> Exif {
    let text = std::fs::read_to_string(path).expect("读取 exif.json 失败");
    let value: Value = serde_json::from_str(&text).expect("解析 exif.json 失败");
    if value.is_null() {
        return Exif::default();
    }
    let object = value.as_object().expect("exif.json 不是对象");
    let field = |key: &str| -> String {
        let text = match object.get(key) {
            Some(Value::String(text)) => Some(text.as_str()),
            None => Some(""),
            Some(_) => None,
        };
        let message = format!("exif.json 的 {key} 不是字符串");
        text.expect(&message).to_string()
    };
    Exif {
        make: field("Make"),
        model: field("Model"),
        lens_make: field("LensMake"),
        lens_model: field("LensModel"),
        exposure_time: field("ExposureTime"),
        f_number: field("FNumber"),
        iso: field("ISO"),
        focal_length: field("FocalLength"),
        equivalent_focal_length: field("FocalLengthIn35mmFormat"),
        exposure_program: field("ExposureProgram"),
        date_time_original: field("DateTimeOriginal"),
        exposure_compensation: field("ExposureCompensation"),
        metering_mode: field("MeteringMode"),
        white_balance: field("WhiteBalance"),
    }
}

fn basename(src: &str) -> &str {
    src.rsplit('/').next().unwrap_or(src)
}

struct Stats {
    fixtures: usize,
    layers: usize,
    segments: usize,
    layer_ok: usize,
    layer_exact: usize,
    segment_ok: usize,
    segment_exact: usize,
    near_fields: Vec<String>,
    // (说明, 是否属于钉死的已知偏差清单)
    diffs: Vec<(String, bool)>,
    known_seen: [bool; KNOWN_DEVIATIONS.len()],
}

/// 钉死的已知偏差清单（与评审侧 `tasks/T6b/known-deviations.json` 同口径）。
///
/// 根因在 T6a 的合成粗体墨迹框越过整数边界，不在本任务范围；清单内的位置必须
/// 真的出现不超过 `max_delta` 的差异，多一处、少一处都算失败。
struct KnownDeviation {
    case: &'static str,
    fixture: &'static str,
    layer: usize,
    segment: Option<usize>,
    field: &'static str,
    max_delta: f64,
}

const KNOWN_DEVIATIONS: [KnownDeviation; 8] = [
    KnownDeviation {
        case: "font-chunfeng",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(1),
        field: "h",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-chunfeng",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(2),
        field: "h",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-chunfeng",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(6),
        field: "h",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-fredericka",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: None,
        field: "w",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-fredericka",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(2),
        field: "h",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-fredericka",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(4),
        field: "w",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-fredericka",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(5),
        field: "x",
        max_delta: 1.0,
    },
    KnownDeviation {
        case: "font-fredericka",
        fixture: "dji_fc3582_small_dark3",
        layer: 1,
        segment: Some(6),
        field: "x",
        max_delta: 1.0,
    },
];

fn known_index(
    case: &str,
    fixture: &str,
    layer: usize,
    segment: Option<usize>,
    field: &str,
) -> Option<usize> {
    KNOWN_DEVIATIONS.iter().position(|entry| {
        entry.case == case
            && entry.fixture == fixture
            && entry.layer == layer
            && entry.segment == segment
            && entry.field == field
    })
}

fn compare_number(
    stats: &mut Stats,
    label: &str,
    field: &str,
    expected: f64,
    actual: f64,
    known: Option<usize>,
) -> bool {
    let message = format!("{label} {field}: 期望 {expected}，实际 {actual}");
    if expected == actual {
        if known.is_some() {
            stats
                .diffs
                .push((format!("{message}（已知偏差已消失，应从清单销账）"), false));
            return false;
        }
        return true;
    }
    let delta = (expected - actual).abs();
    if delta <= TOLERANCE {
        if known.is_some() {
            stats
                .diffs
                .push((format!("{message}（已知偏差已消失，应从清单销账）"), false));
            return false;
        }
        stats.near_fields.push(format!(
            "{label} {field}: 期望 {expected}，实际 {actual}，差 {delta:e}"
        ));
        return true;
    }
    if let Some(index) = known
        && delta <= KNOWN_DEVIATIONS[index].max_delta + TOLERANCE
    {
        stats.known_seen[index] = true;
        stats.diffs.push((message, true));
    } else {
        stats.diffs.push((message, false));
    }
    false
}

#[expect(
    clippy::expect_used,
    reason = "对照测试辅助函数读取固定黄金语料，字段缺失时应直接失败"
)]
fn compare_layer(
    stats: &mut Stats,
    label: &str,
    case: &str,
    fixture: &str,
    layer_index: usize,
    layer: &LayerGeometry,
    golden: &Value,
) -> bool {
    let golden_segments = golden
        .get("segments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut all_ok = true;
    let mut all_exact = true;
    let mut field_f64 = |name: &str, pointer: &str, actual: f64| {
        let message = format!("{label} 缺少 {name}");
        let expected = golden
            .pointer(pointer)
            .and_then(Value::as_f64)
            .expect(&message);
        if expected != actual {
            all_exact = false;
        }
        let known = known_index(case, fixture, layer_index, None, name);
        if !compare_number(stats, label, name, expected, actual, known) {
            all_ok = false;
        }
    };
    field_f64("left", "/left", f64::from(layer.left));
    field_f64("top", "/top", f64::from(layer.top));
    field_f64("w", "/w", f64::from(layer.w));
    field_f64("h", "/h", layer.h);

    if golden_segments.len() != layer.segments.len() {
        stats.diffs.push((
            format!(
                "{label} 段数量：期望 {}，实际 {}",
                golden_segments.len(),
                layer.segments.len()
            ),
            false,
        ));
        all_ok = false;
        all_exact = false;
    }
    for (index, (segment, golden_segment)) in layer
        .segments
        .iter()
        .zip(golden_segments.iter())
        .enumerate()
    {
        stats.segments += 1;
        let seg_label = format!("{label} segments[{index}]");
        let mut seg_ok = true;
        let mut seg_exact = true;
        let mut expect_str = |field: &str, expected: &str, actual: &str| {
            if expected != actual {
                stats.diffs.push((
                    format!("{seg_label} {field}: 期望 {expected:?}，实际 {actual:?}"),
                    false,
                ));
                seg_ok = false;
                seg_exact = false;
            }
        };
        let expected_type = golden_segment
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("");
        let actual_type = segment.kind.as_str();
        expect_str("type", expected_type, actual_type);
        let expected_value = golden_segment
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("");
        expect_str("value", expected_value, &segment.value);
        let expected_src = golden_segment
            .get("src")
            .and_then(Value::as_str)
            .unwrap_or("");
        expect_str("src", basename(expected_src), &segment.src);
        let expected_font = golden_segment
            .get("font")
            .and_then(Value::as_str)
            .unwrap_or("");
        expect_str("font", expected_font, &segment.font);
        let expected_color = golden_segment
            .get("color")
            .and_then(Value::as_str)
            .unwrap_or("");
        expect_str("color", expected_color, &segment.color);
        let mut field_num = |name: &str, actual: f64| {
            let message = format!("{seg_label} 缺少 {name}");
            let expected = golden_segment
                .get(name)
                .and_then(Value::as_f64)
                .expect(&message);
            if expected != actual {
                seg_exact = false;
            }
            let known = known_index(case, fixture, layer_index, Some(index), name);
            if !compare_number(stats, &seg_label, name, expected, actual, known) {
                seg_ok = false;
            }
        };
        field_num("x", segment.x);
        field_num("y", segment.y);
        field_num("w", segment.w);
        field_num("h", segment.h);
        if seg_ok {
            stats.segment_ok += 1;
        }
        if seg_ok && seg_exact {
            stats.segment_exact += 1;
        } else {
            all_exact = false;
        }
        if !seg_ok {
            all_ok = false;
        }
    }
    if all_ok {
        stats.layer_ok += 1;
    }
    if all_ok && all_exact {
        stats.layer_exact += 1;
    }
    all_ok
}

#[test]
fn text_geometry_parity() {
    let root = repo_root().join(".work/rust-migration/golden-meta");
    if !root.is_dir() {
        println!("跳过：无黄金语料");
        return;
    }
    let font_dir = repo_root().join("web/assets/font");
    let logo_dir = repo_root().join("web/public/logo");
    let book = FontBook::load(&font_dir, &SystemFonts::scan());
    let logo_path = logo_dir.to_string_lossy().into_owned();
    let logo_exists = |url: &str| {
        url.strip_prefix("file://")
            .is_some_and(|path| Path::new(path).is_file())
    };
    let read_logo = |url: &str| -> Option<String> {
        let path = url.strip_prefix("file://")?;
        std::fs::read_to_string(path).ok()
    };

    let mut stats = Stats {
        fixtures: 0,
        layers: 0,
        segments: 0,
        layer_ok: 0,
        layer_exact: 0,
        segment_ok: 0,
        segment_exact: 0,
        near_fields: Vec::new(),
        diffs: Vec::new(),
        known_seen: [false; KNOWN_DEVIATIONS.len()],
    };

    for case_dir in sorted_dirs(&root) {
        let case_name = case_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("?")
            .to_string();
        let config_path = case_dir.join("effective-config.json");
        let config_text =
            std::fs::read_to_string(&config_path).expect("读取 effective-config.json 失败");
        let defaults = Config::default_for("1.7.1", ConfigPaths::default());
        let (config, _warnings) = parse_config(Some(&config_text), &defaults);

        for fixture_dir in sorted_dirs(&case_dir.join("dump")) {
            let geometry_path = fixture_dir.join("geometry.json");
            if !geometry_path.is_file() {
                continue;
            }
            let fixture_name = fixture_dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("?")
                .to_string();
            let label = format!("{case_name}/{fixture_name}");
            let geometry_text =
                std::fs::read_to_string(&geometry_path).expect("读取 geometry.json 失败");
            let geometry: Value =
                serde_json::from_str(&geometry_text).expect("解析 geometry.json 失败");
            let input = geometry.get("input").expect("geometry.json 缺少 input");
            let width = u32::try_from(
                input
                    .get("orientedWidth")
                    .and_then(Value::as_u64)
                    .expect("缺少 orientedWidth"),
            )
            .expect("orientedWidth 超出 u32");
            let height = u32::try_from(
                input
                    .get("orientedHeight")
                    .and_then(Value::as_u64)
                    .expect("缺少 orientedHeight"),
            )
            .expect("orientedHeight 超出 u32");
            let exif = read_exif(&fixture_dir.join("exif.json"));

            let message = format!("{label} 计算文字几何失败");
            let layers = build_layers(
                &config,
                &exif,
                width,
                height,
                &book,
                &logo_path,
                &logo_exists,
                &read_logo,
            )
            .expect(&message);
            stats.fixtures += 1;
            let golden_texts = geometry
                .get("texts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if golden_texts.len() != layers.len() {
                stats.diffs.push((
                    format!(
                        "{label} 图层数量：期望 {}，实际 {}",
                        golden_texts.len(),
                        layers.len()
                    ),
                    false,
                ));
            }
            for (index, (layer, golden)) in layers.iter().zip(golden_texts.iter()).enumerate() {
                stats.layers += 1;
                compare_layer(
                    &mut stats,
                    &format!("{label} texts[{index}]"),
                    &case_name,
                    &fixture_name,
                    index,
                    layer,
                    golden,
                );
            }
        }
    }

    println!(
        "比较了 {} 个夹具、{} 个图层、{} 段：段全等 {}/{}（逐位精确 {}），图层全等 {}/{}（逐位精确 {}）",
        stats.fixtures,
        stats.layers,
        stats.segments,
        stats.segment_ok,
        stats.segments,
        stats.segment_exact,
        stats.layer_ok,
        stats.layers,
        stats.layer_exact
    );
    if !stats.near_fields.is_empty() {
        println!(
            "1e-9 容差内但非逐位相等的字段 {} 个：",
            stats.near_fields.len()
        );
        for line in stats.near_fields.iter().take(20) {
            println!("  {line}");
        }
    }
    let known_diffs: Vec<&String> = stats
        .diffs
        .iter()
        .filter(|(_, known)| *known)
        .map(|(message, _)| message)
        .collect();
    let mut unexpected: Vec<String> = stats
        .diffs
        .iter()
        .filter(|(_, known)| !known)
        .map(|(message, _)| message.clone())
        .collect();
    if !known_diffs.is_empty() {
        println!(
            "钉死清单内的已知偏差 {} 处（内置字族粗体合成墨迹框与 Chromium 相差不超过 0.19 像素，越过整数边界后 ceil 差 1）：",
            known_diffs.len()
        );
        for line in &known_diffs {
            println!("  已知项 {line}");
        }
    }
    for (entry, seen) in KNOWN_DEVIATIONS.iter().zip(stats.known_seen.iter()) {
        if !seen {
            let segment_label = entry.segment.map_or_else(
                || "整层".to_string(),
                |segment| format!("segments[{segment}]"),
            );
            unexpected.push(format!(
                "已知偏差清单内位置无差异（应从清单销账）：{}/{fixture} texts[{}] {segment_label} {}",
                entry.case, entry.layer, entry.field,
                fixture = entry.fixture,
            ));
        }
    }
    assert!(
        unexpected.is_empty(),
        "文字几何对照失败，共 {} 处非常规差异，前 20 处：\n{}",
        unexpected.len(),
        unexpected
            .iter()
            .take(20)
            .map(|message| message.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert_eq!(stats.fixtures, 205, "夹具数量应为 205");
    assert_eq!(stats.layers, 353, "图层数量应为 353");
    assert_eq!(stats.segments, 1737, "段数量应为 1737");
}
