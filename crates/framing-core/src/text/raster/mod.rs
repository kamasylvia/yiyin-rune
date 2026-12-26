//! 文字图层的栅格化：把 T6b 的图层几何画成非预乘 RGBA8888 的透明底图。
//!
//! 文本段按字形掩码（纯 Rust 轮廓路线，其他平台同一路径）
//! 查预混合表后逐字形合成，图标段按 SVG 映射与根视口裁剪后直接合成。

pub mod canvas;
pub mod gamma;
pub mod glyph;
pub mod icon;

use crate::error::Error;
use crate::font::FontBook;
use crate::text::layers::LayerGeometry;
use crate::text::layout::{SegmentType, TextSegment};

use canvas::Canvas;

/// 一个栅格化后的文字图层：非预乘 RGBA8888（行主序）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterImage {
    /// 宽度（像素），等于图层宽度。
    pub width: u32,
    /// 高度（像素），等于图层画布高。
    pub height: u32,
    /// 非预乘 RGBA 像素字节，长度 `width × height × 4`。
    pub pixels: Vec<u8>,
}

impl RasterImage {
    /// 把非预乘 RGBA 像素编码成 8 位 RGBA PNG。
    ///
    /// ```
    /// use framing_core::text::raster::RasterImage;
    /// let image = RasterImage { width: 1, height: 1, pixels: vec![255, 0, 0, 128] };
    /// let png = image.encode_png().unwrap();
    /// assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    /// ```
    pub fn encode_png(&self) -> Result<Vec<u8>, Error> {
        canvas::encode_png(self.width, self.height, &self.pixels)
    }
}

/// 文字图层栅格化器；跨图层复用字形缓存。
#[derive(Debug)]
pub struct Rasterizer<'a> {
    book: &'a FontBook,
    glyphs: glyph::GlyphCache,
}

impl<'a> Rasterizer<'a> {
    /// 基于字体簿创建栅格化器。
    pub fn new(book: &'a FontBook) -> Self {
        Self {
            book,
            glyphs: glyph::GlyphCache::new(std::sync::Arc::clone(book.system_fonts())),
        }
    }

    /// 把一个文字图层画成透明底、非预乘 RGBA 的图（比例 1）。
    ///
    /// `canvas_height` 是 `create_text_img` 返回的画布高（不是 `LayerGeometry.h` 里
    /// 最后一层加过底部间距的值）。`read_logo` 收到图标段的文件名 `src`，返回 SVG
    /// 文本；读不到图标、SVG 无固有尺寸或解析失败、颜色串不合法时返回错误。
    ///
    /// ```
    /// use framing_core::font::FontBook;
    /// use framing_core::text::layers::LayerGeometry;
    /// use framing_core::text::raster::Rasterizer;
    /// let book = FontBook::empty();
    /// let mut rasterizer = Rasterizer::new(&book);
    /// let layer = LayerGeometry { left: 0, top: 0, w: 0, h: 0.0, segments: vec![] };
    /// let image = rasterizer.render_layer(&layer, 0, &|_| None).unwrap();
    /// assert_eq!((image.width, image.height), (0, 0));
    /// assert!(image.pixels.is_empty());
    /// ```
    pub fn render_layer(
        &mut self,
        layer: &LayerGeometry,
        canvas_height: u32,
        read_logo: &dyn Fn(&str) -> Option<String>,
    ) -> Result<RasterImage, Error> {
        self.render_layer_scaled(layer, canvas_height, read_logo, 1.0)
    }

    /// 按比例把一个文字图层重新光栅化。
    ///
    /// 画布尺寸是 `round(layer.w × scale) × round(canvas_height × scale)`；文本段的
    /// 基线、水平落点与字号乘 `scale`，图标段的位置与尺寸乘 `scale`。字形按缩放后的
    /// 字号重新取掩码。`scale` 必须为正的有限数，否则返回错误。
    ///
    /// ```
    /// use framing_core::font::FontBook;
    /// use framing_core::text::layers::LayerGeometry;
    /// use framing_core::text::raster::Rasterizer;
    /// let book = FontBook::empty();
    /// let mut rasterizer = Rasterizer::new(&book);
    /// let layer = LayerGeometry { left: 0, top: 0, w: 4, h: 0.0, segments: vec![] };
    /// let image = rasterizer.render_layer_scaled(&layer, 3, &|_| None, 0.5).unwrap();
    /// assert_eq!((image.width, image.height), (2, 2));
    /// assert!(rasterizer.render_layer_scaled(&layer, 3, &|_| None, 0.0).is_err());
    /// ```
    pub fn render_layer_scaled(
        &mut self,
        layer: &LayerGeometry,
        canvas_height: u32,
        read_logo: &dyn Fn(&str) -> Option<String>,
        scale: f64,
    ) -> Result<RasterImage, Error> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(Error::invalid_data("缩放比例必须为正的有限数"));
        }
        let width = scaled_dim(layer.w, scale, "宽度")?;
        let height = scaled_dim(canvas_height, scale, "高度")?;
        let mut canvas =
            Canvas::new(width, height).ok_or_else(|| Error::invalid_data("画布尺寸过大"))?;
        for segment in &layer.segments {
            match segment.kind {
                SegmentType::Text => glyph::draw_text_segment_scaled(
                    &mut self.glyphs,
                    self.book,
                    segment,
                    &mut canvas,
                    scale,
                )?,
                SegmentType::Img => draw_icon_segment(segment, &mut canvas, read_logo, scale)?,
            }
        }
        Ok(RasterImage {
            width,
            height,
            pixels: canvas.to_rgba(),
        })
    }
}

/// 把图层尺寸乘比例后四舍五入为像素数；超出 `u32` 范围返回错误。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "缩放比例为正有限数，结果校验过非负且不超过 u32 上限"
)]
fn scaled_dim(value: u32, scale: f64, what: &str) -> Result<u32, Error> {
    let scaled = (f64::from(value) * scale).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled > f64::from(u32::MAX) {
        return Err(Error::invalid_data(format!("缩放后的图层{what}超出范围")));
    }
    Ok(scaled as u32)
}

/// 画一个图标段：读 SVG、按映射与裁剪光栅化后直接合成（图标段不查预混合表）。
fn draw_icon_segment(
    segment: &TextSegment,
    canvas: &mut Canvas,
    read_logo: &dyn Fn(&str) -> Option<String>,
    scale: f64,
) -> Result<(), Error> {
    let svg = read_logo(&segment.src)
        .ok_or_else(|| Error::invalid_data(format!("无法读取图标：{}", segment.src)))?;
    let x = segment.x * scale;
    let y = segment.y * scale;
    let w = (segment.w * scale).round();
    let h = (segment.h * scale).round();
    let patch = icon::render_icon(&svg, x, y, w, h)?;
    canvas.composite(
        patch.left,
        patch.top,
        patch.width,
        patch.height,
        &patch.pixels,
    );
    Ok(())
}
