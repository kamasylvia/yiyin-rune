//! 编码 JPEG 与有损 WebP，并把元数据写进成品。
//!
//! JPEG 缺省使用 4:2:0 色度采样（与遗留相同），可选 4:4:4；WebP 用纯 Rust 的
//! `image-webp` 有损编码。两者都只接收 RGB8 行主序像素。

use image_webp::{ColorType as WebPColorType, EncoderParams, WebPEncoder};
use jpeg_encoder::{ColorType as JpegColorType, Encoder as JpegEncoder, SamplingFactor};

use super::jpeg;
use super::metadata::OutputMetadata;
use crate::error::Error;

/// JPEG 的色度采样方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChromaSubsampling {
    /// 4:2:0（`F_2_2`），缺省，与遗留相同。
    #[default]
    F420,
    /// 4:4:4（`F_1_1`），彩色细节更干净，文件明显更大。
    F444,
}

/// JPEG 编码参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JpegOptions {
    /// 质量 1 到 100（100 最高）。
    pub quality: u8,
    /// 色度采样方式。
    pub chroma: ChromaSubsampling,
}

/// WebP 编码参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebpOptions {
    /// 质量 1 到 100（100 最高）；`lossless` 为真时忽略。
    pub quality: u8,
    /// 无损（VP8L，仅 8 位 RGB/RGBA；像素与输入逐字节一致）。
    pub lossless: bool,
}

/// 把 RGB8 像素编码成 JPEG，可选写入元数据。
///
/// `quality` 越界、尺寸为零、宽高超过 65535、像素长度不等于 `width × height × 3`
/// 或元数据段过大时返回 [`Error::Encode`]。`metadata` 为 `None` 时输出不带
/// EXIF/XMP/ICC/IPTC 的裸图（编码器自己的 JFIF APP0 仍会写出）。
pub fn encode_jpeg(
    pixels: &[u8],
    width: u32,
    height: u32,
    options: JpegOptions,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    if !(1..=100).contains(&options.quality) {
        return Err(Error::Encode(format!(
            "JPEG 质量必须在 1 到 100 之间：{}",
            options.quality
        )));
    }
    validate_pixels(pixels, width, height, "JPEG")?;
    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
        return Err(Error::Encode(format!(
            "JPEG 宽高不能超过 65535：{width}×{height}"
        )));
    }
    let w = u16::try_from(width).map_err(|_| Error::Encode("JPEG 宽度超出范围".to_string()))?;
    let h = u16::try_from(height).map_err(|_| Error::Encode("JPEG 高度超出范围".to_string()))?;
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new(&mut out, options.quality);
    let sampling = match options.chroma {
        ChromaSubsampling::F420 => SamplingFactor::F_2_2,
        ChromaSubsampling::F444 => SamplingFactor::F_1_1,
    };
    // 库的缺省是质量 ≥90 时自动用 4:4:4；这里显式设定采样因子。
    encoder.set_sampling_factor(sampling);
    if let Some(metadata) = metadata {
        write_jpeg_metadata(&mut encoder, metadata)?;
    }
    encoder
        .encode(pixels, w, h, JpegColorType::Rgb)
        .map_err(|error| Error::Encode(format!("JPEG 编码失败：{error}")))?;
    Ok(out)
}

fn write_jpeg_metadata(
    encoder: &mut JpegEncoder<&mut Vec<u8>>,
    metadata: &OutputMetadata,
) -> Result<(), Error> {
    if let Some(exif) = &metadata.exif {
        let mut payload = jpeg::EXIF_PREFIX.to_vec();
        payload.extend_from_slice(exif);
        add_jpeg_segment(encoder, 1, payload, "EXIF")?;
    }
    if let Some(xmp) = &metadata.xmp {
        let mut payload = jpeg::XMP_PREFIX.to_vec();
        payload.extend_from_slice(xmp);
        add_jpeg_segment(encoder, 1, payload, "XMP")?;
    }
    if let Some(icc) = &metadata.icc {
        const MAX_CHUNK: usize = 65535 - 2 - 14;
        let chunks: Vec<&[u8]> = icc.chunks(MAX_CHUNK).collect();
        if chunks.is_empty() || chunks.len() > 255 {
            return Err(Error::Encode("ICC 配置过大或为空".to_string()));
        }
        let total = u8::try_from(chunks.len())
            .map_err(|_| Error::Encode("ICC 配置分块过多".to_string()))?;
        for (index, chunk) in chunks.iter().enumerate() {
            let seq = u8::try_from(index + 1)
                .map_err(|_| Error::Encode("ICC 分块序号溢出".to_string()))?;
            let mut payload = jpeg::ICC_PREFIX.to_vec();
            payload.push(seq);
            payload.push(total);
            payload.extend_from_slice(chunk);
            add_jpeg_segment(encoder, 2, payload, "ICC")?;
        }
    }
    if let Some(iptc) = &metadata.iptc {
        let mut payload = jpeg::IPTC_PREFIX.to_vec();
        payload.extend_from_slice(iptc);
        add_jpeg_segment(encoder, 13, payload, "IPTC")?;
    }
    Ok(())
}

