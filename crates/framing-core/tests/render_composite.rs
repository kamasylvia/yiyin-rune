//! `render::composite` 的单元测试：合成顺序、圆角、文字与蒙版缩放。

#![allow(clippy::expect_used, reason = "测试辅助函数失败时直接打印原因")]

use framing_core::config::Options;
use framing_core::geom::{BgSize, MaskGeometry, Position, mask_geometry};
use framing_core::render::composite::{TextOverlay, composite};
use framing_core::render::image::{RgbImage, RgbaImage};
use framing_core::render::mask::shadow_mask;
use framing_core::text::raster::RasterImage;

fn pixel(image: &RgbImage, x: usize, y: usize) -> [u8; 3] {
    let width = usize::try_from(image.width).expect("宽度");
    let index = (y * width + x) * 3;
    [
        image.pixels[index],
        image.pixels[index + 1],
        image.pixels[index + 2],
    ]
}

fn main_pattern() -> RgbImage {
    let mut pixels = Vec::with_capacity(10 * 10 * 3);
    for y in 0..10u32 {
        for x in 0..10u32 {
            pixels.extend_from_slice(&[
                u8::try_from((x * 17 + 3) % 256).expect("范围"),
                u8::try_from((y * 23 + 5) % 256).expect("范围"),
                u8::try_from((x + y) * 11 % 256).expect("范围"),
            ]);
        }
    }
    RgbImage {
        width: 10,
        height: 10,
        pixels,
    }
}

#[test]
fn composite_order_main_then_mask_then_white_canvas() {
    let bg = RgbImage::new(20, 20, [0, 0, 0]).expect("构造失败");
    let main = main_pattern();
    let at = Position { left: 5, top: 5 };

    let without_mask = composite(&bg, &main, at, None, &[]).expect("无遮罩合成失败");
    assert_eq!(pixel(&without_mask, 3, 3), [255, 255, 255]);
    for (mx, my) in [(0, 0), (9, 0), (0, 9), (9, 9), (4, 4)] {
        let expected = pixel(&main, mx, my);
        assert_eq!(pixel(&without_mask, mx + 5, my + 5), expected);
    }

    let mut mask = RgbaImage::new(20, 20, [0, 0, 0, 0]).expect("构造失败");
    for (x, y) in [(5, 5), (14, 5), (5, 14), (14, 14)] {
        let index = (y * 20 + x) * 4;
        mask.pixels[index..index + 4].copy_from_slice(&[1, 2, 3, 255]);
    }
    let with_mask = composite(&bg, &main, at, Some(&mask), &[]).expect("带遮罩合成失败");
    for (x, y) in [(5, 5), (14, 5), (5, 14), (14, 14)] {
        assert_eq!(
            pixel(&with_mask, x, y),
            [1, 2, 3],
            "角点 ({x},{y}) 应等于遮罩 RGB"
        );
    }
    assert_eq!(pixel(&with_mask, 10, 10), pixel(&main, 5, 5));
    assert_eq!(pixel(&with_mask, 0, 0), [255, 255, 255]);
}

#[test]
fn composite_text_layers_and_empty_text() {
    let bg = RgbImage::new(12, 12, [0, 0, 0]).expect("构造失败");
    let main = RgbImage::new(1, 1, [9, 9, 9]).expect("构造失败");
    let at = Position { left: 0, top: 0 };
    let base = composite(&bg, &main, at, None, &[]).expect("基础合成失败");

    let empty = RasterImage {
        width: 4,
        height: 4,
        pixels: vec![0; 4 * 4 * 4],
    };
    let empty_overlay = [TextOverlay {
        image: &empty,
        at: Position { left: 2, top: 2 },
    }];
    let unchanged = composite(&bg, &main, at, None, &empty_overlay).expect("空图层合成失败");
    assert_eq!(unchanged, base);

    let zero = RasterImage {
        width: 0,
        height: 0,
        pixels: Vec::new(),
    };
    let zero_overlay = [TextOverlay {
        image: &zero,
        at: Position { left: 0, top: 0 },
    }];
    assert_eq!(
        composite(&bg, &main, at, None, &zero_overlay).expect("零尺寸图层"),
        base
    );
    let flat = RasterImage {
        width: 2,
        height: 0,
        pixels: Vec::new(),
    };
    let flat_overlay = [TextOverlay {
        image: &flat,
        at: Position { left: 0, top: 0 },
    }];
    assert_eq!(
        composite(&bg, &main, at, None, &flat_overlay).expect("零高图层"),
        base
    );

    let text = RasterImage {
        width: 2,
        height: 1,
        pixels: vec![255, 0, 0, 255, 0, 0, 255, 128],
    };
    let overlays = [TextOverlay {
        image: &text,
        at: Position { left: 3, top: 4 },
    }];
    let out = composite(&bg, &main, at, None, &overlays).expect("文字合成失败");
    assert_eq!(pixel(&out, 3, 4), [255, 0, 0]);
    let semi = pixel(&out, 4, 4);
    assert!(semi[0] >= 100 && semi[0] <= 155, "半透明像素 {semi:?}");
    assert!(semi[1] >= 100 && semi[1] <= 155, "半透明像素 {semi:?}");
    assert!(semi[2] > 200, "半透明像素 {semi:?}");
}

