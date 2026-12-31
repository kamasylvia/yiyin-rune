#![allow(
    clippy::expect_used,
    reason = "集成测试辅助函数不在 #[test] 内，clippy 的测试豁免不覆盖它们"
)]

use std::borrow::Cow;

use framing_core::codec::encode::encode_png;
use framing_core::codec::{
    ChromaSubsampling, JpegOptions, JpegScale, Limits, OutputMetadata, WebpOptions, decode,
    decode_jpeg_scaled, encode_jpeg, encode_webp, probe,
};
use framing_core::error::Error;
use framing_core::render::icc::SRGB_ICC;

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const IPTC_PREFIX: &[u8] = b"Photoshop 3.0\0";
const ICC_PREFIX: &[u8] = b"ICC_PROFILE\0";
const EMPTY_TIFF: &[u8] = b"II*\x00\x08\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let length = u16::try_from(payload.len() + 2).expect("段长度不超过 u16");
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn sof_segment(width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut payload = vec![8];
    payload.extend_from_slice(&height.to_be_bytes());
    payload.extend_from_slice(&width.to_be_bytes());
    payload.push(components);
    for index in 1..=components {
        payload.extend_from_slice(&[index, 0x11, 0]);
    }
    segment(0xC0, &payload)
}

fn jpeg_with(apps: &[(u8, Vec<u8>)], width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut data = vec![0xFF, 0xD8];
    for (marker, payload) in apps {
        data.extend(segment(*marker, payload));
    }
    data.extend(sof_segment(width, height, components));
    data.extend_from_slice(&[0xFF, 0xD9]);
    data
}

fn prefixed(prefix: &[u8], suffix: &[u8]) -> Vec<u8> {
    let mut out = prefix.to_vec();
    out.extend_from_slice(suffix);
    out
}

#[test]
fn probe_rejects_short_or_unknown_bytes() {
    for data in [
        b"".as_slice(),
        b"\xFF\x00\x00",
        b"\xFF\xD8\x00",
        b"\x00\x00\x00",
        b"RIFF1234",
        b"RIFF1234NOPE",
        b"MM\0*\0\0\0\x08",
    ] {
        assert!(probe(data).is_err(), "应拒绝 {data:?}");
    }
    assert!(matches!(probe(b"RIFF1234NOPE"), Err(Error::Unsupported(_))));
}

#[test]
fn jpeg_header_edge_cases_do_not_panic() {
    let malformed: Vec<Vec<u8>> = vec![
        vec![0xFF, 0xD8, 0xFF],
        vec![0xFF, 0xD8, 0x00, 0x00],
        vec![0xFF, 0xD8, 0xFF, 0xFF],
        vec![0xFF, 0xD8, 0xFF, 0xD9],
        vec![0xFF, 0xD8, 0xFF, 0x01, 0xFF, 0xD8, 0xFF, 0xD0, 0xFF, 0xD9],
        vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00],
        vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01],
        vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x05, 8, 0, 0],
        {
            let mut data = vec![0xFF, 0xD8];
            data.extend(segment(0xC0, &[8, 0, 1, 0, 0]));
            data.extend_from_slice(&[0xFF, 0xD9]);
            data
        },
        {
            let mut data = vec![0xFF, 0xD8];
            data.extend(segment(0xC0, &[8, 0, 0, 0, 1]));
            data.extend_from_slice(&[0xFF, 0xD9]);
            data
        },
    ];
    for data in malformed {
        assert!(probe(&data).is_err(), "畸形 JPEG 应返回错误");
    }
}

