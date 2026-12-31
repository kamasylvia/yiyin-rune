#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "集成测试辅助函数不在 #[test] 内，clippy 的测试豁免不覆盖它们"
)]

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::PathBuf;

use exif::Reader;
use framing_core::codec::{
    ChromaSubsampling, JpegOptions, OutputMetadata, WebpOptions, decode, encode_jpeg, encode_webp,
};
use moxcms::{ColorProfile, white_point_d65};

fn migration() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/rust-migration")
}

fn synth() -> PathBuf {
    migration().join("fixtures-synth")
}

fn fixtures() -> PathBuf {
    migration().join("fixtures")
}

fn jpeg_apps(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut apps = Vec::new();
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        assert_eq!(bytes[pos], 0xFF, "标记前应有 0xFF（偏移 {pos}）");
        while bytes[pos] == 0xFF {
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
        let payload = bytes[pos + 2..pos + length].to_vec();
        if (0xE0..=0xEF).contains(&marker) {
            apps.push((marker, payload));
        }
        pos += length;
    }
    apps
}

fn jpeg_icc(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut chunks: Vec<(u8, Vec<u8>)> = Vec::new();
    for (marker, payload) in jpeg_apps(bytes) {
        if marker == 0xE2
            && let Some(rest) = payload.strip_prefix(b"ICC_PROFILE\0")
            && rest.len() >= 2
        {
            chunks.push((rest[0], rest[2..].to_vec()));
        }
    }
    chunks.sort_by_key(|(seq, _)| *seq);
    let mut out = Vec::new();
    for (_, data) in chunks {
        out.extend_from_slice(&data);
    }
    if out.is_empty() { None } else { Some(out) }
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
        chunks.push((kind, bytes[pos + 8..pos + 8 + size].to_vec()));
        pos += 8 + size + (size & 1);
    }
    chunks
}

const XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const IPTC_PREFIX: &[u8] = b"Photoshop 3.0\0";
const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const ICC_PREFIX: &[u8] = b"ICC_PROFILE\0";

fn check_srgb_icc(icc: &[u8]) {
    let profile = ColorProfile::new_from_slice(icc).expect("moxcms 解析成品 ICC");
    let white = profile
        .media_white_point
        .unwrap_or(profile.white_point)
        .to_xyzd();
    let expected_white = white_point_d65().to_xyzd();
    assert!(
        (white.x - expected_white.x).abs() <= 0.003
            && (white.y - expected_white.y).abs() <= 0.003
            && (white.z - expected_white.z).abs() <= 0.003,
        "成品 ICC 白点与 sRGB 差超过 0.003：{white:?} vs {expected_white:?}"
    );
    let matrix = profile.colorant_matrix();
    let reference = moxcms::srgb_colorants();
    for row in 0..3 {
        for col in 0..3 {
            let delta = (matrix.v[row][col] - reference.v[row][col]).abs();
            assert!(
                delta <= 0.003,
                "成品 ICC 原色矩阵 [{row}][{col}] 与 sRGB 差 {delta} 超过 0.003"
            );
        }
    }
}

