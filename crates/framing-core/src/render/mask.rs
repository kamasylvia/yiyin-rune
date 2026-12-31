//! 压暗蒙层与阴影遮罩：平均亮度、三档蒙层灰度、圆角矩形的阴影与内部透明化。

use crate::error::Error;
use crate::geom::MaskGeometry;

use super::blur::gaussian_blur_gray;
use super::image::{GrayImage, RgbImage, RgbaImage, checked_len};
use super::resize::{resize_gray, resize_rgb};

/// 计算全图 `(r + g + b) / 3` 的均值。
///
/// 图像宽高为零或像素长度不符时按实际像素数计算；没有像素时返回 0。
///
/// ```
/// use framing_core::render::image::RgbImage;
/// use framing_core::render::mask::average_brightness;
/// let image = RgbImage::new(1, 1, [90, 60, 30]).unwrap();
/// assert!((average_brightness(&image) - 60.0).abs() < 1e-9);
/// ```
pub fn average_brightness(image: &RgbImage) -> f64 {
    let pixel_count = image.pixels.len() / 3;
    if pixel_count == 0 {
        return 0.0;
    }
    let mut total = 0.0;
    for pixel in image.pixels.as_chunks::<3>().0 {
        total += (f64::from(pixel[0]) + f64::from(pixel[1]) + f64::from(pixel[2])) / 3.0;
    }
    total / pixel_count as f64
}

/// 按平均亮度取蒙层灰度：`< 15` 是 180，`< 20` 是 158，`< 40` 是 128，其余是 0。
///
/// 蒙层以 0.2 的透明度铺满整张画布；灰度 0 是黑色压暗。
///
/// ```
/// use framing_core::render::mask::overlay_gray;
/// assert_eq!(overlay_gray(14.9), 180);
/// assert_eq!(overlay_gray(15.0), 158);
/// assert_eq!(overlay_gray(20.0), 128);
/// assert_eq!(overlay_gray(40.0), 0);
/// ```
pub fn overlay_gray(average_brightness: f64) -> u8 {
    if average_brightness < 15.0 {
        180
    } else if average_brightness < 20.0 {
        158
    } else if average_brightness < 40.0 {
        128
    } else {
        0
    }
}

/// 把 `rgba(gray, gray, gray, 0.2)` 的蒙层以 source-over 铺到不透明的 RGB 图上。
///
/// 每个通道按 `round(原值 × 0.8 + gray × 0.2)` 计算。
///
/// ```
/// use framing_core::render::image::RgbImage;
/// use framing_core::render::mask::apply_overlay;
/// let image = RgbImage::new(1, 1, [100, 100, 100]).unwrap();
/// assert_eq!(apply_overlay(&image, 180).pixels, vec![116, 116, 116]);
/// ```
pub fn apply_overlay(image: &RgbImage, gray: u8) -> RgbImage {
    let target = f64::from(gray) * 0.2;
    let mut pixels = Vec::with_capacity(image.pixels.len());
    for pixel in image.pixels.as_chunks::<3>().0 {
        for &channel in pixel {
            let value = f64::from(channel) * 0.8 + target;
            pixels.push(round_to_u8(value));
        }
    }
    // 像素长度若不齐（公开字段可直接构造），补足到原长度以保持形状。
    pixels.resize(image.pixels.len(), 0);
    RgbImage {
        width: image.width,
        height: image.height,
        pixels,
    }
}

/// 阴影遮罩的产出。
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowMask {
    /// 非预乘 RGBA 遮罩：圆角矩形内部透明，外部不透明，边线带抗锯齿。
    pub image: RgbaImage,
    /// 画布背景铺蒙层前的平均亮度。
    pub average_brightness: f64,
    /// 实际使用的蒙层灰度；纯色背景不铺蒙层时为 0。
    pub overlay_gray: u8,
    /// 遮罩画布像素上的高斯标准差；不画阴影时是 0。
    pub shadow_sigma: f64,
}

