//! 管线确定性、预览比例、取消与坏输入的集成测试。

use std::cell::Cell;
use std::path::{Path, PathBuf};

use framing_core::codec::{ChromaSubsampling, JpegScale, Limits, decode, decode_jpeg_scaled};
use framing_core::config::{Config, ConfigPaths};
use framing_core::error::Error;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::geom::BgSize;
use framing_core::pipeline::{
    EncodeOptions, OutputFormat, RenderInput, RenderOptions, encode, render, render_with_decoded,
};
use framing_core::render::image::RgbImage;
use framing_core::render::resize::resize_rgb;
use sha2::{Digest, Sha256};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn font_book() -> FontBook {
    FontBook::load(&repo_root().join("web/assets/font"), &SystemFonts::scan())
}

fn default_config() -> Config {
    Config::default_for("1.7.1", ConfigPaths::default())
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

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "质量已夹在 1 到 100 之间"
)]
fn quality_u8(value: f64) -> u8 {
    value.round().clamp(1.0, 100.0) as u8
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "测试里的尺寸有限、为正且远小于 u32 上限"
)]
fn rounded_u32(value: f64) -> u32 {
    value.round() as u32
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

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn determinism_and_encoding_modes() {
    let fixture = repo_root().join(".work/rust-migration/fixtures/noexif_small_normal.jpg");
    let bytes = std::fs::read(&fixture).expect("读取夹具失败");
    let decoded = decode(&bytes, Limits::default()).expect("解码失败");
    let image = RgbImage::from_decoded(&decoded).expect("转图失败");
    let config = default_config();
    let book = font_book();
    let logo_dir = repo_root().join("web/public/logo");
    let read_logo = read_logo_closure(&logo_dir);
    let exif = exif_of(&bytes);
    let input = RenderInput {
        image: &image,
        full_width: decoded.width,
        full_height: decoded.height,
        exif,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let first = render_with_decoded(&input, &options, Some(&decoded)).expect("首次渲染失败");
    let second = render_with_decoded(&input, &options, Some(&decoded)).expect("二次渲染失败");
    assert_eq!(first.composite, second.composite);
    assert_eq!(first.bg, second.bg);
    assert_eq!(first.texts.len(), second.texts.len());
    for ((_, a), (_, b)) in first.texts.iter().zip(&second.texts) {
        assert_eq!(a, b);
    }
    assert!(first.mask.is_some() && second.mask.is_some(), "遮罩应存在");
    assert_eq!(
        first.mask.as_ref().unwrap().image,
        second.mask.as_ref().unwrap().image
    );
    let encode_options = EncodeOptions::default();
    let first_bytes = encode(&first, &encode_options).expect("首次编码失败");
    let second_bytes = encode(&second, &encode_options).expect("二次编码失败");
    assert_eq!(
        sha256_hex(&first_bytes),
        sha256_hex(&second_bytes),
        "编码字节不确定"
    );

    // 不带解码结果的普通 render：元数据回退到 bare 配置。
    let plain = render(&input, &options).expect("普通渲染失败");
    let plain_jpeg = encode(&plain, &encode_options).expect("普通编码失败");
    assert_eq!(&plain_jpeg[..2], &[0xff, 0xd8]);

    // WebP 输出、质量 0 回落到 100、纯色背景（空颜色回落到 #fff）。
    let mut webp_config = default_config();
    webp_config.options.output_format = "webp".to_string();
    webp_config.options.quality = 0.0;
    webp_config.options.solid_bg = true;
    webp_config.options.solid_color = String::new();
    let webp_input = RenderInput {
        image: &image,
        full_width: decoded.width,
        full_height: decoded.height,
        exif: None,
        config: &webp_config,
        book: &book,
        read_logo: &read_logo,
    };
    let webp_rendered = render(&webp_input, &options).expect("WebP 渲染失败");
    assert_eq!(webp_rendered.geometry.composite.format, "webp");
    assert_eq!(webp_rendered.geometry.composite.quality, 100.0);
    assert!(webp_rendered.geometry.mask.overlay_color.is_none());
    let webp = encode(&webp_rendered, &encode_options_for(&webp_config)).expect("WebP 编码失败");
    assert_eq!(&webp[..4], b"RIFF");
    assert_eq!(&webp[8..12], b"WEBP");
}

fn abs_diff_stats(full: &RgbImage, preview: &RgbImage) -> (f64, u8) {
    assert_eq!((full.width, full.height), (preview.width, preview.height));
    let mut diffs: Vec<u8> = Vec::with_capacity(full.pixels.len());
    let mut sum = 0u64;
    for (a, b) in full.pixels.iter().zip(&preview.pixels) {
        let diff = a.abs_diff(*b);
        sum += u64::from(diff);
        diffs.push(diff);
    }
    let mean = sum as f64 / diffs.len().max(1) as f64;
    diffs.sort_unstable();
    let index = (diffs.len() * 99 / 100).min(diffs.len().saturating_sub(1));
    let p99 = diffs.get(index).copied().unwrap_or(0);
    (mean, p99)
}

#[test]
fn preview_scale_matches_downsampled_full() {
    let logo_dir = repo_root().join("web/public/logo");
    let book = font_book();
    let read_logo = read_logo_closure(&logo_dir);
    let fixtures = [
        repo_root().join(".work/rust-migration/fixtures/nikon_z62_landscape.jpg"),
        repo_root().join(".work/rust-migration/fixtures/sony_a7m4_portrait.jpg"),
        repo_root().join(".work/rust-migration/fixtures/nikon_z62_orientation6.jpg"),
    ];
    let config = default_config();
    let limits = Limits::default();
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let mut checked = 0usize;
    for fixture in fixtures {
        let bytes = std::fs::read(&fixture).expect("读取夹具失败");
        let full = decode(&bytes, limits).expect("整图解码失败");
        let full_image = RgbImage::from_decoded(&full).expect("整图转图失败");
        let exif = exif_of(&bytes);
        let full_input = RenderInput {
            image: &full_image,
            full_width: full.width,
            full_height: full.height,
            exif: exif.clone(),
            config: &config,
            book: &book,
            read_logo: &read_logo,
        };
        let full_rendered =
            render_with_decoded(&full_input, &options, Some(&full)).expect("整图渲染失败");
        for (scale, jpeg_scale) in [(0.5, JpegScale::Half), (0.25, JpegScale::Quarter)] {
            let small = decode_jpeg_scaled(&bytes, jpeg_scale, limits).expect("缩小解码失败");
            let small_image = RgbImage::from_decoded(&small).expect("预览转图失败");
            let preview_input = RenderInput {
                image: &small_image,
                full_width: full.width,
                full_height: full.height,
                exif: exif.clone(),
                config: &config,
                book: &book,
                read_logo: &read_logo,
            };
            let preview = render(&preview_input, &options).expect("预览渲染失败");
            assert!(
                (preview.scale - scale).abs() < 1e-12,
                "scale 不符：{}",
                preview.scale
            );
            let expected_w = rounded_u32(f64::from(full_rendered.composite.width) * scale);
            let expected_h = rounded_u32(f64::from(full_rendered.composite.height) * scale);
            assert_eq!(
                (preview.composite.width, preview.composite.height),
                (expected_w, expected_h),
                "预览输出尺寸不符"
            );
            assert_eq!(
                preview.geometry, full_rendered.geometry,
                "预览几何应与整图一致"
            );
            let downscaled = resize_rgb(
                &full_rendered.composite,
                preview.composite.width,
                preview.composite.height,
            )
            .expect("缩小整图失败");
            let (mean, p99) = abs_diff_stats(&downscaled, &preview.composite);
            assert!(
                mean <= 6.0 && p99 <= 40,
                "预览与整图缩小差异过大：平均 {mean}，99 分位 {p99}"
            );
            let preview_encode = encode(&preview, &EncodeOptions::default());
            assert!(
                matches!(preview_encode, Err(Error::Encode(_))),
                "预览不应编码成功"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 6);
}

#[test]
fn cancellation_milestones() {
    let image = RgbImage::new(64, 48, [120, 80, 40]).expect("建图失败");
    let config = default_config();
    let book = FontBook::empty();
    let read_logo = |_: &str| None::<String>;
    let input = RenderInput {
        image: &image,
        full_width: 64,
        full_height: 48,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    for milestone in [1u8, 10, 20, 30, 50, 60, 70, 90] {
        let cancelled = Cell::new(false);
        let progress = |value: u8| {
            if value == milestone {
                cancelled.set(true);
            }
        };
        let is_cancelled = || cancelled.get();
        let options = RenderOptions {
            progress: &progress,
            cancelled: &is_cancelled,
        };
        let outcome = render(&input, &options);
        assert!(
            matches!(outcome, Err(Error::Cancelled)),
            "里程碑 {milestone} 应取消，得到 {outcome:?}"
        );
        assert!(cancelled.get(), "里程碑 {milestone} 未触发取消");
    }
}

#[test]
fn bad_inputs_and_large_canvas_rate() {
    let truncated = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10];
    assert!(decode(&truncated, Limits::default()).is_err());
    assert!(decode(&[], Limits::default()).is_err());
    let not_image = b"GIF89a not supported".to_vec();
    assert!(decode(&not_image, Limits::default()).is_err());
    let fixture = repo_root().join(".work/rust-migration/fixtures-synth/jpg_base.jpg");
    let bytes = std::fs::read(&fixture).expect("读取 jpg_base 失败");
    let tiny_limits = Limits { max_pixels: 16 };
    assert!(decode(&bytes, tiny_limits).is_err());

    // 坏尺寸与坏像素长度都在管线内返回错误，不 panic。
    let good_image = RgbImage::new(16, 16, [10, 20, 30]).expect("建图失败");
    let config = default_config();
    let book = FontBook::empty();
    let read_logo = |_: &str| None::<String>;
    let no_progress = |_| {};
    let never_cancelled = || false;
    let options = RenderOptions {
        progress: &no_progress,
        cancelled: &never_cancelled,
    };
    let zero_full = RenderInput {
        image: &good_image,
        full_width: 0,
        full_height: 16,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    assert!(render(&zero_full, &options).is_err());
    let zero_full_height = RenderInput {
        image: &good_image,
        full_width: 16,
        full_height: 0,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    assert!(render(&zero_full_height, &options).is_err());

    // 质量未设置（NaN）时版面回落到 100，且不让渲染报错。
    let mut nan_config = default_config();
    nan_config.options.quality = f64::NAN;
    let nan_input = RenderInput {
        image: &good_image,
        full_width: 16,
        full_height: 16,
        exif: None,
        config: &nan_config,
        book: &book,
        read_logo: &read_logo,
    };
    let rendered = render(&nan_input, &options).expect("NaN 质量配置应可渲染");
    assert_eq!(rendered.geometry.composite.quality, 100.0);
    let broken_image = RgbImage {
        width: 4,
        height: 4,
        pixels: vec![0; 3],
    };
    let broken_input = RenderInput {
        image: &broken_image,
        full_width: 4,
        full_height: 4,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    assert!(render(&broken_input, &options).is_err());

    // 超过 10240 宽时遮罩画布先缩放，再与预览背景尺寸不同的支路。
    let mut wide_config = default_config();
    wide_config.options.solid_bg = true;
    wide_config.options.solid_color = "#abc".to_string();
    let preview = RgbImage::new(64, 36, [30, 60, 90]).expect("建预览图失败");
    let wide_input = RenderInput {
        image: &preview,
        full_width: 12000,
        full_height: 6750,
        exif: None,
        config: &wide_config,
        book: &book,
        read_logo: &read_logo,
    };
    let wide = render(&wide_input, &options).expect("超宽尺寸预览失败");
    let scale = 64.0 / 12000.0;
    let expected = BgSize {
        w: rounded_u32(f64::from(wide.geometry.bg.w) * scale),
        h: rounded_u32(f64::from(wide.geometry.bg.h) * scale),
    };
    assert_eq!(
        (wide.composite.width, wide.composite.height),
        (expected.w, expected.h)
    );
    assert!(wide.geometry.mask.canvas_width <= 10_240);
}

#[test]
fn geometry_serialization_and_mask_equality_edges() {
    use framing_core::exif::model::Exif;
    use framing_core::geom::{BgSize, MainPlacement, MaskGeometry, ResetSize};
    use framing_core::pipeline::{Geometry, GeometryComposite, GeometryInput, GeometryMask};

    let base = GeometryMask::from_geometry(&MaskGeometry::default());
    assert_eq!(base, base.clone());
    let mut changed = base.clone();
    changed.canvas_width = 1;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.canvas_height = 1;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.rate = 2.0;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.rect_x = 1.0;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.rect_y = 1.0;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.rect_width = 1;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.rect_height = 1;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.corner_radius = 1.0;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.blur = 1.0;
    assert_ne!(base, changed);
    let mut changed = base.clone();
    changed.overlay_color = Some("rgba(0, 0, 0, 0.2)".to_string());
    changed.average_brightness = Some(12.0);
    assert_eq!(base, changed);

    let make_geometry = |exif: Option<Exif>, mask: GeometryMask| Geometry {
        input: GeometryInput::default(),
        reset: ResetSize::default(),
        bg: BgSize::default(),
        content_height: 0,
        main: MainPlacement::default(),
        texts: Vec::new(),
        mask,
        exif,
        composite: GeometryComposite {
            width: 0,
            height: 0,
            format: "jpeg".to_string(),
            quality: 1.0e20,
        },
    };
    let without_exif = make_geometry(None, base.clone());
    assert!(without_exif.to_json_value()["exif"].is_null());
    let with_exif = make_geometry(Some(Exif::default()), base.clone());
    assert_eq!(with_exif.to_json_value()["exif"]["Make"], "");

    let mut edge_mask = base;
    edge_mask.rect_x = f64::NAN;
    edge_mask.rect_y = 1.5;
    let edge = make_geometry(None, edge_mask).to_json_value();
    assert!(edge["mask"]["rectX"].is_null());
    assert_eq!(edge["mask"]["rectY"], 1.5);
    assert_eq!(
        edge["composite"]["quality"].as_f64().expect("质量应为数字"),
        1.0e20
    );
}
