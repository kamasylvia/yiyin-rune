#![allow(
    clippy::expect_used,
    reason = "集成测试辅助函数不在 #[test] 内，clippy 的测试豁免不覆盖它们"
)]

use std::path::PathBuf;

use framing_core::codec::encode::encode_png;
use framing_core::codec::{
    ChromaSubsampling, JpegOptions, Limits, OutputMetadata, WebpOptions, decode, encode_jpeg,
    encode_webp,
};

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

const ANNEX_LUMA: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const ANNEX_CHROMA: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

fn synth() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/rust-migration/fixtures-synth")
}

fn load_png_rgb(path: &PathBuf) -> (Vec<u8>, u32, u32) {
    let bytes = std::fs::read(path).expect("读 PNG 失败");
    let decoder = png::Decoder::new(bytes.as_slice());
    let mut reader = decoder.read_info().expect("PNG 读头失败");
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).expect("PNG 解码失败");
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    buffer.truncate(info.buffer_size());
    (buffer, info.width, info.height)
}

#[derive(Debug, Default)]
struct JpegParsed {
    dqts: Vec<(u8, [u16; 64])>,
    sampling: Vec<(u8, u8)>,
    apps: Vec<(u8, Vec<u8>)>,
    sof_offset: Option<usize>,
    app_offsets: Vec<(u8, usize)>,
}

fn parse_jpeg(bytes: &[u8]) -> JpegParsed {
    let mut parsed = JpegParsed::default();
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        assert_eq!(bytes[pos], 0xFF, "标记前应有 0xFF（偏移 {pos}）");
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        let payload = &bytes[pos + 2..pos + length];
        let marker_offset = pos - 2;
        match marker {
            0xDB => {
                let mut j = 0usize;
                while j < payload.len() {
                    let precision = payload[j] >> 4;
                    let table = payload[j] & 0x0F;
                    j += 1;
                    let mut stored = [0u16; 64];
                    for item in &mut stored {
                        if precision == 1 {
                            *item = u16::from_be_bytes([payload[j], payload[j + 1]]);
                            j += 2;
                        } else {
                            *item = u16::from(payload[j]);
                            j += 1;
                        }
                    }
                    let mut natural = [0u16; 64];
                    for (k, &idx) in ZIGZAG.iter().enumerate() {
                        natural[idx] = stored[k];
                    }
                    parsed.dqts.push((table, natural));
                }
            }
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                parsed.sof_offset = Some(marker_offset);
                let count = usize::from(payload[5]);
                for c in 0..count {
                    let id = payload[6 + 3 * c];
                    let factor = payload[7 + 3 * c];
                    parsed.sampling.push((id, factor));
                }
            }
            0xE0..=0xEF => {
                parsed.apps.push((marker, payload.to_vec()));
                parsed.app_offsets.push((marker, marker_offset));
            }
            _ => {}
        }
        pos += length;
    }
    parsed
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let mse: f64 = a
        .iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let d = f64::from(x) - f64::from(y);
            d * d
        })
        .sum::<f64>()
        / a.len() as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0_f64 * 255.0 / mse).log10()
    }
}

fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| f64::from(x.abs_diff(y)))
        .sum::<f64>()
        / a.len() as f64
}

