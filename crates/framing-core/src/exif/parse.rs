//! 从 JPEG 字节读取 EXIF 并规范化为遗留的 14 个字段。
//!
//! 遗留主路径先调用外部 exiftool 进程再规整打印串；这里用纯 Rust 的
//! `kamadak-exif` 直接读取原始标签，再交给 [`super::normalize`]。

use std::io::Cursor;

use exif::{Exif as ContainerExif, Field, In, Reader, Tag, Value};

use super::model::Exif;
use super::normalize::{self, RawTags};

/// EXIF 读取或解析错误。
#[derive(Debug, thiserror::Error)]
pub enum ExifError {
    /// 容器中的 EXIF 数据损坏、格式无效或图片格式不受支持。
    #[error("EXIF 数据解析失败：{0}")]
    Parse(#[from] exif::Error),
    /// JPEG 结构无效，无法读取图像尺寸。
    #[error("JPEG 结构无效：{0}")]
    Jpeg(&'static str),
}

/// 读取容器中的 EXIF；图片没有 EXIF 段时返回 `None`。
///
/// 启用了 `continue_on_error`：部分字段损坏时保留已解析的字段，与 exiftool
/// 尽量输出可读字段的行为一致。
pub(crate) fn read_container(image: &[u8]) -> Result<Option<ContainerExif>, ExifError> {
    let mut reader = Reader::new();
    reader.continue_on_error(true);
    let result = reader.read_from_container(&mut Cursor::new(image));
    match result {
        Ok(exif) => Ok(Some(exif)),
        Err(exif::Error::NotFound(_)) => Ok(None),
        Err(exif::Error::PartialResult(partial)) => {
            let (exif, _errors) = partial.into_inner();
            Ok(Some(exif))
        }
        Err(error) => Err(ExifError::Parse(error)),
    }
}

/// 读取图片 EXIF 并输出遗留的 14 个字符串字段。
///
/// 图片没有 EXIF，或 14 个字段全部为空串时返回 `Ok(None)`（对应遗留 `parse()`
/// 返回 `null`）。容器或 EXIF 数据损坏时返回 [`ExifError`]。
///
/// ```
/// use framing_core::exif::parse::read;
/// assert!(read(b"not an image").is_err());
/// assert_eq!(read(&[0xff, 0xd8, 0xff, 0xd9]).unwrap(), None);
/// ```
pub fn read(image: &[u8]) -> Result<Option<Exif>, ExifError> {
    let Some(container) = read_container(image)? else {
        return Ok(None);
    };
    let tags = extract_tags(&container);
    let exif = normalize::normalize(&tags);
    if exif.is_empty() {
        Ok(None)
    } else {
        Ok(Some(exif))
    }
}

fn extract_tags(exif: &ContainerExif) -> RawTags {
    RawTags {
        make: ascii_text(field(exif, Tag::Make)),
        model: ascii_text(field(exif, Tag::Model)),
        lens_make: ascii_text(field(exif, Tag::LensMake)),
        lens_model: ascii_text(field(exif, Tag::LensModel)),
        f_number: rational_value(field(exif, Tag::FNumber)),
        iso: unsigned_value(field(exif, Tag::PhotographicSensitivity)),
        focal_length: rational_value(field(exif, Tag::FocalLength)),
        focal_length_35mm: unsigned_value(field(exif, Tag::FocalLengthIn35mmFilm)),
        exposure_time: rational_value(field(exif, Tag::ExposureTime)),
        date_time_original: ascii_text(field(exif, Tag::DateTimeOriginal)),
        sub_sec_time_original: ascii_text(field(exif, Tag::SubSecTimeOriginal)),
        offset_time_original: ascii_text(field(exif, Tag::OffsetTimeOriginal)),
        exposure_compensation: rational_value(field(exif, Tag::ExposureBiasValue)),
        white_balance: unsigned_value(field(exif, Tag::WhiteBalance)),
        exposure_program: unsigned_value(field(exif, Tag::ExposureProgram)),
        metering_mode: unsigned_value(field(exif, Tag::MeteringMode)),
    }
}

/// 按主 IFD（IFD0/Exif IFD，`kamadak-exif` 都记为 `In::PRIMARY`）取标签。
pub(crate) fn field(exif: &ContainerExif, tag: Tag) -> Option<&Field> {
    exif.get_field(tag, In::PRIMARY)
}

/// 取无符号整数标签的第一个值。
pub(crate) fn unsigned_value(field: Option<&Field>) -> Option<u32> {
    field.and_then(|field| field.value.get_uint(0))
}

/// 取有理数标签的第一个值（支持有符号与无符号）。
pub(crate) fn rational_value(field: Option<&Field>) -> Option<f64> {
    let field = field?;
    match &field.value {
        Value::Rational(values) => values.first().map(exif::Rational::to_f64),
        Value::SRational(values) => values.first().map(exif::SRational::to_f64),
        _ => None,
    }
}

fn ascii_text(field: Option<&Field>) -> Option<String> {
    match &field?.value {
        Value::Ascii(parts) => parts
            .first()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}
