//! 拼接 sfnt 字体文件与剥离老式 `kern` 表的辅助函数。

/// 允许进入拼接 sfnt 的表 tag（与平台 crate 的查询白名单一致，含 AAT 表）。
const ALLOWED_TAGS: [u32; 22] = [
    0x6865_6164, // head
    0x6868_6561, // hhea
    0x686d_7478, // hmtx
    0x6d61_7870, // maxp
    0x636d_6170, // cmap
    0x676c_7966, // glyf
    0x6c6f_6361, // loca
    0x4346_4620, // CFF
    0x4753_5542, // GSUB
    0x4750_4f53, // GPOS
    0x4744_4546, // GDEF
    0x7472_616b, // trak
    0x7362_6978, // sbix
    0x6b65_726e, // kern
    0x6b65_7278, // kerx
    0x6d6f_7278, // morx
    0x6d6f_7274, // mort
    0x616e_6b72, // ankr
    0x6665_6174, // feat
    0x7072_6f70, // prop
    0x6273_6c6e, // bsln
    0x6c63_6172, // lcar
];

/// 把平台给出的若干张表拼成一张单字面 sfnt（TrueType/OpenType 容器）。
///
/// 版本固定为 `0x00010000`，表按 tag 升序排列，校验和与搜索字段填 0，
/// 每张表的数据按 4 字节对齐补 0。没有可用表时返回 `None`。
pub(crate) fn build_sfnt(mut tables: Vec<(u32, Vec<u8>)>) -> Option<Vec<u8>> {
    tables.retain(|(tag, _)| ALLOWED_TAGS.contains(tag));
    tables.sort_by_key(|(tag, _)| *tag);
    if tables.is_empty() {
        return None;
    }
    let count = u16::try_from(tables.len()).ok()?;
    let directory_len = 12usize.checked_add(16usize.checked_mul(tables.len())?)?;
    let mut directory = Vec::with_capacity(directory_len);
    directory.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    directory.extend_from_slice(&count.to_be_bytes());
    directory.extend_from_slice(&0u16.to_be_bytes());
    directory.extend_from_slice(&0u16.to_be_bytes());
    directory.extend_from_slice(&0u16.to_be_bytes());

    let mut data = Vec::new();
    let mut records = Vec::with_capacity(tables.len());
    for (tag, bytes) in tables {
        let offset = directory_len.checked_add(data.len())?;
        let offset_u32 = u32::try_from(offset).ok()?;
        let length_u32 = u32::try_from(bytes.len()).ok()?;
        records.push((tag, offset_u32, length_u32));
        data.extend_from_slice(&bytes);
        let padding = (4 - (data.len() % 4)) % 4;
        data.extend(std::iter::repeat_n(0u8, padding));
    }
    for (tag, offset, length) in records {
        directory.extend_from_slice(&tag.to_be_bytes());
        directory.extend_from_slice(&0u32.to_be_bytes());
        directory.extend_from_slice(&offset.to_be_bytes());
        directory.extend_from_slice(&length.to_be_bytes());
    }
    directory.extend_from_slice(&data);
    Some(directory)
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// 把指定字面的表目录里的 `kern` 表 tag 改成 HarfBuzz 不认识的名字 `krnX`。
///
/// 支持单字体文件与 TTC 集合；数据不合法或下标越界时原样返回。
pub(crate) fn without_legacy_kern(mut bytes: Vec<u8>, index: u32) -> Vec<u8> {
    if bytes.get(0..4) == Some(b"ttcf") {
        let entry =
            usize::try_from(index).map_or(usize::MAX, |i| i.saturating_mul(4).saturating_add(12));
        let Some(base) = read_u32(&bytes, entry).and_then(|v| usize::try_from(v).ok()) else {
            return bytes;
        };
        if base >= bytes.len() {
            return bytes;
        }
        let Some(count) = read_u16(&bytes, base + 4) else {
            return bytes;
        };
        rename_kern(&mut bytes, base + 12, count);
        bytes
    } else {
        let Some(count) = read_u16(&bytes, 4) else {
            return bytes;
        };
        rename_kern(&mut bytes, 12, count);
        bytes
    }
}

fn rename_kern(bytes: &mut [u8], start: usize, count: u16) {
    for i in 0..usize::from(count) {
        let record = i.saturating_mul(16).saturating_add(start);
        let Some(tag) = bytes.get_mut(record..record.saturating_add(4)) else {
            continue;
        };
        if tag == b"kern" {
            tag.copy_from_slice(b"krnX");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory_tags(bytes: &[u8]) -> Vec<[u8; 4]> {
        let count = usize::from(read_u16(bytes, 4).unwrap_or(0));
        (0..count)
            .filter_map(|i| {
                let offset = 12 + i * 16;
                bytes
                    .get(offset..offset + 4)
                    .map(|tag| [tag[0], tag[1], tag[2], tag[3]])
            })
            .collect()
    }

    fn single_font_with_tags(tags: &[&[u8; 4]]) -> Vec<u8> {
        let mut bytes = vec![0u8; 12];
        bytes[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        let count = u16::try_from(tags.len()).expect("测试标签数不超过 u16");
        bytes[4..6].copy_from_slice(&count.to_be_bytes());
        for tag in tags {
            bytes.extend_from_slice(*tag);
            bytes.extend_from_slice(&[0u8; 12]);
        }
        bytes
    }

    fn ttc_with_tags(index: u32, base: u32, tags: &[&[u8; 4]]) -> Vec<u8> {
        let index_usize = usize::try_from(index).unwrap_or(0);
        let header_len = 12 + 4 * (index_usize + 1);
        let mut bytes = vec![0u8; header_len];
        bytes[0..4].copy_from_slice(b"ttcf");
        bytes[12..16].copy_from_slice(&base.to_be_bytes());
        if index != 0 {
            let entry = 12 + index_usize * 4;
            bytes[entry..entry + 4].copy_from_slice(&base.to_be_bytes());
        }
        if base as usize > bytes.len() {
            return bytes;
        }
        bytes.resize(base as usize, 0);
        bytes.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        let count = u16::try_from(tags.len()).expect("测试标签数不超过 u16");
        bytes.extend_from_slice(&count.to_be_bytes());
        bytes.extend_from_slice(&[0u8; 6]);
        for tag in tags {
            bytes.extend_from_slice(*tag);
            bytes.extend_from_slice(&[0u8; 12]);
        }
        bytes
    }

    #[test]
    fn build_sfnt_filters_sorts_and_pads_tables() {
        assert!(build_sfnt(Vec::new()).is_none());
        assert!(build_sfnt(vec![(0x7878_7878, vec![1, 2])]).is_none());
        let bytes = build_sfnt(vec![
            (0x6865_6164, vec![1, 2, 3]),
            (0x7878_7878, vec![9]),
            (0x636d_6170, vec![4]),
        ])
        .expect("有可用表");
        assert_eq!(bytes.len(), 52);
        assert_eq!(read_u16(&bytes, 4), Some(2));
        assert_eq!(directory_tags(&bytes), vec![*b"cmap", *b"head"]);
        assert_eq!(read_u32(&bytes, 12 + 8), Some(44));
        assert_eq!(read_u32(&bytes, 12 + 12), Some(1));
        assert_eq!(read_u32(&bytes, 28 + 8), Some(48));
        assert_eq!(read_u32(&bytes, 28 + 12), Some(3));
        assert_eq!(&bytes[44..48], &[4, 0, 0, 0]);
        assert_eq!(&bytes[48..52], &[1, 2, 3, 0]);
        assert_eq!(read_u16(&bytes[..1], 0), None);
        assert_eq!(read_u32(&bytes[..3], 0), None);
    }

    #[test]
    fn without_legacy_kern_renames_single_font_and_ttc() {
        let mut single = single_font_with_tags(&[b"head", b"kern"]);
        single = without_legacy_kern(single, 0);
        assert_eq!(directory_tags(&single), vec![*b"head", *b"krnX"]);

        let mut ttc = ttc_with_tags(0, 16, &[b"kern", b"hhea"]);
        ttc = without_legacy_kern(ttc, 0);
        let count = usize::from(read_u16(&ttc, 20).unwrap_or(0));
        assert_eq!(count, 2);
        assert_eq!(&ttc[28..32], b"krnX");
        assert_eq!(&ttc[44..48], b"hhea");
    }

    #[test]
    fn without_legacy_kern_handles_truncated_ttc_header() {
        let mut bytes = vec![0u8; 16];
        bytes[0..4].copy_from_slice(b"ttcf");
        bytes[12..16].copy_from_slice(&15u32.to_be_bytes());
        assert_eq!(without_legacy_kern(bytes.clone(), 0), bytes);
    }

    #[test]
    fn without_legacy_kern_leaves_malformed_input_untouched() {
        let malformed = b"abcd".to_vec();
        assert_eq!(without_legacy_kern(malformed.clone(), 0), malformed);
        let short_ttc = b"ttcf".to_vec();
        assert_eq!(without_legacy_kern(short_ttc.clone(), 0), short_ttc);
        let bad_base = ttc_with_tags(0, 0xFFFF, &[b"kern"]);
        assert_eq!(without_legacy_kern(bad_base.clone(), 0), bad_base);
        let oob_index = ttc_with_tags(1, 16, &[b"kern"]);
        assert_eq!(without_legacy_kern(oob_index.clone(), 9), oob_index);
        let mut huge_index = single_font_with_tags(&[b"kern"]);
        huge_index = without_legacy_kern(huge_index, u32::MAX);
        assert_eq!(directory_tags(&huge_index), vec![*b"krnX"]);
    }
}
