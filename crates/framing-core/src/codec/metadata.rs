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

/// 从 TIFF IFD0 提取 XMP 包（标签 0x02BC）；没有时返回 `None`。
pub(crate) fn tiff_xmp(bytes: &[u8]) -> Option<Vec<u8>> {
    let endian = tiff_endian(bytes)?;
    if read_u16(bytes, 2, endian)? != 42 {
        return None;
    }
    let ifd0_offset = usize::try_from(read_u32(bytes, 4, endian)?).ok()?;
    let ifd0 = parse_tiff_ifd(bytes, ifd0_offset, endian)?;
    let entry = ifd0.entries.iter().find(|entry| entry.tag == 0x02BC)?;
    let (start, end) = entry_data_range(bytes, entry, endian)?;
    bytes.get(start..end).map(<[u8]>::to_vec)
}

/// 从完整 TIFF 文件截出只含 EXIF/GPS/Interop 与 IFD0 元数据的 TIFF 块。
///
/// 直接保留原文件的绝对偏移，所以 MakerNote 内部按文件起点计算的偏移仍然有效；
/// IFD0 去掉像素条带/缩略图等大块标签，但其余数据位置不动。只保留 IFD0、EXIF、
/// GPS、Interop，IFD1 及像素数据不进入 EXIF 块。
pub(crate) fn exif_from_tiff(bytes: &[u8]) -> Option<Vec<u8>> {
    let (endian, ifd0, exif, gps, interop) = tiff_exif_layout(bytes)?;
    let mut max_end = ifd0.end;
    let kept_entries: Vec<&TiffEntry> = ifd0
        .entries
        .iter()
        .filter(|entry| !is_image_data_tag(entry.tag))
        .collect();
    for entry in &kept_entries {
        if is_ifd_pointer_tag(entry.tag) {
            continue;
        }
        let (_, end) = entry_data_range(bytes, entry, endian)?;
        max_end = max_end.max(end);
    }
    for ifd in [&exif, &gps, &interop] {
        if ifd.end == 0 {
            continue;
        }
        max_end = max_end.max(ifd.end);
        for entry in &ifd.entries {
            if is_ifd_pointer_tag(entry.tag) {
                continue;
            }
            let (_, end) = entry_data_range(bytes, entry, endian)?;
            max_end = max_end.max(end);
        }
    }
    let mut out = bytes.get(..max_end)?.to_vec();
    let ifd0_offset = usize::try_from(read_u32(bytes, 4, endian)?).ok()?;
    let new_count = u16::try_from(kept_entries.len()).ok()?;
    write_u16(&mut out, ifd0_offset, new_count, endian);
    let mut pos = ifd0_offset + 2;
    for entry in &kept_entries {
        let raw = bytes.get(entry.offset..entry.offset + 12)?;
        out.get_mut(pos..pos + 12)?.copy_from_slice(raw);
        pos += 12;
    }
    write_u32(&mut out, pos, 0, endian);
    if let Some(tail) = out.get_mut(pos + 4..ifd0.end) {
        tail.fill(0);
    }
    Some(out)
}

/// 改写 EXIF：有 MakerNote 时只原地改 Orientation/ExifImageWidth/ExifImageHeight，
/// 避免重新排版让 MakerNote 的内部绝对偏移失效；没有 MakerNote 时沿用
/// little_exif 重排（可补齐缺失的宽高标签）。
fn rewrite_exif(tiff: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    if tiff_has_makernote(tiff) {
        return rewrite_exif_in_place(tiff, width, height);
    }
    let raw = tiff.strip_prefix(jpeg::EXIF_PREFIX).unwrap_or(tiff);
    let buffer = raw.to_vec();
    let mut metadata = Metadata::new_from_vec(&buffer, FileExtension::TIFF).ok()?;
    metadata.set_tag(ExifTag::Orientation(vec![1]));
    metadata.set_tag(ExifTag::ExifImageWidth(vec![width]));
    metadata.set_tag(ExifTag::ExifImageHeight(vec![height]));
    metadata.encode().ok()
}

#[derive(Clone, Copy)]
enum TiffEndian {
    Little,
    Big,
}

fn read_u16(bytes: &[u8], offset: usize, endian: TiffEndian) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;
    let pair = [raw[0], raw[1]];
    Some(match endian {
        TiffEndian::Little => u16::from_le_bytes(pair),
        TiffEndian::Big => u16::from_be_bytes(pair),
    })
}

