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
    let container = parse::read_container(image)?;
    let (orientation, density) = match &container {
        Some(exif) => (orientation_of(exif), density_of(exif)),
        None => (1, Some(72)),
    };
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
