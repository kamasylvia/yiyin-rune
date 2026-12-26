//! `render-text` 子命令：写 `texts.json` 与每个图层的 `text_N.png`。

use std::path::Path;

use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::layers::build_layers_with_canvas;
use framing_core::text::raster::Rasterizer;
use serde_json::{Value, json};

use super::text_geometry::{layer_json, read_exif};
use super::{data_error, object_u32, read_json};

/// 执行 `render-text` 子命令。
///
/// 输入与 `text-geometry` 相同；`geometry` 只读取 `input.orientedWidth` 与
/// `input.orientedHeight`。在 `out_dir` 下写出与 `text-geometry` 输出相同内容的
/// `texts.json`，并给每个图层写一张 `text_<序号>.png`（非预乘 RGBA，宽是图层宽，
/// 高是图层画布高）。没有图层时只写 `{"texts": []}`，不写 PNG。
pub(crate) fn run(
    geometry: &Path,
    config_path: &Path,
    exif_path: &Path,
    font_dir: &Path,
    logo_dir: &Path,
    out_dir: &Path,
) -> Result<(), framing_core::Error> {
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
    let read_logo_url = |url: &str| -> Option<String> {
        let path = url.strip_prefix("file://")?;
        std::fs::read_to_string(path).ok()
    };
    let layered = build_layers_with_canvas(
        &config,
        &exif,
        width,
        height,
        &book,
        &logo_path,
        &logo_exists,
        &read_logo_url,
    )?;

    let read_logo =
        |name: &str| -> Option<String> { std::fs::read_to_string(logo_dir.join(name)).ok() };
    let mut rasterizer = Rasterizer::new(&book);
    let mut images = Vec::with_capacity(layered.len());
    for (layer, canvas_height) in &layered {
        let image = rasterizer.render_layer(layer, *canvas_height, &read_logo)?;
        images.push(image);
    }

    std::fs::create_dir_all(out_dir)?;
    let texts = layered
        .iter()
        .map(|(layer, _)| layer_json(layer))
        .collect::<Vec<Value>>();
    let texts_text = serde_json::to_string(&json!({ "texts": texts }))
        .map_err(|error| data_error(format!("序列化文字几何失败：{error}")))?;
    std::fs::write(out_dir.join("texts.json"), format!("{texts_text}\n"))?;
    for (index, image) in images.iter().enumerate() {
        let png = image.encode_png()?;
        std::fs::write(out_dir.join(format!("text_{index}.png")), png)?;
    }
    Ok(())
}