fn read_u32(bytes: &[u8], offset: usize, endian: TiffEndian) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    let quad = [raw[0], raw[1], raw[2], raw[3]];
    Some(match endian {
        TiffEndian::Little => u32::from_le_bytes(quad),
        TiffEndian::Big => u32::from_be_bytes(quad),
    })
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16, endian: TiffEndian) {
    let raw = match endian {
        TiffEndian::Little => value.to_le_bytes(),
        TiffEndian::Big => value.to_be_bytes(),
    };
    if let Some(slot) = bytes.get_mut(offset..offset + 2) {
        slot.copy_from_slice(&raw);
    }
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32, endian: TiffEndian) {
    let raw = match endian {
        TiffEndian::Little => value.to_le_bytes(),
        TiffEndian::Big => value.to_be_bytes(),
    };
    if let Some(slot) = bytes.get_mut(offset..offset + 4) {
        slot.copy_from_slice(&raw);
    }
}

fn tiff_type_size(typ: u16) -> Option<usize> {
    match typ {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 | 16 | 17 | 18 => Some(8),
        _ => None,
    }
}

struct TiffEntry {
    offset: usize,
    tag: u16,
    typ: u16,
    count: u32,
}

struct TiffIfd {
    entries: Vec<TiffEntry>,
    end: usize,
}

fn tiff_endian(bytes: &[u8]) -> Option<TiffEndian> {
    match bytes.get(..2)? {
        b"II" => Some(TiffEndian::Little),
        b"MM" => Some(TiffEndian::Big),
        _ => None,
    }
}

fn parse_tiff_ifd(bytes: &[u8], offset: usize, endian: TiffEndian) -> Option<TiffIfd> {
    let count = usize::from(read_u16(bytes, offset, endian)?);
    let entries_end = offset.checked_add(2 + count.checked_mul(12)?)?;
    let end = entries_end.checked_add(4)?;
    if end > bytes.len() {
        return None;
    }
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let entry_offset = offset + 2 + index * 12;
        entries.push(TiffEntry {
            offset: entry_offset,
            tag: read_u16(bytes, entry_offset, endian)?,
            typ: read_u16(bytes, entry_offset + 2, endian)?,
            count: read_u32(bytes, entry_offset + 4, endian)?,
        });
    }
    Some(TiffIfd { entries, end })
}

fn entry_data_range(bytes: &[u8], entry: &TiffEntry, endian: TiffEndian) -> Option<(usize, usize)> {
    let element = tiff_type_size(entry.typ)?;
    let count = usize::try_from(entry.count).ok()?;
    let len = count.checked_mul(element)?;
    if len <= 4 {
        let start = entry.offset + 8;
        return Some((start, start.checked_add(len)?));
    }
    let start = usize::try_from(read_u32(bytes, entry.offset + 8, endian)?).ok()?;
    Some((start, start.checked_add(len)?))
}

fn inline_u32(entry: &TiffEntry, endian: TiffEndian, bytes: &[u8]) -> Option<u32> {
    if entry.count != 1 {
        return None;
    }
    match entry.typ {
        4 | 9 | 13 => read_u32(bytes, entry.offset + 8, endian),
        _ => None,
    }
}

fn tiff_exif_layout(bytes: &[u8]) -> Option<(TiffEndian, TiffIfd, TiffIfd, TiffIfd, TiffIfd)> {
    let endian = tiff_endian(bytes)?;
    if read_u16(bytes, 2, endian)? != 42 {
        return None;
    }
    let ifd0_offset = usize::try_from(read_u32(bytes, 4, endian)?).ok()?;
    let ifd0 = parse_tiff_ifd(bytes, ifd0_offset, endian)?;
    let exif_offset = usize::try_from(inline_u32(
        ifd0.entries.iter().find(|entry| entry.tag == 0x8769)?,
        endian,
        bytes,
    )?)
    .ok()?;
    let exif = parse_tiff_ifd(bytes, exif_offset, endian)?;
    let gps = ifd0
        .entries
        .iter()
        .find(|entry| entry.tag == 0x8825)
        .and_then(|entry| inline_u32(entry, endian, bytes))
        .and_then(|offset| usize::try_from(offset).ok())
        .and_then(|offset| parse_tiff_ifd(bytes, offset, endian))
        .unwrap_or(TiffIfd {
            entries: Vec::new(),
            end: 0,
        });
    let interop = exif
        .entries
        .iter()
        .find(|entry| entry.tag == 0xA005)
        .and_then(|entry| inline_u32(entry, endian, bytes))
        .and_then(|offset| usize::try_from(offset).ok())
        .and_then(|offset| parse_tiff_ifd(bytes, offset, endian))
        .unwrap_or(TiffIfd {
            entries: Vec::new(),
            end: 0,
        });
    Some((endian, ifd0, exif, gps, interop))
}