#[test]
fn composite_resizes_smaller_mask_and_rejects_bad_inputs() {
    let bg = RgbImage::new(40, 40, [0, 0, 0]).expect("构造失败");
    let main = RgbImage::new(2, 2, [1, 1, 1]).expect("构造失败");
    let mask = RgbaImage::new(20, 20, [10, 20, 30, 255]).expect("构造失败");
    let out = composite(&bg, &main, Position { left: 19, top: 19 }, Some(&mask), &[])
        .expect("遮罩放大合成失败");
    let corner = pixel(&out, 1, 1);
    assert!(corner[0].abs_diff(10) <= 2);
    assert!(corner[1].abs_diff(20) <= 2);
    assert!(corner[2].abs_diff(30) <= 2);
    let half_mask = RgbaImage::new(40, 20, [10, 20, 30, 255]).expect("构造失败");
    let half_out = composite(
        &bg,
        &main,
        Position { left: 19, top: 19 },
        Some(&half_mask),
        &[],
    )
    .expect("遮罩高度不同时应放大");
    assert_eq!((half_out.width, half_out.height), (40, 40));

    let bad_bg = RgbImage {
        width: 4,
        height: 4,
        pixels: vec![0; 3],
    };
    assert!(composite(&bad_bg, &main, Position::default(), None, &[]).is_err());
    let bad_main = RgbImage {
        width: 2,
        height: 2,
        pixels: vec![0; 3],
    };
    assert!(composite(&bg, &bad_main, Position::default(), None, &[]).is_err());
    assert!(
        composite(
            &bg,
            &main,
            Position {
                left: u32::MAX,
                top: 0
            },
            None,
            &[]
        )
        .is_err()
    );
    let bad_mask = RgbaImage {
        width: 4,
        height: 4,
        pixels: vec![0; 4],
    };
    assert!(composite(&bg, &main, Position::default(), Some(&bad_mask), &[]).is_err());
    let zero_mask = RgbaImage::default();
    assert!(composite(&bg, &main, Position::default(), Some(&zero_mask), &[]).is_err());
    let bad_text = RasterImage {
        width: 2,
        height: 2,
        pixels: vec![0; 4],
    };
    let overlays = [TextOverlay {
        image: &bad_text,
        at: Position::default(),
    }];
    assert!(composite(&bg, &main, Position::default(), None, &overlays).is_err());
    let far_text = RasterImage {
        width: 1,
        height: 1,
        pixels: vec![255, 255, 255, 255],
    };
    let far = [TextOverlay {
        image: &far_text,
        at: Position {
            left: u32::MAX,
            top: 0,
        },
    }];
    assert!(composite(&bg, &main, Position::default(), None, &far).is_err());
}

#[test]
fn rounded_mask_corners_cover_photo_corners() {
    let bg = RgbImage::new(60, 60, [200, 200, 200]).expect("构造失败");
    let main = RgbImage::new(40, 40, [1, 2, 3]).expect("构造失败");
    let geometry = MaskGeometry {
        canvas_width: 60,
        canvas_height: 60,
        rate: 1.0,
        rect_x: 10.0,
        rect_y: 10.0,
        rect_width: 40,
        rect_height: 40,
        corner_radius: 8.0,
        blur: 0.0,
    };
    let mask = shadow_mask(&bg, &geometry).expect("遮罩失败");
    let out = composite(
        &bg,
        &main,
        Position { left: 10, top: 10 },
        Some(&mask.image),
        &[],
    )
    .expect("圆角合成失败");
    for (x, y) in [(10, 10), (49, 10), (10, 49), (49, 49)] {
        let corner = pixel(&out, x, y);
        assert_eq!(corner, [160, 160, 160], "圆角 ({x},{y}) 应等于遮罩 RGB");
        assert_ne!(corner, [1, 2, 3]);
    }
    assert_eq!(pixel(&out, 30, 30), [1, 2, 3]);
}

#[test]
fn mask_geometry_keeps_fractional_rect_fallback() {
    let options = Options::default();
    let fractional = mask_geometry(BgSize { w: 100, h: 100 }, 102, 105, 0, &options);
    assert_eq!(fractional.rect_width, 100);
    assert_eq!(fractional.rect_height, 103);
    assert!((fractional.blur - 6.3).abs() < 1e-9);
    assert!((fractional.rect_x - 6.3).abs() < 1e-9);
    assert!((fractional.rect_y - 6.3).abs() < 1e-9);

    let integer = mask_geometry(BgSize { w: 100, h: 200 }, 100, 105, 10, &options);
    assert_eq!(integer.rect_x, 1.0);
    assert_eq!(integer.rect_y, 10.0);
}
