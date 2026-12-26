//! `render::bg` 与 `render::blur` 的单元测试：纯色、模糊量换算、高斯性质与 `bg_blur` 为 0。

#![allow(clippy::expect_used, reason = "测试辅助函数失败时直接打印原因")]

use std::path::PathBuf;

use framing_core::codec::{Limits, decode};
use framing_core::geom::BgSize;
use framing_core::render::bg::{
    background_blur, background_solid, blur_radius, blur_sigma, parse_color,
};
use framing_core::render::blur::{gaussian_blur_gray, gaussian_blur_rgb};
use framing_core::render::image::{GrayImage, RgbImage};
use framing_core::render::resize::resize_rgb;

fn synth_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.work/rust-migration/fixtures-synth")
        .join(name)
}

fn load_fixture(name: &str) -> RgbImage {
    let bytes = std::fs::read(synth_path(name)).expect("读取夹具失败");
    let decoded = decode(&bytes, Limits::default()).expect("解码夹具失败");
    RgbImage::from_decoded(&decoded).expect("转换夹具失败")
}

#[test]
fn solid_backgrounds_are_exact() {
    let cases: [(&str, [u8; 3]); 5] = [
        ("#fff", [255, 255, 255]),
        ("#222222", [34, 34, 34]),
        ("rgb(34, 51, 68)", [34, 51, 68]),
        ("rgba(34, 51, 68, 0.5)", [34, 51, 68]),
        ("#abc", [170, 187, 204]),
    ];
    let size = BgSize { w: 64, h: 48 };
    for (css, expected) in cases {
        let image = background_solid(size, css).expect("纯色背景生成失败");
        assert_eq!((image.width, image.height), (64, 48));
        assert_eq!(image.pixels.len(), 64 * 48 * 3);
        for pixel in image.pixels.as_chunks::<3>().0 {
            assert_eq!(pixel, &expected, "颜色 {css} 不精确");
        }
        assert_eq!(parse_color(css).expect("颜色解析失败"), expected);
    }
    let rgb = background_solid(size, "rgb(34, 51, 68)").expect("rgb 失败");
    let rgba = background_solid(size, "rgba(34, 51, 68, 0.5)").expect("rgba 失败");
    assert_eq!(rgb.pixels, rgba.pixels);

    assert!(parse_color("not-a-color").is_err());
    assert!(background_solid(size, "not-a-color").is_err());
    assert!(background_solid(BgSize { w: 0, h: 48 }, "#fff").is_err());
    assert!(background_solid(BgSize { w: 64, h: 0 }, "#fff").is_err());
}

#[test]
fn blur_radius_and_sigma_conversion() {
    assert_eq!(blur_radius(1.0), 2.0);
    assert_eq!(blur_radius(50.0), 100.0);
    assert_eq!(blur_radius(100.0), 200.0);
    assert_eq!(blur_radius(150.0), 300.0);
    assert_eq!(blur_radius(0.0), 0.0);
    assert_eq!(blur_radius(-3.0), 0.0);
    assert_eq!(blur_radius(f64::NAN), 0.0);
    assert_eq!(blur_radius(f64::INFINITY), 0.0);

    let square = BgSize { w: 3025, h: 3025 };
    let (x100, y100) = blur_sigma(100.0, square);
    assert!((x100 - 163.7).abs() < 0.1);
    assert!((y100 - 163.7).abs() < 0.1);
    let (x1, y1) = blur_sigma(1.0, square);
    assert!((x1 - 2.0).abs() < 0.05);
    assert!((y1 - 2.0).abs() < 0.05);
    let (x50, y50) = blur_sigma(50.0, square);
    assert!((x50 - 82.0).abs() < 0.1);
    assert!((y50 - 82.0).abs() < 0.1);
    let (x_wide, y_wide) = blur_sigma(100.0, BgSize { w: 3025, h: 1513 });
    assert!((y_wide - x_wide / 2.0).abs() < 0.1);
    assert_eq!(blur_sigma(0.0, square), (0.0, 0.0));
    assert_eq!(blur_sigma(-1.0, square), (0.0, 0.0));
    assert_eq!(blur_sigma(f64::NAN, square), (0.0, 0.0));
}

fn step_image(sigma: f64) -> RgbImage {
    let mut pixels = vec![0u8; 512 * 512 * 3];
    for y in 0..512 {
        for x in 256..512 {
            let index = (y * 512 + x) * 3;
            pixels[index..index + 3].fill(255);
        }
    }
    let image = RgbImage {
        width: 512,
        height: 512,
        pixels,
    };
    gaussian_blur_rgb(&image, sigma, sigma).expect("阶跃模糊失败")
}

