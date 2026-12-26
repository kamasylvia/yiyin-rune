//! 文字测量：按词切分、归一、整形并累加宽度与墨迹框。

use super::shape::shape_run;
use super::word::{normalize_space, word_ranges};
use crate::font::FontBook;
use crate::font::book::Face;
use crate::font::glyph::{GlyphStyle, glyph_bounds};
use crate::font::resolve::{self, Style};

/// 遍历时交给回调的一个字形及其在段内的横向起点。
pub(crate) struct PositionedGlyph<'a> {
    pub(crate) face: &'a Face,
    pub(crate) style: GlyphStyle,
    pub(crate) gid: u16,
    pub(crate) size: f32,
    pub(crate) x: f32,
    pub(crate) x_offset: f32,
    pub(crate) origin: f32,
    pub(crate) run_index: usize,
}

/// 按测量时的累加层级遍历一段文字的全部字形，返回总前进宽度。
///
/// 累加顺序与 `measure` 原有循环一致：字形位置是 `(width + origin) + x_offset`，
/// 然后 `origin += advance`、`run_width += advance`；运行结束 `word_width += run_width`；
/// 词结束 `width += word_width`，全程 float32。
/// 遍历事件：一个字形，或一个词结束（参数是该词开始前的总宽）。
pub(crate) enum GlyphVisit<'a> {
    Glyph(PositionedGlyph<'a>),
    WordEnd(f32),
}

pub(crate) fn for_each_glyph(
    book: &FontBook,
    font: &str,
    text: &str,
    mut visit: impl FnMut(GlyphVisit<'_>),
) -> f32 {
    let css = resolve::parse_font(font);
    let style = Style {
        bold: css.bold,
        italic: css.italic,
    };
    let size = css.size;
    let scale = resolve::hb_scale(size);
    let candidates = resolve::candidates(book, &css, style);
    let chars: Vec<char> = text.chars().collect();
    let mut width = 0.0_f32;
    for (start, end) in word_ranges(&chars) {
        let word = normalize_space(&chars[start..end]);
        let word_start = width;
        let mut word_width = 0.0_f32;
        for (run_index, run) in resolve::split_runs(book, &word, &candidates, style)
            .into_iter()
            .enumerate()
        {
            let glyph_style = GlyphStyle {
                synthetic_bold: run.synthetic_bold,
                skew: run.skew,
            };
            let mut origin = word_width;
            let mut run_width = 0.0_f32;
            for glyph in shape_run(&run.face, &run.text, size, scale) {
                let x = (width + origin) + glyph.x_offset;
                visit(GlyphVisit::Glyph(PositionedGlyph {
                    face: &run.face,
                    style: glyph_style,
                    gid: glyph.gid,
                    size,
                    x,
                    x_offset: glyph.x_offset,
                    origin,
                    run_index,
                }));
                origin += glyph.advance;
                run_width += glyph.advance;
            }
            word_width += run_width;
        }
        visit(GlyphVisit::WordEnd(word_start));
        width += word_width;
    }
    width
}

/// 一段文字测量出来的五个量（像素，float32）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Metrics {
    /// 累加得到的前进宽度。
    pub width: f32,
    /// 墨迹左沿：`-bounds.x`。
    pub left: f32,
    /// 墨迹右沿：`bounds.right()`。
    pub right: f32,
    /// 墨迹上沿（基线以上）：`-bounds.y`。
    pub ascent: f32,
    /// 墨迹下沿（基线以下）：`bounds.bottom()`。
    pub descent: f32,
}

/// `gfx::RectF` 的 float32 版本：按 x、y、宽、高存，右沿和下沿每次现算。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    fn right(&self) -> f32 {
        self.x + self.w
    }

    fn bottom(&self) -> f32 {
        self.y + self.h
    }

    fn offset(&mut self, dx: f32, dy: f32) {
        self.x += dx;
        self.y += dy;
    }

    fn union(&mut self, other: &Self) {
        if self.is_empty() {
            *self = *other;
        } else if !other.is_empty() {
            let rx = self.x.min(other.x);
            let ry = self.y.min(other.y);
            let rr = self.right().max(other.right());
            let rb = self.bottom().max(other.bottom());
            self.x = rx;
            self.y = ry;
            self.w = rr - rx;
            self.h = rb - ry;
        }
    }
}

