#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "集成测试辅助函数不在 #[test] 内，clippy 的测试豁免不覆盖它们"
)]

use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use framing_core::codec::{Limits, decode, decode_jpeg_scaled, probe};
use framing_core::error::Error;
use framing_core::render::orient::apply_orientation;
use moxcms::{ColorProfile, Layout, TransformOptions};
use proptest::prelude::*;
use serde_json::Value;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/rust-migration")
}

fn synth() -> PathBuf {
    root().join("fixtures-synth")
}

fn manifest() -> Option<Vec<Value>> {
    let text = std::fs::read_to_string(synth().join("manifest.json")).ok()?;
    Some(serde_json::from_str(&text).expect("manifest 应为 JSON 数组"))
}

fn raw_jpeg(bytes: &[u8]) -> Vec<u8> {
    let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
    decoder.decode_headers().expect("zune 读 JPEG 头失败");
    decoder.decode().expect("zune 解码 JPEG 失败")
}

#[test]
fn manifest_probe_and_decode() {
    let Some(entries) = manifest() else {
        println!("跳过：无 fixtures-synth");
        return;
    };
    let mut compared = 0usize;
    let mut problems = Vec::new();
    for entry in &entries {
        let file = entry["file"].as_str().expect("file");
        let bytes = std::fs::read(synth().join(file)).expect("读取夹具失败");
        if file == "not_image.gif" {
            if !matches!(probe(&bytes), Err(Error::Unsupported(_))) {
                problems.push(format!("{file}: probe 应返回 Unsupported"));
            }
            if !matches!(
                decode(&bytes, Limits::default()),
                Err(Error::Unsupported(_))
            ) {
                problems.push(format!("{file}: decode 应返回 Unsupported"));
            }
            continue;
        }
        let format = entry["format"].as_str().expect("format");
        let width = u32::try_from(entry["width"].as_u64().expect("width")).expect("width");
        let height = u32::try_from(entry["height"].as_u64().expect("height")).expect("height");
        let orientation = u16::try_from(entry["orientation"].as_u64().expect("orientation"))
            .expect("orientation");
        let has_exif = entry["exif"].as_bool().expect("exif");
        let icc_kind = entry["icc"].as_str();
        let truncated = file == "jpg_truncated.jpg" || file == "png_corrupted.png";
        if truncated {
            let p = probe(&bytes);
            let d = decode(&bytes, Limits::default());
            if p.is_ok() && d.is_ok() {
                problems.push(format!("{file}: 坏文件解码却成功"));
            }
            continue;
        }
        let p = match probe(&bytes) {
            Ok(value) => value,
            Err(error) => {
                problems.push(format!("{file}: probe 失败 {error}"));
                continue;
            }
        };
        if p.format.as_str() != format
            || p.width != width
            || p.height != height
            || p.orientation != orientation
            || p.exif.is_some() != has_exif
            || p.icc.is_some() != icc_kind.is_some()
        {
            problems.push(format!(
                "{file}: probe 不符 格式={} {}×{} 方向={} exif={} icc={}；期望 {format} {width}×{height} 方向={orientation} exif={has_exif} icc={icc_kind:?}",
                p.format.as_str(), p.width, p.height, p.orientation, p.exif.is_some(), p.icc.is_some()
            ));
        }
        match decode(&bytes, Limits::default()) {
            Ok(image) => {
                let (ew, eh) = if (5..=8).contains(&orientation) {
                    (height, width)
                } else {
                    (width, height)
                };
                let want_applied = icc_kind == Some("p3");
                if image.format.as_str() != format
                    || image.width != ew
                    || image.height != eh
                    || image.orientation != orientation
                    || image.icc.is_some() != icc_kind.is_some()
                    || image.icc_applied != want_applied
                    || image.pixels.len() != (ew as usize) * (eh as usize) * 3
                {
                    problems.push(format!(
                        "{file}: decode 不符 格式={} {}×{} 方向={} icc={} applied={} 像素={}；期望 {format} {ew}×{eh} 方向={orientation} icc={icc_kind:?} applied={want_applied}",
                        image.format.as_str(), image.width, image.height, image.orientation,
                        image.icc.is_some(), image.icc_applied, image.pixels.len()
                    ));
                }
                compared += 1;
            }
            Err(error) => problems.push(format!("{file}: decode 失败 {error}")),
        }
    }
    assert!(
        problems.is_empty(),
        "清单核对差异：\n{}",
        problems.join("\n")
    );
    assert!(compared >= 25, "清单核对数量过少：{compared}");
    println!("清单核对通过：{compared} 张解码成功");
}

fn pixel(index: usize) -> [u8; 3] {
    let value = u8::try_from(index).expect("index < 8") * 10;
    [value, value + 1, value + 2]
}

