use framing_core::config::{BgRate, Options};
use framing_core::geom::{
    BgSize, ResetSize, TextLayer, bg_size, content_height, layout, mask_geometry, place_main,
    place_texts, reset_size,
};

#[test]
fn floating_point_order_matches_legacy() {
    // 双精度下 4024 * (1009 / 4024) = 1009.0000000000001，ceil 后为 1010；
    // 若先乘后除会得到精确的 1009。任务书举的 4024 * (6048 / 4024) 实测为 6048，
    // 这里换成能真正体现差异且来自同一条算式形态的数值。
    let direct = 4024.0f64 * (1009.0f64 / 4024.0f64);
    assert_eq!(direct.ceil(), 1010.0);
    assert_eq!(((4024.0f64 * 1009.0f64) / 4024.0f64).ceil(), 1009.0);

    let options = Options::default();
    let bg = bg_size(
        10,
        4024,
        ResetSize {
            reset_w: 1009,
            reset_h: 4024,
        },
        Some(4024),
        &options,
    );
    assert_eq!(bg.w, 1010);
    assert_eq!(bg.h, 4024);
}

#[test]
fn mask_rate_below_one_when_background_width_exceeds_10240() {
    let options = Options::default();
    let bg = BgSize { w: 16000, h: 4000 };
    let mask = mask_geometry(bg, 8000, 2000, 848, &options);
    assert!(mask.rate < 1.0);
    assert_eq!(mask.rate, 0.64);
    assert_eq!(mask.canvas_width, 10240);
    assert_eq!(mask.canvas_height, 2560);
    assert_eq!(mask.rect_x, 2561.0);
    assert_eq!(mask.rect_y, 542.0);
    assert_eq!(mask.rect_width, 5118);
    assert_eq!(mask.rect_height, 1278);
    assert!((mask.corner_radius - 26.880_000_000_000_003).abs() < 1e-9);
    assert!((mask.blur - 76.8).abs() < 1e-9);

    let wide = mask_geometry(BgSize { w: 10241, h: 1 }, 100, 100, 0, &options);
    assert!(wide.rate < 1.0);
    let exact = mask_geometry(BgSize { w: 10240, h: 1 }, 100, 100, 0, &options);
    assert_eq!(exact.rate, 1.0);
}

#[test]
fn landscape_switches_portrait_image() {
    let portrait = Options {
        landscape: true,
        ..Options::default()
    };
    let swapped = reset_size(4024, 6048, &portrait);
    assert_eq!((swapped.reset_w, swapped.reset_h), (6048, 4024));

    let already_landscape = reset_size(6048, 4024, &portrait);
    assert_eq!(
        (already_landscape.reset_w, already_landscape.reset_h),
        (6048, 4024)
    );
    let normal = reset_size(4024, 6048, &Options::default());
    assert_eq!((normal.reset_w, normal.reset_h), (4024, 6048));
}

#[test]
fn reset_size_bg_rate_and_truthiness_branches() {
    let square = Options {
        bg_rate_show: true,
        bg_rate: BgRate { w: 1.0, h: 1.0 },
        ..Options::default()
    };
    let horizontal = reset_size(1200, 900, &square);
    assert_eq!((horizontal.reset_w, horizontal.reset_h), (1200, 1200));

    let ratio = Options {
        bg_rate_show: true,
        bg_rate: BgRate { w: 2.0, h: 3.0 },
        ..Options::default()
    };
    let vertical = reset_size(900, 1200, &ratio);
    assert_eq!((vertical.reset_w, vertical.reset_h), (800, 1200));

    let disabled = reset_size(900, 1200, &Options::default());
    assert_eq!((disabled.reset_w, disabled.reset_h), (900, 1200));

    let zero_width = Options {
        bg_rate_show: true,
        bg_rate: BgRate { w: 0.0, h: 3.0 },
        ..Options::default()
    };
    assert_eq!(
        (
            reset_size(900, 1200, &zero_width).reset_w,
            reset_size(900, 1200, &zero_width).reset_h
        ),
        (900, 1200)
    );

    let zero_height = Options {
        bg_rate_show: true,
        bg_rate: BgRate { w: 2.0, h: 0.0 },
        ..Options::default()
    };
    assert_eq!(
        (
            reset_size(900, 1200, &zero_height).reset_w,
            reset_size(900, 1200, &zero_height).reset_h
        ),
        (900, 1200)
    );

    let nan_width = Options {
        bg_rate_show: true,
        bg_rate: BgRate {
            w: f64::NAN,
            h: 2.0,
        },
        ..Options::default()
    };
    let nan_size = reset_size(900, 1200, &nan_width);
    assert_eq!((nan_size.reset_w, nan_size.reset_h), (900, 1200));
}

