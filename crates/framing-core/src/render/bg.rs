//! 背景生成：纯色背景、模糊背景与模糊量换算。
//!
//! 模糊量把遗留的盒式模糊半径换算成高斯标准差，量级与遗留一致；纯色背景直接生成精确色，
//! 不经过 JPEG 往返。`bg_blur` 为 0 时完全不模糊。

use crate::error::Error;
use crate::geom::BgSize;

use super::blur::gaussian_blur_rgb;
use super::image::RgbImage;
use super::resize::resize_rgb;

/// 解析 CSS 颜色字符串，返回 RGB8，alpha 丢弃。
///
/// 支持 `#rgb`、`#rrggbb`、`rgb()`、`rgba()` 与命名颜色；解析失败返回错误。
///
/// ```
/// use framing_core::render::bg::parse_color;
/// assert_eq!(parse_color("#abc").unwrap(), [170, 187, 204]);
/// assert_eq!(parse_color("rgba(34, 51, 68, 0.5)").unwrap(), [34, 51, 68]);
/// assert!(parse_color("not-a-color").is_err());
/// ```
pub fn parse_color(css: &str) -> Result<[u8; 3], Error> {
    let color = csscolorparser::parse(css)
        .map_err(|error| Error::invalid_data(format!("无法解析颜色 {css:?}：{error}")))?;
    let [r, g, b, _] = color.to_rgba8();
    Ok([r, g, b])
}

/// 遗留的盒式模糊半径 `R = ceil(200 × bg_blur / 100)`。
///
/// 非正值返回 0。
///
/// ```
/// use framing_core::render::bg::blur_radius;
/// assert_eq!(blur_radius(1.0), 2.0);
/// assert_eq!(blur_radius(50.0), 100.0);
/// assert_eq!(blur_radius(150.0), 300.0);
/// assert_eq!(blur_radius(0.0), 0.0);
/// ```
pub fn blur_radius(bg_blur: f64) -> f64 {
    if !bg_blur.is_finite() || bg_blur <= 0.0 {
        return 0.0;
    }
    (2.0 * bg_blur).ceil()
}

/// 把 `bg_blur` 换算成成品像素上的高斯标准差 `(sigma_x, sigma_y)`。
///
/// 遗留在 3025×3025 的方形图上横纵各做两遍宽度 `2R+1` 的盒式模糊，每轴标准差
/// `S = sqrt((2R² + 2R) / 3)`；拉伸到背景尺寸后乘以 `bg.w / 3025`、`bg.h / 3025`。
/// `bg_blur` 非正时返回 `(0, 0)`。
///
/// ```
/// use framing_core::geom::BgSize;
/// use framing_core::render::bg::blur_sigma;
/// let (x, y) = blur_sigma(100.0, BgSize { w: 3025, h: 3025 });
/// assert!((x - 163.7).abs() < 0.1);
/// assert!((y - 163.7).abs() < 0.1);
/// assert_eq!(blur_sigma(0.0, BgSize { w: 3025, h: 3025 }), (0.0, 0.0));
/// ```
pub fn blur_sigma(bg_blur: f64, size: BgSize) -> (f64, f64) {
    let radius = blur_radius(bg_blur);
    if radius <= 0.0 {
        return (0.0, 0.0);
    }
    let sigma_3025 = ((2.0 * radius * radius + 2.0 * radius) / 3.0).sqrt();
    let scale_x = f64::from(size.w) / 3025.0;
    let scale_y = f64::from(size.h) / 3025.0;
    (sigma_3025 * scale_x, sigma_3025 * scale_y)
}

/// 按背景尺寸生成纯色图，每个像素精确等于解析出的颜色。
///
/// 颜色解析失败或尺寸为零时返回错误。
///
/// ```
/// use framing_core::geom::BgSize;
/// use framing_core::render::bg::background_solid;
/// let image = background_solid(BgSize { w: 2, h: 1 }, "#222222").unwrap();
/// assert_eq!(image.pixels, vec![34, 34, 34, 34, 34, 34]);
/// ```
pub fn background_solid(size: BgSize, css_color: &str) -> Result<RgbImage, Error> {
    let color = parse_color(css_color)?;
    RgbImage::new(size.w, size.h, color)
}

