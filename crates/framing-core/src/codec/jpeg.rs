//! JPEG 标记段的读取：EXIF、XMP、IPTC、ICC 都住在 APP 段里。
//!
//! 读文件头时扫描 SOI 之后、SOS 之前的各段；写回成品时由编码器把同样的段插在
//! 它自己的 APP0（JFIF）或 APP14（Adobe）之后。各段内容的约定：
//! - EXIF 的 APP1 负载以 `Exif\0\0` 开头，后面是从 `II*\0` / `MM\0*` 开始的 TIFF；
//! - XMP 的 APP1 负载以 `http://ns.adobe.com/xap/1.0/\0` 开头；
//! - ICC 的 APP2 负载以 `ICC_PROFILE\0` 加序号与总数开始；
//! - IPTC 的 APP13 负载以 `Photoshop 3.0\0` 开头。

use crate::error::Error;

pub(crate) const EXIF_PREFIX: &[u8] = b"Exif\0\0";
pub(crate) const XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub(crate) const IPTC_PREFIX: &[u8] = b"Photoshop 3.0\0";
pub(crate) const ICC_PREFIX: &[u8] = b"ICC_PROFILE\0";

/// 从 JPEG 文件头读出的尺寸与元数据段内容（TIFF 均不带 `Exif\0\0` 前缀）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct JpegHeader {
    pub width: u32,
    pub height: u32,
    pub icc: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub xmp: Option<Vec<u8>>,
    pub iptc: Option<Vec<u8>>,
}

/// 扫描 JPEG 段的头部信息，不解码像素。
pub(crate) fn read_header(data: &[u8]) -> Result<JpegHeader, Error> {
    // 调用方先按魔数确认 FF D8 FF，这里直接扫描 SOI 之后的段。
    let mut header = JpegHeader::default();
    let mut icc_chunks: Vec<(u8, u8, Vec<u8>)> = Vec::new();
    let mut pos = 2usize;
    while pos + 1 < data.len() {
        if data[pos] != 0xFF {
            return Err(Error::Decode(format!("JPEG 标记前缺少 0xFF（偏移 {pos}）")));
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(Error::Decode("JPEG 标记被截断".to_string()));
        }
        let marker = data[pos];
        pos += 1;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if marker == 0x01 || marker == 0xD8 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let length_bytes = data
            .get(pos..pos + 2)
            .ok_or_else(|| Error::Decode("JPEG 段长度被截断".to_string()))?;
        let length = usize::from(u16::from_be_bytes([length_bytes[0], length_bytes[1]]));
        if length < 2 {
            return Err(Error::Decode("JPEG 段长度无效".to_string()));
        }
        let end = pos.saturating_add(length);
        if end > data.len() {
            return Err(Error::Decode("JPEG 段内容被截断".to_string()));
        }
        let payload = &data[pos + 2..end];
        match marker {
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                if payload.len() < 5 {
                    return Err(Error::Decode("JPEG SOF 段过短".to_string()));
                }
                let height = u32::from(u16::from_be_bytes([payload[1], payload[2]]));
                let width = u32::from(u16::from_be_bytes([payload[3], payload[4]]));
                if width == 0 || height == 0 {
                    return Err(Error::Decode("JPEG 图像尺寸为零".to_string()));
                }
                header.width = width;
                header.height = height;
            }
            0xE1 => {
                if let Some(tiff) = payload.strip_prefix(EXIF_PREFIX) {
                    if header.exif.is_none() {
                        header.exif = Some(tiff.to_vec());
                    }
                } else if let Some(xmp) = payload.strip_prefix(XMP_PREFIX) {
                    header.xmp.get_or_insert_with(|| xmp.to_vec());
                }
            }
            0xE2 => {
                if let Some(rest) = payload.strip_prefix(ICC_PREFIX)
                    && rest.len() >= 2
                {
                    icc_chunks.push((rest[0], rest[1], rest[2..].to_vec()));
                }
            }
            0xED => {
                if let Some(iptc) = payload.strip_prefix(IPTC_PREFIX) {
                    header.iptc.get_or_insert_with(|| iptc.to_vec());
                }
            }
            _ => {}
        }
        pos = end;
    }
    if header.width == 0 {
        return Err(Error::Decode("JPEG 缺少 SOF 段".to_string()));
    }
    header.icc = assemble_icc(icc_chunks);
    Ok(header)
}

fn assemble_icc(mut chunks: Vec<(u8, u8, Vec<u8>)>) -> Option<Vec<u8>> {
    let total = chunks.first().map(|chunk| chunk.1)?;
    if total == 0 || chunks.len() != usize::from(total) {
        return None;
    }
    chunks.sort_by_key(|chunk| chunk.0);
    let mut out = Vec::new();
    for (index, (seq, count, data)) in chunks.into_iter().enumerate() {
        if usize::from(seq) != index + 1 || count != total {
            return None;
        }
        out.extend_from_slice(&data);
    }
    Some(out)
}
