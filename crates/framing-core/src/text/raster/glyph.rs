//! 字形掩码的取用、缓存、位置取整、合成，以及合成粗体的轮廓描边与降级路线。

mod bold;
mod fallback;

use std::collections::HashMap;

use crate::error::Error;
use crate::font::FontBook;
use crate::text::layout::TextSegment;
use crate::text::measure::{GlyphVisit, PositionedGlyph, for_each_glyph};

use super::canvas::Canvas;
use super::gamma::{self, Color};

/// 横向位置取整到 1/4 像素：返回整数落点 `ix` 与亚像素相位 `sub_x`。
///
/// ```
/// use framing_core::text::raster::glyph::phase;
/// assert_eq!(phase(12.0), (12, 0.0));
/// assert_eq!(phase(12.125 + 0.74), (12, 0.75));
/// ```
#[expect(
    clippy::cast_possible_truncation,
    reason = "设备位置来自画布坐标，floor 后的整像素落点在 i32 范围内"
)]
pub fn phase(position: f64) -> (i32, f64) {
    let shifted = position + 0.125;
    let base = shifted.floor();
    let units = ((shifted - base) * 4.0).floor();
    (base as i32, (units % 4.0) / 4.0)
}

/// 纵向基线取整：`floor(y + 0.5)`。
///
/// ```
/// use framing_core::text::raster::glyph::baseline;
/// assert_eq!(baseline(10.5), 11);
/// assert_eq!(baseline(10.49), 10);
/// ```
#[expect(
    clippy::cast_possible_truncation,
    reason = "基线来自画布坐标，floor 后的整像素落点在 i32 范围内"
)]
pub fn baseline(y: f64) -> i32 {
    (y + 0.5).floor() as i32
}

/// 文字颜色预乘不透明度后的通道（每个字形再与查表掩码相乘）。
#[derive(Debug, Clone, Copy)]
struct PremultipliedColor {
    r: u8,
    g: u8,
    b: u8,
    alpha: u8,
}

impl PremultipliedColor {
    fn new(color: Color) -> Self {
        Self {
            r: premultiply(color.r, color.alpha),
            g: premultiply(color.g, color.alpha),
            b: premultiply(color.b, color.alpha),
            alpha: color.alpha,
        }
    }
}

/// 色通道与不透明度预乘：`(c × a + 127) / 255`（整除）。
#[expect(clippy::cast_possible_truncation, reason = "公式结果落在 0..=255")]
fn premultiply(channel: u8, alpha: u8) -> u8 {
    ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    face: usize,
    size_bits: u32,
    skew: bool,
}

