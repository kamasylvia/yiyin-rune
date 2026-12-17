//! 背景尺寸计算（对应 `electron/src/modules/image-tool/index.ts` 的 `clacBgImgSize()`）。

use crate::config::Options;

use super::types::{BgSize, ResetSize};
use super::{to_u32, truthy};

/// 按重置宽高比与内容高度计算背景宽高。
///
/// 对应遗留 `clacBgImgSize()`。`reset` 是 [`reset_size`](super::reset_size) 的结果，
/// `image_width`/`image_height` 是转正后的原图尺寸。
///
/// `content_height` 为 `Some(h)` 且 `h != 0` 时走遗留 `:565-568` 分支（按指定高度
/// 等比换算宽度）；`None` 或 `Some(0)` 对应遗留参数为假值的 `:569-574` 分支，
/// 以原图高度与 `reset.reset_h` 的较大值作为起始高度。两个分支之后都会检查主图
/// 宽度占比：若 `image_width / resetWidth > main_img_w_rate / 100`，则先按
/// `ceil(image_width / rate)` 扩宽，再按 `ceil(resetWidth / whRate)` 同步扩高。
/// `main_img_w_rate` 为假值（0 或 `NaN`）时按遗留 `|| 90` 取 90。
///
/// 返回背景宽高（像素）。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::geom::{bg_size, reset_size};
///
/// let options = Options::default();
/// let reset = reset_size(3000, 3000, &options);
/// let first = bg_size(3000, 3000, reset, None, &options);
/// assert_eq!((first.w, first.h), (3334, 3334));
/// let final_bg = bg_size(3000, 3000, reset, Some(3576), &options);
/// assert_eq!((final_bg.w, final_bg.h), (3576, 3576));
/// ```
pub fn bg_size(
    image_width: u32,
    image_height: u32,
    reset: ResetSize,
    content_height: Option<u32>,
    options: &Options,
) -> BgSize {
    let image_w = f64::from(image_width);
    let image_h = f64::from(image_height);
    let mut reset_h = f64::from(reset.reset_h);
    let mut reset_w = f64::from(reset.reset_w);
    let wh_rate = reset_w / reset_h;

    match content_height {
        Some(height) if height != 0 => {
            reset_h = f64::from(height);
            reset_w = (reset_h * wh_rate).ceil();
        }
        _ => {
            let valid_height = if image_h > reset_h { image_h } else { reset_h };
            reset_h = valid_height;
            reset_w = (reset_h * wh_rate).ceil();
        }
    }

    let main_img_w_rate = if truthy(options.main_img_w_rate) {
        options.main_img_w_rate
    } else {
        90.0
    };
    let main_rate = main_img_w_rate / 100.0;
    if image_w / reset_w > main_rate {
        reset_w = (image_w / main_rate).ceil();
        reset_h = (reset_w / wh_rate).ceil();
    }

    BgSize {
        w: to_u32(reset_w),
        h: to_u32(reset_h),
    }
}
