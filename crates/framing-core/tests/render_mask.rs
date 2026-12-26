//! `render::mask` 的单元测试：平均亮度、蒙层三档、阴影遮罩结构与大画布路径。

#![allow(clippy::expect_used, reason = "测试辅助函数失败时直接打印原因")]

use framing_core::geom::MaskGeometry;
use framing_core::render::image::RgbImage;
use framing_core::render::mask::{
    apply_overlay, average_brightness, overlay_gray, shadow_mask, shadow_mask_over,
};

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "测试输入取值在 0 到 255 之间"
)]
fn gradient(brightness: f64) -> RgbImage {
    let base = brightness.round() as u8;
    let values = if (f64::from(base) - brightness).abs() < 1e-9 {
        vec![base; 10]
    } else {
        let mut values = vec![base; 10];
        values[0] = base - 1;
        values
    };
    let mut pixels = Vec::with_capacity(30);
    for value in values {
        pixels.extend_from_slice(&[value, value, value]);
    }
    RgbImage {
        width: 10,
        height: 1,
        pixels,
    }
}

#[test]
fn average_brightness_and_overlay_thresholds() {
    let known = RgbImage::new(1, 1, [90, 60, 30]).expect("构造失败");
    assert!((average_brightness(&known) - 60.0).abs() < 1e-9);
    let empty = RgbImage::default();
    assert_eq!(average_brightness(&empty), 0.0);

    // 十像素的平均：九像素取整值，一像素取低一档，正好得到 14.9、19.9、39.9。
    let cases = [
        (14.9, 180),
        (15.0, 158),
        (19.9, 158),
        (20.0, 128),
        (39.9, 128),
        (40.0, 0),
        (120.0, 0),
    ];
    for (brightness, expected) in cases {
        let image = gradient(brightness);
        let measured = average_brightness(&image);
        assert!(
            (measured - brightness).abs() < 0.01,
            "目标 {brightness}，量到 {measured}"
        );
        assert_eq!(overlay_gray(measured), expected, "亮度 {brightness}");
    }
    assert_eq!(overlay_gray(f64::NAN), 0);
}

#[test]
fn overlay_blends_at_twenty_percent() {
    let image = RgbImage::new(1, 1, [100, 100, 100]).expect("构造失败");
    assert_eq!(apply_overlay(&image, 180).pixels, vec![116, 116, 116]);
    assert_eq!(apply_overlay(&image, 0).pixels, vec![80, 80, 80]);
}

fn square_geometry() -> MaskGeometry {
    MaskGeometry {
        canvas_width: 400,
        canvas_height: 400,
        rate: 1.0,
        rect_x: 100.0,
        rect_y: 100.0,
        rect_width: 200,
        rect_height: 200,
        corner_radius: 0.0,
        blur: 20.0,
    }
}

fn rgba_at(image: &framing_core::render::image::RgbaImage, x: usize, y: usize) -> [u8; 4] {
    let width = usize::try_from(image.width).expect("宽度");
    let index = (y * width + x) * 4;
    [
        image.pixels[index],
        image.pixels[index + 1],
        image.pixels[index + 2],
        image.pixels[index + 3],
    ]
}

#[test]
fn shadow_mask_has_transparent_inside_and_darkened_outside() {
    let bg = RgbImage::new(400, 400, [200, 200, 200]).expect("构造失败");
    let geometry = square_geometry();
    let mask = shadow_mask(&bg, &geometry).expect("遮罩失败");
    assert_eq!(mask.shadow_sigma, 10.0);
    assert!((mask.average_brightness - 200.0).abs() < 1e-6);
    assert_eq!(mask.overlay_gray, 0);
    assert_eq!((mask.image.width, mask.image.height), (400, 400));

    assert_eq!(rgba_at(&mask.image, 200, 200), [0, 0, 0, 0]);
    // 离边 60 像素（6σ）的外部像素没有阴影，只剩 0.2 的黑色蒙层（200 → 160）。
    for (x, y) in [(40, 200), (200, 40), (360, 200), (200, 360), (200, 69)] {
        let pixel = rgba_at(&mask.image, x, y);
        assert_eq!(pixel[3], 255, "位置 ({x},{y}) 的 alpha");
        for channel in &pixel[..3] {
            assert!(
                channel.abs_diff(160) <= 1,
                "位置 ({x},{y}) 的 RGB {pixel:?}"
            );
        }
    }
    for (x, y) in [(135, 200), (200, 135), (265, 200), (200, 265)] {
        assert_eq!(rgba_at(&mask.image, x, y), [0, 0, 0, 0], "位置 ({x},{y})");
    }
    // 左边线中点外侧的像素：阴影不透明度约 0.5。
    let edge = rgba_at(&mask.image, 99, 199);
    assert_eq!(edge[3], 255);
    let ratio = f64::from(edge[0]) / 160.0;
    assert!(
        (ratio - 0.5).abs() <= 0.05,
        "边线中点压暗比例 {ratio}（像素 {edge:?}）"
    );
}

