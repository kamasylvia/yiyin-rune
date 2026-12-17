//! 串联文字分段、图层排版与版面定位：输出最终每个文字图层的位置与段。

use crate::config::Config;
use crate::error::Error;
use crate::exif::model::Exif;
use crate::font::FontBook;
use crate::geom::{TextLayer, bg_size, layout, reset_size};

use super::layout::{TextSegment, create_text_img};
use super::segment::gen_text_img;

/// 最终版面中的一个文字图层。
#[derive(Debug, Clone, PartialEq)]
pub struct LayerGeometry {
    /// 图层在最终背景上的左边距（像素）。
    pub left: u32,
    /// 图层在最终背景上的上边距（像素）。
    pub top: u32,
    /// 图层宽度（像素）。
    pub w: u32,
    /// 图层高度（像素）；最后一层已加上文字底部间距。
    pub h: f64,
    /// 图层内的段列表。
    pub segments: Vec<TextSegment>,
}

/// 从配置、EXIF 与图片尺寸计算所有文字图层的最终几何。
///
/// 先用第一次估出的背景高（`bg_size(..., Some(image_height), ...).h`）把模板与字段
/// 字号缩放，再依次调用 [`gen_text_img`](super::segment::gen_text_img) 与
/// [`create_text_img`](super::layout::create_text_img) 得到每个图层的宽度、画布高与
/// 段，最后把各图层交给 [`layout`](crate::geom::layout) 计算 `left`、`top` 与
/// 最后一层加过底部间距的 `h`。没有任何图层时返回空列表。
///
/// `logo_exists` 收到完整的 `file://` 地址判断图标是否存在；`read_logo` 收到同一地址
/// 返回 SVG 文本，用于解析图标固有尺寸。
///
/// ```
/// use framing_core::config::Config;
/// use framing_core::exif::model::Exif;
/// use framing_core::font::FontBook;
/// use framing_core::text::layers::build_layers;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let layers = build_layers(&config, &Exif::default(), 3000, 3000, &book, "/logo", &|_| false, &|_| None).unwrap();
/// assert!(layers.is_empty());
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "需要配置、EXIF、图片尺寸、字体簿、图标路径与两个图标回调，逐参传递最直白"
)]
pub fn build_layers(
    config: &Config,
    exif: &Exif,
    image_width: u32,
    image_height: u32,
    book: &FontBook,
    logo_path: &str,
    logo_exists: &dyn Fn(&str) -> bool,
    read_logo: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<LayerGeometry>, Error> {
    Ok(build_layers_with_canvas(
        config,
        exif,
        image_width,
        image_height,
        book,
        logo_path,
        logo_exists,
        read_logo,
    )?
    .into_iter()
    .map(|(layer, _)| layer)
    .collect())
}

/// 与 [`build_layers`] 相同，但同时返回每层交给 `geom::layout` 的画布高。
///
/// 返回值里每项是 `(LayerGeometry, canvas_h)`；`LayerGeometry.h` 的最后一层已加上
/// 文字底部间距，而 `canvas_h` 始终是栅格化该图层时应使用的高度。
///
/// ```
/// use framing_core::config::Config;
/// use framing_core::exif::model::Exif;
/// use framing_core::font::FontBook;
/// use framing_core::text::layers::build_layers_with_canvas;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let layers = build_layers_with_canvas(&config, &Exif::default(), 3000, 3000, &book, "/logo", &|_| false, &|_| None).unwrap();
/// assert!(layers.is_empty());
/// ```
#[expect(
    clippy::too_many_arguments,
    reason = "参数与 build_layers 完全一致，便于两个入口共用同一实现"
)]
pub fn build_layers_with_canvas(
    config: &Config,
    exif: &Exif,
    image_width: u32,
    image_height: u32,
    book: &FontBook,
    logo_path: &str,
    logo_exists: &dyn Fn(&str) -> bool,
    read_logo: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<(LayerGeometry, u32)>, Error> {
    let options = &config.options;
    let reset = reset_size(image_width, image_height, options);
    let first_bg = bg_size(
        image_width,
        image_height,
        reset,
        Some(image_height),
        options,
    );
    let bg_height = f64::from(first_bg.h);

    let mut fields = config.temp_fields.clone();
    fields.extend(config.custom_temp_fields.iter().cloned());
    let plans = gen_text_img(
        exif,
        options,
        &fields,
        &config.temps,
        bg_height,
        logo_path,
        logo_exists,
    )?;

    let mut geometries = Vec::new();
    for plan in &plans {
        if let Some(geometry) = create_text_img(
            book,
            &plan.template,
            &plan.items,
            bg_height,
            options,
            read_logo,
        )? {
            geometries.push(geometry);
        }
    }
    if geometries.is_empty() {
        return Ok(Vec::new());
    }

    let text_layers: Vec<TextLayer> = geometries
        .iter()
        .map(|geometry| TextLayer {
            w: geometry.canvas_w,
            h: f64::from(geometry.canvas_h),
        })
        .collect();
    let placed = layout(image_width, image_height, options, &text_layers);
    Ok(placed
        .texts
        .into_iter()
        .zip(geometries)
        .map(|(placement, geometry)| {
            let canvas_h = geometry.canvas_h;
            (
                LayerGeometry {
                    left: placement.left,
                    top: placement.top,
                    w: placement.w,
                    h: placement.h,
                    segments: geometry.segments,
                },
                canvas_h,
            )
        })
        .collect())
}
