//! 内容高度计算（对应 `electron/src/modules/image-tool/index.ts` 的 `calcContentHeight()`）。

use crate::config::Options;

use super::types::ContentMetrics;
use super::{to_u32, truthy};

/// 计算内容高度、主图上边距与文字底部间距。
///
/// 对应遗留 `calcContentHeight()`。`bg_height` 是第一次用图片高度估出的背景高度，
/// `main_height` 是主图高度（即转正后的原图高度），`text_heights` 是各文字图层在
/// 加底部间距之前的测量高度。
///
/// 步骤与遗留一致：先按 `mini_top_bottom_margin / 100` 取上边距；`shadow_show` 为真
/// 时再与 `ceil(main_height * ((shadow || 0) / 100))` 取大值作为主图上边距，
/// 主图上下总间隔为先前的两倍。有文字图层时，主图间隔乘以 `3 / 4` 再加上
/// `text_bottom_offset = bg_height * 0.027`（不取整）；没有文字图层时不乘也不加。
/// 最终内容高度为 `ceil(textH + main_height + mainImgOffset)`。
///
/// 本函数不修改输入，也不把底部间距加到最后一层文字高度上，调用方需按遗留
/// `:627-629` 自行处理最后一层的 `h`。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::geom::content_height;
///
/// let options = Options::default();
/// let metrics = content_height(3334, 3000, &[120.0, 95.0], &options);
/// assert_eq!(metrics.text_bottom_offset, 3334.0 * 0.027);
/// assert_eq!(metrics.main_top, 180);
/// assert_eq!(metrics.content_height, 3576);
/// ```
pub fn content_height(
    bg_height: u32,
    main_height: u32,
    text_heights: &[f64],
    options: &Options,
) -> ContentMetrics {
    let bg_height = f64::from(bg_height);
    let main_height = f64::from(main_height);
    let main_img_top_offset = bg_height * (options.mini_top_bottom_margin / 100.0);
    let text_bottom_offset = bg_height * options.text_bottom_offset;

    let mut content_top = main_img_top_offset.ceil();
    let mut main_img_offset = content_top * 2.0;

    if options.shadow_show {
        let shadow = if truthy(options.shadow) {
            options.shadow
        } else {
            0.0
        };
        let shadow_height = (main_height * (shadow / 100.0)).ceil();
        content_top = content_top.max(shadow_height.ceil());
        main_img_offset = content_top * 2.0;
    }

    if !text_heights.is_empty() {
        main_img_offset *= 3.0 / 4.0;
        main_img_offset += text_bottom_offset;
    }

    let text_h = text_heights.iter().sum::<f64>();
    let content_h = (text_h + main_height + main_img_offset).ceil();

    ContentMetrics {
        content_height: to_u32(content_h),
        main_top: to_u32(content_top),
        text_bottom_offset,
    }
}