/// 生成阴影遮罩：把背景缩放进遮罩画布、铺压暗蒙层、画圆角矩形阴影并清掉矩形内部。
///
/// 对应遗留 `genMainImgShadow()`。`geometry.blur > 0` 时阴影标准差为 `geometry.blur / 2`，
/// 否则不画阴影；画布长边超过 2048 时先在缩小的形状上模糊再放大。
///
/// ```
/// use framing_core::geom::MaskGeometry;
/// use framing_core::render::image::RgbImage;
/// use framing_core::render::mask::shadow_mask;
/// let bg = RgbImage::new(32, 32, [200, 200, 200]).unwrap();
/// let geometry = MaskGeometry {
///     canvas_width: 32,
///     canvas_height: 32,
///     rate: 1.0,
///     rect_x: 8.0,
///     rect_y: 8.0,
///     rect_width: 16,
///     rect_height: 16,
///     corner_radius: 0.0,
///     blur: 4.0,
/// };
/// let mask = shadow_mask(&bg, &geometry).unwrap();
/// assert_eq!(mask.shadow_sigma, 2.0);
/// assert_eq!(&mask.image.pixels[(16 * 32 + 16) * 4..][..4], &[0, 0, 0, 0]);
/// assert_eq!(mask.image.pixels[(16 * 32 + 2) * 4 + 3], 255);
/// ```
pub fn shadow_mask(bg: &RgbImage, geometry: &MaskGeometry) -> Result<ShadowMask, Error> {
    let canvas = canvas_background(bg, geometry)?;
    let average = average_brightness(&canvas);
    let gray = overlay_gray(average);
    let overlaid = apply_overlay(&canvas, gray);
    shadow_mask_over(&overlaid, geometry, average, gray)
}

/// 在已经缩放到遮罩画布并铺好蒙层的背景上画阴影、清矩形内部。
///
/// 供逐步骤计时的调用方复用；`bg_canvas` 的尺寸必须等于 `geometry.canvas_width ×
/// geometry.canvas_height`。纯色背景不铺蒙层时传未铺蒙层的画布，`overlay_gray` 传 0。
///
/// ```
/// use framing_core::geom::MaskGeometry;
/// use framing_core::render::image::RgbImage;
/// use framing_core::render::mask::shadow_mask_over;
/// let canvas = RgbImage::new(8, 8, [50, 50, 50]).unwrap();
/// let geometry = MaskGeometry {
///     canvas_width: 8,
///     canvas_height: 8,
///     rate: 1.0,
///     rect_x: 2.0,
///     rect_y: 2.0,
///     rect_width: 4,
///     rect_height: 4,
///     corner_radius: 0.0,
///     blur: 0.0,
/// };
/// let mask = shadow_mask_over(&canvas, &geometry, 50.0, 0).unwrap();
/// assert_eq!(mask.shadow_sigma, 0.0);
/// assert_eq!(&mask.image.pixels[(4 * 8 + 4) * 4..][..4], &[0, 0, 0, 0]);
/// assert_eq!(mask.image.pixels[(0 * 8 + 0) * 4 + 3], 255);
/// ```
pub fn shadow_mask_over(
    bg_canvas: &RgbImage,
    geometry: &MaskGeometry,
    average_brightness: f64,
    overlay_gray: u8,
) -> Result<ShadowMask, Error> {
    let canvas_len = checked_len(
        geometry.canvas_width,
        geometry.canvas_height,
        3,
        "阴影遮罩画布",
    )?;
    if bg_canvas.width != geometry.canvas_width || bg_canvas.height != geometry.canvas_height {
        return Err(Error::invalid_data("阴影遮罩的输入背景尺寸与画布尺寸不符"));
    }
    let bg_len = bg_canvas.validate()?;
    debug_assert_eq!(canvas_len, bg_len);

    let shadow_sigma = if geometry.blur > 0.0 {
        geometry.blur / 2.0
    } else {
        0.0
    };
    let shadow_indicator = if shadow_sigma > 0.0 {
        Some(build_shadow_indicator(geometry, shadow_sigma)?)
    } else {
        None
    };

    let width = usize::try_from(geometry.canvas_width).unwrap_or(0);
    let height = usize::try_from(geometry.canvas_height).unwrap_or(0);
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(canvas_len / 3 * 4)
        .map_err(|_| Error::invalid_data("阴影遮罩内存分配失败"))?;
    pixels.resize(canvas_len / 3 * 4, 0);

    for y in 0..height {
        let center_y = y as f64 + 0.5;
        for x in 0..width {
            let center_x = x as f64 + 0.5;
            let pixel_index = y * width + x;
            let inside = rounded_rect_coverage(center_x, center_y, geometry, 1.0);
            let alpha = round_to_u8((1.0 - inside) * 255.0);
            let dst = pixel_index * 4;
            if alpha == 0 {
                continue;
            }
            let opacity = match &shadow_indicator {
                Some(indicator) => f64::from(indicator.pixels[pixel_index]) / 255.0,
                None => 0.0,
            };
            let src = pixel_index * 3;
            for channel in 0..3 {
                let base = f64::from(bg_canvas.pixels[src + channel]);
                pixels[dst + channel] = round_to_u8(base * (1.0 - opacity));
            }
            pixels[dst + 3] = alpha;
        }
    }
    Ok(ShadowMask {
        image: RgbaImage {
            width: geometry.canvas_width,
            height: geometry.canvas_height,
            pixels,
        },
        average_brightness,
        overlay_gray,
        shadow_sigma,
    })
}

