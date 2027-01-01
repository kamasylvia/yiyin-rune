//! 合成：白色不透明画布上按 source-over 依次贴主图、遮罩与文字图层。

use tiny_skia::{Color, ColorU8, IntSize, Pixmap, PixmapPaint, Transform};

use crate::error::Error;
use crate::geom::Position;
use crate::text::raster::RasterImage as TextLayerImage;

use super::image::{RgbImage, RgbaImage};
use super::resize::resize_rgba;

/// 一个要贴到画布上的文字图层及其左上角位置。
#[derive(Debug, Clone, Copy)]
pub struct TextOverlay<'a> {
    /// 非预乘 RGBA 文字图层。
    pub image: &'a TextLayerImage,
    /// 图层左上角在画布上的位置（像素）。
    pub at: Position,
}

/// 把背景层、主图、遮罩与文字合成为不透明的 RGB8 画布。
///
/// 顺序：白色不透明画布 → 主图贴在 `main_at` → 遮罩（`None` 时不画；尺寸与画布不同时
/// 先 Lanczos3 放大到背景尺寸）居中贴上 → 文字图层按切片顺序贴在各自的 `at`。全部是
/// source-over。`bg` 用于确定画布尺寸并校验；背景像素由遮罩层提供。
///
/// 图像尺寸为零、像素长度不符或位置超出 `i32` 范围时返回错误。
///
/// ```
/// use framing_core::geom::Position;
/// use framing_core::render::composite::composite;
/// use framing_core::render::image::{RgbImage, RgbaImage};
/// let bg = RgbImage::new(2, 2, [0, 0, 0]).unwrap();
/// let main = RgbImage::new(1, 1, [10, 20, 30]).unwrap();
/// let mut mask = RgbaImage::new(2, 2, [200, 100, 50, 255]).unwrap();
/// mask.pixels[12..16].copy_from_slice(&[0, 0, 0, 0]);
/// let out = composite(&bg, &main, Position { left: 1, top: 1 }, Some(&mask), &[]).unwrap();
/// assert_eq!(&out.pixels[0..3], &[200, 100, 50]);
/// assert_eq!(&out.pixels[9..12], &[10, 20, 30]);
/// ```
pub fn composite(
    bg: &RgbImage,
    main: &RgbImage,
    main_at: Position,
    mask: Option<&RgbaImage>,
    texts: &[TextOverlay<'_>],
) -> Result<RgbImage, Error> {
    bg.validate()?;
    main.validate()?;
    let mut canvas = Pixmap::new(bg.width, bg.height)
        .ok_or_else(|| Error::invalid_data("合成画布尺寸过大或为零"))?;
    canvas.fill(Color::WHITE);

    draw_rgb(&mut canvas, main, main_at.left, main_at.top)?;

    if let Some(mask) = mask {
        let resized = if mask.width != bg.width || mask.height != bg.height {
            Some(resize_rgba(mask, bg.width, bg.height)?)
        } else {
            None
        };
        let mask_image = resized.as_ref().unwrap_or(mask);
        let pixels = premultiply(&mask_image.pixels, mask_image.width, mask_image.height)?;
        let size = IntSize::from_wh(mask_image.width, mask_image.height)
            .ok_or_else(|| Error::invalid_data("遮罩尺寸过大"))?;
        let pixmap = Pixmap::from_vec(pixels, size)
            .ok_or_else(|| Error::invalid_data("遮罩像素缓冲区构造失败"))?;
        let left = i32::try_from((bg.width.saturating_sub(mask_image.width)) / 2)
            .map_err(|_| Error::invalid_data("遮罩位置超出范围"))?;
        let top = i32::try_from((bg.height.saturating_sub(mask_image.height)) / 2)
            .map_err(|_| Error::invalid_data("遮罩位置超出范围"))?;
        canvas.draw_pixmap(
            left,
            top,
            pixmap.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    draw_texts(&mut canvas, texts)?;
    finish(canvas, bg.width, bg.height)
}

fn draw_texts(canvas: &mut Pixmap, texts: &[TextOverlay<'_>]) -> Result<(), Error> {
    for text in texts {
        let image = text.image;
        if image.width == 0 || image.height == 0 {
            continue;
        }
        let pixels = premultiply(&image.pixels, image.width, image.height)?;
        let size = IntSize::from_wh(image.width, image.height)
            .ok_or_else(|| Error::invalid_data("文字图层尺寸过大"))?;
        let pixmap = Pixmap::from_vec(pixels, size)
            .ok_or_else(|| Error::invalid_data("文字图层像素缓冲区构造失败"))?;
        let left =
            i32::try_from(text.at.left).map_err(|_| Error::invalid_data("文字图层位置超出范围"))?;
        let top =
            i32::try_from(text.at.top).map_err(|_| Error::invalid_data("文字图层位置超出范围"))?;
        canvas.draw_pixmap(
            left,
            top,
            pixmap.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    Ok(())
}

fn finish(canvas: Pixmap, width: u32, height: u32) -> Result<RgbImage, Error> {
    let data = canvas.take();
    let pixel_count = usize::try_from(width)
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(height).ok()?))
        .ok_or_else(|| Error::invalid_data("画布像素数溢出"))?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(pixel_count * 3)
        .map_err(|_| Error::invalid_data("合成结果内存分配失败"))?;
    for pixel in data.as_chunks::<4>().0 {
        pixels.extend_from_slice(&pixel[..3]);
    }
    Ok(RgbImage {
        width,
        height,
        pixels,
    })
}

/// 在已有的不透明 RGB 画布上继续绘制文字图层。
pub(crate) fn composite_texts_over_base(
    base: RgbImage,
    texts: &[TextOverlay<'_>],
) -> Result<RgbImage, Error> {
    base.validate()?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(base.pixels.len() / 3 * 4)
        .map_err(|_| Error::invalid_data("文字合成缓冲区分配失败"))?;
    for pixel in base.pixels.as_chunks::<3>().0 {
        pixels.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }
    let size = IntSize::from_wh(base.width, base.height)
        .ok_or_else(|| Error::invalid_data("文字合成画布尺寸过大"))?;
    let mut canvas = Pixmap::from_vec(pixels, size)
        .ok_or_else(|| Error::invalid_data("文字合成画布缓冲区构造失败"))?;
    draw_texts(&mut canvas, texts)?;
    finish(canvas, base.width, base.height)
}

fn draw_rgb(canvas: &mut Pixmap, image: &RgbImage, left: u32, top: u32) -> Result<(), Error> {
    let len = image.validate()?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(len / 3 * 4)
        .map_err(|_| Error::invalid_data("主图像素缓冲区分配失败"))?;
    for pixel in image.pixels.as_chunks::<3>().0 {
        pixels.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }
    let size = IntSize::from_wh(image.width, image.height)
        .ok_or_else(|| Error::invalid_data("主图尺寸过大"))?;
    let pixmap = Pixmap::from_vec(pixels, size)
        .ok_or_else(|| Error::invalid_data("主图像素缓冲区构造失败"))?;
    let x = i32::try_from(left).map_err(|_| Error::invalid_data("主图位置超出范围"))?;
    let y = i32::try_from(top).map_err(|_| Error::invalid_data("主图位置超出范围"))?;
    canvas.draw_pixmap(
        x,
        y,
        pixmap.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Ok(())
}

pub(crate) fn premultiply(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(height).ok()?))
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| Error::invalid_data("图层像素数溢出"))?;
    if pixels.len() != expected {
        return Err(Error::invalid_data("图层像素长度与尺寸不符"));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(expected)
        .map_err(|_| Error::invalid_data("图层像素缓冲区分配失败"))?;
    for pixel in pixels.as_chunks::<4>().0 {
        let premultiplied =
            ColorU8::from_rgba(pixel[0], pixel[1], pixel[2], pixel[3]).premultiply();
        out.extend_from_slice(&[
            premultiplied.red(),
            premultiplied.green(),
            premultiplied.blue(),
            premultiplied.alpha(),
        ]);
    }
    Ok(out)
}
