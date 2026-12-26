//! `render-steps` 子命令（开发用）：对单个夹具跑背景、遮罩、文字与合成，写出中间图与耗时。

use std::path::Path;
use std::time::Instant;

use framing_core::codec::{Limits, decode_with_timing};
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::geom::{BgSize, Position, TextLayer, layout};
use framing_core::render::bg::{background_solid, blur_radius, blur_sigma};
use framing_core::render::blur::gaussian_blur_rgb;
use framing_core::render::composite::{TextOverlay, composite};
use framing_core::render::image::RgbImage;
use framing_core::render::mask::{
    apply_overlay, average_brightness, overlay_gray, shadow_mask_over,
};
use framing_core::render::resize::resize_rgb;
use framing_core::text::layers::build_layers_with_canvas;
use framing_core::text::raster::Rasterizer;
use serde_json::json;

use super::text_geometry::read_exif;
use super::{data_error, object_u32, read_json};

/// 执行 `render-steps` 子命令。
///
/// 输入取自 `golden/effective-config.json`、`golden/dump/<fixture>/geometry.json` 与
/// `exif.json`；照片缺省是 `.work/rust-migration/fixtures/<fixture>.jpg`，给了
/// `image` 就用它。`dump/<fixture>/` 缺失时（黄金语料只给部分夹具建了转储）退回用
/// 解码后的转正尺寸与图片自带的 EXIF。字体目录固定为 `web/assets/font`，图标目录固定
/// 为 `web/public/logo`。在 `out_dir` 下写出 `oriented.png`、`bg.png`、`mask.png`、
/// `composite.png` 与 `steps.json`。
pub(crate) fn run(
    golden: &Path,
    fixture: &str,
    out_dir: &Path,
    image: Option<&Path>,
) -> Result<(), framing_core::Error> {
    let total_start = Instant::now();
    let geometry_path = golden.join("dump").join(fixture).join("geometry.json");
    let exif_path = golden.join("dump").join(fixture).join("exif.json");
    let config_path = golden.join("effective-config.json");

    let config_text = std::fs::read_to_string(&config_path)?;
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let (config, _warnings) = parse_config(Some(&config_text), &defaults);
    let options = config.options.clone();

    let default_image = Path::new(".work/rust-migration/fixtures").join(format!("{fixture}.jpg"));
    let image_path = image.map_or(default_image, Path::to_path_buf);
    let bytes = std::fs::read(&image_path)?;
    let decode_start = Instant::now();
    let (decoded, _decode_timings) = decode_with_timing(&bytes, Limits::default())?;
    let decode_ms = elapsed_ms(decode_start);
    let oriented = RgbImage::from_decoded(&decoded)?;

    let (width, height) = if geometry_path.is_file() {
        let geometry_value = read_json(&geometry_path)?;
        let input = geometry_value
            .get("input")
            .ok_or_else(|| data_error("geometry.json 缺少 input"))?;
        (
            object_u32(input, "orientedWidth", "input")?,
            object_u32(input, "orientedHeight", "input")?,
        )
    } else {
        (oriented.width, oriented.height)
    };
    let exif = if exif_path.is_file() {
        read_exif(&exif_path)?
    } else {
        framing_core::exif::parse::read(&bytes)?.unwrap_or_default()
    };

    let font_dir = Path::new("web/assets/font");
    let logo_dir = Path::new("web/public/logo");
    let logo_abs = std::env::current_dir()?.join(logo_dir);
    let system = SystemFonts::scan();
    let book = FontBook::load(font_dir, &system);
    let logo_path = logo_abs.to_string_lossy().into_owned();
    let logo_exists = |url: &str| {
        url.strip_prefix("file://")
            .is_some_and(|path| Path::new(path).is_file())
    };
    let read_logo_url = |url: &str| -> Option<String> {
        let path = url.strip_prefix("file://")?;
        std::fs::read_to_string(path).ok()
    };

    let text_start = Instant::now();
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
    let mut text_images = Vec::with_capacity(layered.len());
    for (layer, canvas_height) in &layered {
        let image = rasterizer.render_layer(layer, *canvas_height, &read_logo)?;
        text_images.push(image);
    }
    let text_ms = elapsed_ms(text_start);

    let measured: Vec<TextLayer> = layered
        .iter()
        .map(|(layer, canvas_height)| TextLayer {
            w: layer.w,
            h: f64::from(*canvas_height),
        })
        .collect();
    let placed = layout(width, height, &options, &measured);
    let bg_size = placed.bg;
    let geometry = placed.mask;

    let mut resize_ms = 0.0;
    let mut blur_ms = 0.0;
    let bg_image = if options.solid_bg {
        let color = if options.solid_color.is_empty() {
            "#fff"
        } else {
            options.solid_color.as_str()
        };
        let start = Instant::now();
        let image = background_solid(bg_size, color)?;
        resize_ms += elapsed_ms(start);
        image
    } else {
        timed_blur_background(
            &oriented,
            bg_size,
            options.bg_blur,
            &mut resize_ms,
            &mut blur_ms,
        )?
    };

    let canvas_w = geometry.canvas_width;
    let canvas_h = geometry.canvas_height;
    let canvas_holder = if bg_size.w != canvas_w || bg_size.h != canvas_h {
        let start = Instant::now();
        let resized = resize_rgb(&bg_image, canvas_w, canvas_h)?;
        resize_ms += elapsed_ms(start);
        Some(resized)
    } else {
        None
    };
    let canvas_bg = canvas_holder.as_ref().unwrap_or(&bg_image);

    let overlay_start = Instant::now();
    let average = average_brightness(canvas_bg);
    let gray = if options.solid_bg {
        0
    } else {
        overlay_gray(average)
    };
    let overlay_holder = if options.solid_bg {
        None
    } else {
        Some(apply_overlay(canvas_bg, gray))
    };
    let overlaid = overlay_holder.as_ref().unwrap_or(canvas_bg);
    let overlay_ms = elapsed_ms(overlay_start);

    let shadow_start = Instant::now();
    let mask = shadow_mask_over(overlaid, &geometry, average, gray)?;
    let shadow_ms = elapsed_ms(shadow_start);

    let overlays: Vec<TextOverlay<'_>> = layered
        .iter()
        .zip(text_images.iter())
        .map(|((layer, _), image)| TextOverlay {
            image,
            at: Position {
                left: layer.left,
                top: layer.top,
            },
        })
        .collect();
    let composite_start = Instant::now();
    let composite_image = composite(
        &bg_image,
        &oriented,
        Position {
            left: placed.main.left,
            top: placed.main.top,
        },
        Some(&mask.image),
        &overlays,
    )?;
    let composite_ms = elapsed_ms(composite_start);

    std::fs::create_dir_all(out_dir)?;
    std::fs::write(out_dir.join("oriented.png"), oriented.encode_png()?)?;
    std::fs::write(out_dir.join("bg.png"), bg_image.encode_png()?)?;
    std::fs::write(out_dir.join("mask.png"), mask.image.encode_png()?)?;
    std::fs::write(out_dir.join("composite.png"), composite_image.encode_png()?)?;

    let (sigma_x, sigma_y) = blur_sigma(options.bg_blur, bg_size);
    let steps = json!({
        "bg": {"w": bg_size.w, "h": bg_size.h},
        "blurRadius": blur_radius(options.bg_blur),
        "blurSigma": {"x": sigma_x, "y": sigma_y},
        "averageBrightness": average,
        "overlayGray": gray,
        "shadowSigma": mask.shadow_sigma,
        "timingsMs": {
            "decode": decode_ms,
            "resize": resize_ms,
            "blur": blur_ms,
            "overlay": overlay_ms,
            "shadow": shadow_ms,
            "text": text_ms,
            "composite": composite_ms,
            "total": elapsed_ms(total_start),
        },
    });
    let steps_text = serde_json::to_string_pretty(&steps)
        .map_err(|error| data_error(format!("序列化 steps.json 失败：{error}")))?;
    std::fs::write(out_dir.join("steps.json"), format!("{steps_text}\n"))?;
    Ok(())
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "背景尺寸已校验非零，缩放系数不超过 1，结果夹在 1 到 u32 上限之间"
)]
fn proxy_size(size: BgSize) -> (u32, u32) {
    let max_side = f64::from(size.w.max(size.h));
    let factor = (2048.0 / max_side).min(1.0);
    let width = (f64::from(size.w) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    let height = (f64::from(size.h) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    (width, height)
}

fn timed_blur_background(
    source: &RgbImage,
    size: BgSize,
    bg_blur: f64,
    resize_ms: &mut f64,
    blur_ms: &mut f64,
) -> Result<RgbImage, framing_core::Error> {
    if size.w == 0 || size.h == 0 {
        return Err(data_error("背景尺寸的宽高不能为零"));
    }
    let (sigma_x, sigma_y) = blur_sigma(bg_blur, size);
    if sigma_x == 0.0 && sigma_y == 0.0 {
        let start = Instant::now();
        let image = resize_rgb(source, size.w, size.h)?;
        *resize_ms += elapsed_ms(start);
        return Ok(image);
    }
    let (proxy_w, proxy_h) = proxy_size(size);
    let start = Instant::now();
    let proxy = resize_rgb(source, proxy_w, proxy_h)?;
    *resize_ms += elapsed_ms(start);
    let sigma_proxy_x = sigma_x * f64::from(proxy_w) / f64::from(size.w);
    let sigma_proxy_y = sigma_y * f64::from(proxy_h) / f64::from(size.h);
    let start = Instant::now();
    let blurred = gaussian_blur_rgb(&proxy, sigma_proxy_x, sigma_proxy_y)?;
    *blur_ms += elapsed_ms(start);
    if proxy_w == size.w && proxy_h == size.h {
        Ok(blurred)
    } else {
        let start = Instant::now();
        let image = resize_rgb(&blurred, size.w, size.h)?;
        *resize_ms += elapsed_ms(start);
        Ok(image)
    }
}