#[test]
fn jpeg_quantization_and_sampling() {
    let (pixels, w, h) = load_png_rgb(&synth().join("tex_960x640.png"));
    let make = |quality, chroma| {
        encode_jpeg(
            &pixels,
            w,
            h,
            JpegOptions { quality, chroma },
            Some(&OutputMetadata::bare()),
        )
        .expect("JPEG 编码失败")
    };
    let q50 = parse_jpeg(&make(50, ChromaSubsampling::F420));
    let luma = &q50
        .dqts
        .iter()
        .find(|(id, _)| *id == 0)
        .expect("缺亮度表")
        .1;
    let chroma = &q50
        .dqts
        .iter()
        .find(|(id, _)| *id == 1)
        .expect("缺色度表")
        .1;
    assert_eq!(*luma, ANNEX_LUMA, "质量 50 亮度量化表应为 Annex K");
    assert_eq!(*chroma, ANNEX_CHROMA, "质量 50 色度量化表应为 Annex K");

    for quality in [90u8, 100] {
        let parsed = parse_jpeg(&make(quality, ChromaSubsampling::F420));
        assert_eq!(
            parsed.sampling,
            vec![(0, 0x22), (1, 0x11), (2, 0x11)],
            "质量 {quality} F420 采样因子不对"
        );
    }
    let q100 = parse_jpeg(&make(100, ChromaSubsampling::F444));
    assert_eq!(q100.sampling, vec![(0, 0x11), (1, 0x11), (2, 0x11)]);
    for (id, table) in &q100.dqts {
        assert!(table.iter().all(|&v| v == 1), "质量 100 表 {id} 应全为 1");
    }
    let q100_420 = parse_jpeg(&make(100, ChromaSubsampling::F420));
    for (_, table) in &q100_420.dqts {
        assert!(table.iter().all(|&v| v == 1), "质量 100 F420 表应全为 1");
    }
}

#[test]
fn jpeg_rates_against_reference() {
    let (master, w, h) = load_png_rgb(&synth().join("tex_2000x1333.png"));
    let cases = [
        (100u8, ChromaSubsampling::F420, 32.0, 1.08, 33.53, 0.833),
        (100, ChromaSubsampling::F444, 49.1, 2.36, 50.58, 1.813),
        (80, ChromaSubsampling::F420, 30.1, 0.18, 31.61, 0.141),
    ];
    for (quality, chroma, min_psnr, max_bpp, ref_psnr, ref_bpp) in cases {
        let encoded = encode_jpeg(
            &master,
            w,
            h,
            JpegOptions { quality, chroma },
            Some(&OutputMetadata::bare()),
        )
        .expect("JPEG 编码失败");
        let decoded = decode(&encoded, Limits::default()).expect("解码成品失败");
        let value = psnr(&master, &decoded.pixels);
        let bpp = encoded.len() as f64 / (f64::from(w) * f64::from(h));
        let name = if chroma == ChromaSubsampling::F420 {
            "4:2:0"
        } else {
            "4:4:4"
        };
        println!(
            "JPEG q{quality} {name}：PSNR {value:.2} dB（参照 {ref_psnr:.2}），{bpp:.3} 字节/像素（参照 {ref_bpp:.3}），{} 字节",
            encoded.len()
        );
        assert!(
            value >= min_psnr,
            "JPEG q{quality} {name} PSNR 过低：{value}"
        );
        assert!(
            bpp <= max_bpp,
            "JPEG q{quality} {name} 字节/像素过大：{bpp}"
        );
    }
    let first = encode_jpeg(
        &master,
        w,
        h,
        JpegOptions {
            quality: 100,
            chroma: ChromaSubsampling::F420,
        },
        Some(&OutputMetadata::bare()),
    )
    .expect("编码");
    let second = encode_jpeg(
        &master,
        w,
        h,
        JpegOptions {
            quality: 100,
            chroma: ChromaSubsampling::F420,
        },
        Some(&OutputMetadata::bare()),
    )
    .expect("编码");
    assert_eq!(first, second, "同一张图编两次应逐字节相同");
}

fn riff_chunks(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert!(bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
    let mut chunks = Vec::new();
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let kind = String::from_utf8_lossy(&bytes[pos..pos + 4]).to_string();
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data = bytes[pos + 8..pos + 8 + size].to_vec();
        chunks.push((kind, data));
        pos += 8 + size + (size & 1);
    }
    chunks
}