fn hermite(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let m1 = (p2 - p0) * 0.5;
    let m2 = (p3 - p1) * 0.5;
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p1
        + (t3 - 2.0 * t2 + t) * m1
        + (-2.0 * t3 + 3.0 * t2) * p2
        + (t3 - t2) * m2
}

fn transition_width(image: &RgbImage) -> f64 {
    let row = 256usize;
    let base = row * 512 * 3;
    let value = |x: isize| -> f64 {
        let clamped = usize::try_from(x.clamp(0, 511)).expect("位置在 0..512");
        f64::from(image.pixels[base + clamped * 3])
    };
    let cross = |level: f64| -> f64 {
        for x in 1..512isize {
            if value(x - 1) < level && value(x) >= level {
                let p0 = value(x - 2);
                let p1 = value(x - 1);
                let p2 = value(x);
                let p3 = value(x + 1);
                let mut low = 0.0;
                let mut high = 1.0;
                for _ in 0..60 {
                    let mid = (low + high) * 0.5;
                    if hermite(p0, p1, p2, p3, mid) >= level {
                        high = mid;
                    } else {
                        low = mid;
                    }
                }
                return (x - 1) as f64 + 0.5 + (low + high) * 0.5;
            }
        }
        0.5
    };
    cross(229.5) - cross(25.5)
}

#[test]
fn gaussian_sigma_matches_step_transition_width() {
    for sigma in [0.8, 4.0, 20.0, 80.0] {
        let width = transition_width(&step_image(sigma));
        let estimated = width / 2.563;
        let relative = (estimated - sigma).abs() / sigma;
        assert!(
            relative <= 0.10,
            "sigma={sigma} 时过渡宽度 {width}，估计 {estimated}，误差 {relative:.3}"
        );
    }
}

#[test]
fn gaussian_basic_properties() {
    let mut pixels = vec![0u8; 19 * 13 * 3];
    for (index, value) in pixels.iter_mut().enumerate() {
        *value = u8::try_from((index * 37) % 256).expect("取值在 0..256");
    }
    let pattern = RgbImage {
        width: 19,
        height: 13,
        pixels,
    };
    assert_eq!(
        gaussian_blur_rgb(&pattern, 0.0, 0.0).expect("零 sigma 失败"),
        pattern
    );
    let gray = GrayImage::new(19, 13, 77).expect("灰度构造失败");
    assert_eq!(
        gaussian_blur_gray(&gray, 0.0).expect("灰度零 sigma 失败"),
        gray
    );

    let flat = RgbImage::new(37, 29, [100, 100, 100]).expect("均匀图构造失败");
    let blurred = gaussian_blur_rgb(&flat, 4.0, 4.0).expect("均匀图模糊失败");
    assert!(
        blurred
            .pixels
            .iter()
            .all(|&value| (99..=101).contains(&value)),
        "边界处理改变了均匀图的值"
    );
    let flat_gray = GrayImage::new(37, 29, 100).expect("均匀灰度构造失败");
    let blurred_gray = gaussian_blur_gray(&flat_gray, 4.0).expect("均匀灰度模糊失败");
    assert!(
        blurred_gray
            .pixels
            .iter()
            .all(|&value| (99..=101).contains(&value)),
        "灰度边界处理改变了均匀图的值"
    );

    let texture = load_fixture("tex_960x640.png");
    let mut variances = Vec::new();
    for sigma in [0.0, 2.0, 8.0, 32.0, 128.0] {
        let blurred = gaussian_blur_rgb(&texture, sigma, sigma).expect("纹理模糊失败");
        variances.push(laplacian_variance(&blurred));
    }
    for pair in variances.windows(2) {
        assert!(pair[0] > pair[1], "拉普拉斯方差没有严格递减：{variances:?}");
    }
}

fn laplacian_variance(image: &RgbImage) -> f64 {
    let width = usize::try_from(image.width).expect("宽度");
    let height = usize::try_from(image.height).expect("高度");
    let luma = |x: usize, y: usize| -> f64 {
        let index = (y * width + x) * 3;
        0.299 * f64::from(image.pixels[index])
            + 0.587 * f64::from(image.pixels[index + 1])
            + 0.114 * f64::from(image.pixels[index + 2])
    };
    let mut sum = 0.0;
    let mut count = 0usize;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let response = luma(x - 1, y) + luma(x + 1, y) + luma(x, y - 1) + luma(x, y + 1)
                - 4.0 * luma(x, y);
            sum += response * response;
            count += 1;
        }
    }
    sum / count as f64
}