fn add_jpeg_segment(
    encoder: &mut JpegEncoder<&mut Vec<u8>>,
    segment: u8,
    payload: Vec<u8>,
    what: &str,
) -> Result<(), Error> {
    encoder
        .add_app_segment(segment, payload)
        .map_err(|error| Error::Encode(format!("{what} 段写入失败：{error}")))
}

/// 把 RGB8 像素编码成有损 WebP，可选写入元数据。
///
/// `quality` 越界、像素长度不符时返回 [`Error::Encode`]；单边超过 16383 像素
/// 返回 [`Error::Unsupported`]（WebP 格式上限）。元数据里 ICC 写进 `ICCP` 块，
/// EXIF 写进 `EXIF` 块（原样 TIFF 字节），XMP 写进 `XMP ` 块；IPTC 不写。
///
/// 对外接受 1 到 100；由于 `image-webp` 在内部质量 100 时码率会异常膨胀，实际
/// 传给库的 `lossy_quality` 上限为 99（见函数内注释）。
pub fn encode_webp(
    pixels: &[u8],
    width: u32,
    height: u32,
    options: WebpOptions,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    if !options.lossless && !(1..=100).contains(&options.quality) {
        return Err(Error::Encode(format!(
            "WebP 质量必须在 1 到 100 之间：{}",
            options.quality
        )));
    }
    validate_pixels(pixels, width, height, "WebP")?;
    if width > 16383 || height > 16383 {
        return Err(Error::Unsupported(format!(
            "WebP 单边不能超过 16383 像素：{width}×{height}"
        )));
    }
    let mut out = Vec::new();
    let mut encoder = WebPEncoder::new(&mut out);
    let mut params = EncoderParams::default();
    // 无损走 VP8L（use_lossy = false）；有损时 image-webp 的内部量化索引在 100 时码率骤增
    // （2.67 MP 母版上约 0.769 字节/像素，超过验收上限 0.63）；内部 99 档为 0.517 字节/像素
    // 且 PSNR 反而略高。对外仍接受 1 到 100，100 映射到内部 99。
    params.use_lossy = !options.lossless;
    params.lossy_quality = options.quality.min(99);
    encoder.set_params(params);
    if let Some(metadata) = metadata {
        if let Some(icc) = &metadata.icc {
            encoder.set_icc_profile(icc.clone());
        }
        if let Some(exif) = &metadata.exif {
            encoder.set_exif_metadata(exif.clone());
        }
        if let Some(xmp) = &metadata.xmp {
            encoder.set_xmp_metadata(xmp.clone());
        }
    }
    encoder
        .encode(pixels, width, height, WebPColorType::Rgb8)
        .map_err(|error| Error::Encode(format!("WebP 编码失败：{error}")))?;
    Ok(out)
}

/// 把 RGB8 像素存成 8 位 RGB PNG（CLI 的 `probe --save-png` 与目检用）。
///
/// 尺寸为零或像素长度不等于 `width × height × 3` 时返回 [`Error::Encode`]。
pub fn encode_png(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
    validate_pixels(pixels, width, height, "PNG")?;
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| Error::Encode(format!("PNG 文件头写入失败：{error}")))?;
        writer
            .write_image_data(pixels)
            .map_err(|error| Error::Encode(format!("PNG 像素写入失败：{error}")))?;
    }
    Ok(out)
}

pub(super) fn validate_pixels(
    pixels: &[u8],
    width: u32,
    height: u32,
    what: &str,
) -> Result<(), Error> {
    if width == 0 || height == 0 {
        return Err(Error::Encode(format!("{what} 宽高不能为零")));
    }
    let w = usize::try_from(width).map_err(|_| Error::Encode(format!("{what} 宽度溢出")))?;
    let h = usize::try_from(height).map_err(|_| Error::Encode(format!("{what} 高度溢出")))?;
    let expected = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(|| Error::Encode(format!("{what} 像素数量溢出")))?;
    if pixels.len() != expected {
        return Err(Error::Encode(format!(
            "{what} 像素长度 {} 与 {width}×{height}×3 不符",
            pixels.len()
        )));
    }
    Ok(())
}
