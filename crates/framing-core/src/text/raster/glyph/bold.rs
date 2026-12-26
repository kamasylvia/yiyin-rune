//! 合成粗体：字形轮廓命令 → tiny-skia 路径（描边仍由 tiny-skia 生成）→ zeno 填充出覆盖率 → 小位图掩码。

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, PathSegment, PathStroker, Stroke};
use zeno::PathBuilder as ZenoPathBuilder;

use crate::font::glyph::bold_stroke_ratio;
use crate::font::{GlyphMask, OutlineCommand};

/// 把 tiny-skia 路径转成 zeno 命令表（坐标不变，仍是 y 向下）。
fn zeno_commands(path: &Path) -> Vec<zeno::Command> {
    let mut commands: Vec<zeno::Command> = Vec::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                commands.move_to([point.x, point.y]);
            }
            PathSegment::LineTo(point) => {
                commands.line_to([point.x, point.y]);
            }
            PathSegment::QuadTo(control, end) => {
                commands.quad_to([control.x, control.y], [end.x, end.y]);
            }
            PathSegment::CubicTo(first, second, end) => {
                commands.curve_to([first.x, first.y], [second.x, second.y], [end.x, end.y]);
            }
            PathSegment::Close => {
                commands.close();
            }
        }
    }
    commands
}

/// 覆盖率的 src-over 合成（白色填充叠在已有覆盖率上，与两次填充同一画面的合成约定一致）。
#[expect(
    clippy::cast_possible_truncation,
    reason = "合成公式结果落在 0..=255，+127 后整除 255 不越界"
)]
fn over_alpha(dst: u8, src: u8) -> u8 {
    let src = u32::from(src);
    let dst = u32::from(dst);
    ((src * 255 + dst * (255 - src) + 127) / 255) as u8
}

/// 图标/字形路径光栅化的通用尺寸与偏移辅助。
#[expect(
    clippy::cast_possible_truncation,
    reason = "字形路径坐标在有限范围内，floor/ceil 后转 i32 与 u32 在画布允许范围内"
)]
pub(super) fn rasterize_paths(
    original: &Path,
    stroke: Option<&Path>,
    sub_x: f64,
    sub_y: f64,
) -> Option<GlyphMask> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for path in std::iter::once(original).chain(stroke) {
        let bounds = path.bounds();
        if bounds.width() <= 0.0 && bounds.height() <= 0.0 {
            continue;
        }
        min_x = min_x.min(bounds.left());
        min_y = min_y.min(bounds.top());
        max_x = max_x.max(bounds.right());
        max_y = max_y.max(bounds.bottom());
    }
    // tiny-skia 的 Path 由有限坐标构成，Rect::bounds 也保证各边有限；只有全部路径都
    // 被跳过时四个初值仍是无穷。
    if !min_x.is_finite() {
        return None;
    }
    let shifted_left = min_x + sub_x as f32;
    let shifted_top = min_y + sub_y as f32;
    let shifted_right = max_x + sub_x as f32;
    let shifted_bottom = max_y + sub_y as f32;
    let left_i = shifted_left.floor() as i32;
    let top_i = shifted_top.floor() as i32;
    let right_i = shifted_right.ceil() as i32;
    let bottom_i = shifted_bottom.ceil() as i32;
    let left = left_i.checked_sub(1)?;
    let top = top_i.checked_sub(1)?;
    let width_i = right_i.checked_sub(left_i)?.checked_add(2)?;
    let height_i = bottom_i.checked_sub(top_i)?.checked_add(2)?;
    let width = u32::try_from(width_i).ok()?;
    let height = u32::try_from(height_i).ok()?;
    let width_usize = usize::try_from(width).ok()?;
    let height_usize = usize::try_from(height).ok()?;
    let pixel_count = width_usize.checked_mul(height_usize)?;
    // 病态坐标（如 1e9 量级）会在分配前拒绝：字形小位图远小于此上限。
    const MAX_PIXELS: usize = 64_000_000;
    if pixel_count > MAX_PIXELS {
        return None;
    }
    // zeno 解析面积抗锯齿出 8 位覆盖率；填充路径与描边路径各渲染一遍按 src-over 合成
    //（两条路径分开填，避免重叠区 winding 互相抵消）。平移把路径落点对到小位图坐标。
    let mut luma = vec![0_u8; pixel_count];
    for path in std::iter::once(original).chain(stroke) {
        let commands = zeno_commands(path);
        let mut coverage = vec![0_u8; pixel_count];
        let mut mask = zeno::Mask::new(&commands);
        mask.size(width, height);
        mask.transform(Some(zeno::Transform::new(
            1.0,
            0.0,
            0.0,
            1.0,
            sub_x as f32 - left as f32,
            sub_y as f32 - top as f32,
        )));
        mask.render_into(&mut coverage, None);
        for (dst, src) in luma.iter_mut().zip(&coverage) {
            *dst = over_alpha(*dst, *src);
        }
    }
    if !luma.iter().any(|&value| value > 0) {
        return None;
    }
    Some(GlyphMask {
        left,
        top,
        width,
        height,
        luma,
    })
}