#[test]
fn background_blur_zero_is_plain_resize_and_hundred_blurs() {
    let source = load_fixture("tex_sq_3000.jpg");
    let size = BgSize { w: 600, h: 600 };
    let plain = resize_rgb(&source, size.w, size.h).expect("缩放失败");
    let zero = background_blur(&source, size, 0.0).expect("零模糊失败");
    assert_eq!(zero.pixels, plain.pixels);
    let blurred = background_blur(&source, size, 100.0).expect("模糊失败");
    let difference: f64 = blurred
        .pixels
        .iter()
        .zip(plain.pixels.iter())
        .map(|(&a, &b)| (f64::from(a) - f64::from(b)).abs())
        .sum::<f64>()
        / plain.pixels.len() as f64;
    assert!(
        difference > 5.0,
        "模糊与未模糊的平均绝对差只有 {difference}"
    );
    assert!(background_blur(&source, BgSize { w: 0, h: 10 }, 100.0).is_err());
    assert!(background_blur(&source, BgSize { w: 10, h: 0 }, 100.0).is_err());
}

#[test]
fn blur_rejects_bad_sigma_and_bad_buffers() {
    let image = RgbImage::new(4, 4, [10, 20, 30]).expect("构造失败");
    assert!(gaussian_blur_rgb(&image, -1.0, 0.0).is_err());
    assert!(gaussian_blur_rgb(&image, f64::NAN, 0.0).is_err());
    assert!(gaussian_blur_rgb(&image, f64::INFINITY, 0.0).is_err());
    let broken = RgbImage {
        width: 4,
        height: 4,
        pixels: vec![0; 3],
    };
    assert!(gaussian_blur_rgb(&broken, 1.0, 1.0).is_err());
    let gray = GrayImage::new(4, 4, 0).expect("构造失败");
    assert!(gaussian_blur_gray(&gray, -1.0).is_err());
    let broken_gray = GrayImage {
        width: 4,
        height: 4,
        pixels: vec![0; 2],
    };
    assert!(gaussian_blur_gray(&broken_gray, 1.0).is_err());

    // 单像素宽与各向异性的大 sigma 走镜像与大 sigma 分支。
    let column = GrayImage::new(1, 7, 100).expect("构造失败");
    let blurred = gaussian_blur_gray(&column, 1.5).expect("单列模糊失败");
    assert!(
        blurred
            .pixels
            .iter()
            .all(|&value| (99..=101).contains(&value))
    );
    let anisotropic = gaussian_blur_rgb(&image, 20.0, 0.0).expect("各向异性模糊失败");
    assert_eq!((anisotropic.width, anisotropic.height), (4, 4));
    let vertical_only = gaussian_blur_rgb(&image, 0.0, 2.0).expect("仅纵向模糊失败");
    assert_eq!((vertical_only.width, vertical_only.height), (4, 4));
    let vertical =
        gaussian_blur_gray(&GrayImage::new(5, 5, 80).expect("构造"), 20.0).expect("纵向模糊失败");
    assert!(
        vertical
            .pixels
            .iter()
            .all(|&value| (79..=81).contains(&value))
    );
}

#[test]
fn background_blur_proxy_and_empty_cases() {
    let tiny = RgbImage::new(8, 8, [40, 80, 120]).expect("构造失败");
    let size = BgSize { w: 2100, h: 12 };
    let image = background_blur(&tiny, size, 100.0).expect("大背景模糊失败");
    assert_eq!((image.width, image.height), (2100, 12));
    assert_eq!(image.pixels.len(), 2100 * 12 * 3);
    for pixel in image.pixels.as_chunks::<3>().0 {
        assert!(pixel[0].abs_diff(40) <= 1);
        assert!(pixel[1].abs_diff(80) <= 1);
        assert!(pixel[2].abs_diff(120) <= 1);
    }
    let line = RgbImage::new(1, 1, [90, 90, 90]).expect("构造失败");
    let tall = background_blur(&line, BgSize { w: 1, h: 2100 }, 100.0).expect("窄高背景失败");
    assert_eq!((tall.width, tall.height), (1, 2100));
}