#[test]
fn jpeg_segments_and_xmp_iptc_are_copied_verbatim() {
    let source = std::fs::read(synth().join("jpg_xmp_iptc.jpg")).expect("读 jpg_xmp_iptc");
    let source_apps = jpeg_apps(&source);
    let original_xmp = source_apps
        .iter()
        .find(|(m, p)| *m == 0xE1 && p.starts_with(XMP_PREFIX))
        .map(|(_, p)| p.clone())
        .expect("原图应有 XMP APP1");
    let original_iptc = source_apps
        .iter()
        .find(|(m, p)| *m == 0xED && p.starts_with(IPTC_PREFIX))
        .map(|(_, p)| p.clone())
        .expect("原图应有 IPTC APP13");

    let source_bytes = std::fs::read(synth().join("jpg_xmp_iptc.jpg")).expect("读 jpg_xmp_iptc");
    let image = match decode(&source_bytes, Default::default()) {
        Ok(image) => image,
        Err(error) => panic!("解码 jpg_xmp_iptc 失败：{error}"),
    };
    let output = encode_jpeg(
        &image.pixels,
        image.width,
        image.height,
        JpegOptions {
            quality: 80,
            chroma: ChromaSubsampling::F420,
        },
        Some(&OutputMetadata::from_decoded(&image)),
    )
    .expect("编码 JPEG");
    let apps = jpeg_apps(&output);
    let exif_pos = apps
        .iter()
        .position(|(m, p)| *m == 0xE1 && p.starts_with(EXIF_PREFIX))
        .expect("成品应有 EXIF APP1");
    let xmp_pos = apps
        .iter()
        .position(|(m, p)| *m == 0xE1 && p.starts_with(XMP_PREFIX))
        .expect("成品应有 XMP APP1");
    let icc_pos = apps
        .iter()
        .position(|(m, p)| *m == 0xE2 && p.starts_with(ICC_PREFIX))
        .expect("成品应有 ICC APP2");
    let iptc_pos = apps
        .iter()
        .position(|(m, p)| *m == 0xED && p.starts_with(IPTC_PREFIX))
        .expect("成品应有 IPTC APP13");
    assert!(
        exif_pos < xmp_pos && xmp_pos < icc_pos && icc_pos < iptc_pos,
        "APP 段顺序不对"
    );
    assert_eq!(apps[xmp_pos].1, original_xmp, "XMP 段应与原图逐字节相同");
    assert_eq!(apps[iptc_pos].1, original_iptc, "IPTC 段应与原图逐字节相同");
    let icc = jpeg_icc(&output).expect("成品 JPEG 应有 ICC");
    let _ = ColorProfile::new_from_slice(&icc).expect("成品 ICC 可解析");
    // 没有 SOF 之前的其它 APP 段；SOF 与 APP 顺序由 app 列表与 SOF 偏移另行保证。
    let sof = {
        let mut pos = 2usize;
        loop {
            while output[pos] == 0xFF {
                pos += 1;
            }
            let marker = output[pos];
            pos += 1;
            if marker == 0xD9 || marker == 0xDA {
                break usize::MAX;
            }
            if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
                continue;
            }
            let length = usize::from(u16::from_be_bytes([output[pos], output[pos + 1]]));
            if (0xC0..=0xC3).contains(&marker) || (0xC5..=0xC7).contains(&marker) {
                break pos - 2;
            }
            pos += length;
        }
    };
    let mut pos = 2usize;
    while pos < sof {
        while output[pos] == 0xFF {
            pos += 1;
        }
        let marker = output[pos];
        pos += 1;
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([output[pos], output[pos + 1]]));
        if (0xE0..=0xEF).contains(&marker) {
            assert!(pos - 2 < sof, "APP 段应在 SOF 之前");
        }
        pos += length;
    }
}

fn value_key(value: &exif::Value) -> String {
    match value {
        // Undefined 的 Debug 带值在 EXIF 数据里的偏移，重写 TIFF 后偏移必然变化，
        // 这里只比较原始字节。
        exif::Value::Undefined(bytes, _) => format!("Undefined({bytes:?})"),
        other => format!("{other:?}"),
    }
}

fn exif_fields(bytes: &[u8]) -> Option<BTreeSet<(u16, u16, String)>> {
    let mut cursor = Cursor::new(bytes);
    match Reader::new().read_from_container(&mut cursor) {
        Ok(exif) => Some(
            exif.fields()
                .map(|f| (f.ifd_num.index(), f.tag.number(), value_key(&f.value)))
                .collect(),
        ),
        Err(exif::Error::NotFound(_)) => None,
        Err(error) => panic!("kamadak-exif 解析失败：{error}"),
    }
}

fn strip_pointers_and_rewritten(
    fields: &BTreeSet<(u16, u16, String)>,
) -> BTreeSet<(u16, u16, String)> {
    fields
        .iter()
        .filter(|(_, tag, _)| !matches!(*tag, 0x8769 | 0x8825 | 0xA005 | 0x0112 | 0xA002 | 0xA003))
        .cloned()
        .collect()
}

#[test]
fn exif_preserved_across_all_fixtures() {
    let mut checked = 0usize;
    let mut rows = Vec::new();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .expect("读既有夹具目录")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "jpg"))
        .collect();
    paths.sort();
    let pixels: Vec<u8> = (0u32..64 * 48)
        .flat_map(|i| {
            [
                u8::try_from(i % 256).expect("mod 256"),
                u8::try_from((i * 3) % 256).expect("mod 256"),
                u8::try_from((i * 7) % 256).expect("mod 256"),
            ]
        })
        .collect();
    assert_eq!(pixels.len(), 64 * 48 * 3);
    for path in paths {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let source = std::fs::read(&path).expect("读原图");
        let Some(original) = exif_fields(&source) else {
            println!("{name}: 原图无 EXIF，跳过");
            continue;
        };
        let metadata = OutputMetadata::from_original(&source, 64, 48).expect("读原图元数据");
        let output = encode_jpeg(
            &pixels,
            64,
            48,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420,
            },
            Some(&metadata),
        )
        .expect("编码");
        let Some(produced) = exif_fields(&output) else {
            panic!("{name}: 成品丢掉了 EXIF");
        };
        let kept_original = strip_pointers_and_rewritten(&original);
        let kept_produced = strip_pointers_and_rewritten(&produced);
        let missing: Vec<_> = kept_original.difference(&kept_produced).collect();
        let extra: Vec<_> = kept_produced.difference(&kept_original).collect();
        assert!(missing.is_empty(), "{name}: 成品缺少原字段 {missing:?}");
        assert!(extra.is_empty(), "{name}: 成品多出字段 {extra:?}");

        let find = |tag: u16| -> Option<&String> {
            produced
                .iter()
                .find(|(_, t, _)| *t == tag)
                .map(|(_, _, value)| value)
        };
        let orientation = find(0x0112).expect("缺少 Orientation");
        assert_eq!(orientation, "Short([1])", "{name}: Orientation 应为 1");
        let width_value = find(0xA002).expect("缺少 ExifImageWidth");
        let height_value = find(0xA003).expect("缺少 ExifImageHeight");
        assert_eq!(width_value, "Long([64])", "{name}: 成品宽");
        assert_eq!(height_value, "Long([48])", "{name}: 成品高");
        rows.push(format!("{name}: {} 字段保留", kept_produced.len()));
        checked += 1;
    }
    assert_eq!(checked, 11, "既有夹具应有 11 张带 EXIF：实际 {checked}");
    println!("EXIF 保留：11 张全部通过\n{}", rows.join("\n"));
}

