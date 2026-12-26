//! 管线需要的图像元数据：方向、密度与转正后的宽高。
//!
//! 宽高从 JPEG 的 SOF 段读取；方向与密度从 EXIF 的 IFD0 标签读取。密度换算规则
//! 来自遗留使用 sharp 读取 17 种分辨率组合的实测结果。

use super::parse::{self, ExifError};
use exif::Tag;

/// 图像元数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageMeta {
    /// 原始像素宽度。
    pub width: u32,
    /// 原始像素高度。
    pub height: u32,
    /// EXIF 方向（1 到 8；缺失或越界时按 1）。
    pub orientation: u16,
    /// 每英寸像素数；EXIF 无单位且 `XResolution` 为 1 时为 `None`。
    pub density: Option<u32>,
    /// 按方向转正后的宽度（方向 5 到 8 时与高度互换）。
    pub oriented_width: u32,
    /// 按方向转正后的高度（方向 5 到 8 时与宽度互换）。
    pub oriented_height: u32,
}

/// 读取图片的方向、密度与转正后的尺寸。
///
/// JPEG 结构无效或 EXIF 损坏时返回 [`ExifError`]；没有 EXIF 的 JPEG 方向按 1、
/// 密度按 72 处理。
///
/// ```
/// use framing_core::exif::image_meta::read;
/// assert!(read(b"not a jpeg").is_err());
/// ```
pub fn read(image: &[u8]) -> Result<ImageMeta, ExifError> {
    let (width, height) = jpeg_dimensions(image)?;
    match jpeg_exif_tiff(image)? {
        Some(tiff) => read_tiff(tiff, width, height),
        None => Ok(ImageMeta {
            width,
            height,
            orientation: 1,
            density: Some(72),
            oriented_width: width,
            oriented_height: height,
        }),
    }
}

/// 从原始 TIFF/EXIF 字节（从 `II*\0` 或 `MM\0*` 开始，可带 `Exif\0\0` 前缀）读取
/// 方向、密度与转正后的尺寸。
///
/// `width` 与 `height` 是解码前文件头里的宽高（像素）。EXIF 数据损坏时返回
/// [`ExifError`]；数据里没有任何可读标签时按方向 1、密度 `None` 处理。
///
/// ```
/// use framing_core::exif::image_meta::read_tiff;
/// assert!(read_tiff(b"not tiff", 4, 2).is_err());
/// ```
pub fn read_tiff(tiff: &[u8], width: u32, height: u32) -> Result<ImageMeta, ExifError> {
    let raw = tiff.strip_prefix(b"Exif\0\0").unwrap_or(tiff);
    if raw.len() < 8 {
        return Err(ExifError::Jpeg("EXIF 数据过短"));
    }
    let mut reader = exif::Reader::new();
    reader.continue_on_error(true);
    let parsed = match reader.read_raw(raw.to_vec()) {
        Ok(exif) => exif,
        Err(exif::Error::NotFound(_)) => {
            return Ok(ImageMeta {
                width,
                height,
                orientation: 1,
                density: None,
                oriented_width: width,
                oriented_height: height,
            });
        }
        Err(exif::Error::PartialResult(partial)) => {
            let (exif, _errors) = partial.into_inner();
            exif
        }
        Err(error) => return Err(ExifError::Parse(error)),
    };
    let orientation = orientation_of(&parsed);
    let density = density_of(&parsed);
    let swapped = (5..=8).contains(&orientation);
    let (oriented_width, oriented_height) = if swapped {
        (height, width)
    } else {
        (width, height)
    };
    Ok(ImageMeta {
        width,
        height,
        orientation,
        density,
        oriented_width,
        oriented_height,
    })
}

