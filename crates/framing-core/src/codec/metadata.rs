//! 写入成品的元数据。
//!
//! 成品恒带一份 sRGB 配置；原图有 EXIF 时改写 Orientation、ExifImageWidth、
//! ExifImageHeight 并保留其余标签，原图没有 EXIF 时不造。XMP 与 IPTC 从原图
//! 原样带到成品（WebP 只写 XMP，IPTC 在 WebP 里没有标准位置）。

use little_exif::exif_tag::ExifTag;
use little_exif::filetype::FileExtension;
use little_exif::metadata::Metadata;

use super::decode::DecodedImage;
use super::jpeg;
use crate::error::Error;
use crate::render::icc::SRGB_ICC;

/// 写进成品的元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputMetadata {
    /// 改写后的 EXIF TIFF 字节（从 `II*\0` 或 `MM\0*` 开始，不带 `Exif\0\0` 前缀）。
    pub exif: Option<Vec<u8>>,
    /// 成品恒带的 sRGB ICC 配置。
    pub icc: Option<Vec<u8>>,
    /// 原图的 XMP 包（不带 JPEG 的命名空间前缀）。
    pub xmp: Option<Vec<u8>>,
    /// 原图的 IPTC 负载（不带 JPEG 的 `Photoshop 3.0\0` 前缀）。
    pub iptc: Option<Vec<u8>>,
}

impl OutputMetadata {
    /// 用解码后的原图构造成品元数据：EXIF 改为方向 1 与成品的宽高，XMP、IPTC
    /// 原样带上，ICC 固定为 sRGB。
    ///
    /// EXIF 改写失败时保留原 EXIF 字节，不返回错误（与解码器容错口径一致）。
    pub fn from_decoded(image: &DecodedImage) -> Self {
        let exif = image.exif.as_deref().map(|tiff| {
            rewrite_exif(tiff, image.width, image.height).unwrap_or_else(|| tiff.to_vec())
        });
        Self {
            exif,
            icc: Some(SRGB_ICC.to_vec()),
            xmp: image.xmp.clone(),
            iptc: image.iptc.clone(),
        }
    }

    /// 只有 sRGB 配置的成品元数据（原图没有元数据时用）。
    pub fn bare() -> Self {
        Self {
            exif: None,
            icc: Some(SRGB_ICC.to_vec()),
            xmp: None,
            iptc: None,
        }
    }

    /// 直接从原图文件的字节读取元数据，供 `encode --source` 这类不需要解码源图
    /// 像素的调用方使用。
    ///
    /// EXIF 的宽高写成 `width` 与 `height`（成品的宽高）。文件头无法识别或损坏
    /// 时返回错误。
    pub fn from_original(bytes: &[u8], width: u32, height: u32) -> Result<Self, Error> {
        let header = super::decode::read_header(bytes)?;
        let exif = header
            .exif
            .as_deref()
            .map(|tiff| rewrite_exif(tiff, width, height).unwrap_or_else(|| tiff.to_vec()));
        Ok(Self {
            exif,
            icc: Some(SRGB_ICC.to_vec()),
            xmp: header.xmp,
            iptc: header.iptc,
        })
    }
}

/// 用 little_exif 改写 EXIF：方向改成 1，像素宽高改成成品尺寸，其余标签保留。
fn rewrite_exif(tiff: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let raw = tiff.strip_prefix(jpeg::EXIF_PREFIX).unwrap_or(tiff);
    let buffer = raw.to_vec();
    let mut metadata = Metadata::new_from_vec(&buffer, FileExtension::TIFF).ok()?;
    metadata.set_tag(ExifTag::Orientation(vec![1]));
    metadata.set_tag(ExifTag::ExifImageWidth(vec![width]));
    metadata.set_tag(ExifTag::ExifImageHeight(vec![height]));
    metadata.encode().ok()
}
