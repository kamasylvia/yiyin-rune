//! `bench` 子命令：对单张照片量预览解码+渲染、刷新渲染、导出全流程耗时。

use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::Args;
use framing_core::codec::{Format, JpegScale, Limits, Probe, decode, decode_jpeg_scaled, probe};
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::error::Error;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::pipeline::{RenderInput, RenderOptions, encode, render, render_with_decoded};
use framing_core::render::image::RgbImage;
use framing_core::render::resize::resize_rgb;
use serde_json::json;
use yiyin_cli::task::{encode_options_for, read_logo_file, write_file_atomic};

use crate::data_error;

/// `bench` 子命令参数。
#[derive(Debug, Args)]
pub(crate) struct BenchArgs {
    /// 输入照片路径。
    #[arg(long)]
    pub(crate) image: PathBuf,
    /// 内置字体目录。
    #[arg(long)]
    pub(crate) fonts: PathBuf,
    /// 品牌图标目录。
    #[arg(long)]
    pub(crate) logos: PathBuf,
    /// 生效配置 JSON；缺省用默认配置。
    #[arg(long)]
    pub(crate) config: Option<PathBuf>,
    /// 预览比例（缺省 0.25）。
    #[arg(long, default_value_t = 0.25)]
    pub(crate) scale: f64,
    /// 每个数量重复次数（缺省 5）。
    #[arg(long, default_value_t = 5)]
    pub(crate) repeat: usize,
    /// 把最后一次预览合成结果存成 PNG。
    #[arg(long = "save-preview")]
    pub(crate) save_preview: Option<PathBuf>,
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let length = values.len();
    if length == 0 {
        return 0.0;
    }
    if length % 2 == 1 {
        values[length / 2]
    } else {
        (values[length / 2 - 1] + values[length / 2]) / 2.0
    }
}

fn scaled_pixels(value: u32, scale: f64, what: &str) -> Result<u32, Error> {
    let scaled = (f64::from(value) * scale).round();
    if !scaled.is_finite() || scaled < 1.0 || scaled > f64::from(u32::MAX) {
        return Err(data_error(format!("{what}按比例缩放后超出范围")));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "已校验结果为 1 到 u32::MAX 之间的有限整数"
    )]
    Ok(scaled as u32)
}

fn jpeg_scale_for(scale: f64) -> Option<JpegScale> {
    for (value, target) in [
        (0.5, JpegScale::Half),
        (0.25, JpegScale::Quarter),
        (0.125, JpegScale::Eighth),
    ] {
        if (scale - value).abs() < 1e-9 {
            return Some(target);
        }
    }
    None
}

/// 按比例得到预览图：JPEG 用缩小解码，其它格式或非 1/2、1/4、1/8 的格式整张解码后缩放。
fn decode_preview(
    bytes: &[u8],
    header: &Probe,
    full_width: u32,
    full_height: u32,
    scale: f64,
    limits: Limits,
) -> Result<RgbImage, Error> {
    if header.format == Format::Jpeg
        && let Some(jpeg_scale) = jpeg_scale_for(scale)
    {
        let decoded = decode_jpeg_scaled(bytes, jpeg_scale, limits)?;
        return RgbImage::from_decoded(&decoded);
    }
    let decoded = decode(bytes, limits)?;
    let image = RgbImage::from_decoded(&decoded)?;
    let width = scaled_pixels(full_width, scale, "宽度")?;
    let height = scaled_pixels(full_height, scale, "高度")?;
    resize_rgb(&image, width, height)
}

fn load_config(path: Option<&Path>) -> Result<Config, Error> {
    let Some(path) = path else {
        return Ok(Config::default_for("1.7.1", ConfigPaths::default()));
    };
    let text = std::fs::read_to_string(path)?;
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let (config, _warnings) = parse_config(Some(&text), &defaults);
    Ok(config)
}

/// 执行 `bench` 子命令，标准输出一份 JSON。
pub(crate) fn run(args: &BenchArgs) -> Result<(), Error> {
    if !args.scale.is_finite() || args.scale <= 0.0 {
        return Err(data_error("--scale 必须是正的有限数"));
    }
    if args.repeat == 0 {
        return Err(data_error("--repeat 必须至少为 1"));
    }
    let config = load_config(args.config.as_deref())?;
    let book = FontBook::load(&args.fonts, &SystemFonts::scan());
    let bytes = std::fs::read(&args.image)?;
    let header = probe(&bytes)?;
    let limits = Limits::default();
    let exif = framing_core::exif::parse::read(&bytes)?.filter(|value| !value.is_empty());
    let (full_width, full_height) = if (5..=8).contains(&header.orientation) {
        (header.height, header.width)
    } else {
        (header.width, header.height)
    };
    let logos = args.logos.as_path();
    let read_logo = |reference: &str| read_logo_file(logos, reference);
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let encode_options = encode_options_for(&config)?;

    let mut preview_decode_ms = Vec::with_capacity(args.repeat);
    let mut preview_render_ms = Vec::with_capacity(args.repeat);
    let mut preview_size = (0_u32, 0_u32);
    for iteration in 0..args.repeat {
        let started = Instant::now();
        let image = decode_preview(&bytes, &header, full_width, full_height, args.scale, limits)?;
        preview_decode_ms.push(elapsed_ms(started));
        let input = RenderInput {
            image: &image,
            full_width,
            full_height,
            exif: exif.clone(),
            config: &config,
            book: &book,
            read_logo: &read_logo,
        };
        let started = Instant::now();
        let rendered = render(&input, &options)?;
        preview_render_ms.push(elapsed_ms(started));
        preview_size = (rendered.composite.width, rendered.composite.height);
        if iteration + 1 == args.repeat
            && let Some(path) = &args.save_preview
        {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            let png = rendered.composite.encode_png()?;
            write_file_atomic(path, &png)?;
        }
    }

    let mut full_decode_ms = Vec::with_capacity(args.repeat);
    let mut full_render_ms = Vec::with_capacity(args.repeat);
    let mut full_encode_ms = Vec::with_capacity(args.repeat);
    let mut full_size = (0_u32, 0_u32);
    let mut full_bytes = 0_usize;
    for _ in 0..args.repeat {
        let started = Instant::now();
        let decoded = decode(&bytes, limits)?;
        let image = RgbImage::from_decoded(&decoded)?;
        full_decode_ms.push(elapsed_ms(started));
        let input = RenderInput {
            image: &image,
            full_width: decoded.width,
            full_height: decoded.height,
            exif: exif.clone(),
            config: &config,
            book: &book,
            read_logo: &read_logo,
        };
        let started = Instant::now();
        let rendered = render_with_decoded(&input, &options, Some(&decoded))?;
        full_render_ms.push(elapsed_ms(started));
        let started = Instant::now();
        let encoded = encode(&rendered, &encode_options)?;
        full_encode_ms.push(elapsed_ms(started));
        full_size = (rendered.composite.width, rendered.composite.height);
        full_bytes = encoded.len();
    }

    let output = json!({
        "scale": args.scale,
        "repeat": args.repeat,
        "preview": {
            "decodeMs": median(preview_decode_ms),
            "renderMs": median(preview_render_ms),
            "width": preview_size.0,
            "height": preview_size.1,
        },
        "full": {
            "decodeMs": median(full_decode_ms),
            "renderMs": median(full_render_ms),
            "encodeMs": median(full_encode_ms),
            "width": full_size.0,
            "height": full_size.1,
            "bytes": full_bytes,
        },
    });
    let text = serde_json::to_string(&output)
        .map_err(|error| data_error(format!("序列化基准结果失败：{error}")))?;
    println!("{text}");
    Ok(())
}