fn canvas_background(bg: &RgbImage, geometry: &MaskGeometry) -> Result<RgbImage, Error> {
    bg.validate()?;
    if geometry.canvas_width == 0 || geometry.canvas_height == 0 {
        return Err(Error::invalid_data("阴影遮罩画布尺寸不能为零"));
    }
    if bg.width == geometry.canvas_width && bg.height == geometry.canvas_height {
        return Ok(bg.clone());
    }
    resize_rgb(bg, geometry.canvas_width, geometry.canvas_height)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "画布尺寸非零且缩放系数不超过 1，结果夹在 1 到 u32 上限之间"
)]
fn shadow_proxy_size(width: u32, height: u32) -> (u32, u32) {
    let max_side = f64::from(width.max(height));
    if max_side <= 2048.0 {
        return (width, height);
    }
    let factor = 2048.0 / max_side;
    let proxy_w = (f64::from(width) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    let proxy_h = (f64::from(height) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    (proxy_w, proxy_h)
}

/// 阴影指示器的代理图：在不超过 2048 的代理画布上按 SDF 覆盖率做高斯模糊；
/// 整图画布由 [`build_shadow_indicator`] 再放大到遮罩画布尺寸，分块渲染直接按坐标取样。
pub(crate) fn shadow_indicator_proxy(
    geometry: &MaskGeometry,
    sigma: f64,
) -> Result<GrayImage, Error> {
    let (proxy_w, proxy_h) = shadow_proxy_size(geometry.canvas_width, geometry.canvas_height);
    let scale_x = f64::from(proxy_w) / f64::from(geometry.canvas_width);
    let scale_y = f64::from(proxy_h) / f64::from(geometry.canvas_height);
    let sample_scale = (scale_x + scale_y) * 0.5;
    let mut cover = GrayImage::new(proxy_w, proxy_h, 0)?;
    let width = usize::try_from(proxy_w).unwrap_or(0);
    let height = usize::try_from(proxy_h).unwrap_or(0);
    for y in 0..height {
        let canvas_y = (y as f64 + 0.5) / scale_y;
        for x in 0..width {
            let canvas_x = (x as f64 + 0.5) / scale_x;
            let coverage = rounded_rect_coverage(canvas_x, canvas_y, geometry, sample_scale);
            cover.pixels[y * width + x] = round_to_u8(coverage * 255.0);
        }
    }
    gaussian_blur_gray(&cover, sigma * sample_scale)
}

fn build_shadow_indicator(geometry: &MaskGeometry, sigma: f64) -> Result<GrayImage, Error> {
    let blurred = shadow_indicator_proxy(geometry, sigma)?;
    if blurred.width == geometry.canvas_width && blurred.height == geometry.canvas_height {
        Ok(blurred)
    } else {
        resize_gray(&blurred, geometry.canvas_width, geometry.canvas_height)
    }
}

/// 圆角矩形的像素覆盖率（1 在矩形内，0 在矩形外，边线附近平滑过渡）。
pub(crate) fn rounded_rect_coverage(
    x: f64,
    y: f64,
    geometry: &MaskGeometry,
    pixel_scale: f64,
) -> f64 {
    if geometry.rect_width == 0 || geometry.rect_height == 0 {
        return 0.0;
    }
    let half_w = f64::from(geometry.rect_width) * 0.5;
    let half_h = f64::from(geometry.rect_height) * 0.5;
    let radius = geometry.corner_radius.max(0.0).min(half_w).min(half_h);
    let center_x = geometry.rect_x + half_w;
    let center_y = geometry.rect_y + half_h;
    let px = (x - center_x).abs() - (half_w - radius);
    let py = (y - center_y).abs() - (half_h - radius);
    let outside_x = px.max(0.0);
    let outside_y = py.max(0.0);
    let outside = (outside_x * outside_x + outside_y * outside_y).sqrt();
    let inside = px.max(py).min(0.0);
    let distance = outside + inside - radius;
    (0.5 - distance * pixel_scale).clamp(0.0, 1.0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "调用处结果夹在 0.0 到 255.0 的闭区间后再取整"
)]
pub(crate) fn round_to_u8(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
