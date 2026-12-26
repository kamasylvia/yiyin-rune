//! 用 rustybuzz 整形一个运行，并按字面类型给出前进宽度与偏移。

use rustybuzz::Direction;
use ttf_parser::GlyphId;

use crate::font::book::Face;

/// 整形出来的一个字形：字形号、前进宽度（像素）与 x 偏移（像素）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShapedGlyph {
    pub(crate) gid: u16,
    pub(crate) advance: f32,
    pub(crate) x_offset: f32,
}

/// 16.16 定点位置换成像素 float32（与参考模型的 `f32(pos / 65536)` 一致）。
#[expect(
    clippy::cast_possible_truncation,
    reason = "16.16 定点数按规格展开成双精度再舍入为像素 float32"
)]
fn fixed16_to_f32(value: i64) -> f32 {
    (value as f64 / 65536.0) as f32
}

/// 把整形器给出的字体单位位置按 `scale`（16.16 像素/em）缩放到像素。
fn scale_units(units: i32, scale: i64, upem: u16) -> f32 {
    let scaled = (i64::from(units) * scale) / i64::from(upem);
    fixed16_to_f32(scaled)
}

/// 把字体单位乘以 `scale` 再除以 `upem`，向零截断成 16.16 定点数。
fn scaled_fixed(units: i64, scale: i64, upem: u16) -> i64 {
    (units * scale) / i64::from(upem)
}

/// 已知字面的前进宽度公式（`trak`/`sbix` 两条来路），返回 16.16 定点数。
#[expect(
    clippy::cast_possible_truncation,
    reason = "按 Blink 的公式在 float32 里缩放后向零截断成 16.16 定点整数"
)]
fn known_advance(face: &Face, units: u16, size: f32, scale: i64, upem: u16) -> i64 {
    if face.uses_trak_path() {
        scaled_fixed(i64::from(units), scale, upem)
    } else {
        let width = (f64::from(units) * f64::from(size) / f64::from(upem)) as f32;
        (width * 65536.0_f32) as i64
    }
}

/// 字体缺 U+3000、整形器用空格字形顶替时是否接受。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdeographicSpace {
    /// 不算能画，留给下一个候选字面（Blink `ExtractShapeResults` 的规则）。
    RejectSubstitute,
    /// 接受空格字形顶替（兜底字体的放宽判定）。
    AcceptSubstitute,
}

/// 用与 `shape_run` 相同的设置整形一段文本，检查是否每个字素簇都能画出来。
///
/// 结果里没有 0 号字形才算能画；字体缺 U+3000 时 HarfBuzz 会用空格字形顶替，
/// 这种情况按 Blink 的做法不算能画（`ideographic_space` 为 `AcceptSubstitute` 时放宽，
/// 供兜底字体使用）。
fn renders_with(face: &Face, text: &str, ideographic_space: IdeographicSpace) -> bool {
    let Some(rb_face) = rustybuzz::Face::from_slice(&face.data, face.index) else {
        return false;
    };
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(Direction::LeftToRight);
    let shaped = rustybuzz::shape(&rb_face, &[], buffer);
    let infos = shaped.glyph_infos();
    if infos.is_empty() || infos.iter().any(|info| info.glyph_id == 0) {
        return false;
    }
    if ideographic_space == IdeographicSpace::RejectSubstitute && text == "\u{3000}" {
        let space_glyph =
            ttf_parser::Face::glyph_index(&rb_face, ' ').map_or(u32::MAX, |gid| u32::from(gid.0));
        if infos.iter().all(|info| info.glyph_id == space_glyph) {
            return false;
        }
    }
    true
}

/// 这个字面能否画出这段字素簇：整形后没有 0 号字形，且不把 U+3000 顶替成空格字形。
pub(crate) fn renders(face: &Face, text: &str) -> bool {
    renders_with(face, text, IdeographicSpace::RejectSubstitute)
}

