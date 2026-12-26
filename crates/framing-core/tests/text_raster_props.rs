//! T6c 栅格模块的性质测试：预混合表、选档、位置取整、裁剪、低精度合成与映射。

use framing_core::text::raster::canvas::Canvas;
use framing_core::text::raster::gamma::{parse_color, select_table, table};
use framing_core::text::raster::glyph::{baseline, phase};
use framing_core::text::raster::icon::{Mapping, clip_fractions};
use proptest::prelude::*;

fn premultiplied_pixel() -> impl Strategy<Value = [u8; 4]> {
    (any::<u8>(), any::<u8>(), any::<u8>(), any::<u8>())
        .prop_map(|(r, g, b, a)| [r.min(a), g.min(a), b.min(a), a])
}

proptest! {
    #[test]
    fn preblend_tables_endpoints_and_monotonic(k in 0_usize..8) {
        let values = table(k).expect("八档存在");
        prop_assert_eq!(values[0], 0);
        prop_assert_eq!(values[255], 255);
        prop_assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn select_table_stays_in_first_four_and_ignores_quadrant_inner_values(
        r in any::<u8>(), g in any::<u8>(), b in any::<u8>(),
        r2 in 64_u8..128, g2 in 64_u8..128, b2 in 64_u8..128,
    ) {
        prop_assert!(select_table(r, g, b) <= 3);
        // 同一象限内的值互换不改变表号（只取高两位决定）。
        prop_assert_eq!(select_table(r2, g, b), select_table(64, g, b));
        prop_assert_eq!(select_table(r, g2, b), select_table(r, 64, b));
        prop_assert_eq!(select_table(r, g, b2), select_table(r, g, 64));
    }

    #[test]
    fn select_table_specific_colors_and_alpha_independence(
        r in any::<u8>(), g in any::<u8>(), b in any::<u8>(),
        alpha_tenths in 0_u32..=10,
    ) {
        prop_assert_eq!(select_table(0, 0, 0), 0);
        prop_assert_eq!(select_table(255, 0, 0), 0);
        prop_assert_eq!(select_table(0, 128, 0), 1);
        prop_assert_eq!(select_table(0, 192, 0), 2);
        prop_assert_eq!(select_table(255, 255, 255), 3);
        prop_assert_eq!(select_table(255, 204, 0), 3);
        prop_assert_eq!(select_table(0, 255, 255), 2);
        prop_assert_eq!(select_table(255, 0, 255), 0);
        let alpha = f64::from(alpha_tenths) / 10.0;
        let text = format!("rgba({r}, {g}, {b}, {alpha})");
        let color = parse_color(&text).expect("生成的 rgba 应合法");
        prop_assert_eq!(select_table(color.r, color.g, color.b), select_table(r, g, b));
    }

    #[test]
    fn phase_rounds_to_quarter_and_carries(x in 0.0_f64..10_000.0) {
        let (ix, sub_x) = phase(x);
        let shifted = x + 0.125;
        let base = shifted.floor();
        prop_assert_eq!(f64::from(ix), base);
        prop_assert!(sub_x == 0.0 || sub_x == 0.25 || sub_x == 0.5 || sub_x == 0.75);
        let frac = shifted - base;
        prop_assert!(sub_x <= frac && frac < sub_x + 0.25);
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "测试输入限定在 -1000..1000，floor 后转 i32 不截断"
    )]
    fn baseline_is_floor_plus_half(y in -1000.0_f64..1000.0) {
        prop_assert_eq!(baseline(y), (y + 0.5).floor() as i32);
    }

    #[test]
    fn clip_fractions_sum_matches_quarter_rounding(f in 0.0_f64..1.0) {
        let (top, bottom) = clip_fractions(f);
        let expected_top = if f <= 0.0 { 1.0 } else { ((1.0 - f) * 4.0).round() / 4.0 };
        let expected_bottom = if f <= 0.0 { 0.0 } else { (f * 4.0).round() / 4.0 };
        prop_assert_eq!(top, expected_top);
        prop_assert_eq!(bottom, expected_bottom);
        prop_assert!((top + bottom - (expected_top + expected_bottom)).abs() < 1e-12);
        if f == 0.0 {
            prop_assert_eq!((top, bottom), (1.0, 0.0));
        }
    }

    #[test]
    fn lowp_composite_transparent_source_keeps_canvas(dst in premultiplied_pixel()) {
        let mut canvas = Canvas::new(1, 1).expect("画布");
        canvas.composite(0, 0, 1, 1, &dst);
        let before = canvas.to_rgba();
        canvas.composite(0, 0, 1, 1, &[0, 0, 0, 0]);
        prop_assert_eq!(canvas.to_rgba(), before);
    }

    #[test]
    fn lowp_composite_opaque_source_replaces_canvas(src in premultiplied_pixel()) {
        let mut src = src;
        src[3] = 255;
        let mut canvas = Canvas::new(1, 1).expect("画布");
        canvas.composite(0, 0, 1, 1, &[200, 100, 50, 200]);
        canvas.composite(0, 0, 1, 1, &src);
        let out = canvas.to_rgba();
        prop_assert_eq!(out.as_slice(), &src[..]);
    }

    #[test]
    fn lowp_composite_result_alpha_at_least_source_alpha(
        dst in premultiplied_pixel(), src in premultiplied_pixel(),
    ) {
        let mut canvas = Canvas::new(1, 1).expect("画布");
        canvas.composite(0, 0, 1, 1, &dst);
        canvas.composite(0, 0, 1, 1, &src);
        let out = canvas.to_rgba();
        prop_assert!(out[3] >= src[3]);
    }

    #[test]
    fn unpremultiply_roundtrip_at_full_alpha(pixel in premultiplied_pixel()) {
        let mut pixel = pixel;
        pixel[3] = 255;
        let mut canvas = Canvas::new(1, 1).expect("画布");
        // 全透明底上合成不透明像素，结果就是源本身。
        canvas.composite(0, 0, 1, 1, &pixel);
        let out = canvas.to_rgba();
        prop_assert_eq!(out.as_slice(), &pixel[..]);
    }

    #[test]
    fn stretch_mapping_corners(
        natural_w in 1.0_f64..5000.0, natural_h in 1.0_f64..5000.0,
        w in 1.0_f64..5000.0, h in 1.0_f64..5000.0,
    ) {
        let mapping = Mapping::stretch(natural_w, natural_h, w, h);
        prop_assert_eq!(mapping.map(0.0, 0.0), (0.0, 0.0));
        let (mapped_w, mapped_h) = mapping.map(natural_w, natural_h);
        prop_assert!((mapped_w - w).abs() < 1e-9 * w.max(1.0));
        prop_assert!((mapped_h - h).abs() < 1e-9 * h.max(1.0));
    }

    #[test]
    fn meet_mapping_centers_view_box(
        vb_x in -100.0_f64..100.0, vb_y in -100.0_f64..100.0,
        vb_w in 0.5_f64..1000.0, vb_h in 0.5_f64..1000.0,
        natural_w in 1.0_f64..5000.0, natural_h in 1.0_f64..5000.0,
        w in 1.0_f64..5000.0, h in 1.0_f64..5000.0,
    ) {
        let mapping = Mapping::meet((vb_x, vb_y, vb_w, vb_h), natural_w, natural_h, w, h);
        let (center_x, center_y) = mapping.map(vb_x + vb_w / 2.0, vb_y + vb_h / 2.0);
        prop_assert!((center_x - w / 2.0).abs() < 1e-6 * w.max(1.0));
        prop_assert!((center_y - h / 2.0).abs() < 1e-6 * h.max(1.0));
        for &(u, v) in &[(vb_x, vb_y), (vb_x + vb_w, vb_y), (vb_x, vb_y + vb_h), (vb_x + vb_w, vb_y + vb_h)] {
            let (px, py) = mapping.map(u, v);
            prop_assert!(px >= -1e-6 && px <= w + 1e-6, "px={px} w={w}");
            prop_assert!(py >= -1e-6 && py <= h + 1e-6, "py={py} h={h}");
        }
    }

    #[test]
    fn color_hex_and_rgba_roundtrip(
        value in 0_u32..0x1_0000,
        r in any::<u8>(), g in any::<u8>(), b in any::<u8>(),
        alpha_percent in 0_u32..=100,
    ) {
        let hex6 = format!("#{value:06x}");
        let color = parse_color(&hex6).expect("六位十六进制应合法");
        prop_assert_eq!(u32::from(color.r) << 16 | u32::from(color.g) << 8 | u32::from(color.b), value);
        prop_assert_eq!(color.alpha, 255);
        let alpha = f64::from(alpha_percent) / 100.0;
        let rgba = format!("rgba({r}, {g}, {b}, {alpha})");
        let color = parse_color(&rgba).expect("生成的 rgba 应合法");
        prop_assert_eq!((color.r, color.g, color.b), (r, g, b));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "alpha 已在 0..1 内，乘 255 四舍五入后转 i32 不截断"
        )]
        let expected_alpha = (alpha * 255.0).round() as i32;
        prop_assert_eq!(i32::from(color.alpha), expected_alpha);
    }
}

#[test]
fn color_invalid_strings_error() {
    for text in [
        "#12",
        "#1234",
        "#12345",
        "#gggggg",
        "rgba(256, 0, 0, 1)",
        "rgba(0, 0, 0, 2)",
        "rgba(0, 0, 0)",
        "rgb(0, 0, 0)",
        "not-a-color",
    ] {
        assert!(parse_color(text).is_err(), "{text}");
    }
}
