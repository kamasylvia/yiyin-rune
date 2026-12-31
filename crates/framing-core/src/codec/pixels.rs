//! 各格式的文件头读取与 RGB8 像素解码（不处理方向与 ICC）。

use std::io::Cursor;

use image_webp::WebPDecoder;
use png::Transformations;
use tiff::decoder::{Decoder as TiffDecoder, DecodingResult, Limits as TiffLimits};
use tiff::tags::Tag as TiffTag;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, JpegScale as ZuneScale};

use super::decode::JpegScale;
use super::limits::Limits;
use crate::error::Error;

/// PNG 文件头：(宽, 高, ICC, EXIF TIFF, XMP, 位深)。
pub(crate) type PngHeader = (
    u32,
    u32,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    u8,
);

/// WebP 文件头：(宽, 高, ICC, EXIF TIFF, XMP)。
pub(crate) type WebpHeader = (u32, u32, Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>);

/// TIFF 文件头：(宽, 高, 方向, ICC, EXIF, XMP, 每样本位数)。
pub(crate) type TiffHeader = (
    u32,
    u32,
    u16,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    u8,
);

/// 从原始 EXIF 负载剥掉可选的 `Exif\0\0` 前缀。
pub(crate) fn normalize_exif(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.starts_with(b"Exif\0\0") {
        bytes.drain(..6);
    }
    bytes
}

pub(crate) fn png_header(bytes: &[u8]) -> Result<PngHeader, Error> {
    let decoder = png::Decoder::new(bytes);
    let reader = decoder
        .read_info()
        .map_err(|error| Error::Decode(format!("PNG 文件头读取失败：{error}")))?;
    let info = reader.info();
    let icc = info.icc_profile.as_deref().map(<[u8]>::to_vec);
    let exif = scan_png_exif(bytes)?
        .or_else(|| info.exif_metadata.as_deref().map(<[u8]>::to_vec))
        .map(normalize_exif);
    let xmp = info
        .utf8_text
        .iter()
        .find(|chunk| chunk.keyword == "XML:com.adobe.xmp")
        .and_then(|chunk| chunk.get_text().ok())
        .map(String::into_bytes);
    let bit_depth = if matches!(info.bit_depth, png::BitDepth::Sixteen) {
        16
    } else {
        8
    };
    Ok((info.width, info.height, icc, exif, xmp, bit_depth))
}

fn scan_png_exif(bytes: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    // 调用方已由 png 解码器确认签名并读到 PNG，这里直接从 IHDR 块之后扫描。
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let length_bytes = &bytes[pos..pos + 4];
        let length = usize::try_from(u32::from_be_bytes([
            length_bytes[0],
            length_bytes[1],
            length_bytes[2],
            length_bytes[3],
        ]))
        .map_err(|_| Error::Decode("PNG 块长度超出范围".to_string()))?;
        let data_start = pos + 8;
        let data_end = data_start
            .checked_add(length)
            .ok_or_else(|| Error::Decode("PNG 块长度溢出".to_string()))?;
        let crc_end = data_end
            .checked_add(4)
            .ok_or_else(|| Error::Decode("PNG 块长度溢出".to_string()))?;
        if crc_end > bytes.len() {
            return Err(Error::Decode("PNG 块被截断".to_string()));
        }
        let kind = &bytes[pos + 4..pos + 8];
        if kind == b"eXIf" {
            return Ok(Some(bytes[data_start..data_end].to_vec()));
        }
        if kind == b"IEND" {
            break;
        }
        pos = crc_end;
    }
    Ok(None)
}

pub(crate) fn webp_header(bytes: &[u8]) -> Result<WebpHeader, Error> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes))
        .map_err(|error| Error::Decode(format!("WebP 文件头读取失败：{error}")))?;
    let (width, height) = decoder.dimensions();
    let icc = decoder
        .icc_profile()
        .map_err(|error| Error::Decode(format!("WebP ICC 读取失败：{error}")))?;
    let exif = decoder
        .exif_metadata()
        .map_err(|error| Error::Decode(format!("WebP EXIF 读取失败：{error}")))?
        .map(normalize_exif);
    let xmp = decoder
        .xmp_metadata()
        .map_err(|error| Error::Decode(format!("WebP XMP 读取失败：{error}")))?;
    Ok((width, height, icc, exif, xmp))
}

pub(crate) fn tiff_header(bytes: &[u8]) -> Result<TiffHeader, Error> {
    let mut decoder = TiffDecoder::new(Cursor::new(bytes))
        .map_err(|error| Error::Decode(format!("TIFF 文件头读取失败：{error}")))?;
    let (width, height) = decoder
        .dimensions()
        .map_err(|error| Error::Decode(format!("TIFF 尺寸读取失败：{error}")))?;
    let orientation = decoder
        .find_tag_unsigned::<u16>(TiffTag::Orientation)
        .ok()
        .flatten()
        .filter(|value| (1..=8).contains(value))
        .unwrap_or(1);
    let icc = decoder.get_tag_u8_vec(TiffTag::IccProfile).ok();
    let exif = super::metadata::exif_from_tiff(bytes);
    let xmp = super::metadata::tiff_xmp(bytes);
    let bits_per_sample = decoder
        .colortype()
        .map(|color| color.bit_depth())
        .unwrap_or(8);
    Ok((width, height, orientation, icc, exif, xmp, bits_per_sample))
}

