use std::path::{Path, PathBuf};

use serde_json::Value;
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::geom::{TextLayer, bg_size, layout, reset_size};

const TOLERANCE: f64 = 0.01;
const RATE_TOLERANCE: f64 = 1e-9;

fn geometry_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/rust-migration/golden-meta")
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
    reason = "测试辅助函数读取固定黄金语料字段，缺失时直接让测试失败"
)]
fn required_f64(object: &Value, key: &str, _context: &str) -> f64 {
    object
        .get(key)
        .and_then(Value::as_f64)
        .expect("几何字段缺少数值")
}

#[expect(
    clippy::expect_used,
    reason = "测试辅助函数读取固定黄金语料字段，缺失时直接让测试失败"
)]
fn required_u32(object: &Value, key: &str, _context: &str) -> u32 {
    let value = object.get(key).expect("几何字段缺失");
    let number = value.as_u64().expect("几何字段不是非负整数");
    u32::try_from(number).expect("几何字段超出 u32 范围")
}

fn compare_field(
    diffs: &mut Vec<String>,
    fields: &mut usize,
    label: &str,
    field: &str,
    expected: Option<f64>,
    actual: f64,
) {
    *fields += 1;
    let Some(expected) = expected else {
        diffs.push(format!("{label} {field}: 期望缺失或非数值，实际 {actual}"));
        return;
    };
    let tolerance = if field == "mask.rate" {
        RATE_TOLERANCE
    } else {
        TOLERANCE
    };
    if (expected - actual).abs() > tolerance {
        diffs.push(format!("{label} {field}: 期望 {expected}，实际 {actual}"));
    }
}

fn expected_number(geometry: &Value, pointer: &str) -> Option<f64> {
    geometry.pointer(pointer).and_then(Value::as_f64)
}

#[test]
fn geometry_parity() {
    let root = geometry_root();
    if !root.is_dir() {
        println!("跳过：无黄金语料");
        return;
    }

    let mut files = 0usize;
    let mut fields = 0usize;
    let mut diffs: Vec<String> = Vec::new();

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
        let options = config.options;

        let dump_dir = case_dir.join("dump");
        for fixture_dir in sorted_dirs(&dump_dir) {
            let fixture_name = fixture_dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("?")
                .to_string();
            let geometry_path = fixture_dir.join("geometry.json");
            if !geometry_path.is_file() {
                continue;
            }
            let geometry_text =
                std::fs::read_to_string(&geometry_path).expect("读取 geometry.json 失败");
            let geometry: Value =
                serde_json::from_str(&geometry_text).expect("解析 geometry.json 失败");
            let label = format!("{case_name}/{fixture_name}");

            let input = geometry.get("input").expect("geometry.json 缺少 input");
            let width = required_u32(input, "orientedWidth", &format!("{label} input"));
            let height = required_u32(input, "orientedHeight", &format!("{label} input"));
            let texts_value = geometry
                .get("texts")
                .and_then(Value::as_array)
                .expect("geometry.json 缺少 texts 数组");
            let mut layers: Vec<TextLayer> = Vec::with_capacity(texts_value.len());
            for (index, item) in texts_value.iter().enumerate() {
                let context = format!("{label} texts[{index}]");
                let w = required_u32(item, "w", &context);
                let h = required_f64(item, "h", &context);
                layers.push(TextLayer { w, h });
            }

            // 转储里最后一层的 h 已加上底部间距；按第一次估出的背景高还原成测量高度，
            // 再喂给 layout（行为规格第 9 条）。
            let reset = reset_size(width, height, &options);
            let first_bg = bg_size(width, height, reset, Some(height), &options);
            let bottom_offset = f64::from(first_bg.h) * 0.027;
            if let Some(last) = layers.last_mut() {
                last.h -= bottom_offset;
            }
            let result = layout(width, height, &options, &layers);

            let mut check = |field: &str, pointer: &str, actual: f64| {
                compare_field(
                    &mut diffs,
                    &mut fields,
                    &label,
                    field,
                    expected_number(&geometry, pointer),
                    actual,
                );
            };
            check(
                "reset.resetW",
                "/reset/resetW",
                f64::from(result.reset.reset_w),
            );
            check(
                "reset.resetH",
                "/reset/resetH",
                f64::from(result.reset.reset_h),
            );
            check("bg.w", "/bg/w", f64::from(result.bg.w));
            check("bg.h", "/bg/h", f64::from(result.bg.h));
            check(
                "contentHeight",
                "/contentHeight",
                f64::from(result.content_height),
            );
            check("main.left", "/main/left", f64::from(result.main.left));
            check("main.top", "/main/top", f64::from(result.main.top));
            check("main.w", "/main/w", f64::from(result.main.w));
            check("main.h", "/main/h", f64::from(result.main.h));
            check(
                "mask.canvasWidth",
                "/mask/canvasWidth",
                f64::from(result.mask.canvas_width),
            );
            check(
                "mask.canvasHeight",
                "/mask/canvasHeight",
                f64::from(result.mask.canvas_height),
            );
            check("mask.rate", "/mask/rate", result.mask.rate);
            check("mask.rectX", "/mask/rectX", f64::from(result.mask.rect_x));
            check("mask.rectY", "/mask/rectY", f64::from(result.mask.rect_y));
            check(
                "mask.rectWidth",
                "/mask/rectWidth",
                f64::from(result.mask.rect_width),
            );
            check(
                "mask.rectHeight",
                "/mask/rectHeight",
                f64::from(result.mask.rect_height),
            );
            check(
                "mask.cornerRadius",
                "/mask/cornerRadius",
                result.mask.corner_radius,
            );
            check("mask.blur", "/mask/blur", result.mask.blur);

            if texts_value.len() != result.texts.len() {
                diffs.push(format!(
                    "{label} texts.count: 期望 {}，实际 {}",
                    texts_value.len(),
                    result.texts.len()
                ));
            }
            for (index, expected) in texts_value.iter().enumerate() {
                let field_base = format!("texts[{index}]");
                let Some(actual) = result.texts.get(index) else {
                    continue;
                };
                let context = format!("{label} {field_base}");
                let expected_left = required_f64(expected, "left", &context);
                let expected_top = required_f64(expected, "top", &context);
                let expected_w = required_f64(expected, "w", &context);
                let expected_h = required_f64(expected, "h", &context);
                compare_field(
                    &mut diffs,
                    &mut fields,
                    &label,
                    &format!("{field_base}.left"),
                    Some(expected_left),
                    f64::from(actual.left),
                );
                compare_field(
                    &mut diffs,
                    &mut fields,
                    &label,
                    &format!("{field_base}.top"),
                    Some(expected_top),
                    f64::from(actual.top),
                );
                compare_field(
                    &mut diffs,
                    &mut fields,
                    &label,
                    &format!("{field_base}.w"),
                    Some(expected_w),
                    f64::from(actual.w),
                );
                compare_field(
                    &mut diffs,
                    &mut fields,
                    &label,
                    &format!("{field_base}.h"),
                    Some(expected_h),
                    actual.h,
                );
            }
            files += 1;
        }
    }

    assert!(
        diffs.is_empty(),
        "几何对照有 {} 处差异（{} 个文件）：\n{}",
        diffs.len(),
        files,
        diffs.join("\n")
    );
    assert!(files > 0, "黄金语料为空");
    println!("比较了 {files} 个文件、{fields} 个字段、0 差异");
}