/// 在 JPEG 标记段中查找 APP1 的 EXIF 负载（不含 `Exif\0\0` 前缀）。
fn jpeg_exif_tiff(image: &[u8]) -> Result<Option<&[u8]>, ExifError> {
    let mut pos = 2usize;
    while pos + 2 <= image.len() {
        if image[pos] != 0xFF {
            return Err(ExifError::Jpeg("标记段前缺少 0xFF"));
        }
        while pos < image.len() && image[pos] == 0xFF {
            pos += 1;
        }
        if pos >= image.len() {
            return Err(ExifError::Jpeg("标记被截断"));
        }
        let marker = image[pos];
        pos += 1;
        if marker == 0xDA || marker == 0xD9 {
            return Ok(None);
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
            continue;
        }
        let length_bytes = image
            .get(pos..pos + 2)
            .ok_or(ExifError::Jpeg("段长度被截断"))?;
        let length = usize::from(u16::from_be_bytes([length_bytes[0], length_bytes[1]]));
        if length < 2 {
            return Err(ExifError::Jpeg("段长度无效"));
        }
        let end = pos.saturating_add(length);
        if end > image.len() {
            return Err(ExifError::Jpeg("段内容被截断"));
        }
        let payload = &image[pos + 2..end];
        if marker == 0xE1
            && let Some(tiff) = payload.strip_prefix(b"Exif\0\0")
        {
            return Ok(Some(tiff));
        }
        pos = end;
    }
    Ok(None)
}

fn orientation_of(exif: &exif::Exif) -> u16 {
    match parse::unsigned_value(parse::field(exif, Tag::Orientation)) {
        Some(value @ 1..=8) => u16::try_from(value).unwrap_or(1),
        _ => 1,
    }
}

fn density_of(exif: &exif::Exif) -> Option<u32> {
    let Some(x_resolution) = parse::rational_value(parse::field(exif, Tag::XResolution)) else {
        return Some(72);
    };
    let unit = parse::unsigned_value(parse::field(exif, Tag::ResolutionUnit)).unwrap_or(2);
    match unit {
        1 => {
            if x_resolution == 1.0 {
                None
            } else {
                Some(round_to_u32(x_resolution * 25.4))
            }
        }
        3 => Some(round_to_u32(x_resolution * 2.54)),
        _ => Some(round_to_u32(x_resolution)),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "先舍入并夹到 u32 范围，且非有限值返回 0，转换不会溢出或变负"
)]
fn round_to_u32(value: f64) -> u32 {
    if !value.is_finite() {
        return 0;
    }
    value.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn jpeg_dimensions(data: &[u8]) -> Result<(u32, u32), ExifError> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(ExifError::Jpeg("不是 JPEG 文件"));
    }
    let mut pos = 2usize;
    loop {
        while pos < data.len() && data[pos] != 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(ExifError::Jpeg("缺少 SOF 段"));
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(ExifError::Jpeg("标记被截断"));
        }
        let marker = data[pos];
        pos += 1;
        match marker {
            0x01 | 0xD0..=0xD7 => continue,
            0xD8..=0xDA => {
                return Err(ExifError::Jpeg("在 SOF 之前遇到扫描数据或结束标记"));
            }
            _ => {}
        }
        let length_bytes = data
            .get(pos..pos + 2)
            .ok_or(ExifError::Jpeg("段长度被截断"))?;
        let length = usize::from(u16::from_be_bytes([length_bytes[0], length_bytes[1]]));
        if length < 2 {
            return Err(ExifError::Jpeg("段长度无效"));
        }
        let end = pos.saturating_add(length);
        if end > data.len() {
            return Err(ExifError::Jpeg("段内容被截断"));
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            let payload = &data[pos + 2..end];
            if payload.len() < 5 {
                return Err(ExifError::Jpeg("SOF 段过短"));
            }
            let height = u32::from(u16::from_be_bytes([payload[1], payload[2]]));
            let width = u32::from(u16::from_be_bytes([payload[3], payload[4]]));
            if width == 0 || height == 0 {
                return Err(ExifError::Jpeg("图像尺寸为零"));
            }
            return Ok((width, height));
        }
        pos = end;
    }
}