#[test]
fn bg_size_none_and_zero_share_falsy_branch_and_widen_width() {
    let options = Options::default();
    let reset = ResetSize {
        reset_w: 1200,
        reset_h: 900,
    };
    let none_bg = bg_size(1200, 900, reset, None, &options);
    let zero_bg = bg_size(1200, 900, reset, Some(0), &options);
    assert_eq!(none_bg, zero_bg);
    assert_eq!((none_bg.w, none_bg.h), (1334, 1001));

    let bigger_reset = ResetSize {
        reset_w: 1200,
        reset_h: 1200,
    };
    let max_image_height = bg_size(1200, 1500, bigger_reset, None, &options);
    assert_eq!((max_image_height.w, max_image_height.h), (1500, 1500));

    let small = bg_size(
        100,
        100,
        ResetSize {
            reset_w: 100,
            reset_h: 100,
        },
        Some(120),
        &options,
    );
    assert_eq!((small.w, small.h), (120, 120));

    let zero_rate = Options {
        main_img_w_rate: 0.0,
        ..Options::default()
    };
    assert_eq!(
        bg_size(
            100,
            100,
            ResetSize {
                reset_w: 100,
                reset_h: 100
            },
            Some(120),
            &zero_rate
        ),
        small
    );
    let nan_rate = Options {
        main_img_w_rate: f64::NAN,
        ..Options::default()
    };
    assert_eq!(
        bg_size(
            100,
            100,
            ResetSize {
                reset_w: 100,
                reset_h: 100
            },
            Some(120),
            &nan_rate
        ),
        small
    );
}

#[test]
fn content_height_empty_and_nonempty_text_branches() {
    let options = Options::default();
    let empty = content_height(3334, 3000, &[], &options);
    assert_eq!(empty.main_top, 180);
    assert_eq!(empty.text_bottom_offset, 3334.0 * 0.027);
    assert_eq!(empty.content_height, 3360);

    let filled = content_height(3334, 3000, &[120.0, 95.0], &options);
    assert_eq!(filled.main_top, 180);
    assert_eq!(filled.content_height, 3576);
    assert_eq!(filled.text_bottom_offset, empty.text_bottom_offset);

    let no_shadow = Options {
        shadow_show: false,
        ..Options::default()
    };
    let no_shadow_empty = content_height(3334, 3000, &[], &no_shadow);
    assert_eq!(no_shadow_empty.main_top, 0);
    assert_eq!(no_shadow_empty.content_height, 3000);
    let no_shadow_text = content_height(3334, 3000, &[120.0, 95.0], &no_shadow);
    assert_eq!(no_shadow_text.content_height, 3306);

    let zero_shadow = Options {
        shadow: 0.0,
        ..Options::default()
    };
    let no_shadow_value = content_height(3334, 3000, &[], &zero_shadow);
    assert_eq!(no_shadow_value.main_top, 0);
    assert_eq!(no_shadow_value.content_height, 3000);

    let margin = Options {
        mini_top_bottom_margin: 6.0,
        ..Options::default()
    };
    let margin_h = content_height(3334, 3000, &[], &margin);
    assert_eq!(margin_h.main_top, 201);
    assert_eq!(margin_h.content_height, 3402);

    let nan_shadow = Options {
        shadow: f64::NAN,
        ..Options::default()
    };
    let nan_result = content_height(3334, 3000, &[], &nan_shadow);
    assert_eq!(nan_result.main_top, 0);
}

