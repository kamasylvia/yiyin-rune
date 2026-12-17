//! 主图与文字定位（对应 `genBgImg()` 的 `:266-267` 与 `composite()` 的 `:358-391`）。

use crate::jsnum::math_round;

use super::to_u32;
use super::types::{BgSize, Position, TextLayer, TextPlacement};

/// 计算主图在最终背景上的位置。
///
/// 对应遗留 `genBgImg()` 的 `:266-267`：`left = round((bg.w - main.w) / 2)`，
/// `top = main_top + round((bg.h - contentHeight) / 2)`。`main_top` 是
/// [`content_height`](super::content_height) 给出的主图初始上边距。
///
/// ```
/// use framing_core::geom::{place_main, BgSize};
///
/// let position = place_main(BgSize { w: 7209, h: 4796 }, 6048, 4796, 242);
/// assert_eq!((position.left, position.top), (581, 242));
/// ```
pub fn place_main(bg: BgSize, main_width: u32, content_height: u32, main_top: u32) -> Position {
    let left = math_round((f64::from(bg.w) - f64::from(main_width)) / 2.0);
    let top = f64::from(main_top) + math_round((f64::from(bg.h) - f64::from(content_height)) / 2.0);
    Position {
        left: to_u32(left),
        top: to_u32(top),
    }
}

/// 计算各文字图层在最终背景上的位置。
///
/// 对应遗留 `composite()` 的 `:358-391`：图层从最后一层往前叠放，最后一层的
/// `top` 是 `round(bg.h - h)`，其前面每层的 `top` 是上一层的（已取整）`top` 减去
/// 当前层的 `h` 后再取整；每层的 `left` 都是 `round((bg.w - w) / 2)`。
///
/// 输入 `texts` 的 `h` 应是加过文字底部间距之后的最终高度（最后一层可能带小数），
/// 返回顺序与输入图层顺序一致。
///
/// ```
/// use framing_core::geom::{place_texts, BgSize, TextLayer};
///
/// let texts = [
///     TextLayer { w: 1333, h: 161.0 },
///     TextLayer { w: 1323, h: 247.744 },
/// ];
/// let placed = place_texts(BgSize { w: 7209, h: 4796 }, &texts);
/// assert_eq!((placed[0].left, placed[0].top), (2938, 4387));
/// assert_eq!((placed[1].left, placed[1].top), (2943, 4548));
/// ```
pub fn place_texts(bg: BgSize, texts: &[TextLayer]) -> Vec<TextPlacement> {
    let mut placed = Vec::with_capacity(texts.len());
    let mut previous_top: Option<f64> = None;
    for layer in texts.iter().rev() {
        let left = math_round((f64::from(bg.w) - f64::from(layer.w)) / 2.0);
        let top = match previous_top {
            Some(prev) => math_round(prev - layer.h),
            None => math_round(f64::from(bg.h) - layer.h),
        };
        previous_top = Some(top);
        placed.push(TextPlacement {
            left: to_u32(left),
            top: to_u32(top),
            w: layer.w,
            h: layer.h,
        });
    }
    placed.reverse();
    placed
}
