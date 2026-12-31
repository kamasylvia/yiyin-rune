//! `render::image` 与 `render::resize` 的单元测试。

#![allow(clippy::expect_used, reason = "测试辅助函数失败时直接打印原因")]

use framing_core::codec::{DecodedImage, Format};
use framing_core::render::image::{GrayImage, RgbImage, RgbaImage};
use framing_core::render::resize::{resize_rgb, resize_rgba};

fn decoded(width: u32, height: u32, pixels: Vec<u8>) -> DecodedImage {
    DecodedImage {
        format: Format::Png,
        width,
        height,
        pixels,
        bit_depth: 8,
        orientation: 1,
        density: None,
        icc: None,
        icc_applied: false,
        exif: None,
        xmp: None,
        iptc: None,
    }
}

#[test]
fn image_constructors_fill_and_validate() {
    let rgb = RgbImage::new(2, 1, [1, 2, 3]).expect("RGB 构造失败");
    assert_eq!((rgb.width, rgb.height), (2, 1));
    assert_eq!(rgb.pixels, vec![1, 2, 3, 1, 2, 3]);
    assert!(RgbImage::new(0, 1, [0, 0, 0]).is_err());
    assert!(RgbImage::new(1, 0, [0, 0, 0]).is_err());
    assert!(RgbImage::new(u32::MAX, u32::MAX, [0, 0, 0]).is_err());

    let gray = GrayImage::new(3, 2, 7).expect("灰度构造失败");
    assert_eq!(gray.pixels, vec![7; 6]);
    assert!(GrayImage::new(0, 2, 0).is_err());
    assert!(GrayImage::new(u32::MAX, u32::MAX, 0).is_err());

    let rgba = RgbaImage::new(1, 2, [9, 8, 7, 6]).expect("RGBA 构造失败");
    assert_eq!(rgba.pixels, vec![9, 8, 7, 6, 9, 8, 7, 6]);
    assert!(RgbaImage::new(0, 0, [0; 4]).is_err());
    assert!(RgbaImage::new(u32::MAX, u32::MAX, [0; 4]).is_err());
}

#[test]
fn from_decoded_and_png_encoding() {
    let image =
        RgbImage::from_decoded(&decoded(2, 1, vec![1, 2, 3, 4, 5, 6])).expect("from_decoded 失败");
    assert_eq!(image.pixels, vec![1, 2, 3, 4, 5, 6]);
    let png = image.encode_png().expect("RGB PNG 编码失败");
    assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);

    assert!(RgbImage::from_decoded(&decoded(0, 1, vec![])).is_err());
    assert!(RgbImage::from_decoded(&decoded(2, 1, vec![1, 2, 3])).is_err());

    let broken = RgbImage {
        width: 2,
        height: 1,
        pixels: vec![1, 2, 3],
    };
    assert!(broken.encode_png().is_err());

    let mut rgba = RgbaImage::new(1, 1, [1, 2, 3, 4]).expect("RGBA 构造失败");
    let png = rgba.encode_png().expect("RGBA PNG 编码失败");
    assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    rgba.pixels.truncate(3);
    assert!(rgba.encode_png().is_err());
}

#[test]
fn resize_copies_same_size_and_resizes_both_formats() {
    let source = RgbImage::new(4, 2, [10, 20, 30]).expect("RGB 构造失败");
    let same = resize_rgb(&source, 4, 2).expect("同尺寸缩放失败");
    assert_eq!(same, source);

    let small = resize_rgb(&source, 2, 1).expect("缩小失败");
    assert_eq!((small.width, small.height), (2, 1));
    assert_eq!(small.pixels.len(), 2 * 3);
    for pixel in small.pixels.as_chunks::<3>().0 {
        assert_eq!(pixel, &[10, 20, 30], "缩小后的像素 {small:?}");
    }

    let large = resize_rgb(&source, 8, 4).expect("放大失败");
    assert_eq!((large.width, large.height), (8, 4));
    assert_eq!(large.pixels.len(), 8 * 4 * 3);

    let rgba = RgbaImage::new(4, 4, [100, 150, 200, 128]).expect("RGBA 构造失败");
    assert_eq!(resize_rgba(&rgba, 4, 4).expect("同尺寸 RGBA"), rgba);
    let down = resize_rgba(&rgba, 2, 2).expect("RGBA 缩小失败");
    assert_eq!((down.width, down.height), (2, 2));
    for pixel in down.pixels.as_chunks::<4>().0 {
        assert!(pixel[0].abs_diff(100) <= 4, "RGBA 缩小像素 {pixel:?}");
        assert!(pixel[1].abs_diff(150) <= 4, "RGBA 缩小像素 {pixel:?}");
        assert!(pixel[2].abs_diff(200) <= 4, "RGBA 缩小像素 {pixel:?}");
        assert!(pixel[3].abs_diff(128) <= 4, "RGBA 缩小像素 {pixel:?}");
    }

    let same_width = resize_rgb(&source, 4, 1).expect("只改高度失败");
    assert_eq!((same_width.width, same_width.height), (4, 1));
    let rgba_same_width = resize_rgba(&rgba, 4, 2).expect("只改高度 RGBA 失败");
    assert_eq!((rgba_same_width.width, rgba_same_width.height), (4, 2));
    assert!(resize_rgb(&source, 0, 2).is_err());
    let broken = RgbImage {
        width: 4,
        height: 2,
        pixels: vec![0; 3],
    };
    assert!(resize_rgb(&broken, 2, 2).is_err());
    let broken_rgba = RgbaImage {
        width: 2,
        height: 2,
        pixels: vec![0; 4],
    };
    assert!(resize_rgba(&broken_rgba, 1, 1).is_err());
}

#[test]
fn gray_image_constructs_and_validates_via_blur() {
    let gray = GrayImage::new(2, 2, 9).expect("灰度构造失败");
    assert_eq!(gray.pixels.len(), 4);
    let blurred = framing_core::render::blur::gaussian_blur_gray(&gray, 0.0).expect("零 sigma");
    assert_eq!(blurred, gray);
}