/// 把轮廓命令转成 tiny-skia 路径，按 Skia 的 sink 规则跳过重复点。
///
/// 坐标取 `(x, −y)`（y 向下）；命令坐标已按字号缩放（见 `GlyphFont::outline`）。
#[expect(
    clippy::cast_possible_truncation,
    reason = "轮廓坐标是 f64，tiny-skia 路径只支持 f32；转换后由 tiny-skia 做光栅化"
)]
pub(super) fn path_from_commands(commands: &[OutlineCommand]) -> Option<Path> {
    let mut builder = PathBuilder::new();
    let mut started = false;
    let mut current = (0.0_f64, 0.0_f64);
    let going_to = |builder: &mut PathBuilder,
                    started: &mut bool,
                    current: &mut (f64, f64),
                    target: (f64, f64)| {
        if !*started {
            *started = true;
            builder.move_to(current.0 as f32, -(current.1 as f32));
        }
        *current = target;
    };
    for command in commands {
        match *command {
            OutlineCommand::MoveTo(x, y) => {
                started = false;
                current = (x, y);
            }
            OutlineCommand::LineTo(x, y) => {
                if current != (x, y) {
                    going_to(&mut builder, &mut started, &mut current, (x, y));
                    builder.line_to(x as f32, -(y as f32));
                }
            }
            OutlineCommand::QuadTo(x1, y1, x, y) => {
                if current != (x1, y1) || current != (x, y) {
                    going_to(&mut builder, &mut started, &mut current, (x, y));
                    builder.quad_to(x1 as f32, -(y1 as f32), x as f32, -(y as f32));
                }
            }
            OutlineCommand::CurveTo(x1, y1, x2, y2, x, y) => {
                if current != (x1, y1) || current != (x2, y2) || current != (x, y) {
                    going_to(&mut builder, &mut started, &mut current, (x, y));
                    builder.cubic_to(
                        x1 as f32,
                        -(y1 as f32),
                        x2 as f32,
                        -(y2 as f32),
                        x as f32,
                        -(y as f32),
                    );
                }
            }
            OutlineCommand::Close => {
                if started {
                    builder.close();
                }
            }
        }
    }
    builder.finish()
}