#[test]
fn place_main_and_place_texts_order_and_empty() {
    let bg = BgSize { w: 7209, h: 4796 };
    let main = place_main(bg, 6048, 4796, 242);
    assert_eq!((main.left, main.top), (581, 242));

    let texts = [
        TextLayer { w: 1333, h: 161.0 },
        TextLayer {
            w: 1323,
            h: 247.744,
        },
    ];
    let placed = place_texts(bg, &texts);
    assert_eq!(placed.len(), 2);
    assert_eq!(
        (placed[0].left, placed[0].top, placed[0].w, placed[0].h),
        (2938, 4387, 1333, 161.0)
    );
    assert_eq!(
        (placed[1].left, placed[1].top, placed[1].w, placed[1].h),
        (2943, 4548, 1323, 247.744)
    );

    let single = place_texts(bg, &[TextLayer { w: 100, h: 50.0 }]);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].left, 3555);
    assert_eq!(single[0].top, 4746);

    assert!(place_texts(bg, &[]).is_empty());
}

#[test]
fn mask_geometry_branches_and_shadow_defaults() {
    let options = Options::default();
    let normal = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &options);
    assert_eq!(normal.canvas_width, 7209);
    assert_eq!(normal.canvas_height, 4796);
    assert_eq!((normal.rect_x, normal.rect_y), (582.0, 242.0));
    assert_eq!((normal.rect_width, normal.rect_height), (6046, 4022));
    assert_eq!(normal.blur, (4024.0f64 * 0.06));
    assert!((normal.corner_radius - (4024.0f64 * 0.021)).abs() < 1e-9);

    let shadow_zero = Options {
        shadow: 0.0,
        ..Options::default()
    };
    let zero_blur = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &shadow_zero);
    assert_eq!(zero_blur.blur, 4024.0 * 0.06);

    let shadow_off = Options {
        shadow_show: false,
        radius_show: false,
        ..Options::default()
    };
    let off = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &shadow_off);
    assert_eq!(off.blur, 0.0);
    assert_eq!(off.corner_radius, 0.0);

    let radius_zero = Options {
        radius: 0.0,
        ..Options::default()
    };
    let radius_default = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &radius_zero);
    assert_eq!(radius_default.corner_radius, normal.corner_radius);

    let radius_nan = Options {
        radius: f64::NAN,
        ..Options::default()
    };
    let nan_radius = mask_geometry(BgSize { w: 7209, h: 4796 }, 6048, 4024, 242, &radius_nan);
    assert_eq!(nan_radius.corner_radius, normal.corner_radius);

    // 主图宽出画布 2 像素时 contentOffsetX 为 0，主图 top 为 0 时 contentOffsetY 为 0，
    // 两者都退回 ctx.shadowBlur（这里 blur = ceil(100 * 6%) = 6）。
    let fallback = mask_geometry(BgSize { w: 100, h: 100 }, 102, 100, 0, &options);
    assert_eq!((fallback.rect_x, fallback.rect_y), (6.0, 6.0));

    let fallback_off = mask_geometry(BgSize { w: 100, h: 100 }, 102, 100, 0, &shadow_off);
    assert_eq!((fallback_off.rect_x, fallback_off.rect_y), (0.0, 0.0));
}

#[test]
fn layout_sony_square_and_empty_texts() {
    let options = Options::default();
    let texts = [
        TextLayer { w: 774, h: 120.0 },
        TextLayer { w: 1002, h: 95.0 },
    ];
    let result = layout(3000, 3000, &options, &texts);
    assert_eq!((result.reset.reset_w, result.reset.reset_h), (3000, 3000));
    assert_eq!((result.bg.w, result.bg.h), (3576, 3576));
    assert_eq!(result.content_height, 3576);
    assert_eq!(
        (
            result.main.left,
            result.main.top,
            result.main.w,
            result.main.h
        ),
        (288, 180, 3000, 3000)
    );
    assert_eq!((result.texts[0].left, result.texts[0].top), (1401, 3271));
    assert_eq!((result.texts[1].left, result.texts[1].top), (1287, 3391));
    assert_eq!(result.texts[1].h, 95.0 + 3334.0 * 0.027);
    assert_eq!(result.mask.rate, 1.0);
    assert_eq!((result.mask.rect_x, result.mask.rect_y), (289.0, 180.0));

    let empty = layout(1200, 900, &options, &[]);
    assert!(empty.texts.is_empty());
    assert_eq!((empty.bg.w, empty.bg.h), (1344, 1008));
    assert_eq!(empty.content_height, 1008);
    assert_eq!((empty.main.left, empty.main.top), (72, 54));
}