#[test]
fn orientation_one_to_eight_hand_computed() {
    let source: Vec<u8> = (0..8).flat_map(pixel).collect();
    let cases: [(u16, u32, u32, [usize; 8]); 8] = [
        (1, 4, 2, [0, 1, 2, 3, 4, 5, 6, 7]),
        (2, 4, 2, [3, 2, 1, 0, 7, 6, 5, 4]),
        (3, 4, 2, [7, 6, 5, 4, 3, 2, 1, 0]),
        (4, 4, 2, [4, 5, 6, 7, 0, 1, 2, 3]),
        (5, 2, 4, [0, 4, 1, 5, 2, 6, 3, 7]),
        (6, 2, 4, [4, 0, 5, 1, 6, 2, 7, 3]),
        (7, 2, 4, [7, 3, 6, 2, 5, 1, 4, 0]),
        (8, 2, 4, [3, 7, 2, 6, 1, 5, 0, 4]),
    ];
    for (orientation, width, height, order) in cases {
        let (out, w, h) = apply_orientation(source.clone(), 4, 2, orientation);
        assert_eq!((w, h), (width, height), "方向 {orientation} 尺寸不对");
        let expected: Vec<u8> = order.iter().flat_map(|&i| pixel(i)).collect();
        assert_eq!(out, expected, "方向 {orientation} 像素不对");
    }
}

#[test]
fn fixture_orientation6_swaps_dimensions() {
    let path = root().join("fixtures/nikon_z62_orientation6.jpg");
    let Ok(bytes) = std::fs::read(&path) else {
        println!("跳过：无既有夹具");
        return;
    };
    let info = probe(&bytes).expect("probe 失败");
    assert_eq!(info.orientation, 6);
    let image = decode(&bytes, Limits::default()).expect("decode 失败");
    assert_eq!((image.width, image.height), (info.height, info.width));
}

fn apply(bytes: &[u8], w: u32, h: u32, orientation: u16) -> (Vec<u8>, u32, u32) {
    apply_orientation(bytes.to_vec(), w, h, orientation)
}

fn twisted(orientation: u16) -> u16 {
    match orientation {
        1 => 3,
        2 => 4,
        3 => 1,
        4 => 2,
        5 => 7,
        6 => 8,
        7 => 5,
        _ => 6,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]
    #[test]
    fn orientation_group_properties(
        orientation in 1u16..=8,
        w in 1u32..=6,
        h in 1u32..=6,
        seed in any::<u64>(),
    ) {
        let mut state = seed | 1;
        let mut pixels = Vec::with_capacity((w * h * 3) as usize);
        for _ in 0..w * h * 3 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            pixels.push(state.to_le_bytes()[0]);
        }
        let original = pixels.clone();
        let (once, w1, h1) = apply(&pixels, w, h, orientation);
        if orientation >= 5 {
            prop_assert_eq!((w1, h1), (h, w));
        } else {
            prop_assert_eq!((w1, h1), (w, h));
        }
        let (twice, w2, h2) = apply(&once, w1, h1, orientation);
        if orientation == 6 || orientation == 8 {
            prop_assert_eq!((w2, h2), (w, h));
            let (rot, rw, rh) = apply(&pixels, w, h, 3);
            prop_assert_eq!((&twice, w2, h2), (&rot, rw, rh));
        } else {
            prop_assert_eq!((&twice, w2, h2), (&original, w, h));
        }
        let (four, w4, h4) = apply(&pixels, w, h, orientation);
        let (four, w4, h4) = apply(&four, w4, h4, orientation);
        let (four, w4, h4) = apply(&four, w4, h4, orientation);
        let (four, w4, h4) = apply(&four, w4, h4, orientation);
        prop_assert_eq!((four, w4, h4), (original, w, h));

        let (turned, tw, th) = apply(&once, w1, h1, 3);
        let (expect, ew, eh) = apply(&pixels, w, h, twisted(orientation));
        prop_assert_eq!((turned, tw, th), (expect, ew, eh));
    }
}