/// 解码 JPEG 像素为 RGB8（已按可选比例缩小）。
pub(crate) fn decode_jpeg(
    bytes: &[u8],
    width: u32,
    height: u32,
    limits: Limits,
    scale: Option<JpegScale>,
) -> Result<(Vec<u8>, u32, u32), Error> {
    let max_width = usize::try_from(width).unwrap_or(usize::MAX);
    let max_height = usize::try_from(height).unwrap_or(usize::MAX);
    let mut options = DecoderOptions::default()
        .set_max_width(max_width)
        .set_max_height(max_height)
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    if let Some(scale) = scale {
        let zune_scale = match scale {
            JpegScale::Half => ZuneScale::Half,
            JpegScale::Quarter => ZuneScale::Quarter,
            JpegScale::Eighth => ZuneScale::Eighth,
        };
        options = options.jpeg_set_scale(Some(zune_scale));
    }
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder
        .decode_headers()
        .map_err(|error| Error::Decode(format!("JPEG 文件头解码失败：{error}")))?;
    let components = decoder.info().map_or(3, |info| info.components);
    let (out_w, out_h) = decoder
        .output_dimensions()
        .ok_or_else(|| Error::Decode("JPEG 输出尺寸不可用".to_string()))?;
    let _ = limits;
    let out = decoder.decode().map_err(|error| {
        if components == 4 {
            Error::Unsupported(format!("CMYK JPEG 无法转换为 RGB：{error}"))
        } else {
            Error::Decode(format!("JPEG 解码失败：{error}"))
        }
    })?;
    let width_u32 =
        u32::try_from(out_w).map_err(|_| Error::Decode("JPEG 输出宽度超出范围".to_string()))?;
    let height_u32 =
        u32::try_from(out_h).map_err(|_| Error::Decode("JPEG 输出高度超出范围".to_string()))?;
    let expected = out_w
        .checked_mul(out_h)
        .and_then(|pixels| pixels.checked_mul(3))
        .ok_or_else(|| Error::Decode("JPEG 输出尺寸溢出".to_string()))?;
    if out.len() != expected {
        return Err(Error::Decode(format!(
            "JPEG 输出长度 {} 与 {out_w}×{out_h}×3 不符",
            out.len()
        )));
    }
    Ok((out, width_u32, height_u32))
}

/// 解码 PNG 像素为 RGB8；alpha 与 tRNS 铺到白底。
pub(crate) fn decode_png(
    bytes: &[u8],
    width: u32,
    height: u32,
    limits: Limits,
) -> Result<Vec<u8>, Error> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_limits(png::Limits {
        bytes: limits.allowance(),
    });
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder
        .read_info()
        .map_err(|error| Error::Decode(format!("PNG 文件头解码失败：{error}")))?;
    let buffer_size = reader.output_buffer_size();
    let mut buffer = vec![0u8; buffer_size];
    let out_info = reader
        .next_frame(&mut buffer)
        .map_err(|error| Error::Decode(format!("PNG 像素解码失败：{error}")))?;
    buffer.truncate(out_info.buffer_size());
    let mode = match out_info.color_type {
        png::ColorType::Grayscale => SampleMode::Gray,
        png::ColorType::GrayscaleAlpha => SampleMode::GrayAlpha,
        png::ColorType::Rgb => SampleMode::Rgb,
        png::ColorType::Rgba => SampleMode::Rgba,
        png::ColorType::Indexed => {
            return Err(Error::Unsupported(
                "PNG 调色板未在 EXPAND 后展开".to_string(),
            ));
        }
    };
    let depth = match out_info.bit_depth {
        png::BitDepth::Eight => 8u8,
        png::BitDepth::Sixteen => 16u8,
        _ => {
            return Err(Error::Unsupported(format!(
                "不支持的 PNG 位深：{:?}",
                out_info.bit_depth
            )));
        }
    };
    let pixels = convert_samples(&buffer, width, height, mode, depth)?;
    Ok(pixels)
}

/// 解码 WebP 像素为 RGB8；带 alpha 时铺到白底。动图取第一帧。
pub(crate) fn decode_webp(bytes: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes))
        .map_err(|error| Error::Decode(format!("WebP 文件头解码失败：{error}")))?;
    decoder.set_memory_limit(limits.allowance());
    let has_alpha = decoder.has_alpha();
    let size = decoder
        .output_buffer_size()
        .ok_or_else(|| Error::Decode("WebP 输出尺寸溢出".to_string()))?;
    let mut buffer = vec![0u8; size];
    decoder
        .read_image(&mut buffer)
        .map_err(|error| Error::Decode(format!("WebP 像素解码失败：{error}")))?;
    if has_alpha {
        Ok(composite_rgba(&buffer))
    } else {
        Ok(buffer)
    }
}

