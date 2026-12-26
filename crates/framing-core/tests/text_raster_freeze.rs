//! 文字图层自回归冻结：把 Rust 自己的文字图层 PNG 输出冻结成 SHA-256 清单。
//!
//! 不再与遗留 Electron 版逐像素比较（PLAN §3.2）。冻结范围与 T6c 评审时
//! `yiyin-cli render-text` 跑过的 9 个用例相同；管线与 `render-text` 子命令
//! 完全一致（`FontBook::load`、`build_layers_with_canvas`、
//! `Rasterizer::render_layer`、`encode_png`），只是把落盘换成对字节算哈希。
//!
//! 清单在 `.work/rust-migration/golden-rust/text-layers.sha256`，每行是
//! `哈希  宽x高  用例/夹具/text_序号.png`，按路径排序。没有清单、清单与当前
//! 输出不一致都会让测试失败并列出差异；`FRAMING_REFREEZE=1` 时重写清单。

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::text_raster::{read_exif, sorted_dirs};
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::layers::build_layers_with_canvas;
use framing_core::text::raster::Rasterizer;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// 冻结的 9 个用例（按名字排序），与 T6c3 评审时 `render-text` 的范围一致。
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

/// 清单文件开头两行注释。
const MANIFEST_HEADER: [&str; 2] = [
    "# framing-core 文字图层自回归冻结（Rust 自身输出的 SHA-256，非 Electron 像素对照）",
    "# 重冻结：FRAMING_REFREEZE=1 cargo nextest run -E 'test(text_raster_freeze)'",
];

/// 每类差异最多列出的条数。
const MAX_LISTED: usize = 20;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn manifest_path() -> PathBuf {
    repo_root().join(".work/rust-migration/golden-rust/text-layers.sha256")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    // sha2 0.11 的摘要类型没有 LowerHex，逐字节拼小写十六进制。
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
#[expect(
    clippy::panic,
    reason = "冻结测试遇到计算、栅格化、编码或清单不一致应直接让测试失败并打印原因"
)]
fn text_raster_freeze() {
    let meta_root = repo_root().join(".work/rust-migration/golden-meta");
    if !meta_root.is_dir() {
        println!("跳过：无黄金语料");
        return;
    }
    let font_dir = repo_root().join("web/assets/font");
    let logo_dir = repo_root().join("web/public/logo");
    let book = FontBook::load(&font_dir, &SystemFonts::scan());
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

    // 实际输出：路径 -> （哈希，宽x高）。BTreeMap 按路径排序，即清单顺序。
    let mut actual: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut fixtures = 0_usize;
    let mut layers_total = 0_usize;

    for case_name in CASES {
        let case_dir = meta_root.join(case_name);
        let config_path = case_dir.join("effective-config.json");
        let Ok(config_text) = std::fs::read_to_string(&config_path) else {
            continue;
        };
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
            let golden_texts_len = geometry
                .get("texts")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            assert_eq!(
                layered.len(),
                golden_texts_len,
                "{label} 图层数量应等于 geometry.json 中 texts 的个数"
            );
            for (layer_index, (layer, canvas_height)) in layered.iter().enumerate() {
                layers_total += 1;
                let layer_label = format!("{label} text_{layer_index}");
                let image = rasterizer
                    .render_layer(layer, *canvas_height, &read_logo_name)
                    .unwrap_or_else(|error| panic!("{layer_label} 栅格化失败：{error}"));
                let png = image
                    .encode_png()
                    .unwrap_or_else(|error| panic!("{layer_label} PNG 编码失败：{error}"));
                let key = format!("{label}/text_{layer_index}.png");
                let dims = format!("{}x{}", image.width, image.height);
                actual.insert(key, (sha256_hex(&png), dims));
            }
        }
    }

    let manifest = manifest_path();
    let refreeze = std::env::var("FRAMING_REFREEZE").is_ok_and(|value| value == "1");
    if refreeze {
        let mut text = String::new();
        for line in MANIFEST_HEADER {
            text.push_str(line);
            text.push('\n');
        }
        for (path, (hash, dims)) in &actual {
            text.push_str(&format!("{hash}  {dims}  {path}\n"));
        }
        if let Some(parent) = manifest.parent() {
            std::fs::create_dir_all(parent).expect("创建 golden-rust 目录失败");
        }
        std::fs::write(&manifest, text).expect("写入冻结清单失败");
        println!("已重冻结：{fixtures} 个夹具，{layers_total} 个图层");
        return;
    }

    if !manifest.is_file() {
        panic!(
            "冻结清单不存在：{}。重冻结方法：FRAMING_REFREEZE=1 cargo nextest run -E 'test(text_raster_freeze)'",
            manifest.display()
        );
    }
    let manifest_text = std::fs::read_to_string(&manifest).expect("读取冻结清单失败");
    let mut expected: BTreeMap<String, (String, String)> = BTreeMap::new();
    for line in manifest_text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(fields.len(), 3, "冻结清单行格式应为三列：{line}");
        expected.insert(
            fields[2].to_string(),
            (fields[0].to_string(), fields[1].to_string()),
        );
    }

    let mut missing: Vec<String> = Vec::new();
    let mut different: Vec<String> = Vec::new();
    for (path, wanted) in &expected {
        match actual.get(path) {
            None => missing.push(path.clone()),
            Some(got) if *got != *wanted => {
                different.push(format!(
                    "{path}：清单 {} {}，实际 {} {}",
                    wanted.0, wanted.1, got.0, got.1
                ));
            }
            Some(_) => {}
        }
    }
    let mut extra: Vec<String> = Vec::new();
    for path in actual.keys() {
        if !expected.contains_key(path) {
            extra.push(path.clone());
        }
    }

    if !missing.is_empty() || !extra.is_empty() || !different.is_empty() {
        let mut message = format!(
            "文字图层冻结不一致：缺失 {} 条、多余 {} 条、哈希不同 {} 条",
            missing.len(),
            extra.len(),
            different.len()
        );
        for (title, items) in [
            ("缺失（清单有、实际没有）", &missing),
            ("多余（实际有、清单没有）", &extra),
            ("哈希不同", &different),
        ] {
            if items.is_empty() {
                continue;
            }
            message.push_str(&format!("\n{title}："));
            for item in items.iter().take(MAX_LISTED) {
                message.push_str(&format!("\n  {item}"));
            }
            if items.len() > MAX_LISTED {
                message.push_str(&format!(
                    "\n  ……共 {} 条，只列前 {MAX_LISTED} 条",
                    items.len()
                ));
            }
        }
        panic!("{message}");
    }

    println!("冻结一致：{fixtures} 个夹具，{layers_total} 个图层");
}