impl FontKey {
    fn new(glyph: &PositionedGlyph<'_>) -> Self {
        Self {
            face: std::ptr::from_ref(glyph.face) as usize,
            size_bits: glyph.size.to_bits(),
            skew: glyph.style.skew,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct MaskKey {
    face: usize,
    size_bits: u32,
    gid: u16,
    sub_x_bits: u64,
    sub_y_bits: u64,
    skew: bool,
    synthetic_bold: bool,
}

impl MaskKey {
    fn new(glyph: &PositionedGlyph<'_>, sub_x: f64, sub_y: f64) -> Self {
        Self {
            face: std::ptr::from_ref(glyph.face) as usize,
            size_bits: glyph.size.to_bits(),
            gid: glyph.gid,
            sub_x_bits: sub_x.to_bits(),
            sub_y_bits: sub_y.to_bits(),
            skew: glyph.style.skew,
            synthetic_bold: glyph.style.synthetic_bold,
        }
    }
}

/// 跨图层复用的字形缓存：平台字体对象与字形掩码各按自己的键只取一次。
#[derive(Debug)]
pub(crate) struct GlyphCache {
    fonts: HashMap<FontKey, Option<yiyin_platform::GlyphFont>>,
    masks: HashMap<MaskKey, Option<yiyin_platform::GlyphMask>>,
}

type FontMap = HashMap<FontKey, Option<yiyin_platform::GlyphFont>>;

fn font_from<'m>(
    fonts: &'m mut FontMap,
    glyph: &PositionedGlyph<'_>,
) -> Option<&'m yiyin_platform::GlyphFont> {
    use std::collections::hash_map::Entry;
    let key = FontKey::new(glyph);
    match fonts.entry(key) {
        Entry::Occupied(entry) => entry.into_mut().as_ref(),
        Entry::Vacant(entry) => {
            let source = if glyph.face.system {
                yiyin_platform::FontSource::System(glyph.face.postscript_name.as_str())
            } else {
                yiyin_platform::FontSource::Data(glyph.face.data.as_slice())
            };
            let font = yiyin_platform::GlyphFont::new(source, f64::from(glyph.size));
            entry.insert(font).as_ref()
        }
    }
}

fn regular_mask_from(
    fonts: &mut FontMap,
    glyph: &PositionedGlyph<'_>,
    sub_x: f64,
    sub_y: f64,
) -> Option<yiyin_platform::GlyphMask> {
    let skew = if glyph.style.skew { 0.25 } else { 0.0 };
    if let Some(font) = font_from(fonts, glyph)
        && let Some(mask) = font.mask(glyph.gid, sub_x, sub_y, skew)
    {
        return Some(mask);
    }
    fallback::mask(glyph.face, glyph.gid, glyph.size, glyph.style, sub_x, sub_y)
}

fn bold_mask_from(
    fonts: &mut FontMap,
    glyph: &PositionedGlyph<'_>,
    sub_x: f64,
    sub_y: f64,
) -> Option<yiyin_platform::GlyphMask> {
    let skew_value = if glyph.style.skew { 0.25 } else { 0.0 };
    if let Some(font) = font_from(fonts, glyph)
        && let Some(commands) = font.outline(glyph.gid, skew_value)
    {
        return bold::mask_from_commands(&commands, glyph.size, sub_x, sub_y);
    }
    fallback::mask(glyph.face, glyph.gid, glyph.size, glyph.style, sub_x, sub_y)
}

impl GlyphCache {
    pub(crate) fn new() -> Self {
        Self {
            fonts: HashMap::new(),
            masks: HashMap::new(),
        }
    }

    fn mask(
        &mut self,
        glyph: &PositionedGlyph<'_>,
        sub_x: f64,
        sub_y: f64,
    ) -> Option<&yiyin_platform::GlyphMask> {
        use std::collections::hash_map::Entry;
        let key = MaskKey::new(glyph, sub_x, sub_y);
        match self.masks.entry(key) {
            Entry::Occupied(entry) => entry.into_mut().as_ref(),
            Entry::Vacant(entry) => {
                // masks 的 entry 与 fonts 字段是不同字段，可同时可变借用。
                let computed = if glyph.style.synthetic_bold {
                    bold_mask_from(&mut self.fonts, glyph, sub_x, sub_y)
                } else {
                    regular_mask_from(&mut self.fonts, glyph, sub_x, sub_y)
                };
                entry.insert(computed).as_ref()
            }
        }
    }
}

/// 按段颜色与查表把字形掩码预乘并合成到画布。
#[expect(
    clippy::cast_possible_truncation,
    reason = "预乘公式与查表结果都落在 0..=255"
)]
fn composite_mask(
    canvas: &mut Canvas,
    mask: &yiyin_platform::GlyphMask,
    ix: i32,
    iy: i32,
    color: PremultipliedColor,
    table: &[u8; 256],
) {
    let pixel_count = (mask.width as usize).saturating_mul(mask.height as usize);
    if mask.luma.len() != pixel_count {
        return;
    }
    let mut source = Vec::with_capacity(pixel_count * 4);
    for &luma in &mask.luma {
        let mapped = u32::from(table[usize::from(luma)]);
        let alpha = (u32::from(color.alpha) * mapped + 127) / 255;
        let red = (u32::from(color.r) * mapped + 127) / 255;
        let green = (u32::from(color.g) * mapped + 127) / 255;
        let blue = (u32::from(color.b) * mapped + 127) / 255;
        source.extend_from_slice(&[red as u8, green as u8, blue as u8, alpha as u8]);
    }
    canvas.composite(
        ix + mask.left,
        iy + mask.top,
        mask.width,
        mask.height,
        &source,
    );
}