#[test]
fn webp_rates_chunks_and_determinism() {
    let (master, w, h) = load_png_rgb(&synth().join("tex_2000x1333.png"));
    let encode = |quality| {
        encode_webp(
            &master,
            w,
            h,
            WebpOptions {
                quality,
                lossless: false,
            },
            Some(&OutputMetadata::bare()),
        )
        .expect("WebP 编码失败")
    };
    let q100 = encode(100);
    let q100_again = encode(100);
    assert_eq!(q100, q100_again, "同一张图编两次应逐字节相同");
    let q80 = encode(80);
    let chunks100 = riff_chunks(&q100);
    let kinds100: Vec<&str> = chunks100.iter().map(|(k, _)| k.as_str()).collect();
    assert!(kinds100.contains(&"VP8 "), "应有损 VP8 块：{kinds100:?}");
    assert!(
        !kinds100.contains(&"VP8L"),
        "不应用无损 VP8L 块：{kinds100:?}"
    );
    assert!(
        kinds100.contains(&"ICCP"),
        "带元数据应有 ICCP：{kinds100:?}"
    );
    assert!(
        !kinds100.contains(&"EXIF"),
        "bare 不应有 EXIF：{kinds100:?}"
    );
    for quality_pair in [(100u8, &q100), (80, &q80)] {
        let (quality, blob) = quality_pair;
        let chunks = riff_chunks(blob);
        assert!(chunks.iter().any(|(k, _)| k == "VP8 "));
        let decoded = decode(blob, Limits::default()).expect("解码 WebP 失败");
        assert_eq!(decoded.pixels.len(), master.len());
        let value = psnr(&master, &decoded.pixels);
        let bpp = blob.len() as f64 / (f64::from(w) * f64::from(h));
        let (min_psnr, max_bpp, ref_psnr, ref_bpp) = if quality == 100 {
            (31.9, 0.63, 33.43, 0.482)
        } else {
            (30.2, 0.14, 31.69, 0.107)
        };
        println!(
            "WebP q{quality}：PSNR {value:.2} dB（参照 {ref_psnr:.2}），{bpp:.3} 字节/像素（参照 {ref_bpp:.3}），{} 字节",
            blob.len()
        );
        assert!(value >= min_psnr, "WebP q{quality} PSNR 过低：{value}");
        assert!(bpp <= max_bpp, "WebP q{quality} 字节/像素过大：{bpp}");
    }
    assert!(
        q80.len() * 5 <= q100.len() * 4,
        "质量 80 应比质量 100 至少小 20%：{} vs {}",
        q80.len(),
        q100.len()
    );
    let decoded100 = decode(&q100, Limits::default()).expect("解码 q100");
    let decoded80 = decode(&q80, Limits::default()).expect("解码 q80");
    let mad100 = mean_abs_diff(&master, &decoded100.pixels);
    let mad80 = mean_abs_diff(&master, &decoded80.pixels);
    println!("WebP 对母版平均绝对差：q100={mad100:.3}，q80={mad80:.3}");
    assert!(mad80 > mad100, "质量 80 的平均绝对差应大于质量 100");
}

#[test]
fn encode_rejects_bad_arguments() {
    let pixels = vec![0u8; 4 * 2 * 3];
    assert!(
        encode_jpeg(
            &pixels,
            4,
            2,
            JpegOptions {
                quality: 0,
                chroma: ChromaSubsampling::F420
            },
            None
        )
        .is_err()
    );
    assert!(
        encode_jpeg(
            &pixels,
            4,
            2,
            JpegOptions {
                quality: 101,
                chroma: ChromaSubsampling::F420
            },
            None
        )
        .is_err()
    );
    assert!(
        encode_jpeg(
            &pixels,
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            Some(&OutputMetadata::bare())
        )
        .is_ok()
    );
    assert!(
        encode_jpeg(
            &pixels[..23],
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            None
        )
        .is_err()
    );
    assert!(
        encode_webp(
            &pixels,
            4,
            2,
            WebpOptions {
                quality: 0,
                lossless: false
            },
            None
        )
        .is_err()
    );
    assert!(
        encode_webp(
            &pixels,
            4,
            2,
            WebpOptions {
                quality: 101,
                lossless: false
            },
            None
        )
        .is_err()
    );
    assert!(
        encode_webp(
            &pixels[..23],
            4,
            2,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            None
        )
        .is_err()
    );
    let wide = vec![0u8; 16384 * 3];
    assert!(matches!(
        encode_webp(
            &wide,
            16384,
            1,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            None
        ),
        Err(framing_core::error::Error::Unsupported(_))
    ));
    let _ = encode_png(&pixels, 4, 2).expect("PNG 编码");
    assert!(encode_png(&pixels, 0, 2).is_err());
}