#[test]
fn icc_p3_matches_direct_moxcms_and_changes_pixels() {
    let bytes = std::fs::read(synth().join("jpg_icc_p3.jpg")).expect("读取 P3 夹具");
    let header = probe(&bytes).expect("probe");
    let icc = header.icc.expect("P3 应有 ICC");
    let raw = raw_jpeg(&bytes);
    let profile = ColorProfile::new_from_slice(&icc).expect("moxcms 解析 P3");
    let destination = ColorProfile::new_srgb();
    let transform = profile
        .create_transform_8bit(
            Layout::Rgb,
            &destination,
            Layout::Rgb,
            TransformOptions::default(),
        )
        .expect("创建变换");
    let mut direct = vec![0u8; raw.len()];
    transform
        .transform(&raw, &mut direct)
        .expect("直接变换失败");
    let image = decode(&bytes, Limits::default()).expect("decode");
    assert!(image.icc_applied);
    assert_eq!(
        image.pixels, direct,
        "解码结果应与直接 moxcms 变换逐字节相同"
    );
    let pixels = (raw.len() / 3) as f64;
    let mut channel_diff = [0f64; 3];
    for (a, b) in raw
        .as_chunks::<3>()
        .0
        .iter()
        .zip(direct.as_chunks::<3>().0.iter())
    {
        for c in 0..3 {
            channel_diff[c] += f64::from(a[c].abs_diff(b[c]));
        }
    }
    let channel_mean: Vec<f64> = channel_diff.iter().map(|sum| sum / pixels).collect();
    assert!(
        channel_mean.iter().any(|&mean| mean > 3.0),
        "变换后至少一个通道平均差应大于 3，实际 {channel_mean:?}"
    );
}

#[test]
fn icc_srgb_garbage_and_none_are_untouched() {
    for file in ["jpg_icc_srgb.jpg", "jpg_icc_garbage.jpg"] {
        let bytes = std::fs::read(synth().join(file)).expect("读取夹具");
        let raw = raw_jpeg(&bytes);
        let image = decode(&bytes, Limits::default()).expect("decode");
        assert!(!image.icc_applied, "{file} 不应执行 ICC 变换");
        assert_eq!(image.pixels, raw, "{file} 像素应与解码器原始输出相同");
    }
    let bytes = std::fs::read(synth().join("jpg_base.jpg")).expect("读取 jpg_base");
    let raw = raw_jpeg(&bytes);
    let image = decode(&bytes, Limits::default()).expect("decode");
    assert!(!image.icc_applied);
    assert_eq!(image.pixels, raw);

    let srgb_icc = probe(&std::fs::read(synth().join("jpg_icc_srgb.jpg")).expect("读 srgb"))
        .expect("probe")
        .icc
        .expect("srgb ICC");
    let (w, h) = (17u32, 9u32);
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|i| [u8::try_from(i % 256).expect("mod 256"), 40, 200])
        .collect();
    let mut png_bytes = Vec::new();
    {
        let mut info = png::Info::with_size(w, h);
        info.color_type = png::ColorType::Rgb;
        info.bit_depth = png::BitDepth::Eight;
        info.icc_profile = Some(srgb_icc.into());
        let encoder = png::Encoder::with_info(&mut png_bytes, info).expect("PNG info");
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(&pixels).expect("PNG 数据");
    }
    let image = decode(&png_bytes, Limits::default()).expect("解码带 sRGB 的 PNG");
    assert!(!image.icc_applied, "PNG 内嵌 sRGB 配置不应变换");
    assert_eq!(image.pixels, pixels);
}

#[test]
fn limits_default_and_too_large() {
    assert_eq!(Limits::default().max_pixels, 512_000_000);
    let bytes = std::fs::read(synth().join("jpg_base.jpg")).expect("读取 jpg_base");
    let limit = 960 * 640 - 1;
    let error = decode(&bytes, Limits { max_pixels: limit }).expect_err("应返回 TooLarge");
    assert!(
        matches!(
            error,
            Error::TooLarge {
                width: 960,
                height: 640,
                max_pixels,
            } if max_pixels == limit
        ),
        "错误变体不对：{error:?}"
    );
}

