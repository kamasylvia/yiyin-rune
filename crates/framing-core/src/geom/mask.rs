//! 阴影遮罩几何（对应 `web/modules/image-tool/index.ts` 的 `genMainImgShadow()`）。

use crate::config::Options;

use super::types::{BgSize, MaskGeometry};
use super::{to_u32, truthy};

/// 计算阴影遮罩的画布、矩形、圆角与模糊量。
///
/// 对应渲染进程 `genMainImgShadow()` 的画布尺寸 `:25` 与遮罩几何 `:60-75`。
/// `main_width`/`main_height` 是主图（转正后的原图）尺寸，`main_top` 是主图在
/// 最终背景上的 `top`。
///
/// `rate` 在背景宽超过 10240 时为 `10240 / bg.w`，否则为 1。画布宽高为
/// `floor(bg * rate)`；`contentOffsetX = ceil((canvas.width - main.w * rate) / 2) + 1`，
/// `contentOffsetY = floor(main.top * rate)`；矩形宽高为 `floor(main * rate) - 2`。
/// `rect_x`/`rect_y` 的偏移量为假值（0）时退回阴影模糊量（未设置时为 0）；退回值保留
/// `f64` 精度，可以是小数。
/// `blur` 在 `shadow_show` 为真时为
/// `ceil(main.h * rate) * ((shadow || 6) / 100)`，否则为 0；`corner_radius` 在
/// `radius_show` 为真时为 `ceil(main.h * rate) * ((radius || 2.1) / 100)`，否则为 0。
///
/// 画布尺寸与矩形宽高为 `u32`；`rect_x`/`rect_y`、`rate`、`corner_radius`、`blur`
/// 保留 `f64` 结果。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::geom::{mask_geometry, BgSize};
///
/// let options = Options::default();
/// let mask = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &options);
/// assert_eq!((mask.canvas_width, mask.canvas_height), (7209, 4796));
/// assert_eq!((mask.rect_x, mask.rect_y), (582.0, 242.0));
/// assert_eq!((mask.rect_width, mask.rect_height), (6046, 4022));
/// assert_eq!(mask.rate, 1.0);
/// ```
pub fn mask_geometry(
    bg: BgSize,
    main_width: u32,
    main_height: u32,
    main_top: u32,
    options: &Options,
) -> MaskGeometry {
    let bg_w = f64::from(bg.w);
    let bg_h = f64::from(bg.h);
    let main_w = f64::from(main_width);
    let main_h = f64::from(main_height);

    let rate = if bg.w > 10240 { 10240.0 / bg_w } else { 1.0 };

    let canvas_width = (bg_w * rate).floor();
    let canvas_height = (bg_h * rate).floor();
    let content_offset_x = ((canvas_width - main_w * rate) / 2.0).ceil() + 1.0;
    let content_offset_y = (f64::from(main_top) * rate).floor();

    let shadow = if truthy(options.shadow) {
        options.shadow
    } else {
        6.0
    };
    let blur = if options.shadow_show {
        (main_h * rate).ceil() * (shadow / 100.0)
    } else {
        0.0
    };
    let shadow_blur = if truthy(blur) { blur } else { 0.0 };
    let rect_x = if truthy(content_offset_x) {
        content_offset_x
    } else {
        shadow_blur
    };
    let rect_y = if truthy(content_offset_y) {
        content_offset_y
    } else {
        shadow_blur
    };
    let rect_width = (main_w * rate).floor() - 2.0;
    let rect_height = (main_h * rate).floor() - 2.0;

    let radius = if truthy(options.radius) {
        options.radius
    } else {
        2.1
    };
    let corner_radius = if options.radius_show {
        (main_h * rate).ceil() * (radius / 100.0)
    } else {
        0.0
    };

    MaskGeometry {
        canvas_width: to_u32(canvas_width),
        canvas_height: to_u32(canvas_height),
        rate,
        rect_x,
        rect_y,
        rect_width: to_u32(rect_width),
        rect_height: to_u32(rect_height),
        corner_radius,
        blur,
    }
}
