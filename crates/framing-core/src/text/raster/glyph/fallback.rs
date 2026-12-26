//! 字形字体路线没有墨迹（或建字体失败）时的纯 Rust 降级路线。

use tiny_skia::{LineCap, LineJoin, PathBuilder, PathStroker, Stroke, Transform};
use ttf_parser::GlyphId;

use crate::font::GlyphMask;

use crate::font::book::Face;
use crate::font::glyph::{GlyphStyle, OutlineSink, bold_stroke_ratio};

use super::bold::rasterize_paths;

/// 用 ttf-parser 轮廓与 tiny-skia 填充生成字形掩码；没有轮廓时返回 `None`。
///
/// `sub_x`、`sub_y` 已由调用方按 1/4 像素与整像素规则取整。
pub(super) fn mask(
    face: &Face,
    gid: u16,
    size: f32,
    style: GlyphStyle,
    sub_x: f64,
    sub_y: f64,
) -> Option<GlyphMask> {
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
    let skew = Transform::from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0);
    let skewed = if style.skew {
        path.clone().transform(skew)?
    } else {
        path.clone()
    };
    if !style.synthetic_bold {
        return rasterize_paths(&skewed, None, sub_x, sub_y);
    }
    let stroke = Stroke {
        width: size * bold_stroke_ratio(size),
        miter_limit: 4.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        dash: None,
    };
    // 描边作用在错切后的轮廓上：Skia m112 的 generatePath 已带错切，
    // internalGetPath 描边时只去掉设备矩阵，不去掉 fPreSkewX。
    let stroked = PathStroker::new().stroke(&skewed, &stroke, 1.0)?;
    rasterize_paths(&skewed, Some(&stroked), sub_x, sub_y)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::font::FontBook;
    use crate::font::book::WeightRequest;

    fn fredericka(book: &FontBook) -> std::sync::Arc<crate::font::book::Face> {
        book.select_face("FrederickatheGreat", WeightRequest::Regular)
            .expect("内置字体")
            .0
    }

    #[test]
    fn fallback_masks_cover_plain_bold_skew_and_empty() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        let book = FontBook::load(&dir, &crate::font::SystemFonts::empty());
        let face = fredericka(&book);
        let parsed = face.parsed().expect("可解析");
        let glyph_m = parsed.glyph_index('m').expect("m 有字形").0;
        let glyph_space = parsed.glyph_index(' ').expect("空格有字形").0;
        let plain = GlyphStyle {
            synthetic_bold: false,
            skew: false,
        };
        let plain_mask = mask(&face, glyph_m, 20.0, plain, 0.0, 0.0).expect("直体掩码");
        assert!(plain_mask.luma.iter().any(|&value| value > 0));
        let bold = GlyphStyle {
            synthetic_bold: true,
            skew: false,
        };
        let bold_mask = mask(&face, glyph_m, 20.0, bold, 0.25, 0.0).expect("合成粗体掩码");
        assert!(bold_mask.luma.iter().any(|&value| value > 0));
        let skewed = GlyphStyle {
            synthetic_bold: false,
            skew: true,
        };
        let skew_mask = mask(&face, glyph_m, 20.0, skewed, 0.0, 0.0).expect("错切掩码");
        assert!(skew_mask.luma.iter().any(|&value| value > 0));
        let both = GlyphStyle {
            synthetic_bold: true,
            skew: true,
        };
        assert!(mask(&face, glyph_m, 20.0, both, 0.0, 0.0).is_some());
        assert!(mask(&face, glyph_space, 20.0, plain, 0.0, 0.0).is_none());
        assert!(mask(&face, u16::MAX, 20.0, plain, 0.0, 0.0).is_none());
    }
}
