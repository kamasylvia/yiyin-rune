//! 文字图层的栅格化：把 T6b 的图层几何画成非预乘 RGBA8888 的透明底图。
//!
//! 文本段按字形掩码（macOS 走 CoreGraphics 平台接口，其他平台走纯 Rust 降级路线）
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
            glyphs: glyph::GlyphCache::new(),
        }
    }

    /// 把一个文字图层画成透明底、非预乘 RGBA 的图。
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
        let mut canvas = Canvas::new(layer.w, canvas_height)
            .ok_or_else(|| Error::invalid_data("画布尺寸过大"))?;
        for segment in &layer.segments {
            match segment.kind {
                SegmentType::Text => {
                    glyph::draw_text_segment(&mut self.glyphs, self.book, segment, &mut canvas)?;
                }
                SegmentType::Img => draw_icon_segment(segment, &mut canvas, read_logo)?,
            }
        }
        Ok(RasterImage {
            width: layer.w,
            height: canvas_height,
            pixels: canvas.to_rgba(),
        })
    }
}

/// 画一个图标段：读 SVG、按映射与裁剪光栅化后直接合成（图标段不查预混合表）。
fn draw_icon_segment(
    segment: &TextSegment,
    canvas: &mut Canvas,
    read_logo: &dyn Fn(&str) -> Option<String>,
) -> Result<(), Error> {
    let svg = read_logo(&segment.src)
        .ok_or_else(|| Error::invalid_data(format!("无法读取图标：{}", segment.src)))?;
    let patch = icon::render_icon(&svg, segment.x, segment.y, segment.w, segment.h)?;
    canvas.composite(
        patch.left,
        patch.top,
        patch.width,
        patch.height,
        &patch.pixels,
    );
    Ok(())
}
