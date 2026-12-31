//! 图片文件头探测、解码、转正与 ICC 转 sRGB 的入口。
//!
//! 所有入口都只接收字节、返回字节或结构体；不碰文件系统、不开线程。

use std::time::Instant;

use crate::error::Error;
use crate::exif::image_meta;
use crate::render::{icc, orient};

use super::jpeg::{self, JpegHeader};
use super::limits::Limits;
use super::pixels;

/// 图片格式（按文件头魔数识别，不看扩展名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// JPEG。
    Jpeg,
    /// PNG。
    Png,
    /// WebP。
    Webp,
    /// TIFF。
    Tiff,
}

impl Format {
    /// 返回小写的格式名（`"jpeg"`、`"png"`、`"webp"`、`"tiff"`）。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff => "tiff",
        }
    }
}

/// 只读文件头得到的图片信息，不含解码后的像素。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// 文件头识别的格式。
    pub format: Format,
    /// 转正前的宽度（像素）。
    pub width: u32,
    /// 转正前的高度（像素）。
    pub height: u32,
    /// EXIF 方向（1 到 8；缺失或越界按 1）。
    pub orientation: u16,
    /// 每英寸像素数（无 EXIF 的非 JPEG 图为 `None`）。
    pub density: Option<u32>,
    /// 原图嵌入的 ICC 配置字节（原样）；没有为 `None`。
    pub icc: Option<Vec<u8>>,
    /// EXIF TIFF 字节（从 `II*\0` 或 `MM\0*` 开始，不带 `Exif\0\0` 前缀）。
    pub exif: Option<Vec<u8>>,
}

/// 解码后的图：RGB8、行主序、已按方向转正，带原始元数据与 ICC 是否已应用的标记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    /// 原图格式。
    pub format: Format,
    /// 转正后的宽度（像素）。
    pub width: u32,
    /// 转正后的高度（像素）。
    pub height: u32,
    /// RGB8 行主序像素，长度 `width × height × 3`。
    pub pixels: Vec<u8>,
    /// 输入位深（每通道位数，8 或 16）；像素始终已转成 RGB8。
    pub bit_depth: u8,
    /// 原图的 EXIF 方向值。
    pub orientation: u16,
    /// 每英寸像素数。
    pub density: Option<u32>,
    /// 原图嵌入的 ICC 配置，原样。
    pub icc: Option<Vec<u8>>,
    /// 是否实际执行了「转到 sRGB」的像素变换。
    pub icc_applied: bool,
    /// EXIF TIFF 字节（从 TIFF 头开始）。
    pub exif: Option<Vec<u8>>,
    /// XMP 包（不带 JPEG 命名空间前缀）。
    pub xmp: Option<Vec<u8>>,
    /// IPTC 负载（不带 JPEG 的 `Photoshop 3.0\0` 前缀）。
    pub iptc: Option<Vec<u8>>,
}

/// JPEG 缩小解码比例。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegScale {
    /// 宽高各缩到 1/2。
    Half,
    /// 宽高各缩到 1/4。
    Quarter,
    /// 宽高各缩到 1/8。
    Eighth,
}

impl JpegScale {
    /// 缩小比例的分母（2、4 或 8）。
    pub fn denominator(&self) -> u32 {
        match self {
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
        }
    }
}

/// 解码各阶段耗时（毫秒）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodeTimings {
    /// 文件头扫描之外，纯像素解码（含 JPEG 缩小解码）耗时。
    pub decode_ms: f64,
    /// EXIF 方向转正耗时。
    pub orient_ms: f64,
    /// ICC 转 sRGB 耗时。
    pub icc_ms: f64,
}

/// 内部文件头信息。
#[derive(Debug, Clone)]
pub(crate) struct Header {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    /// 输入位深（每通道位数）：PNG/TIFF 可为 16，其余格式按 8。
    pub bit_depth: u8,
    pub orientation: u16,
    pub density: Option<u32>,
    pub icc: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
    pub iptc: Option<Vec<u8>>,
}

/// 只读文件头，不解码像素，也不分配像素缓冲。
///
/// 不支持的格式返回 [`Error::Unsupported`]；文件头损坏返回 [`Error::Decode`]。
pub fn probe(bytes: &[u8]) -> Result<Probe, Error> {
    let header = read_header(bytes)?;
    Ok(Probe {
        format: header.format,
        width: header.width,
        height: header.height,
        orientation: header.orientation,
        density: header.density,
        icc: header.icc,
        exif: header.exif,
    })
}

/// 解码成 RGB8、按 EXIF 方向转正，并在需要时把 ICC 转到 sRGB。
///
/// 在读文件头得到宽高之后、分配像素缓冲之前检查 `limits.max_pixels`；超出时返回
/// [`Error::TooLarge`]。
pub fn decode(bytes: &[u8], limits: Limits) -> Result<DecodedImage, Error> {
    decode_inner(bytes, limits, None).map(|(image, _)| image)
}

/// 与 [`decode`] 相同，同时返回像素解码、转正与 ICC 变换三段耗时（毫秒）。
pub fn decode_with_timing(
    bytes: &[u8],
    limits: Limits,
) -> Result<(DecodedImage, DecodeTimings), Error> {
    decode_inner(bytes, limits, None)
}

