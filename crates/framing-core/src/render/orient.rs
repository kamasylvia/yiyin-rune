//! 按 EXIF 方向转正 RGB8 像素。
//!
//! 方向值采用 EXIF 2.32 的定义：1 为原样，2 水平镜像，3 旋转 180°，4 垂直镜像，
//! 5 主对角线转置，6 顺时针转 90°，7 副对角线转置，8 逆时针转 90°。方向 5 到 8
//! 转正后宽高互换。越界的方向按 1 处理。

/// 计算转正后的宽高。
///
/// `orientation` 越界时按 1 处理。方向 5 到 8 返回 `(height, width)`，其余返回
/// `(width, height)`。
pub fn oriented_dimensions(width: u32, height: u32, orientation: u16) -> (u32, u32) {
    if (5..=8).contains(&orientation) {
        (height, width)
    } else {
        (width, height)
    }
}

/// 按 EXIF 方向把行主序 RGB8 像素转正。
///
/// `pixels` 的长度应为 `width × height × 3`；方向 1（或越界值）直接返回原缓冲，
/// 不复制。其余方向返回新缓冲；方向 5 到 8 的结果宽高互换。长度不符时返回空缓冲
/// （调用方已做校验，这里只保证不越界访问）。
pub fn apply_orientation(
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    orientation: u16,
) -> (Vec<u8>, u32, u32) {
    if !(2..=8).contains(&orientation) {
        return (pixels, width, height);
    }
    let w = usize::try_from(width).unwrap_or(usize::MAX);
    let h = usize::try_from(height).unwrap_or(usize::MAX);
    if pixels.len() != w.saturating_mul(h).saturating_mul(3) {
        return (Vec::new(), width, height);
    }
    let (out_w, out_h) = oriented_dimensions(width, height, orientation);
    let ow = usize::try_from(out_w).unwrap_or(usize::MAX);
    let oh = usize::try_from(out_h).unwrap_or(usize::MAX);
    let mut out = vec![0u8; pixels.len()];
    for y in 0..oh {
        for x in 0..ow {
            let (sx, sy) = source_coords(x, y, w, h, orientation);
            let src = (sy * w + sx) * 3;
            let dst = (y * ow + x) * 3;
            out[dst..dst + 3].copy_from_slice(&pixels[src..src + 3]);
        }
    }
    (out, out_w, out_h)
}

fn source_coords(x: usize, y: usize, w: usize, h: usize, orientation: u16) -> (usize, usize) {
    match orientation {
        2 => (w - 1 - x, y),
        3 => (w - 1 - x, h - 1 - y),
        4 => (x, h - 1 - y),
        5 => (y, x),
        6 => (y, h - 1 - x),
        7 => (w - 1 - y, h - 1 - x),
        8 => (w - 1 - y, x),
        _ => (x, y),
    }
}