fn xorshift(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn random_below(state: &mut u64, modulus: usize) -> usize {
    let modulus = u64::try_from(modulus).unwrap_or(u64::MAX).max(1);
    usize::try_from(xorshift(state) % modulus).unwrap_or(0)
}

#[test]
fn malformed_mutations_never_panic_or_hang() {
    let Some(entries) = manifest() else {
        println!("跳过：无 fixtures-synth");
        return;
    };
    let excluded = [
        "big_7360x4912.jpg",
        "big_7360x4912_p3.jpg",
        "tex_big_7360x4912.jpg",
    ];
    let files: Vec<(String, Vec<u8>)> = entries
        .iter()
        .filter_map(|entry| entry["file"].as_str())
        .filter(|file| !excluded.contains(file))
        .map(|file| {
            let bytes = std::fs::read(synth().join(file)).expect("读夹具失败");
            (file.to_string(), bytes)
        })
        .collect();
    assert!(!files.is_empty());
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut probe_ok = 0usize;
    let mut probe_err = 0usize;
    let mut decode_ok = 0usize;
    let mut decode_err = 0usize;
    let mut panics = 0usize;
    let mut timeouts = 0usize;
    let mut total = 0usize;
    for case in 0..300usize {
        let (name, original) = &files[case % files.len()];
        let data = if case < 150 {
            let cut = random_below(&mut rng, original.len() + 1);
            original[..cut].to_vec()
        } else {
            let mut mutated = original.clone();
            let flips = 1 + random_below(&mut rng, 16);
            for _ in 0..flips {
                if mutated.is_empty() {
                    break;
                }
                let pos = random_below(&mut rng, mutated.len());
                let bit = random_below(&mut rng, 8);
                mutated[pos] ^= 1 << bit;
            }
            mutated
        };
        let label = name.clone();
        total += 1;
        let (tx, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let p = probe(&data).is_ok();
                let d = decode(&data, Limits::default()).is_ok();
                (p, d)
            }));
            let _ = tx.send(outcome);
        });
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok((p_ok, d_ok))) => {
                if p_ok {
                    probe_ok += 1
                } else {
                    probe_err += 1
                }
                if d_ok {
                    decode_ok += 1
                } else {
                    decode_err += 1
                }
                let _ = handle.join();
            }
            Ok(Err(_)) => {
                panics += 1;
                let _ = handle.join();
                println!("变异后 panic：{label} 第 {case} 例");
            }
            Err(_) => {
                timeouts += 1;
                println!("变异后超时：{label} 第 {case} 例");
            }
        }
    }
    println!(
        "坏文件变异统计：{total} 例，panic={panics}，timeout={timeouts}，probe Ok={probe_ok} Err={probe_err}，decode Ok={decode_ok} Err={decode_err}"
    );
    assert_eq!(panics, 0, "变异测试出现 panic");
    assert_eq!(timeouts, 0, "变异测试出现超时");
    assert_eq!(total, 300);
}

fn box_downscale(pixels: &[u8], w: u32, h: u32, factor: u32) -> (Vec<u8>, u32, u32) {
    let f = usize::try_from(factor).expect("factor fits usize");
    let w = usize::try_from(w).expect("w fits usize");
    let h = usize::try_from(h).expect("h fits usize");
    let ow = w / f;
    let oh = h / f;
    let mut out = vec![0u8; ow * oh * 3];
    let count = u32::try_from(f * f).expect("factor² fits u32");
    for y in 0..oh {
        for x in 0..ow {
            let mut sums = [0u32; 3];
            for dy in 0..f {
                for dx in 0..f {
                    let src = ((y * f + dy) * w + x * f + dx) * 3;
                    for c in 0..3 {
                        sums[c] += u32::from(pixels[src + c]);
                    }
                }
            }
            let dst = (y * ow + x) * 3;
            for c in 0..3 {
                out[dst + c] = u8::try_from(sums[c] / count).expect("平均值不超过 255");
            }
        }
    }
    (
        out,
        u32::try_from(ow).expect("ow fits u32"),
        u32::try_from(oh).expect("oh fits u32"),
    )
}

#[test]
fn scaled_jpeg_decode_matches_area_average() {
    let bytes = std::fs::read(synth().join("tex_big_7360x4912.jpg")).expect("读取大图");
    let full = decode(&bytes, Limits::default()).expect("整张解码");
    let cases = [
        (framing_core::codec::JpegScale::Half, 2u32),
        (framing_core::codec::JpegScale::Quarter, 4),
        (framing_core::codec::JpegScale::Eighth, 8),
    ];
    for (scale, factor) in cases {
        let scaled = decode_jpeg_scaled(&bytes, scale, Limits::default()).expect("缩小解码");
        let (expected, ew, eh) = box_downscale(&full.pixels, full.width, full.height, factor);
        assert_eq!((scaled.width, scaled.height), (ew, eh));
        assert_eq!(scaled.pixels.len(), expected.len());
        assert!(!scaled.icc_applied);
        let diff: u64 = scaled
            .pixels
            .iter()
            .zip(expected.iter())
            .map(|(&a, &b)| u64::from(a.abs_diff(b)))
            .sum();
        let mad = diff as f64 / scaled.pixels.len() as f64;
        println!("缩小 1/{factor}：{ew}×{eh}，与整数面积平均的平均绝对差 {mad:.3}");
        assert!(mad <= 8.0, "1/{factor} 缩小解码平均绝对差过大：{mad}");
    }
}

#[test]
fn scaled_progressive_jpeg_supported_or_reported() {
    let bytes = std::fs::read(synth().join("tex_2000x1333_progressive.jpg")).expect("读取渐进式");
    match decode_jpeg_scaled(
        &bytes,
        framing_core::codec::JpegScale::Half,
        Limits::default(),
    ) {
        Ok(image) => {
            println!("渐进式 JPEG 支持缩小解码：{}×{}", image.width, image.height);
            assert!(image.width < 2000 && image.height < 1333);
        }
        Err(error) => println!("渐进式 JPEG 不支持缩小解码：{error}"),
    }
}