#[test]
fn output_icc_is_srgb_and_no_exif_stays_absent() {
    let pixels: Vec<u8> = (0u32..32 * 16)
        .flat_map(|i| [u8::try_from(i % 256).expect("mod 256"), 100, 200])
        .collect();
    let bare = OutputMetadata::bare();
    let jpeg = encode_jpeg(
        &pixels,
        32,
        16,
        JpegOptions {
            quality: 80,
            chroma: ChromaSubsampling::F420,
        },
        Some(&bare),
    )
    .expect("编码 bare JPEG");
    let icc = jpeg_icc(&jpeg).expect("bare JPEG 应有 ICC");
    assert_eq!(icc.len(), 6922, "sRGB 配置应为 6922 字节");
    check_srgb_icc(&icc);
    assert!(
        !jpeg_apps(&jpeg)
            .iter()
            .any(|(m, p)| *m == 0xE1 && p.starts_with(EXIF_PREFIX)),
        "bare 不应有 EXIF"
    );
    let webp = encode_webp(
        &pixels,
        32,
        16,
        WebpOptions {
            quality: 80,
            lossless: false,
        },
        Some(&bare),
    )
    .expect("编码 bare WebP");
    let chunks = riff_chunks(&webp);
    let webp_icc = chunks
        .iter()
        .find(|(k, _)| k == "ICCP")
        .map(|(_, d)| d.clone())
        .expect("bare WebP 应有 ICCP");
    assert_eq!(webp_icc, icc);
    check_srgb_icc(&webp_icc);
    assert!(
        !chunks.iter().any(|(k, _)| k == "EXIF"),
        "bare WebP 不应有 EXIF"
    );

    let source = std::fs::read(fixtures().join("noexif_small_normal.jpg")).expect("读无 EXIF 原图");
    let no_exif = OutputMetadata::from_original(&source, 32, 16).expect("无 EXIF 元数据");
    assert!(no_exif.exif.is_none());
    let jpeg = encode_jpeg(
        &pixels,
        32,
        16,
        JpegOptions {
            quality: 80,
            chroma: ChromaSubsampling::F420,
        },
        Some(&no_exif),
    )
    .expect("编码");
    assert!(
        !jpeg_apps(&jpeg)
            .iter()
            .any(|(m, p)| *m == 0xE1 && p.starts_with(EXIF_PREFIX)),
        "无 EXIF 原图不应造出 EXIF APP1"
    );
    assert!(jpeg_icc(&jpeg).is_some(), "无 EXIF 原图仍应有 ICC");
    let webp = encode_webp(
        &pixels,
        32,
        16,
        WebpOptions {
            quality: 80,
            lossless: false,
        },
        Some(&no_exif),
    )
    .expect("编码 WebP");
    let chunks = riff_chunks(&webp);
    assert!(chunks.iter().any(|(k, _)| k == "ICCP"));
    assert!(!chunks.iter().any(|(k, _)| k == "EXIF"));

    let source = std::fs::read(fixtures().join("nikon_z62_landscape.jpg")).expect("读带 EXIF 原图");
    let with_exif = OutputMetadata::from_original(&source, 32, 16).expect("带 EXIF 元数据");
    let webp = encode_webp(
        &pixels,
        32,
        16,
        WebpOptions {
            quality: 80,
            lossless: false,
        },
        Some(&with_exif),
    )
    .expect("编码 WebP");
    let chunks = riff_chunks(&webp);
    assert!(chunks.iter().any(|(k, _)| k == "ICCP"));
    assert!(
        chunks.iter().any(|(k, _)| k == "EXIF"),
        "带 EXIF 原图应写 EXIF 块"
    );
}