/// 解码 TIFF 第一页像素为 RGB8；支持 8/16 位的灰度、灰度加 alpha、RGB、RGBA。
pub(crate) fn decode_tiff(
    bytes: &[u8],
    width: u32,
    height: u32,
    limits: Limits,
) -> Result<Vec<u8>, Error> {
    let allowance = limits.allowance();
    let mut limits = TiffLimits::default();
    limits.decoding_buffer_size = allowance;
    limits.intermediate_buffer_size = allowance;
    let mut decoder = TiffDecoder::new(Cursor::new(bytes))
        .map_err(|error| Error::Decode(format!("TIFF 文件头解码失败：{error}")))?
        .with_limits(limits);
    decoder
        .dimensions()
        .map_err(|error| Error::Decode(format!("TIFF 尺寸读取失败：{error}")))?;
    let color = decoder
        .colortype()
        .map_err(|error| Error::Decode(format!("TIFF 颜色类型读取失败：{error}")))?;
    let mode = match color {
        tiff::ColorType::Gray(8 | 16) => SampleMode::Gray,
        tiff::ColorType::GrayA(8 | 16) => SampleMode::GrayAlpha,
        tiff::ColorType::RGB(8 | 16) => SampleMode::Rgb,
        tiff::ColorType::RGBA(8 | 16) => SampleMode::Rgba,
        other => {
            return Err(Error::Unsupported(format!(
                "不支持的 TIFF 像素格式：{other:?}"
            )));
        }
    };
    let result = decoder
        .read_image()
        .map_err(|error| Error::Decode(format!("TIFF 像素解码失败：{error}")))?;
    let raw = match result {
        DecodingResult::U8(data) => data,
        DecodingResult::U16(data) => data.into_iter().map(u16_to_u8).collect::<Vec<u8>>(),
        _ => {
            return Err(Error::Decode("TIFF 解码结果类型不受支持".to_string()));
        }
    };
    convert_samples(&raw, width, height, mode, 8)
}

#[derive(Clone, Copy)]
enum SampleMode {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl SampleMode {
    fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// 把单色/带 alpha 的 8/16 位样本转为 RGB8；带 alpha 时铺到白底。
fn convert_samples(
    data: &[u8],
    width: u32,
    height: u32,
    mode: SampleMode,
    depth: u8,
) -> Result<Vec<u8>, Error> {
    let channels = mode.channels();
    let w = usize::try_from(width).map_err(|_| Error::Decode("宽度溢出".to_string()))?;
    let h = usize::try_from(height).map_err(|_| Error::Decode("高度溢出".to_string()))?;
    let expected_samples = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(channels))
        .ok_or_else(|| Error::Decode("像素数量溢出".to_string()))?;
    let mut samples = Vec::with_capacity(expected_samples);
    if depth == 8 {
        samples.extend_from_slice(data);
    } else {
        for pair in data.as_chunks::<2>().0 {
            samples.push(u16_to_u8(u16::from_be_bytes(*pair)));
        }
    }
    let mut out = Vec::with_capacity(w.saturating_mul(h).saturating_mul(3));
    match mode {
        SampleMode::Gray => {
            for &g in &samples {
                out.extend_from_slice(&[g, g, g]);
            }
        }
        SampleMode::GrayAlpha => {
            for pair in samples.as_chunks::<2>().0 {
                let [g, a] = *pair;
                out.extend_from_slice(&[composite(g, a), composite(g, a), composite(g, a)]);
            }
        }
        SampleMode::Rgb => {
            for pixel in samples.as_chunks::<3>().0 {
                out.extend_from_slice(pixel);
            }
        }
        SampleMode::Rgba => {
            for pixel in samples.as_chunks::<4>().0 {
                let [r, g, b, a] = *pixel;
                out.extend_from_slice(&[composite(r, a), composite(g, a), composite(b, a)]);
            }
        }
    }
    Ok(out)
}

fn composite_rgba(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    for pixel in data.as_chunks::<4>().0 {
        let [r, g, b, a] = *pixel;
        out.extend_from_slice(&[composite(r, a), composite(g, a), composite(b, a)]);
    }
    out
}

fn composite(channel: u8, alpha: u8) -> u8 {
    let value = u32::from(channel) * u32::from(alpha) + 255 * (255 - u32::from(alpha)) + 127;
    u8::try_from(value / 255).unwrap_or(255)
}

fn u16_to_u8(value: u16) -> u8 {
    let rounded = (u32::from(value) * 255 + 32767) / 65535;
    u8::try_from(rounded).unwrap_or(255)
}
