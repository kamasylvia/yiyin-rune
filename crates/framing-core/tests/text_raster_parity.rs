//! 与黄金 `text_N.png` 逐层比较栅格化文字图层的 alpha。
//!
//! 分类看几何：全是文本段且没有合成粗体是「PingFang 纯文字」；全是文本段且有合成粗体是
//! 「含合成粗体」；含图标段且没有合成粗体文本段是「含图标」；两者都有是「混合」。
//! 混合层按图标段矩形分区判定，其余类别按整层判定。阈值与通过标准一致。

mod common;

use std::path::{Path, PathBuf};

use common::text_raster::*;
use serde_json::Value;
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::font::FontBook;
use framing_core::text::layers::build_layers_with_canvas;
use framing_core::text::raster::Rasterizer;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
#[expect(
    clippy::panic,
    reason = "对照测试遇到计算或栅格化失败应直接让测试失败并打印原因"
)]
fn text_raster_parity() {
    let meta_root = repo_root().join(".work/rust-migration/golden-meta");
    if !meta_root.is_dir() {
        println!("跳过：无黄金语料");
        return;
    }
    let golden_root = repo_root().join(".work/rust-migration/golden");
    let font_dir = repo_root().join("web/assets/font");
    let logo_dir = repo_root().join("web/public/logo");
    let book = FontBook::load(&font_dir);
    let mut rasterizer = Rasterizer::new(&book);
    let logo_path = logo_dir.to_string_lossy().into_owned();
    let logo_exists = |url: &str| {
        url.strip_prefix("file://")
            .is_some_and(|path| Path::new(path).is_file())
    };
    let read_logo_url = |url: &str| -> Option<String> {
        let path = url.strip_prefix("file://")?;
        std::fs::read_to_string(path).ok()
    };
    let read_logo_name =
        |name: &str| -> Option<String> { std::fs::read_to_string(logo_dir.join(name)).ok() };

    let mut fixtures = 0_usize;
    let mut layers_total = 0_usize;
    let mut stats = [
        (LayerKind::Text, ClassStats::new()),
        (LayerKind::Bold, ClassStats::new()),
        (LayerKind::Icon, ClassStats::new()),
        (LayerKind::Mixed, ClassStats::new()),
    ];
    let mut failures: Vec<String> = Vec::new();
    let mut special_note: Option<String> = None;
    let mut canvas_height_notes: Vec<String> = Vec::new();

    for case_dir in sorted_dirs(&meta_root) {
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
            let layered = build_layers_with_canvas(
                &config,
                &exif,
                width,
                height,
                &book,
                &logo_path,
                &logo_exists,
                &read_logo_url,
            )
            .unwrap_or_else(|error| panic!("{label} 计算文字图层失败：{error}"));
            fixtures += 1;
            let golden_texts: Vec<Value> = geometry
                .get("texts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if layered.len() != golden_texts.len() {
                failures.push(format!(
                    "{label} 图层数量：黄金 {}，Rust {}",
                    golden_texts.len(),
                    layered.len()
                ));
            }
            let last_index = layered.len().saturating_sub(1);
            for (layer_index, ((layer, canvas_height), golden)) in
                layered.iter().zip(golden_texts.iter()).enumerate()
            {
                layers_total += 1;
                let layer_label = format!("{label} text_{layer_index}");
                let golden_png = golden_root
                    .join(&case_name)
                    .join("dump")
                    .join(&fixture_name)
                    .join(format!("text_{layer_index}.png"));
                let (golden_w, golden_h, golden_rgba) = decode_png_rgba(&golden_png);
                let image = rasterizer
                    .render_layer(layer, *canvas_height, &read_logo_name)
                    .unwrap_or_else(|error| panic!("{layer_label} 栅格化失败：{error}"));
                let (iou, mad) = alpha_metrics(
                    &golden_rgba,
                    golden_w,
                    golden_h,
                    &image.pixels,
                    image.width,
                    image.height,
                );
                let expected_w = golden
                    .get("w")
                    .and_then(Value::as_u64)
                    .unwrap_or(u64::from(layer.w));
                if image.width != golden_w || image.height != golden_h {
                    if is_special_layer(&case_name, &fixture_name, layer_index) {
                        special_note = Some(format!(
                            "{layer_label} 尺寸：黄金 {golden_w}×{golden_h}（geometry w={expected_w}），Rust {}×{}，IoU {iou:.4}，平均差 {mad:.3}",
                            image.width, image.height
                        ));
                    } else if is_canvas_height_exception(
                        &case_name,
                        &fixture_name,
                        layer_index == last_index,
                    ) && image.width == golden_w
                        && image.height.abs_diff(golden_h) <= 1
                    {
                        canvas_height_notes.push(format!(
                            "{layer_label} 画布高：黄金 {golden_h}，Rust {}（允许差 1）",
                            image.height
                        ));
                        let kind = classify(layer);
                        let entry = stats
                            .iter_mut()
                            .find(|(entry_kind, _)| *entry_kind == kind)
                            .map(|(_, value)| value)
                            .expect("类别统计存在");
                        record_layer(
                            kind,
                            entry,
                            layer,
                            &golden_rgba,
                            golden_w,
                            golden_h,
                            &image.pixels,
                            image.width,
                            image.height,
                            &layer_label,
                            iou,
                            mad,
                            &mut failures,
                        );
                        continue;
                    } else {
                        failures.push(format!(
                            "{layer_label} PNG 尺寸：黄金 {golden_w}×{golden_h}，Rust {}×{}（画布高 {canvas_height}）",
                            image.width, image.height
                        ));
                    }
                }
                if is_special_layer(&case_name, &fixture_name, layer_index) {
                    if special_note.is_none() {
                        special_note = Some(format!(
                            "{layer_label} 尺寸：黄金 {golden_w}×{golden_h}（geometry w={expected_w}），Rust {}×{}，IoU {iou:.4}，平均差 {mad:.3}",
                            image.width, image.height
                        ));
                    }
                    if iou < 0.80 {
                        failures.push(format!(
                            "{layer_label} 是 T6b 已知偏差层，但 IoU {iou:.4} < 0.80"
                        ));
                    }
                    continue;
                }
                let kind = classify(layer);
                let entry = stats
                    .iter_mut()
                    .find(|(entry_kind, _)| *entry_kind == kind)
                    .map(|(_, value)| value)
                    .expect("类别统计存在");
                record_layer(
                    kind,
                    entry,
                    layer,
                    &golden_rgba,
                    golden_w,
                    golden_h,
                    &image.pixels,
                    image.width,
                    image.height,
                    &layer_label,
                    iou,
                    mad,
                    &mut failures,
                );
            }
        }
    }

    println!(
        "比较了 {fixtures} 个夹具、{layers_total} 个图层：PingFang 纯文字 {} 层（IoU 最低 {:.4}，平均差最大 {:.3}，逐像素全同 {}）；含合成粗体 {} 层（IoU 最低 {:.4}，平均差最大 {:.3}，逐像素全同 {}）；含图标 {} 层（IoU 最低 {:.4}，平均差最大 {:.3}，逐像素全同 {}）；混合 {} 层（图标区 IoU 最低 {:.4}，平均差最大 {:.3}；文字区 IoU 最低 {:.4}，平均差最大 {:.3}）",
        stats[0].1.count,
        stats[0].1.whole.min_iou,
        stats[0].1.whole.max_mad,
        stats[0].1.exact,
        stats[1].1.count,
        stats[1].1.whole.min_iou,
        stats[1].1.whole.max_mad,
        stats[1].1.exact,
        stats[2].1.count,
        stats[2].1.whole.min_iou,
        stats[2].1.whole.max_mad,
        stats[2].1.exact,
        stats[3].1.count,
        stats[3].1.icon.min_iou,
        stats[3].1.icon.max_mad,
        stats[3].1.text.min_iou,
        stats[3].1.text.max_mad,
    );
    if let Some(note) = &special_note {
        println!("T6b 已知偏差层单独报告：{note}");
    }
    for note in &canvas_height_notes {
        println!("画布高已知例外：{note}");
    }
    assert_eq!(fixtures, 205, "夹具数量应为 205");
    assert_eq!(layers_total, 353, "图层数量应为 353");
    assert!(
        failures.is_empty(),
        "文字图层栅格对照失败，共 {} 处，前 20 处：\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