/// 测量一段文字在指定 CSS font 字符串下的宽度与墨迹框。
///
/// `book` 提供字体族到字体数据的映射；未知族名会被跳过。计算逐层照 Blink：
/// 运行内累加字形宽度与墨迹框，词内合并运行，段内平移并合并各词。
///
/// ```
/// use framing_core::font::FontBook;
/// use framing_core::text::measure::measure;
/// let book = FontBook::empty();
/// let metrics = measure(&book, "12px UnknownFamily", "abc");
/// assert_eq!(metrics, Default::default());
/// ```
pub fn measure(book: &FontBook, font: &str, text: &str) -> Metrics {
    let mut bounds = RectF::default();
    let mut word_bounds = RectF::default();
    let mut run_bounds = RectF::default();
    let mut current_run: Option<usize> = None;
    let width = for_each_glyph(book, font, text, |event| match event {
        GlyphVisit::Glyph(glyph) => {
            if current_run != Some(glyph.run_index) {
                if current_run.is_some() {
                    word_bounds.union(&run_bounds);
                    run_bounds = RectF::default();
                }
                current_run = Some(glyph.run_index);
            }
            if let Some(glyph_box) = glyph_bounds(glyph.face, glyph.gid, glyph.size, glyph.style) {
                let mut glyph_rect = RectF {
                    x: glyph_box.left,
                    y: glyph_box.top,
                    w: glyph_box.width(),
                    h: glyph_box.height(),
                };
                glyph_rect.offset(glyph.x_offset, 0.0);
                glyph_rect.offset(glyph.origin, 0.0);
                run_bounds.union(&glyph_rect);
            }
        }
        GlyphVisit::WordEnd(word_start) => {
            if current_run.is_some() {
                word_bounds.union(&run_bounds);
                run_bounds = RectF::default();
                current_run = None;
            }
            word_bounds.offset(word_start, 0.0);
            bounds.union(&word_bounds);
            word_bounds = RectF::default();
        }
    });
    Metrics {
        width,
        left: -bounds.x,
        right: bounds.right(),
        ascent: -bounds.y,
        descent: bounds.bottom(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{RectF, measure};
    use crate::font::FontBook;

    fn book() -> FontBook {
        FontBook::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
            &crate::font::system::SystemFonts::scan(),
        )
    }

    #[test]
    fn neoneon_av_matches_sum_of_single_glyph_advances() {
        let book = book();
        let font = "100.02px Neoneon, PingFang SC";
        let av = measure(&book, font, "AV").width;
        let a = measure(&book, font, "A").width;
        let v = measure(&book, font, "V").width;
        assert!(a > 0.0);
        assert!(v > 0.0);
        assert_eq!(av, a + v, "Neoneon 的 kern 表应被改名，AV 不应收紧");
    }

    #[test]
    fn empty_zero_width_and_unknown_family_measure_to_zero() {
        let book = book();
        let font = "12px PingFang SC";
        assert_eq!(measure(&book, font, ""), Default::default());
        assert_eq!(
            measure(&book, font, "\u{200B}\u{FEFF}\u{00AD}"),
            Default::default()
        );
        assert_eq!(
            measure(&book, "12px UnknownFamily", "abc"),
            Default::default()
        );
        assert_eq!(
            measure(&book, "12px UnknownFamily, Missing", "abc"),
            Default::default()
        );
    }

    #[test]
    fn rect_union_matches_empty_and_nonempty_rules() {
        let rect = RectF {
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
        };
        let empty = RectF::default();
        let mut value = empty;
        value.union(&rect);
        assert_eq!(value, rect);
        value.union(&empty);
        assert_eq!(value, rect);
        let mut other = RectF {
            x: 0.0,
            y: 0.0,
            w: 2.0,
            h: 2.0,
        };
        let union = RectF {
            x: 1.0,
            y: -1.0,
            w: 3.0,
            h: 2.0,
        };
        other.union(&union);
        assert_eq!(other.x, 0.0);
        assert_eq!(other.y, -1.0);
        assert_eq!(other.right(), 4.0);
        assert_eq!(other.bottom(), 2.0);
    }
}