fn tiff_has_makernote(tiff: &[u8]) -> bool {
    let Some((_, _, exif, _, _)) = tiff_exif_layout(tiff) else {
        return false;
    };
    exif.entries
        .iter()
        .any(|entry| entry.tag == 0x927C && entry.count > 0)
}

fn is_image_data_tag(tag: u16) -> bool {
    matches!(
        tag,
        0x0100
            | 0x0101
            | 0x0102
            | 0x0103
            | 0x0106
            | 0x0111
            | 0x0115
            | 0x0116
            | 0x0117
            | 0x011C
            | 0x013D
            | 0x0140
            | 0x0142
            | 0x0143
            | 0x0144
            | 0x0145
            | 0x014A
            | 0x0152
            | 0x0153
            | 0x0201
            | 0x0202
            | 0x02BC
            | 0x8649
            | 0x8773
    )
}

fn is_ifd_pointer_tag(tag: u16) -> bool {
    matches!(tag, 0x8769 | 0x8825 | 0xA005)
}

fn rewrite_exif_in_place(tiff: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (endian, ifd0, exif, _, _) = tiff_exif_layout(tiff)?;
    let mut out = tiff.to_vec();
    if let Some(entry) = ifd0.entries.iter().find(|entry| entry.tag == 0x0112)
        && entry.count == 1
    {
        match entry.typ {
            3 => write_u16(&mut out, entry.offset + 8, 1, endian),
            4 | 9 | 13 => write_u32(&mut out, entry.offset + 8, 1, endian),
            _ => {}
        }
    }
    for (tag, value) in [(0xA002u16, width), (0xA003, height)] {
        if let Some(entry) = exif.entries.iter().find(|entry| entry.tag == tag)
            && entry.count == 1
        {
            match entry.typ {
                3 => {
                    if let Ok(small) = u16::try_from(value) {
                        write_u16(&mut out, entry.offset + 8, small, endian);
                    }
                }
                4 | 9 | 13 => write_u32(&mut out, entry.offset + 8, value, endian),
                _ => {}
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "单元测试失败直接报出")]
    use super::*;

    fn put_entry(bytes: &mut [u8], offset: usize, tag: u16, typ: u16, count: u32, value: u32) {
        write_u16(bytes, offset, tag, TiffEndian::Little);
        write_u16(bytes, offset + 2, typ, TiffEndian::Little);
        write_u32(bytes, offset + 4, count, TiffEndian::Little);
        write_u32(bytes, offset + 8, value, TiffEndian::Little);
    }

    fn synthetic_exif_with_makernote() -> Vec<u8> {
        let mut bytes = vec![0u8; 96];
        bytes[..2].copy_from_slice(b"II");
        write_u16(&mut bytes, 2, 42, TiffEndian::Little);
        write_u32(&mut bytes, 4, 8, TiffEndian::Little);
        write_u16(&mut bytes, 8, 2, TiffEndian::Little);
        put_entry(&mut bytes, 10, 0x0112, 3, 1, 6);
        put_entry(&mut bytes, 22, 0x8769, 4, 1, 38);
        write_u16(&mut bytes, 38, 3, TiffEndian::Little);
        put_entry(&mut bytes, 40, 0xA002, 4, 1, 100);
        put_entry(&mut bytes, 52, 0xA003, 4, 1, 50);
        put_entry(&mut bytes, 64, 0x927C, 7, 16, 80);
        bytes[80..96].copy_from_slice(b"MAKERNOTE-123456");
        bytes
    }

    #[test]
    fn in_place_rewrite_keeps_makernote_bytes_and_offsets() {
        let source = synthetic_exif_with_makernote();
        assert!(tiff_has_makernote(&source));
        let rewritten = rewrite_exif(&source, 640, 480).expect("改写 EXIF");
        assert_eq!(rewritten.len(), source.len());
        assert_eq!(&rewritten[80..96], b"MAKERNOTE-123456");
        assert_eq!(read_u16(&rewritten, 10 + 8, TiffEndian::Little), Some(1));
        assert_eq!(read_u32(&rewritten, 40 + 8, TiffEndian::Little), Some(640));
        assert_eq!(read_u32(&rewritten, 52 + 8, TiffEndian::Little), Some(480));
    }
}