#[test]
fn shadow_mask_applies_low_brightness_overlay_and_corner_radius() {
    let dark = RgbImage::new(400, 400, [10, 10, 10]).expect("构造失败");
    let geometry = MaskGeometry {
        corner_radius: 40.0,
        ..square_geometry()
    };
    let mask = shadow_mask(&dark, &geometry).expect("遮罩失败");
    assert_eq!(mask.overlay_gray, 180);
    // 10 × 0.8 + 180 × 0.2 = 44。
    let far = rgba_at(&mask.image, 40, 200);
    assert_eq!(far[3], 255);
    for channel in &far[..3] {
        assert!(channel.abs_diff(44) <= 1, "远端 RGB {far:?}");
    }
    // 圆角切掉的左上角区域属于外部，中心仍透明。
    assert_eq!(rgba_at(&mask.image, 101, 101)[3], 255);
    assert_eq!(rgba_at(&mask.image, 200, 200), [0, 0, 0, 0]);
}

#[test]
fn shadow_mask_without_shadow_leaves_background_untouched() {
    let bg = RgbImage::new(400, 400, [200, 200, 200]).expect("构造失败");
    let geometry = MaskGeometry {
        blur: 0.0,
        ..square_geometry()
    };
    let mask = shadow_mask(&bg, &geometry).expect("遮罩失败");
    assert_eq!(mask.shadow_sigma, 0.0);
    assert_eq!(rgba_at(&mask.image, 200, 200), [0, 0, 0, 0]);
    let far = rgba_at(&mask.image, 40, 200);
    assert_eq!(far[3], 255);
    assert!(far[..3].iter().all(|&value| value.abs_diff(160) <= 1));
}

#[test]
fn shadow_mask_large_canvas_uses_proxy_and_small_branch_errors() {
    let big = RgbImage::new(2100, 40, [100, 100, 100]).expect("构造失败");
    let geometry = MaskGeometry {
        canvas_width: 2100,
        canvas_height: 40,
        rate: 1.0,
        rect_x: 100.0,
        rect_y: 5.0,
        rect_width: 1900,
        rect_height: 30,
        corner_radius: 5.0,
        blur: 8.0,
    };
    let mask = shadow_mask(&big, &geometry).expect("大画布遮罩失败");
    assert_eq!((mask.image.width, mask.image.height), (2100, 40));
    assert_eq!(mask.shadow_sigma, 4.0);
    assert_eq!(rgba_at(&mask.image, 1050, 20), [0, 0, 0, 0]);
    assert_eq!(rgba_at(&mask.image, 2, 20)[3], 255);

    let small_bg = RgbImage::new(200, 200, [50, 50, 50]).expect("构造失败");
    let geometry_small = MaskGeometry {
        canvas_width: 100,
        canvas_height: 100,
        rate: 0.5,
        rect_x: 20.0,
        rect_y: 20.0,
        rect_width: 60,
        rect_height: 60,
        corner_radius: 1000.0,
        blur: 4.0,
    };
    let resized = shadow_mask(&small_bg, &geometry_small).expect("画布缩放分支失败");
    assert_eq!((resized.image.width, resized.image.height), (100, 100));

    let empty_rect = MaskGeometry {
        rect_width: 0,
        ..square_geometry()
    };
    let empty_mask = shadow_mask(&bg_400(), &empty_rect).expect("零宽矩形失败");
    assert_eq!(rgba_at(&empty_mask.image, 200, 200)[3], 255);

    let zero_canvas = MaskGeometry {
        canvas_width: 0,
        ..square_geometry()
    };
    assert!(shadow_mask(&bg_400(), &zero_canvas).is_err());
    let zero_height = MaskGeometry {
        canvas_height: 0,
        ..square_geometry()
    };
    assert!(shadow_mask(&bg_400(), &zero_height).is_err());
    let broken = RgbImage {
        width: 400,
        height: 400,
        pixels: vec![0; 3],
    };
    assert!(shadow_mask(&broken, &square_geometry()).is_err());
    assert!(shadow_mask_over(&bg_400(), &geometry_small, 100.0, 0).is_err());
    let same_width = MaskGeometry {
        canvas_height: 300,
        ..square_geometry()
    };
    assert!(shadow_mask_over(&bg_400(), &same_width, 100.0, 0).is_err());
    assert!(shadow_mask_over(&broken, &square_geometry(), 100.0, 0).is_err());

    let wide_bg = RgbImage::new(400, 300, [80, 80, 80]).expect("构造失败");
    let short_canvas = MaskGeometry {
        canvas_height: 200,
        ..square_geometry()
    };
    let short_mask = shadow_mask(&wide_bg, &short_canvas).expect("宽度相同、高度缩放失败");
    assert_eq!(
        (short_mask.image.width, short_mask.image.height),
        (400, 200)
    );

    let narrow_bg = RgbImage::new(1, 2100, [100, 100, 100]).expect("构造失败");
    let narrow_geometry = MaskGeometry {
        canvas_width: 1,
        canvas_height: 2100,
        rate: 1.0,
        rect_x: 0.0,
        rect_y: 500.0,
        rect_width: 1,
        rect_height: 1000,
        corner_radius: 0.0,
        blur: 4.0,
    };
    let narrow_mask = shadow_mask(&narrow_bg, &narrow_geometry).expect("窄高画布失败");
    assert_eq!(
        (narrow_mask.image.width, narrow_mask.image.height),
        (1, 2100)
    );
}

fn bg_400() -> RgbImage {
    RgbImage::new(400, 400, [80, 80, 80]).expect("构造失败")
}