/// 从轮廓命令生成合成粗体的填充路径与描边路径。
///
/// 填充路径就是 `path_from_commands` 的结果（y 向下坐标里带 −0.25 错切）；描边路径是
/// 对这条带错切的轮廓本身按 `size × bold_stroke_ratio(size)` 描边，斜接上限 4、平头、
/// 斜接连接。
///
/// 顺序依据 Skia m112：`SkScalerContext_mac_ct.cpp` 第 131–134 行 `computeMatrices`
/// 把含 `fPreSkewX` 的 `skTransform` 交给系统文字框架，第 648–676 行 `generatePath` 用它
/// 调 `CTFontCreatePathForGlyph`，所以交出的路径已经带错切；`SkScalerContext.cpp`
/// 第 746–797 行 `internalGetPath` 在描边时先乘 `getMatrixFrom2x2` 的逆矩阵转到只含字号
/// 的用户空间、描边、再乘回去，而第 801–805 行 `getMatrixFrom2x2` 只含设备矩阵
/// `fPost2x2`、不含 `fPreSkewX`。因此描边作用在带错切的轮廓上。
fn bold_paths(commands: &[OutlineCommand], size: f32) -> Option<(Path, Path)> {
    let path = path_from_commands(commands)?;
    let stroke = Stroke {
        width: size * bold_stroke_ratio(size),
        miter_limit: 4.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        dash: None,
    };
    let stroked = PathStroker::new().stroke(&path, &stroke, 1.0)?;
    Some((path, stroked))
}

/// 用字形轮廓命令生成合成粗体掩码：描边加填充。
pub(super) fn mask_from_commands(
    commands: &[OutlineCommand],
    size: f32,
    sub_x: f64,
    sub_y: f64,
) -> Option<GlyphMask> {
    let (fill, stroked) = bold_paths(commands, size)?;
    rasterize_paths(&fill, Some(&stroked), sub_x, sub_y)
}

#[cfg(test)]
mod tests {
    use tiny_skia::Transform;

    use super::*;

