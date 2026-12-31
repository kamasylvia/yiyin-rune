#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "集成测试辅助代码失败直接报出"
)]

//! TIFF 输入与 EXIF/XMP 元数据提取、三种成品输出。

use std::collections::BTreeSet;
use std::io::Cursor;

use exif::Reader;
use framing_core::codec::{
    HeicOptions, JpegOptions, Limits, OutputMetadata, WebpOptions, decode, encode_heic,
    encode_jpeg, encode_webp,
};
use little_exif::filetype::FileExtension;
use little_exif::metadata::Metadata;

const TIFF: &[u8] = include_bytes!("fixtures/exif-small.tiff");

fn container_fields(bytes: &[u8]) -> BTreeSet<(u16, u16, String)> {
    let mut cursor = Cursor::new(bytes);
    let parsed = Reader::new()
        .read_from_container(&mut cursor)
        .expect("解析成品容器里的 EXIF");
    parsed
        .fields()
        .map(|field| {
            let value = match &field.value {
                exif::Value::Undefined(raw, _) => format!("Undefined({raw:?})"),
                other => format!("{other:?}"),
            };
            (field.ifd_num.index(), field.tag.number(), value)
        })
        .collect()
}

fn has_ascii(fields: &BTreeSet<(u16, u16, String)>, tag: u16, needle: &str) -> bool {
    fields
        .iter()
        .any(|(_, field_tag, value)| *field_tag == tag && value.contains(needle))
}

fn assert_key_exif(fields: &BTreeSet<(u16, u16, String)>) {
    assert!(
        has_ascii(fields, 0x010F, "NIKON CORPORATION"),
        "缺少 Make：{fields:?}"
    );
    assert!(
        has_ascii(fields, 0x0110, "NIKON D70"),
        "缺少 Model：{fields:?}"
    );
    assert!(
        fields.iter().any(|(_, tag, _)| *tag == 0x829A),
        "缺少 ExposureTime"
    );
    assert!(
        fields.iter().any(|(_, tag, _)| *tag == 0x829D),
        "缺少 FNumber"
    );
    assert!(fields.iter().any(|(_, tag, _)| *tag == 0x8827), "缺少 ISO");
    assert!(
        fields.iter().any(|(_, tag, _)| *tag == 0x920A),
        "缺少 FocalLength"
    );
}

#[test]
fn tiff_exif_and_xmp_are_extracted() {
    let decoded = decode(TIFF, Limits::default()).expect("解码 TIFF 失败");
    let exif = decoded.exif.expect("TIFF 应提取出 EXIF");
    let parsed = Reader::new().read_raw(exif).expect("解析提取出的 EXIF");
    let mut fields = BTreeSet::new();
    for field in parsed.fields() {
        let value = match &field.value {
            exif::Value::Undefined(raw, _) => format!("Undefined({raw:?})"),
            other => format!("{other:?}"),
        };
        fields.insert((field.ifd_num.index(), field.tag.number(), value));
    }
    assert_key_exif(&fields);
    let xmp = decoded.xmp.expect("TIFF 应提取出 XMP");
    assert!(String::from_utf8_lossy(&xmp).contains("XMP Core"));
}

#[test]
fn tiff_metadata_survives_to_jpeg_webp_heic() {
    let decoded = decode(TIFF, Limits::default()).expect("解码 TIFF 失败");
    let metadata = OutputMetadata::from_decoded(&decoded);
    let pixels = &decoded.pixels;
    let (width, height) = (decoded.width, decoded.height);

    let jpeg = encode_jpeg(
        pixels,
        width,
        height,
        JpegOptions {
            quality: 80,
            chroma: framing_core::codec::ChromaSubsampling::F420,
        },
        Some(&metadata),
    )
    .expect("编码 JPEG 失败");
    assert_key_exif(&container_fields(&jpeg));

    let webp = encode_webp(
        pixels,
        width,
        height,
        WebpOptions {
            quality: 80,
            lossless: true,
        },
        Some(&metadata),
    )
    .expect("编码 WebP 失败");
    assert_key_exif(&container_fields(&webp));

    let heic = encode_heic(
        pixels,
        width,
        height,
        HeicOptions {
            quality: 80,
            lossless: false,
        },
        Some(&metadata),
    )
    .expect("编码 HEIC 失败");
    let heic_meta = Metadata::new_from_vec(&heic, FileExtension::HEIF)
        .expect("little_exif 应能读取 HEIC 的 EXIF");
    let make = heic_meta
        .get_tag_by_hex(0x010F, None)
        .next()
        .expect("HEIC 缺 Make");
    let endian = heic_meta.get_endian();
    assert!(
        make.value_as_u8_vec(&endian)
            .windows(b"NIKON CORPORATION".len())
            .any(|window| window == b"NIKON CORPORATION"),
        "HEIC 的 Make 不正确"
    );
    assert!(
        heic_meta.get_tag_by_hex(0x8827, None).next().is_some(),
        "HEIC 缺 ISO"
    );
    assert!(
        heic.windows(b"Exif".len()).any(|w| w == b"Exif"),
        "HEIC 应包含 Exif item"
    );
}