/// 兜底字体用的放宽判定：U+3000 顶替成空格字形也接受。
pub(crate) fn renders_last_resort(face: &Face, text: &str) -> bool {
    renders_with(face, text, IdeographicSpace::AcceptSubstitute)
}

/// 整形一段文本：方向固定从左到右，不带语言与用户特性。
pub(crate) fn shape_run(face: &Face, text: &str, size: f32, scale: i64) -> Vec<ShapedGlyph> {
    let Some(rb_face) = rustybuzz::Face::from_slice(&face.data, face.index) else {
        return Vec::new();
    };
    let upem = ttf_parser::Face::units_per_em(&rb_face);
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(Direction::LeftToRight);
    let shaped = rustybuzz::shape(&rb_face, &[], buffer);
    let infos = shaped.glyph_infos();
    let positions = shaped.glyph_positions();
    let mut out = Vec::with_capacity(infos.len());
    for (info, pos) in infos.iter().zip(positions.iter()) {
        let gid = u16::try_from(info.glyph_id).unwrap_or(0);
        let x_offset = scale_units(pos.x_offset, scale, upem);
        let advance = if face.known {
            let units = rb_face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0);
            if units != 0 && pos.x_advance == 0 {
                0.0
            } else {
                // 以整形器给出的位置为准，只把整形器的缺省宽度换成 Blink 的公式值。
                let pos16 = scaled_fixed(i64::from(pos.x_advance), scale, upem);
                let shaper_default = scaled_fixed(i64::from(units), scale, upem);
                let delta = pos16 - shaper_default;
                fixed16_to_f32(known_advance(face, units, size, scale, upem) + delta)
            }
        } else {
            scale_units(pos.x_advance, scale, upem)
        };
        out.push(ShapedGlyph {
            gid,
            advance,
            x_offset,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{renders, renders_last_resort, shape_run};
    use crate::font::FontBook;
    use crate::font::book::{Face, WeightRequest};
    use crate::font::resolve::hb_scale;

    fn invalid_face() -> Face {
        Face {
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
        }
    }

    #[test]
    fn invalid_or_empty_text_never_renders_or_shapes() {
        let bad = invalid_face();
        assert!(shape_run(&bad, "A", 12.0, hb_scale(12.0)).is_empty());
        assert!(!renders(&bad, "A"));
        let book = FontBook::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
            &crate::font::system::SystemFonts::scan(),
        );
        let face = book
            .fallback_face("Helvetica", "Helvetica")
            .expect("Helvetica 是系统字体");
        assert!(!renders(&face, ""));
        assert!(renders(&face, "A"));
        assert!(!renders(&face, "ℤ"));
        assert!(renders_last_resort(&face, "A"));
        let builtin = FontBook::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
            &crate::font::system::SystemFonts::scan(),
        );
        let (fred, _) = builtin
            .select_face("FrederickatheGreat", WeightRequest::Regular)
            .expect("内置字体");
        assert!(!renders(&fred, "\u{3000}"));
        assert!(renders_last_resort(&fred, "\u{3000}"));
    }

    #[test]
    fn helvetica_av_is_narrower_than_single_glyphs_when_available() {
        let book = FontBook::load(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
            &crate::font::system::SystemFonts::scan(),
        );
        let Some(face) = book.fallback_face("Helvetica", "Helvetica") else {
            return;
        };
        let size = 100.02_f32;
        let scale = hb_scale(size);
        let mut av = 0.0_f32;
        for glyph in shape_run(&face, "AV", size, scale) {
            av += glyph.advance;
        }
        let a = shape_run(&face, "A", size, scale)
            .first()
            .map_or(0.0, |glyph| glyph.advance);
        let v = shape_run(&face, "V", size, scale)
            .first()
            .map_or(0.0, |glyph| glyph.advance);
        assert!(a > 0.0);
        assert!(v > 0.0);
        assert!(
            av < a + v,
            "Helvetica 的 AAT kern 表应保留并生效：AV={av} 单字和={}",
            a + v
        );
    }
}
