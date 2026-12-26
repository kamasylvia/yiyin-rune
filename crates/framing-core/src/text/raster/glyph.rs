//! 字形掩码的取用、缓存、位置取整、合成，以及合成粗体的轮廓描边与降级路线。

mod bold;
mod fallback;

use std::collections::HashMap;
use std::sync::Arc;

use crate::error::Error;
use crate::font::{FontBook, FontSource, GlyphMask, OutlineCommand, SystemFonts};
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

/// 字形轮廓命令的收集器：把字体单位坐标按字号缩放，`skew` 非 0 时做伪斜体错切
///（`x' = x + skew × y`，与 `bold::path_from_commands` 在 y 向下坐标里的 −0.25 约定一致）。
struct CommandSink {
    commands: Vec<OutlineCommand>,
    scale: f64,
    skew: f64,
}

impl CommandSink {
    fn point(&self, x: f32, y: f32) -> (f64, f64) {
        let scaled_y = f64::from(y) * self.scale;
        (f64::from(x) * self.scale + self.skew * scaled_y, scaled_y)
    }
}

impl ttf_parser::OutlineBuilder for CommandSink {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.point(x, y);
        self.commands.push(OutlineCommand::MoveTo(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.point(x, y);
        self.commands.push(OutlineCommand::LineTo(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.point(x1, y1);
        let (x, y) = self.point(x, y);
        self.commands.push(OutlineCommand::QuadTo(x1, y1, x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.point(x1, y1);
        let (x2, y2) = self.point(x2, y2);
        let (x, y) = self.point(x, y);
        self.commands
            .push(OutlineCommand::CurveTo(x1, y1, x2, y2, x, y));
    }

    fn close(&mut self) {
        self.commands.push(OutlineCommand::Close);
    }
}

/// 字形字体的数据来源：文件字节（可能带集合序号）或系统索引里的字面。
#[derive(Debug)]
enum GlyphSource {
    Data {
        bytes: Vec<u8>,
        index: u32,
    },
    System {
        fonts: Arc<SystemFonts>,
        id: fontdb::ID,
    },
}

/// 已创建的字形字体：按（来源、字号）建一次、复用多次；轮廓与掩码都走纯 Rust 路径。
pub struct GlyphFont {
    size: f64,
    source: GlyphSource,
}

impl std::fmt::Debug for GlyphFont {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("GlyphFont")
    }
}

impl GlyphFont {
    /// 按来源与字号创建字形字体；字体数据无效、或系统来源在 `system` 里找不到时返回 `None`。
    ///
    /// `system` 是系统字体索引：[`FontSource::System`] 按 PostScript 名在里面找字面
    /// （不复制字体文件字节，查询时经索引借数据）；[`FontSource::Data`] 的字节被拷一份进字体对象。
    pub fn new(source: FontSource<'_>, size: f64, system: &Arc<SystemFonts>) -> Option<Self> {
        match source {
            FontSource::System(name) => {
                let id = system.face_id(name)?;
                let fonts = Arc::clone(system);
                let font = Self {
                    size,
                    source: GlyphSource::System { fonts, id },
                };
                // 建一次解析一次，无效数据直接返回 None。
                font.with_face(|_, _| ())?;
                Some(font)
            }
            FontSource::Data(bytes) => Self::from_data(bytes, 0, size),
        }
    }

    /// 按字体字节与集合序号创建（字体簿里非系统字面的内部入口）；数据无效返回 `None`。
    pub(crate) fn from_data(bytes: &[u8], index: u32, size: f64) -> Option<Self> {
        ttf_parser::Face::parse(bytes, index).ok()?;
        Some(Self {
            size,
            source: GlyphSource::Data {
                bytes: bytes.to_vec(),
                index,
            },
        })
    }

    fn with_face<T>(&self, f: impl FnOnce(&ttf_parser::Face<'_>, f64) -> T) -> Option<T> {
        match &self.source {
            GlyphSource::Data { bytes, index } => {
                let face = ttf_parser::Face::parse(bytes, *index).ok()?;
                let scale = self.size / f64::from(face.units_per_em());
                Some(f(&face, scale))
            }
            GlyphSource::System { fonts, id } => fonts
                .with_face_data(*id, |data, index| {
                    let face = ttf_parser::Face::parse(data, index).ok()?;
                    let scale = self.size / f64::from(face.units_per_em());
                    Some(f(&face, scale))
                })
                .flatten(),
        }
    }

    /// 取字形轮廓命令（坐标已按字号缩放、y 向上，曲线不拉直）；
    /// `skew` 非 0 时先对每个点做伪斜体错切 `x + skew × y`。
    /// 字形没有轮廓时返回空命令表；字体解析失败时返回 `None`。
    pub fn outline(&self, gid: u16, skew: f64) -> Option<Vec<OutlineCommand>> {
        self.with_face(|face, scale| {
            let mut sink = CommandSink {
                commands: Vec::new(),
                scale,
                skew,
            };
            let _ = face.outline_glyph(ttf_parser::GlyphId(gid), &mut sink);
            sink.commands
        })
    }

    /// 取字形小位图掩码：轮廓错切后加亚像素偏移 (`sub_x`、`sub_y`，横向落点已由调用方
    /// 按 1/4 像素量化、纵向基线取整) 交给光栅器出 8 位覆盖率；没有墨迹时返回 `None`。
    /// 不做 hinting。
    pub fn mask(&self, gid: u16, sub_x: f64, sub_y: f64, skew: f64) -> Option<GlyphMask> {
        let commands = self.outline(gid, skew)?;
        let path = bold::path_from_commands(&commands)?;
        bold::rasterize_paths(&path, None, sub_x, sub_y)
    }
}

/// 跨图层复用的字形缓存：字形字体对象与字形掩码各按自己的键只取一次。
#[derive(Debug)]
pub(crate) struct GlyphCache {
    fonts: HashMap<FontKey, Option<GlyphFont>>,
    masks: HashMap<MaskKey, Option<GlyphMask>>,
    system: Arc<SystemFonts>,
}

type FontMap = HashMap<FontKey, Option<GlyphFont>>;

fn font_from<'m>(
    fonts: &'m mut FontMap,
    system: &Arc<SystemFonts>,
    glyph: &PositionedGlyph<'_>,
) -> Option<&'m GlyphFont> {
    use std::collections::hash_map::Entry;
    let key = FontKey::new(glyph);
    match fonts.entry(key) {
        Entry::Occupied(entry) => entry.into_mut().as_ref(),
        Entry::Vacant(entry) => {
            let font = if glyph.face.system {
                GlyphFont::new(
                    FontSource::System(glyph.face.postscript_name.as_str()),
                    f64::from(glyph.size),
                    system,
                )
            } else {
                GlyphFont::from_data(
                    glyph.face.data.as_slice(),
                    glyph.face.index,
                    f64::from(glyph.size),
                )
            };
            entry.insert(font).as_ref()
        }
    }
}

fn regular_mask_from(
    fonts: &mut FontMap,
    system: &Arc<SystemFonts>,
    glyph: &PositionedGlyph<'_>,
    sub_x: f64,
    sub_y: f64,
) -> Option<GlyphMask> {
    let skew = if glyph.style.skew { 0.25 } else { 0.0 };
    if let Some(font) = font_from(fonts, system, glyph)
        && let Some(mask) = font.mask(glyph.gid, sub_x, sub_y, skew)
    {
        return Some(mask);
    }
    fallback::mask(glyph.face, glyph.gid, glyph.size, glyph.style, sub_x, sub_y)
}

fn bold_mask_from(
    fonts: &mut FontMap,
    system: &Arc<SystemFonts>,
    glyph: &PositionedGlyph<'_>,
    sub_x: f64,
    sub_y: f64,
) -> Option<GlyphMask> {
    let skew_value = if glyph.style.skew { 0.25 } else { 0.0 };
    if let Some(font) = font_from(fonts, system, glyph)
        && let Some(commands) = font.outline(glyph.gid, skew_value)
    {
        return bold::mask_from_commands(&commands, glyph.size, sub_x, sub_y);
    }
    fallback::mask(glyph.face, glyph.gid, glyph.size, glyph.style, sub_x, sub_y)
}

impl GlyphCache {
    pub(crate) fn new(system: Arc<SystemFonts>) -> Self {
        Self {
            fonts: HashMap::new(),
            masks: HashMap::new(),
            system,
        }
    }

    fn mask(&mut self, glyph: &PositionedGlyph<'_>, sub_x: f64, sub_y: f64) -> Option<&GlyphMask> {
        use std::collections::hash_map::Entry;
        let key = MaskKey::new(glyph, sub_x, sub_y);
        match self.masks.entry(key) {
            Entry::Occupied(entry) => entry.into_mut().as_ref(),
            Entry::Vacant(entry) => {
                // masks 的 entry 与 fonts 字段是不同字段，可同时可变借用。
                let computed = if glyph.style.synthetic_bold {
                    bold_mask_from(&mut self.fonts, &self.system, glyph, sub_x, sub_y)
                } else {
                    regular_mask_from(&mut self.fonts, &self.system, glyph, sub_x, sub_y)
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
    mask: &GlyphMask,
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

/// 画一个文本段（比例 1）：解析颜色，逐字形取掩码、查表并合成。
#[cfg(test)]
pub(crate) fn draw_text_segment(
    cache: &mut GlyphCache,
    book: &FontBook,
    segment: &TextSegment,
    canvas: &mut Canvas,
) -> Result<(), Error> {
    draw_text_segment_scaled(cache, book, segment, canvas, 1.0)
}

/// 按比例画一个文本段：基线、水平落点与字号都乘 `scale` 后重新取掩码。
pub(crate) fn draw_text_segment_scaled(
    cache: &mut GlyphCache,
    book: &FontBook,
    segment: &TextSegment,
    canvas: &mut Canvas,
    scale: f64,
) -> Result<(), Error> {
    let color = gamma::parse_color(&segment.color)?;
    let table = gamma::table(gamma::select_table(color.r, color.g, color.b))
        .ok_or_else(|| Error::invalid_data("预混合表档号越界"))?;
    let premultiplied = PremultipliedColor::new(color);
    let baseline_y = baseline(segment.y * scale);
    for_each_glyph(book, &segment.font, &segment.value, |event| {
        if let GlyphVisit::Glyph(glyph) = event {
            let position = (segment.x + f64::from(glyph.x)) * scale;
            let (ix, sub_x) = phase(position);
            let sub_y = 0.0;
            let scaled = PositionedGlyph {
                face: glyph.face,
                style: glyph.style,
                gid: glyph.gid,
                size: scaled_size(glyph.size, scale),
                x: glyph.x,
                x_offset: glyph.x_offset,
                origin: glyph.origin,
                run_index: glyph.run_index,
            };
            if let Some(mask) = cache.mask(&scaled, sub_x, sub_y) {
                composite_mask(canvas, mask, ix, baseline_y, premultiplied, table);
            }
        }
    });
    Ok(())
}

/// 把字号乘比例；`scale` 为 1 时结果与输入逐位相同。
#[expect(
    clippy::cast_possible_truncation,
    reason = "字号按比例缩放后作为 f32 交给字形缓存，预览比例下的精度损失可接受"
)]
fn scaled_size(size: f32, scale: f64) -> f32 {
    (f64::from(size) * scale) as f32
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
        FontBook::load(&dir, &crate::font::SystemFonts::empty())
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
        let mut cache = GlyphCache::new(std::sync::Arc::new(crate::font::SystemFonts::empty()));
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
        let mask = GlyphMask {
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
        let system = std::sync::Arc::new(crate::font::SystemFonts::empty());
        assert!(regular_mask_from(&mut fonts, &system, &regular, 0.0, 0.0).is_none());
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
        assert!(bold_mask_from(&mut fonts, &system, &bold, 0.0, 0.0).is_none());
    }

    #[test]
    fn data_and_system_sources_give_same_outline() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        let mut system = crate::font::SystemFonts::empty();
        system.load_dir(&dir);
        let system = std::sync::Arc::new(system);
        let bytes = std::fs::read(dir.join("FrederickatheGreat.ttf")).expect("读内置字体");
        let parsed = ttf_parser::Face::parse(&bytes, 0).expect("可解析");
        let gid = parsed.glyph_index('H').expect("H 有字形").0;
        let via_data =
            GlyphFont::new(FontSource::Data(&bytes), 24.0, &system).expect("文件来源字体");
        let via_system = GlyphFont::new(
            FontSource::System("FrederickatheGreat-Regular"),
            24.0,
            &system,
        )
        .expect("系统来源字体");
        for skew in [0.0, 0.25] {
            assert_eq!(
                via_data.outline(gid, skew),
                via_system.outline(gid, skew),
                "skew {skew} 时两来源轮廓应相同"
            );
        }
        assert!(GlyphFont::new(FontSource::Data(b"not a font"), 20.0, &system).is_none());
        assert!(GlyphFont::new(FontSource::System("NoSuchFont-XYZ"), 20.0, &system).is_none());
    }
}