    #[test]
    fn commands_to_path_skips_duplicate_points_and_closes() {
        let commands = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(0.0, 0.0),
            OutlineCommand::LineTo(8.0, 0.0),
            OutlineCommand::QuadTo(12.0, 0.0, 12.0, 4.0),
            OutlineCommand::CurveTo(12.0, 8.0, 8.0, 12.0, 4.0, 12.0),
            OutlineCommand::Close,
            OutlineCommand::MoveTo(20.0, 20.0),
            OutlineCommand::Close,
        ];
        let path = path_from_commands(&commands).expect("应能建成路径");
        let bounds = path.bounds();
        assert!(bounds.width() > 0.0);
        assert!(bounds.height() > 0.0);
        assert!(path_from_commands(&[]).is_none());
        assert!(path_from_commands(&[OutlineCommand::MoveTo(1.0, 1.0)]).is_none());
    }

    #[test]
    fn command_edge_branches() {
        // 没有先 MoveTo 时，LineTo 先补 moveTo 当前点（原点）。
        let implicit = [
            OutlineCommand::LineTo(5.0, 5.0),
            OutlineCommand::LineTo(10.0, 5.0),
            OutlineCommand::Close,
        ];
        assert!(path_from_commands(&implicit).is_some());
        // 控制点与目标点都与当前点相同，Quad/Curve 都跳过。
        let degenerate = [
            OutlineCommand::MoveTo(1.0, 1.0),
            OutlineCommand::QuadTo(1.0, 1.0, 1.0, 1.0),
            OutlineCommand::CurveTo(1.0, 1.0, 1.0, 1.0, 1.0, 1.0),
            OutlineCommand::LineTo(6.0, 1.0),
            OutlineCommand::Close,
        ];
        assert!(path_from_commands(&degenerate).is_some());
        // 前两个点与当前点相同、只有终点不同的 CurveTo。
        let curve_end_only = [
            OutlineCommand::MoveTo(2.0, 2.0),
            OutlineCommand::CurveTo(2.0, 2.0, 2.0, 2.0, 8.0, 6.0),
            OutlineCommand::Close,
        ];
        assert!(path_from_commands(&curve_end_only).is_some());
        // 退化直线本身没有填充面积，但合成粗体描边会画出细条。
        let line_only = [
            OutlineCommand::MoveTo(2.0, 0.0),
            OutlineCommand::LineTo(2.0, 10.0),
            OutlineCommand::Close,
        ];
        assert!(mask_from_commands(&line_only, 20.0, 0.0, 0.0).is_some());
        let dot_only = [
            OutlineCommand::MoveTo(1.0, 1.0),
            OutlineCommand::LineTo(1.0, 1.0),
        ];
        assert!(mask_from_commands(&dot_only, 20.0, 0.0, 0.0).is_none());
    }

    #[test]
    fn mask_from_commands_plain_and_skewed() {
        let commands = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(16.0, 0.0),
            OutlineCommand::LineTo(16.0, 12.0),
            OutlineCommand::LineTo(0.0, 12.0),
            OutlineCommand::Close,
        ];
        let plain = mask_from_commands(&commands, 20.0, 0.0, 0.0).expect("直体应有掩码");
        assert!(plain.luma.iter().any(|&value| value > 0));
        let skewed_cmds = skewed_commands(&commands);
        let skewed = mask_from_commands(&skewed_cmds, 20.0, 0.25, 0.0).expect("错切应有掩码");
        assert!(skewed.luma.iter().any(|&value| value > 0));
        assert!(mask_from_commands(&[], 20.0, 0.0, 0.0).is_none());
    }

    /// 直立矩形轮廓：坐标已按字号缩放、y 向上（如 `GlyphFont::outline` 给出的约定）。
    fn upright_commands() -> Vec<OutlineCommand> {
        vec![
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(20.0, 0.0),
            OutlineCommand::LineTo(20.0, 40.0),
            OutlineCommand::LineTo(0.0, 40.0),
            OutlineCommand::Close,
        ]
    }

    /// 按错切关系造出的斜体轮廓：每个点的 x 换成 x + 0.25×y，y 不变。
    fn skewed_commands(commands: &[OutlineCommand]) -> Vec<OutlineCommand> {
        let map = |x: f64, y: f64| (x + 0.25 * y, y);
        commands
            .iter()
            .map(|command| match *command {
                OutlineCommand::MoveTo(x, y) => {
                    let (x, y) = map(x, y);
                    OutlineCommand::MoveTo(x, y)
                }
                OutlineCommand::LineTo(x, y) => {
                    let (x, y) = map(x, y);
                    OutlineCommand::LineTo(x, y)
                }
                OutlineCommand::QuadTo(x1, y1, x, y) => {
                    let (x1, y1) = map(x1, y1);
                    let (x, y) = map(x, y);
                    OutlineCommand::QuadTo(x1, y1, x, y)
                }
                OutlineCommand::CurveTo(x1, y1, x2, y2, x, y) => {
                    let (x1, y1) = map(x1, y1);
                    let (x2, y2) = map(x2, y2);
                    let (x, y) = map(x, y);
                    OutlineCommand::CurveTo(x1, y1, x2, y2, x, y)
                }
                OutlineCommand::Close => OutlineCommand::Close,
            })
            .collect()
    }

    fn assert_bounds_close(actual: tiny_skia::Rect, expected: tiny_skia::Rect, message: &str) {
        const TOLERANCE: f32 = 1e-4;
        for (name, a, b) in [
            ("left", actual.left(), expected.left()),
            ("top", actual.top(), expected.top()),
            ("right", actual.right(), expected.right()),
            ("bottom", actual.bottom(), expected.bottom()),
        ] {
            assert!(
                (a - b).abs() <= TOLERANCE,
                "{message}：{name} 实际 {a}，期望 {b}"
            );
        }
    }

    fn stroke_spec(size: f32) -> Stroke {
        Stroke {
            width: size * bold_stroke_ratio(size),
            miter_limit: 4.0,
            line_cap: LineCap::Butt,
            line_join: LineJoin::Miter,
            dash: None,
        }
    }

    #[test]
    fn platform_skew_relation_matches_path_from_commands() {
        let upright = upright_commands();
        let skewed = skewed_commands(&upright);
        let upright_path = path_from_commands(&upright).expect("直体轮廓");
        let skewed_path = path_from_commands(&skewed).expect("斜体轮廓");
        let expected = upright_path
            .transform(Transform::from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0))
            .expect("变换后有效")
            .bounds();
        assert_bounds_close(skewed_path.bounds(), expected, "斜体轮廓");
    }

    #[test]
    fn bold_stroke_strokes_the_skewed_outline() {
        let upright = upright_commands();
        let skewed = skewed_commands(&upright);
        // 线宽随字号增大；字号 800 时描边宽 25 像素，顺序写反的包围盒差超过 0.5 像素。
        let size = 800.0;
        let (_, stroke_path) = bold_paths(&skewed, size).expect("错切粗体路径");
        let skewed_path = path_from_commands(&skewed).expect("斜体轮廓");
        let expected = PathStroker::new()
            .stroke(&skewed_path, &stroke_spec(size), 1.0)
            .expect("斜体直接描边")
            .bounds();
        assert_bounds_close(stroke_path.bounds(), expected, "错切粗体描边");

        // 顺序写反时（先在直体描边、再乘 −0.25 错切）包围盒四边差之和超过 0.5 像素。
        let upright_path = path_from_commands(&upright).expect("直体轮廓");
        let wrong = PathStroker::new()
            .stroke(&upright_path, &stroke_spec(size), 1.0)
            .expect("直体描边")
            .transform(Transform::from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0))
            .expect("乘错切")
            .bounds();
        let delta = (wrong.left() - expected.left()).abs()
            + (wrong.right() - expected.right()).abs()
            + (wrong.top() - expected.top()).abs()
            + (wrong.bottom() - expected.bottom()).abs();
        assert!(delta > 0.5, "顺序写反会造成明显差异，实际 {delta}");
    }

    #[test]
    fn plain_stroke_matches_direct_stroke() {
        let upright = upright_commands();
        let size = 20.0;
        let (_, stroke_path) = bold_paths(&upright, size).expect("直体粗体路径");
        let upright_path = path_from_commands(&upright).expect("直体轮廓");
        let expected = PathStroker::new()
            .stroke(&upright_path, &stroke_spec(size), 1.0)
            .expect("直体描边")
            .bounds();
        assert_bounds_close(stroke_path.bounds(), expected, "直体粗体描边");
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "测试字号来自固定的探针表，传给 bold_paths 的 f32 与字形字体的 f64 同值"
    )]
    fn bold_italic_expansion_matches_electron_probe() {
        use std::path::PathBuf;
        use std::sync::Arc;

        use crate::font::book::WeightRequest;
        use crate::font::{FontBook, FontSource, SystemFonts};
        use crate::text::raster::glyph::GlyphFont;

        let font_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        let book = FontBook::load(&font_dir, &crate::font::SystemFonts::empty());
        let face = book
            .select_face("FrederickatheGreat", WeightRequest::Regular)
            .expect("内置 FrederickatheGreat 字体")
            .0;
        let expected = [
            (73.35, 'H', [1.373116_f64, 1.268173, 1.182671, 1.266376]),
            (73.35, 'I', [1.146094_f64, 1.322449, 1.216415, 1.159054]),
            (73.35, '1', [1.338561_f64, 1.467888, 1.173836, 1.178032]),
            (73.35, 'A', [2.152103_f64, 1.521576, 1.146091, 1.146095]),
            (73.35, 'N', [1.585649_f64, 1.302277, 1.220707, 1.146095]),
            (148.0, 'H', [2.770568_f64, 2.558838, 2.386299, 2.555199]),
            (148.0, 'I', [2.312500_f64, 2.668335, 2.454384, 2.338654]),
            (148.0, '1', [2.700845_f64, 2.961800, 2.368484, 2.376938]),
            (148.0, 'A', [4.342348_f64, 3.070114, 2.312500, 2.312500]),
            (148.0, 'N', [3.199401_f64, 2.627625, 2.463051, 2.312500]),
        ];
        for (size, ch, expected_row) in expected {
            let parsed = face.parsed().expect("FrederickatheGreat 可解析");
            let gid = parsed.glyph_index(ch).expect("字形存在").0;
            let font = GlyphFont::new(
                FontSource::Data(face.data.as_slice()),
                size,
                &Arc::new(SystemFonts::empty()),
            )
            .expect("创建字形字体");
            let commands = font.outline(gid, 0.25).expect("取斜体轮廓");
            let italic_bounds = path_from_commands(&commands).expect("斜体路径").bounds();
            let (fill, stroke) = bold_paths(&commands, size as f32).expect("合成粗体路径");
            let fill_bounds = fill.bounds();
            let stroke_bounds = stroke.bounds();
            let union_left = fill_bounds.left().min(stroke_bounds.left());
            let union_right = fill_bounds.right().max(stroke_bounds.right());
            let union_top = fill_bounds.top().min(stroke_bounds.top());
            let union_bottom = fill_bounds.bottom().max(stroke_bounds.bottom());
            let actual = [
                f64::from(italic_bounds.left() - union_left),
                f64::from(union_right - italic_bounds.right()),
                f64::from(italic_bounds.top() - union_top),
                f64::from(union_bottom - italic_bounds.bottom()),
            ];
            let delta: f64 = actual
                .iter()
                .zip(expected_row.iter())
                .map(|(actual, expected)| (actual - expected).abs())
                .sum();
            assert!(
                delta <= 0.02,
                "字号 {size} 字形 {ch}：计算值 向左 {:.6} 向右 {:.6} 向上 {:.6} 向下 {:.6}，期望 向左 {:.6} 向右 {:.6} 向上 {:.6} 向下 {:.6}，差和 {delta:.6}",
                actual[0],
                actual[1],
                actual[2],
                actual[3],
                expected_row[0],
                expected_row[1],
                expected_row[2],
                expected_row[3]
            );
        }
    }

    #[test]
    fn rasterize_paths_rejects_degenerate_and_out_of_range() {
        let mut builder = PathBuilder::new();
        builder.move_to(1.0, 1.0);
        builder.line_to(1.0, 1.0);
        let dot = builder.finish().expect("退化点路径");
        assert_eq!(dot.bounds().width(), 0.0);
        assert_eq!(dot.bounds().height(), 0.0);
        assert!(rasterize_paths(&dot, None, 0.0, 0.0).is_none());

        let horizontal = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(40.0, 0.0),
            OutlineCommand::Close,
        ];
        let line_path = path_from_commands(&horizontal).expect("水平线路径");
        assert!(rasterize_paths(&line_path, None, 0.0, 0.0).is_none());

        let wide = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(6.0e9, 0.0),
            OutlineCommand::LineTo(6.0e9, 40.0),
            OutlineCommand::LineTo(0.0, 40.0),
            OutlineCommand::Close,
        ];
        assert!(mask_from_commands(&wide, 20.0, 0.0, 0.0).is_none());

        let tall = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(40.0, 0.0),
            OutlineCommand::LineTo(40.0, 1.2e9),
            OutlineCommand::LineTo(0.0, 1.2e9),
            OutlineCommand::Close,
        ];
        assert!(mask_from_commands(&tall, 20.0, 0.0, 0.0).is_none());

        let huge = [
            OutlineCommand::MoveTo(0.0, 0.0),
            OutlineCommand::LineTo(4.0e9, 0.0),
            OutlineCommand::LineTo(4.0e9, 1.0e9),
            OutlineCommand::LineTo(0.0, 1.0e9),
            OutlineCommand::Close,
        ];
        assert!(mask_from_commands(&huge, 20.0, 0.0, 0.0).is_none());

        assert!(mask_from_commands(&upright_commands(), 0.0, 0.0, 0.0).is_none());
    }
}