/// JPEG 的 1/2、1/4、1/8 缩小解码，结果同样按方向转正并做 ICC 转 sRGB。
///
/// 只支持 JPEG；其它格式返回 [`Error::Unsupported`]。
pub fn decode_jpeg_scaled(
    bytes: &[u8],
    scale: JpegScale,
    limits: Limits,
) -> Result<DecodedImage, Error> {
    decode_inner(bytes, limits, Some(scale)).map(|(image, _)| image)
}

/// 与 [`decode_jpeg_scaled`] 相同，同时返回各阶段耗时（毫秒）。
pub fn decode_jpeg_scaled_with_timing(
    bytes: &[u8],
    scale: JpegScale,
    limits: Limits,
) -> Result<(DecodedImage, DecodeTimings), Error> {
    decode_inner(bytes, limits, Some(scale))
}

fn decode_inner(
    bytes: &[u8],
    limits: Limits,
    scale: Option<JpegScale>,
) -> Result<(DecodedImage, DecodeTimings), Error> {
    let header = read_header(bytes)?;
    if scale.is_some() && header.format != Format::Jpeg {
        return Err(Error::Unsupported("缩小解码只支持 JPEG".to_string()));
    }
    // 上限在读到宽高之后、分配像素缓冲之前检查。
    limits.check(header.width, header.height)?;

    let started = Instant::now();
    let (pixels, source_width, source_height) = match header.format {
        Format::Jpeg => pixels::decode_jpeg(bytes, header.width, header.height, limits, scale)?,
        Format::Png => (
            pixels::decode_png(bytes, header.width, header.height, limits)?,
            header.width,
            header.height,
        ),
        Format::Webp => (
            pixels::decode_webp(bytes, limits)?,
            header.width,
            header.height,
        ),
        Format::Tiff => (
            pixels::decode_tiff(bytes, header.width, header.height, limits)?,
            header.width,
            header.height,
        ),
    };
    let decode_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let (pixels, width, height) =
        orient::apply_orientation(pixels, source_width, source_height, header.orientation);
    let orient_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let (pixels, icc_applied) = icc::to_srgb(pixels, header.icc.as_deref());
    let icc_ms = started.elapsed().as_secs_f64() * 1000.0;

    Ok((
        DecodedImage {
            format: header.format,
            width,
            height,
            pixels,
            bit_depth: header.bit_depth,
            orientation: header.orientation,
            density: header.density,
            icc: header.icc,
            icc_applied,
            exif: header.exif,
            xmp: header.xmp,
            iptc: header.iptc,
        },
        DecodeTimings {
            decode_ms,
            orient_ms,
            icc_ms,
        },
    ))
}

/// 按魔数识别格式并读取文件头信息（不检查像素上限）。
pub(crate) fn read_header(bytes: &[u8]) -> Result<Header, Error> {
    let format = detect_format(bytes)?;
    match format {
        Format::Jpeg => {
            let JpegHeader {
                width: _,
                height: _,
                icc,
                exif,
                xmp,
                iptc,
            } = jpeg::read_header(bytes)?;
            let meta = image_meta::read(bytes)
                .map_err(|error| Error::Decode(format!("JPEG 元数据读取失败：{error}")))?;
            Ok(Header {
                format,
                width: meta.width,
                height: meta.height,
                bit_depth: 8,
                orientation: meta.orientation,
                density: meta.density,
                icc,
                exif,
                xmp,
                iptc,
            })
        }
        Format::Png => {
            let (width, height, icc, exif, bit_depth) = pixels::png_header(bytes)?;
            let (orientation, density) = meta_from_exif(&exif, width, height)?;
            Ok(Header {
                format,
                width,
                height,
                bit_depth,
                orientation,
                density,
                icc,
                exif,
                xmp: None,
                iptc: None,
            })
        }
        Format::Webp => {
            let (width, height, icc, exif, xmp) = pixels::webp_header(bytes)?;
            let (orientation, density) = meta_from_exif(&exif, width, height)?;
            Ok(Header {
                format,
                width,
                height,
                bit_depth: 8,
                orientation,
                density,
                icc,
                exif,
                xmp,
                iptc: None,
            })
        }
        Format::Tiff => {
            let (width, height, orientation, icc, bit_depth) = pixels::tiff_header(bytes)?;
            // TIFF 的 EXIF 是它自己的 IFD，第一版不保留；方向已从标签 274 读出。
            Ok(Header {
                format,
                width,
                height,
                bit_depth,
                orientation,
                density: None,
                icc,
                exif: None,
                xmp: None,
                iptc: None,
            })
        }
    }
}

fn meta_from_exif(
    exif: &Option<Vec<u8>>,
    width: u32,
    height: u32,
) -> Result<(u16, Option<u32>), Error> {
    match exif {
        Some(tiff) => {
            let meta = image_meta::read_tiff(tiff, width, height)
                .map_err(|error| Error::Decode(format!("EXIF 读取失败：{error}")))?;
            Ok((meta.orientation, meta.density))
        }
        None => Ok((1, None)),
    }
}

fn detect_format(bytes: &[u8]) -> Result<Format, Error> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok(Format::Jpeg);
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(Format::Png);
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(Format::Webp);
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        return Ok(Format::Tiff);
    }
    Err(Error::Unsupported("不支持的图片格式".to_string()))
}
