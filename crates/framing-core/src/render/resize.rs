//! 图像缩放：`fast_image_resize` 的 Lanczos3 卷积。

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

use crate::error::Error;

use super::image::{GrayImage, RgbImage, RgbaImage, alloc_filled, checked_len};

/// 用 Lanczos3 把 RGB8 图像缩放到 `width × height`。
///
/// 目标宽高为零、像素长度与尺寸不符、字节数溢出或缩放库报错时返回错误。目标尺寸与源
/// 尺寸相同时原样拷贝，结果逐字节相同。
///
/// ```
/// use framing_core::render::image::RgbImage;
/// use framing_core::render::resize::resize_rgb;
/// let source = RgbImage::new(4, 2, [10, 20, 30]).unwrap();
/// let resized = resize_rgb(&source, 8, 4).unwrap();
/// assert_eq!((resized.width, resized.height), (8, 4));
/// let same = resize_rgb(&source, 4, 2).unwrap();
/// assert_eq!(same.pixels, source.pixels);
/// ```
pub fn resize_rgb(source: &RgbImage, width: u32, height: u32) -> Result<RgbImage, Error> {
    let pixels = resize_pixels(
        &source.pixels,
        source.width,
        source.height,
        width,
        height,
        3,
        PixelType::U8x3,
        "RGB",
    )?;
    Ok(RgbImage {
        width,
        height,
        pixels,
    })
}

/// 用 Lanczos3 把非预乘 RGBA8888 图像缩放到 `width × height`。
///
/// 缩放时考虑 alpha 通道的预乘权重；目标尺寸与源尺寸相同时原样拷贝。
///
/// ```
/// use framing_core::render::image::RgbaImage;
/// use framing_core::render::resize::resize_rgba;
/// let source = RgbaImage::new(2, 2, [255, 0, 0, 128]).unwrap();
/// let resized = resize_rgba(&source, 1, 1).unwrap();
/// assert_eq!(resized.pixels, vec![255, 0, 0, 128]);
/// ```
pub fn resize_rgba(source: &RgbaImage, width: u32, height: u32) -> Result<RgbaImage, Error> {
    let pixels = resize_pixels(
        &source.pixels,
        source.width,
        source.height,
        width,
        height,
        4,
        PixelType::U8x4,
        "RGBA",
    )?;
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

/// 用 Lanczos3 把灰度图缩放到 `width × height`（影子遮罩的大画布回缩用）。
pub(crate) fn resize_gray(source: &GrayImage, width: u32, height: u32) -> Result<GrayImage, Error> {
    let pixels = resize_pixels(
        &source.pixels,
        source.width,
        source.height,
        width,
        height,
        1,
        PixelType::U8,
        "灰度",
    )?;
    Ok(GrayImage {
        width,
        height,
        pixels,
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "RGB、RGBA 与灰度共用一份缩放实现，尺寸、通道数与像素类型逐参传入最直白"
)]
fn resize_pixels(
    source: &[u8],
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
    channels: usize,
    pixel_type: PixelType,
    what: &str,
) -> Result<Vec<u8>, Error> {
    let channels_u = channels;
    let src_len = checked_len(source_width, source_height, channels_u, what)?;
    if source.len() != src_len {
        return Err(Error::invalid_data(format!(
            "{what} 图像像素长度与尺寸不符"
        )));
    }
    let dst_len = checked_len(width, height, channels_u, what)?;
    if width == source_width && height == source_height {
        let mut out = Vec::new();
        out.try_reserve_exact(src_len)
            .map_err(|_| Error::invalid_data(format!("{what} 图像内存分配失败")))?;
        out.extend_from_slice(source);
        return Ok(out);
    }

    let src_image = ImageRef::new(source_width, source_height, source, pixel_type)
        .map_err(|error| Error::invalid_data(format!("缩放源图构造失败：{error}")))?;
    let zeroed = alloc_filled(dst_len, 1, &[0], what)?;
    let mut dst_image = Image::from_vec_u8(width, height, zeroed, pixel_type)
        .map_err(|error| Error::invalid_data(format!("缩放目标图构造失败：{error}")))?;
    let mut resizer = Resizer::new();
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
    resizer
        .resize(&src_image, &mut dst_image, &options)
        .map_err(|error| Error::invalid_data(format!("{what} 缩放失败：{error}")))?;
    Ok(dst_image.into_vec())
}
