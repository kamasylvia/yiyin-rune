//! 字形轮廓与墨迹框：取轮廓、合成粗体（描边）、合成斜体（错切），输出控制点框。

use tiny_skia::{LineCap, LineJoin, PathBuilder, PathStroker, Stroke, Transform};
use ttf_parser::{GlyphId, OutlineBuilder};

use super::book::Face;

/// 合成斜体的错切系数：`x' = x + (-0.25) × y`。
const SYNTHETIC_ITALIC_SKEW: f32 = -0.25;

/// 字形的合成样式：是否叠合成粗体、是否叠合成斜体。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GlyphStyle {
    pub(crate) synthetic_bold: bool,
    pub(crate) skew: bool,
}

/// 字形墨迹框（像素、基线相对、y 向下）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct InkBox {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl InkBox {
    pub(crate) fn width(self) -> f32 {
        self.right - self.left
    }

    pub(crate) fn height(self) -> f32 {
        self.bottom - self.top
    }
}

pub(crate) struct OutlineSink<'a> {
    pub(crate) builder: &'a mut PathBuilder,
    pub(crate) scale: f32,
}

impl OutlineBuilder for OutlineSink<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.builder.move_to(x * self.scale, -y * self.scale);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.builder.line_to(x * self.scale, -y * self.scale);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.builder.quad_to(
            x1 * self.scale,
            -y1 * self.scale,
            x * self.scale,
            -y * self.scale,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.builder.cubic_to(
            x1 * self.scale,
            -y1 * self.scale,
            x2 * self.scale,
            -y2 * self.scale,
            x * self.scale,
            -y * self.scale,
        );
    }

    fn close(&mut self) {
        self.builder.close();
    }
}

/// 合成粗体的描边宽度相对字号的系数。
///
/// 字号 9 以下取 1/24，36 以上取 1/32，中间线性。
pub(crate) fn bold_stroke_ratio(size: f32) -> f32 {
    if size <= 9.0 {
        1.0 / 24.0
    } else if size >= 36.0 {
        1.0 / 32.0
    } else {
        1.0 / 24.0 + (size - 9.0) * (1.0 / 32.0 - 1.0 / 24.0) / 27.0
    }
}

/// 取一个字形的墨迹框；没有轮廓或框为空时返回 `None`。
///
/// 坐标缩放到 `size` 像素，合成粗体先按 `size × k` 描边（斜接、限制 4、平头），
/// 合成斜体再错切 `-0.25`，框取路径控制点的包围盒。
pub(crate) fn glyph_bounds(face: &Face, gid: u16, size: f32, style: GlyphStyle) -> Option<InkBox> {
    let parsed = face.parsed()?;
    let scale = size / f32::from(parsed.units_per_em());
    let mut builder = PathBuilder::new();
    {
        let mut sink = OutlineSink {
            builder: &mut builder,
            scale,
        };
        parsed.outline_glyph(GlyphId(gid), &mut sink)?;
    }
    let path = builder.finish()?;
    let path = if style.synthetic_bold {
        let stroke = Stroke {
            width: size * bold_stroke_ratio(size),
            miter_limit: 4.0,
            line_cap: LineCap::Butt,
            line_join: LineJoin::Miter,
            dash: None,
        };
        PathStroker::new().stroke(&path, &stroke, 1.0)?
    } else {
        path
    };
    let path = if style.skew {
        path.transform(Transform::from_row(
            1.0,
            0.0,
            SYNTHETIC_ITALIC_SKEW,
            1.0,
            0.0,
            0.0,
        ))?
    } else {
        path
    };
    let bounds = path.bounds();
    let non_empty = (bounds.width() > 0.0) & (bounds.height() > 0.0);
    non_empty.then_some(InkBox {
        left: bounds.left(),
        top: bounds.top(),
        right: bounds.right(),
        bottom: bounds.bottom(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::font::book::{FontBook, WeightRequest};

    fn book() -> FontBook {
        FontBook::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
            &crate::font::SystemFonts::empty(),
        )
    }

    #[test]
    fn bold_stroke_ratio_has_three_regions() {
        assert_eq!(bold_stroke_ratio(8.0), 1.0 / 24.0);
        assert_eq!(bold_stroke_ratio(9.0), 1.0 / 24.0);
        assert_eq!(bold_stroke_ratio(36.0), 1.0 / 32.0);
        assert_eq!(bold_stroke_ratio(40.0), 1.0 / 32.0);
        let mid = bold_stroke_ratio(20.0);
        assert!(mid > 1.0 / 32.0);
        assert!(mid < 1.0 / 24.0);
    }

    #[test]
    fn glyph_bounds_covers_synthetic_bold_skew_and_missing_outlines() {
        let book = book();
        let (face, _) = book
            .select_face("FrederickatheGreat", WeightRequest::Regular)
            .expect("内置字体");
        let parsed = face.parsed().expect("内置字体可解析");
        let m = parsed.glyph_index('m').expect("m 有字形").0;
        let plain_style = GlyphStyle {
            synthetic_bold: false,
            skew: false,
        };
        for size in [8.0_f32, 20.0, 60.0] {
            let plain = glyph_bounds(&face, m, size, plain_style);
            assert!(plain.is_some());
            let bold = glyph_bounds(
                &face,
                m,
                size,
                GlyphStyle {
                    synthetic_bold: true,
                    skew: false,
                },
            );
            assert!(bold.is_some());
            let skewed = glyph_bounds(
                &face,
                m,
                size,
                GlyphStyle {
                    synthetic_bold: false,
                    skew: true,
                },
            );
            assert!(skewed.is_some());
            let both = glyph_bounds(
                &face,
                m,
                size,
                GlyphStyle {
                    synthetic_bold: true,
                    skew: true,
                },
            );
            assert!(both.is_some());
        }
        let space = parsed.glyph_index(' ').expect("空格有字形").0;
        assert!(glyph_bounds(&face, space, 20.0, plain_style).is_none());
        let bad = Face {
            data: Vec::new(),
            index: 0,
            family: String::new(),
            postscript_name: String::new(),
            weight: 400,
            weight_trait: 0.0,
            known: false,
            bold_trait: false,
            italic_trait: false,
            system: false,
        };
        assert!(glyph_bounds(&bad, 0, 20.0, plain_style).is_none());
    }
}
