//! 完整版面编排：按管线顺序串联各几何步骤。

use crate::config::Options;

use super::place::{place_main, place_texts};
use super::types::{
    BgSize, ContentMetrics, Layout, MainPlacement, MaskGeometry, ResetSize, TextLayer,
    TextPlacement,
};
use super::{bg_size, content_height, mask_geometry, reset_size};

/// 按遗留管线顺序算出整套版面几何。
///
/// 顺序与 `genWatermark()` 一致：
/// 1. [`reset_size`](super::reset_size) 按宽高比与横屏开关重置尺寸；
/// 2. 用图片高度先调一次 [`bg_size`](super::bg_size) 估出背景高度；
/// 3. 以该背景高度和输入文字测量高度调 [`content_height`](super::content_height) 得到
///    内容高度、主图初始 `top` 与文字底部间距；
/// 4. 以内容高度再调一次 [`bg_size`](super::bg_size) 得到最终背景；
/// 5. [`place_main`](super::place_main) 计算主图位置，并按遗留 `:627-629` 把文字
///    底部间距加到最后一层文字高度上；
/// 6. [`place_texts`](super::place_texts) 计算各文字图层位置；
/// 7. [`mask_geometry`](super::mask_geometry) 计算遮罩几何。
///
/// `image_width`/`image_height` 是转正后的图片尺寸；`texts` 的 `h` 是文字测量高度
/// （未加底部间距）。返回的 [`Layout`] 中最后一层文字的 `h` 已加上底部间距。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::geom::{layout, TextLayer};
///
/// let options = Options::default();
/// let texts = [
///     TextLayer { w: 774, h: 120.0 },
///     TextLayer { w: 1002, h: 95.0 },
/// ];
/// let result = layout(3000, 3000, &options, &texts);
/// assert_eq!((result.bg.w, result.bg.h), (3576, 3576));
/// assert_eq!(result.content_height, 3576);
/// assert_eq!((result.main.left, result.main.top), (288, 180));
/// assert_eq!(result.texts[1].top, 3391);
/// ```
pub fn layout(
    image_width: u32,
    image_height: u32,
    options: &Options,
    texts: &[TextLayer],
) -> Layout {
    let reset: ResetSize = reset_size(image_width, image_height, options);
    let first_bg: BgSize = bg_size(
        image_width,
        image_height,
        reset,
        Some(image_height),
        options,
    );

    let measured_heights: Vec<f64> = texts.iter().map(|layer| layer.h).collect();
    let metrics: ContentMetrics =
        content_height(first_bg.h, image_height, &measured_heights, options);

    let bg: BgSize = bg_size(
        image_width,
        image_height,
        reset,
        Some(metrics.content_height),
        options,
    );
    let main_position = place_main(bg, image_width, metrics.content_height, metrics.main_top);

    let mut final_layers: Vec<TextLayer> = texts.to_vec();
    if let Some(last) = final_layers.last_mut() {
        last.h += metrics.text_bottom_offset;
    }
    let placed_texts: Vec<TextPlacement> = place_texts(bg, &final_layers);
    let mask: MaskGeometry =
        mask_geometry(bg, image_width, image_height, main_position.top, options);

    Layout {
        reset,
        bg,
        content_height: metrics.content_height,
        main: MainPlacement {
            left: main_position.left,
            top: main_position.top,
            w: image_width,
            h: image_height,
        },
        texts: placed_texts,
        mask,
    }
}