/// 模糊背景的低频代理（`proxy_size(size)` 大小）：源图缩到代理尺寸并模糊；
/// `bg_blur` 无效（sigma 为零）时只缩不糊。分块渲染按画布坐标直接从代理取样，
/// 等价于整图路径把代理放大到整张画布后再裁剪。
pub(crate) fn blurred_background_proxy(
    source: &RgbImage,
    size: BgSize,
    bg_blur: f64,
) -> Result<RgbImage, Error> {
    if size.w == 0 || size.h == 0 {
        return Err(Error::invalid_data("背景尺寸的宽高不能为零"));
    }
    let (sigma_x, sigma_y) = blur_sigma(bg_blur, size);
    let (proxy_w, proxy_h) = proxy_size(size);
    let proxy = resize_rgb(source, proxy_w, proxy_h)?;
    if sigma_x == 0.0 {
        return Ok(proxy);
    }
    let sigma_proxy_x = sigma_x * f64::from(proxy_w) / f64::from(size.w);
    let sigma_proxy_y = sigma_y * f64::from(proxy_h) / f64::from(size.h);
    gaussian_blur_rgb(&proxy, sigma_proxy_x, sigma_proxy_y)
}

/// 生成模糊背景：主图缩放到长边不超过 2048 的代理图，高斯模糊，再放大到背景尺寸。
///
/// 代理图尺寸为背景尺寸乘以 `f = min(1, 2048 / max(bg.w, bg.h))` 后四舍五入、至少 1 像素；
/// 模糊标准差按代理图比例换算，模糊完用 Lanczos3 放大。`bg_blur` 非正时只把源图缩放到
/// 背景尺寸。源图像素长度不符、目标尺寸为零或参数非法时返回错误。
///
/// ```
/// use framing_core::geom::BgSize;
/// use framing_core::render::bg::background_blur;
/// use framing_core::render::image::RgbImage;
/// let source = RgbImage::new(2, 2, [100, 100, 100]).unwrap();
/// let bg = background_blur(&source, BgSize { w: 4, h: 4 }, 0.0).unwrap();
/// assert_eq!((bg.width, bg.height), (4, 4));
/// assert_eq!(bg.pixels[..3], [100, 100, 100]);
/// ```
pub fn background_blur(source: &RgbImage, size: BgSize, bg_blur: f64) -> Result<RgbImage, Error> {
    if size.w == 0 || size.h == 0 {
        return Err(Error::invalid_data("背景尺寸的宽高不能为零"));
    }
    let (sigma_x, sigma_y) = blur_sigma(bg_blur, size);
    if sigma_x == 0.0 {
        return resize_rgb(source, size.w, size.h);
    }
    let (proxy_w, proxy_h) = proxy_size(size);
    let proxy = resize_rgb(source, proxy_w, proxy_h)?;
    let sigma_proxy_x = sigma_x * f64::from(proxy_w) / f64::from(size.w);
    let sigma_proxy_y = sigma_y * f64::from(proxy_h) / f64::from(size.h);
    let blurred = gaussian_blur_rgb(&proxy, sigma_proxy_x, sigma_proxy_y)?;
    if proxy_w == size.w && proxy_h == size.h {
        Ok(blurred)
    } else {
        resize_rgb(&blurred, size.w, size.h)
    }
}

/// 模糊背景的代理图尺寸。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "背景尺寸已校验非零，缩放系数不超过 1，结果夹在 1 到 u32 上限之间"
)]
fn proxy_size(size: BgSize) -> (u32, u32) {
    let max_side = f64::from(size.w.max(size.h));
    let factor = (2048.0 / max_side).min(1.0);
    let width = (f64::from(size.w) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    let height = (f64::from(size.h) * factor)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32;
    (width, height)
}