#[test]
fn jpeg_app_segments_edge_branches() {
    let apps = vec![
        (0xE1, prefixed(EXIF_PREFIX, EMPTY_TIFF)),
        (0xE1, prefixed(EXIF_PREFIX, EMPTY_TIFF)),
        (0xE1, prefixed(XMP_PREFIX, b"<x/>")),
        (0xE1, b"JUNK".to_vec()),
        (0xE2, b"JUNK".to_vec()),
        (0xE2, prefixed(ICC_PREFIX, &[1])),
        (0xED, b"JUNK".to_vec()),
        (0xED, prefixed(IPTC_PREFIX, b"data")),
    ];
    let data = jpeg_with(&apps, 4, 2, 3);
    let probed = probe(&data).expect("段边界 JPEG 应可读头");
    assert_eq!((probed.width, probed.height), (4, 2));
    assert_eq!(probed.exif.as_deref(), Some(EMPTY_TIFF));
    let metadata = OutputMetadata::from_original(&data, 4, 2).expect("读取元数据");
    assert_eq!(metadata.xmp.as_deref(), Some(b"<x/>".as_slice()));
    assert_eq!(metadata.iptc.as_deref(), Some(b"data".as_slice()));

    let icc_payload = |seq: u8, total: u8, body: &[u8]| {
        let mut payload = ICC_PREFIX.to_vec();
        payload.push(seq);
        payload.push(total);
        payload.extend_from_slice(body);
        payload
    };
    let bad_total = jpeg_with(&[(0xE2, icc_payload(1, 0, b"abc"))], 4, 2, 3);
    assert!(probe(&bad_total).expect("解析").icc.is_none());
    let short = jpeg_with(&[(0xE2, icc_payload(1, 2, b"abc"))], 4, 2, 3);
    assert!(probe(&short).expect("解析").icc.is_none());
    let repeated_seq = jpeg_with(
        &[
            (0xE2, icc_payload(1, 2, b"A")),
            (0xE2, icc_payload(1, 2, b"B")),
        ],
        4,
        2,
        3,
    );
    assert!(probe(&repeated_seq).expect("解析").icc.is_none());
    let bad_count = jpeg_with(
        &[
            (0xE2, icc_payload(1, 2, b"A")),
            (0xE2, icc_payload(2, 3, b"B")),
        ],
        4,
        2,
        3,
    );
    assert!(probe(&bad_count).expect("解析").icc.is_none());
    let valid_chunks = jpeg_with(
        &[
            (0xE2, icc_payload(2, 2, b"B")),
            (0xE2, icc_payload(1, 2, b"A")),
        ],
        4,
        2,
        3,
    );
    assert_eq!(
        probe(&valid_chunks).expect("解析").icc.as_deref(),
        Some(b"AB".as_slice())
    );
}

fn jpeg_with_scan(width: u16, height: u16, components: u8) -> Vec<u8> {
    let mut data = jpeg_with(&[], width, height, components);
    data.truncate(data.len() - 2);
    let mut sos = vec![components];
    for index in 1..=components {
        sos.extend_from_slice(&[index, 0]);
    }
    sos.extend_from_slice(&[0, 63, 0]);
    data.extend(segment(0xDA, &sos));
    data.extend_from_slice(&[0xFF, 0xD9]);
    data
}

#[test]
fn jpeg_unsupported_component_counts() {
    let two = jpeg_with_scan(4, 2, 2);
    let two_result = decode(&two, Limits::default());
    eprintln!("two-component decode: {two_result:?}");
    assert!(two_result.is_err());
    let four = jpeg_with_scan(4, 2, 4);
    let four_result = decode(&four, Limits::default());
    eprintln!("four-component decode: {four_result:?}");
    assert!(four_result.is_err());
    assert!(matches!(four_result, Err(Error::Unsupported(_))));
}

fn plain_png(exif: Option<Vec<u8>>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut info = png::Info::with_size(2, 1);
    info.color_type = png::ColorType::Rgb;
    info.bit_depth = png::BitDepth::Eight;
    info.exif_metadata = exif.map(Cow::Owned);
    let encoder = png::Encoder::with_info(&mut bytes, info).expect("PNG 信息");
    let mut writer = encoder.write_header().expect("PNG 头");
    writer
        .write_image_data(&[255, 0, 0, 0, 255, 0])
        .expect("PNG 像素");
    drop(writer);
    bytes
}

