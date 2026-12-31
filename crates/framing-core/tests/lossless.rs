#![allow(
    clippy::expect_used,
    clippy::cast_possible_truncation,
    reason = "集成测试：失败直接报出；测试像素值在 0..=255 内"
)]

//! 无损输出：WebP / HEIC 往返、位深检测、配置 `lossless` 往返。

use framing_core::codec::{
    HeicOptions, Limits, OutputMetadata, WebpOptions, decode, encode_heic, encode_webp,
};
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::pipeline::OutputFormat;

fn gradient(width: u32, height: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.push((x * 255 / (width - 1)) as u8);
            pixels.push((y * 255 / (height - 1)) as u8);
            pixels.push(((x + y) * 255 / (width + height - 2)) as u8);
        }
    }
    pixels
}

#[test]
fn supports_lossless_matrix() {
    assert!(!OutputFormat::Jpeg.supports_lossless());
    assert!(OutputFormat::Webp.supports_lossless());
    assert!(OutputFormat::Heic.supports_lossless());
}

#[test]
fn webp_lossless_roundtrip_is_exact() {
    let (width, height) = (61, 47);
    let pixels = gradient(width, height);
    let bytes = encode_webp(
        &pixels,
        width,
        height,
        WebpOptions {
            quality: 100,
            lossless: true,
        },
        None,
    )
    .expect("无损 WebP 编码失败");
    assert!(
        bytes.windows(4).any(|chunk| chunk == b"VP8L"),
        "无损 WebP 应使用 VP8L 块"
    );
    let decoded = decode(&bytes, Limits::default()).expect("解码无损 WebP 失败");
    assert_eq!((decoded.width, decoded.height), (width, height));
    assert_eq!(decoded.bit_depth, 8);
    assert_eq!(decoded.pixels, pixels, "无损 WebP 往返应逐字节一致");
}

#[test]
fn heic_lossless_encodes_and_is_not_smaller_than_lossy() {
    // core 的解码器不接受 HEIC 输入，这里只验编码产物；往返保真由 sips 转 PNG 另验。
    let (width, height) = (64, 48);
    let pixels = gradient(width, height);
    let lossless = encode_heic(
        &pixels,
        width,
        height,
        HeicOptions {
            quality: 100,
            lossless: true,
        },
        None,
    )
    .expect("无损 HEIC 编码失败");
    assert_eq!(&lossless[4..8], b"ftyp", "应是 ISOBMFF 容器");
    let lossy = encode_heic(
        &pixels,
        width,
        height,
        HeicOptions {
            quality: 90,
            lossless: false,
        },
        None,
    )
    .expect("有损 HEIC 编码失败");
    eprintln!(
        "heic sizes: lossless={} lossy={}",
        lossless.len(),
        lossy.len()
    );
    assert!(
        lossless.len() >= lossy.len(),
        "无损 HEIC 不应比有损更小：{} vs {}",
        lossless.len(),
        lossy.len()
    );
    let again = encode_heic(
        &pixels,
        width,
        height,
        HeicOptions {
            quality: 100,
            lossless: true,
        },
        None,
    )
    .expect("无损 HEIC 再编码失败");
    assert_eq!(lossless, again, "无损 HEIC 应可复现");
}

#[test]
fn heic_writes_srgb_nclx_and_icc() {
    let (width, height) = (16, 12);
    let pixels = gradient(width, height);
    let metadata = OutputMetadata::bare();
    let bytes = encode_heic(
        &pixels,
        width,
        height,
        HeicOptions {
            quality: 90,
            lossless: false,
        },
        Some(&metadata),
    )
    .expect("HEIC 编码失败");
    assert!(
        bytes.windows(8).any(|window| window == b"colrnclx"),
        "HEIC 应写入 nclx 色彩配置"
    );
    assert!(
        bytes.windows(8).any(|window| window == b"colrprof"),
        "HEIC 应保留 ICC 色彩配置"
    );
    let pos = bytes
        .windows(8)
        .position(|window| window == b"colrnclx")
        .expect("应存在 nclx colr box");
    let nclx = &bytes[pos + 8..];
    assert_eq!(
        u16::from_be_bytes([nclx[0], nclx[1]]),
        1,
        "primaries BT.709"
    );
    assert_eq!(u16::from_be_bytes([nclx[2], nclx[3]]), 13, "transfer sRGB");
    assert_eq!(u16::from_be_bytes([nclx[4], nclx[5]]), 6, "matrix BT.601");
    assert_eq!(nclx[6], 0x80, "full range flag");
}

fn sixteen_bit_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 4, 3);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Sixteen);
        let mut writer = encoder.write_header().expect("写 PNG 头失败");
        let mut data = Vec::new();
        for index in 0..(4 * 3 * 3u16) {
            data.extend_from_slice(&(index.wrapping_mul(700)).to_le_bytes());
        }
        writer.write_image_data(&data).expect("写 PNG 数据失败");
    }
    bytes
}

#[test]
fn sixteen_bit_png_reports_bit_depth_16() {
    let decoded = decode(&sixteen_bit_png(), Limits::default()).expect("解码 16 位 PNG 失败");
    assert_eq!(decoded.bit_depth, 16);
    assert_eq!(decoded.pixels.len(), 4 * 3 * 3);
}

#[test]
fn sixteen_bit_png_lossless_output_is_eight_bit() {
    let decoded = decode(&sixteen_bit_png(), Limits::default()).expect("解码 16 位 PNG 失败");
    assert_eq!(decoded.bit_depth, 16);
    let encoded = encode_webp(
        &decoded.pixels,
        decoded.width,
        decoded.height,
        WebpOptions {
            quality: 100,
            lossless: true,
        },
        None,
    )
    .expect("16 位输入应能无损编码为 8 位 WebP");
    let output = decode(&encoded, Limits::default()).expect("解码无损 WebP 失败");
    assert_eq!(output.bit_depth, 8);
    assert_eq!(output.pixels, decoded.pixels);
}

#[test]
fn eight_bit_png_reports_bit_depth_8() {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 4, 3);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("写 PNG 头失败");
        writer
            .write_image_data(&[128u8; 4 * 3 * 3])
            .expect("写 PNG 数据失败");
    }
    let decoded = decode(&bytes, Limits::default()).expect("解码 8 位 PNG 失败");
    assert_eq!(decoded.bit_depth, 8);
}

#[test]
fn config_lossless_roundtrips() {
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let mut config = defaults.clone();
    config.options.lossless = true;
    let text = config.to_json_string();
    assert!(text.contains("\"lossless\": true"), "序列化应写出 lossless");
    let (parsed, warnings) = parse_config(Some(&text), &defaults);
    assert!(warnings.is_empty(), "不应有告警：{warnings:?}");
    assert!(parsed.options.lossless);
    // 缺字段的旧配置按 false 处理。
    let (old, _) = parse_config(Some("{\"version\":\"1.7.1\"}"), &defaults);
    assert!(!old.options.lossless);
}