/// 画一个文本段：解析颜色，逐字形取掩码、查表并合成。
pub(crate) fn draw_text_segment(
    cache: &mut GlyphCache,
    book: &FontBook,
    segment: &TextSegment,
    canvas: &mut Canvas,
) -> Result<(), Error> {
    let color = gamma::parse_color(&segment.color)?;
    let table = gamma::table(gamma::select_table(color.r, color.g, color.b))
        .ok_or_else(|| Error::invalid_data("预混合表档号越界"))?;
    let premultiplied = PremultipliedColor::new(color);
    let baseline_y = baseline(segment.y);
    for_each_glyph(book, &segment.font, &segment.value, |event| {
        if let GlyphVisit::Glyph(glyph) = event {
            let position = segment.x + f64::from(glyph.x);
            let (ix, sub_x) = phase(position);
            let sub_y = 0.0;
            if let Some(mask) = cache.mask(&glyph, sub_x, sub_y) {
                composite_mask(canvas, mask, ix, baseline_y, premultiplied, table);
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::font::book::FontData;
    use crate::font::book::WeightRequest;
    use crate::font::glyph::GlyphStyle;
    use crate::text::layout::SegmentType;

    fn test_book() -> FontBook {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        FontBook::load(&dir)
    }

    fn text_segment(value: &str, font: &str, color: &str) -> TextSegment {
        TextSegment {
            kind: SegmentType::Text,
            value: value.to_string(),
            src: String::new(),
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            font: font.to_string(),
            color: color.to_string(),
        }
    }

    #[test]
    fn draw_text_segment_covers_bold_skew_and_invalid_color() {
        let book = test_book();
        let mut cache = GlyphCache::new();
        let mut canvas = Canvas::new(80, 40).expect("画布");
        let both = text_segment("m", "bold italic 20px FrederickatheGreat", "#ffffff");
        draw_text_segment(&mut cache, &book, &both, &mut canvas).expect("合成粗体加斜体可画");
        assert!(
            canvas
                .to_rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0)
        );
        draw_text_segment(&mut cache, &book, &both, &mut canvas).expect("缓存命中可画");
        let bad = text_segment("m", "20px FrederickatheGreat", "not-a-color");
        assert!(draw_text_segment(&mut cache, &book, &bad, &mut canvas).is_err());
    }

    #[test]
    fn composite_mask_skips_mismatched_luma() {
        let mut canvas = Canvas::new(2, 2).expect("画布");
        let mask = yiyin_platform::GlyphMask {
            left: 0,
            top: 0,
            width: 1,
            height: 1,
            luma: vec![255, 255],
        };
        let color = PremultipliedColor::new(Color {
            r: 255,
            g: 255,
            b: 255,
            alpha: 255,
        });
        let table = gamma::table(0).expect("表");
        composite_mask(&mut canvas, &mask, 0, 0, color, table);
        assert!(canvas.to_rgba().iter().all(|&byte| byte == 0));
    }

    #[test]
    fn mask_sources_fall_back_when_font_creation_fails() {
        let mut book = FontBook::empty();
        book.insert_font(
            "Bad",
            400,
            FontData {
                bytes: vec![],
                index: 0,
            },
        );
        let face = book
            .select_face("Bad", WeightRequest::Regular)
            .expect("空字面仍可选中")
            .0;
        let regular = PositionedGlyph {
            face: &face,
            style: GlyphStyle {
                synthetic_bold: false,
                skew: false,
            },
            gid: 1,
            size: 20.0,
            x: 0.0,
            x_offset: 0.0,
            origin: 0.0,
            run_index: 0,
        };
        let mut fonts = FontMap::new();
        assert!(regular_mask_from(&mut fonts, &regular, 0.0, 0.0).is_none());
        let bold = PositionedGlyph {
            face: &face,
            style: GlyphStyle {
                synthetic_bold: true,
                skew: false,
            },
            gid: 1,
            size: 20.0,
            x: 0.0,
            x_offset: 0.0,
            origin: 0.0,
            run_index: 0,
        };
        assert!(bold_mask_from(&mut fonts, &bold, 0.0, 0.0).is_none());
    }
}