#[test]
fn png_exif_prefix_and_truncation_edges() {
    let bytes = plain_png(Some(prefixed(EXIF_PREFIX, EMPTY_TIFF)));
    let probed = probe(&bytes).expect("带前缀 EXIF 的 PNG 应可读");
    assert_eq!(probed.exif.as_deref(), Some(EMPTY_TIFF));

    let plain = plain_png(None);
    let mut no_iend = plain.clone();
    no_iend.truncate(no_iend.len() - 12);
    let no_iend_probe = probe(&no_iend);
    eprintln!("no-IEND probe ok={}", no_iend_probe.is_ok());
    if let Ok(probed) = no_iend_probe {
        assert!(probed.exif.is_none(), "截掉 IEND 后不应读到 EXIF");
    }
    let mut broken_tail = plain;
    broken_tail.truncate(broken_tail.len() - 12);
    broken_tail.extend_from_slice(&[0, 0, 1, 0]);
    broken_tail.extend_from_slice(b"junk");
    broken_tail.extend_from_slice(&[0, 0, 0, 0]);
    assert!(probe(&broken_tail).is_err());
}

#[test]
fn encode_dimension_and_metadata_limits() {
    let rgb = vec![10u8; 4 * 2 * 3];
    assert!(
        encode_jpeg(
            &rgb,
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            None,
        )
        .is_ok()
    );
    assert!(
        encode_webp(
            &rgb,
            4,
            2,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            None
        )
        .is_ok()
    );
    assert!(encode_png(&rgb, 4, 2).is_ok());
    assert!(encode_png(&[], 0, 1).is_err());
    assert!(encode_png(&[0; 3], 1, 0).is_err());

    let wide = vec![0u8; 65536 * 3];
    assert!(matches!(
        encode_jpeg(
            &wide,
            65536,
            1,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            None,
        ),
        Err(Error::Encode(_))
    ));
    let tall = vec![0u8; 65536 * 3];
    assert!(matches!(
        encode_jpeg(
            &tall,
            1,
            65536,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            None,
        ),
        Err(Error::Encode(_))
    ));

    let wide_webp = vec![0u8; 16384 * 3];
    assert!(matches!(
        encode_webp(
            &wide_webp,
            16384,
            1,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            None
        ),
        Err(Error::Unsupported(_))
    ));
    let tall_webp = vec![0u8; 16384 * 3];
    assert!(matches!(
        encode_webp(
            &tall_webp,
            1,
            16384,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            None
        ),
        Err(Error::Unsupported(_))
    ));

    let empty_icc = OutputMetadata {
        exif: None,
        icc: Some(Vec::new()),
        xmp: None,
        iptc: None,
    };
    assert!(
        encode_jpeg(
            &rgb,
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            Some(&empty_icc),
        )
        .is_err()
    );
    let huge_icc = OutputMetadata {
        exif: None,
        icc: Some(vec![7u8; 65_519 * 256]),
        xmp: None,
        iptc: None,
    };
    assert!(
        encode_jpeg(
            &rgb,
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            Some(&huge_icc),
        )
        .is_err()
    );
    let xmp_only = OutputMetadata {
        exif: None,
        icc: None,
        xmp: Some(b"<x/>".to_vec()),
        iptc: None,
    };
    assert!(
        encode_webp(
            &rgb,
            4,
            2,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            Some(&xmp_only)
        )
        .is_ok()
    );
    let icc_only = OutputMetadata {
        exif: None,
        icc: Some(SRGB_ICC.to_vec()),
        xmp: None,
        iptc: None,
    };
    assert!(
        encode_webp(
            &rgb,
            4,
            2,
            WebpOptions {
                quality: 80,
                lossless: false
            },
            Some(&icc_only)
        )
        .is_ok()
    );
    let no_icc = OutputMetadata {
        exif: None,
        icc: None,
        xmp: None,
        iptc: None,
    };
    assert!(
        encode_jpeg(
            &rgb,
            4,
            2,
            JpegOptions {
                quality: 80,
                chroma: ChromaSubsampling::F420
            },
            Some(&no_icc),
        )
        .is_ok()
    );
}

#[test]
fn scaled_jpeg_rejects_other_formats() {
    let png = plain_png(None);
    assert!(matches!(
        decode_jpeg_scaled(&png, JpegScale::Half, Limits::default()),
        Err(Error::Unsupported(_))
    ));
}
