//! 可分离高斯模糊：有限冲激响应 ±3σ、边界镜像、超大 σ 先降采样再模糊。
//!
//! 同一份实现服务 RGB8 与灰度图；核心不开线程。

use crate::error::Error;

use super::image::{GrayImage, RgbImage, checked_len};

/// 对 RGB8 图像做可分离高斯模糊，横纵方向可分别指定标准差。
///
/// σ 为 0 的方向不模糊；两个方向都为 0 时原样拷贝。σ 为负、非有限值，图像尺寸为零或
/// 像素长度不符时返回错误。σ 大于 8 像素的方向先按整数倍做盒式缩小，让 σ 不超过 8 像素
/// 再模糊，最后用双线性插值放大回原尺寸。
///
/// ```
/// use framing_core::render::blur::gaussian_blur_rgb;
/// use framing_core::render::image::RgbImage;
/// let image = RgbImage::new(4, 4, [100, 100, 100]).unwrap();
/// let blurred = gaussian_blur_rgb(&image, 1.5, 0.0).unwrap();
/// assert_eq!(blurred.pixels, image.pixels);
/// ```
pub fn gaussian_blur_rgb(source: &RgbImage, sigma_x: f64, sigma_y: f64) -> Result<RgbImage, Error> {
    let pixels = blur_pixels(
        source.width,
        source.height,
        &source.pixels,
        3,
        sigma_x,
        sigma_y,
        "RGB",
    )?;
    Ok(RgbImage {
        width: source.width,
        height: source.height,
        pixels,
    })
}

/// 对灰度图做各向同性高斯模糊，规则与 [`gaussian_blur_rgb`] 相同。
///
/// ```
/// use framing_core::render::blur::gaussian_blur_gray;
/// use framing_core::render::image::GrayImage;
/// let image = GrayImage::new(3, 1, 100).unwrap();
/// assert_eq!(gaussian_blur_gray(&image, 0.0).unwrap().pixels, image.pixels);
/// let blurred = gaussian_blur_gray(&image, 1.0).unwrap();
/// assert_eq!(blurred.pixels, image.pixels);
/// ```
pub fn gaussian_blur_gray(source: &GrayImage, sigma: f64) -> Result<GrayImage, Error> {
    let pixels = blur_pixels(
        source.width,
        source.height,
        &source.pixels,
        1,
        sigma,
        sigma,
        "灰度",
    )?;
    Ok(GrayImage {
        width: source.width,
        height: source.height,
        pixels,
    })
}

fn blur_pixels(
    width: u32,
    height: u32,
    pixels: &[u8],
    channels: usize,
    sigma_x: f64,
    sigma_y: f64,
    what: &str,
) -> Result<Vec<u8>, Error> {
    validate_sigma(sigma_x, what)?;
    validate_sigma(sigma_y, what)?;
    let len = checked_len(width, height, channels, what)?;
    if pixels.len() != len {
        return Err(Error::invalid_data(format!(
            "{what} 图像像素长度与尺寸不符"
        )));
    }
    if sigma_x == 0.0 && sigma_y == 0.0 {
        let mut out = Vec::new();
        out.try_reserve_exact(len)
            .map_err(|_| Error::invalid_data(format!("{what} 图像内存分配失败")))?;
        out.extend_from_slice(pixels);
        return Ok(out);
    }

    let factor_x = downsample_factor(sigma_x);
    let factor_y = downsample_factor(sigma_y);
    let reduced = factor_x > 1 || factor_y > 1;
    let (mut data, work_w, work_h) = if reduced {
        downsample(pixels, width, height, channels, factor_x, factor_y)
    } else {
        (pixels.to_vec(), width, height)
    };

    let sigma_x_work = sigma_x / f64::from(factor_x);
    let sigma_y_work = sigma_y / f64::from(factor_y);
    if sigma_x_work > 0.0 {
        data = blur_axis(
            &data,
            work_w,
            work_h,
            channels,
            sigma_x_work,
            Axis::Horizontal,
        );
    }
    if sigma_y_work > 0.0 {
        data = blur_axis(
            &data,
            work_w,
            work_h,
            channels,
            sigma_y_work,
            Axis::Vertical,
        );
    }
    if reduced {
        Ok(upsample(&data, work_w, work_h, width, height, channels))
    } else {
        Ok(data)
    }
}

fn validate_sigma(sigma: f64, what: &str) -> Result<(), Error> {
    if !sigma.is_finite() || sigma < 0.0 {
        return Err(Error::invalid_data(format!(
            "{what} 模糊的 sigma 必须是非负有限值：{sigma}"
        )));
    }
    Ok(())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "σ 已校验为非负有限值并夹到 u32 上限，转成整数倍率后最多产生 1 像素的缩小图"
)]
fn downsample_factor(sigma: f64) -> u32 {
    if sigma > 8.0 {
        (sigma / 8.0).ceil().min(f64::from(u32::MAX)) as u32
    } else {
        1
    }
}

fn div_ceil(value: u32, divisor: u32) -> u32 {
    value / divisor + u32::from(!value.is_multiple_of(divisor))
}

fn downsample(
    src: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    factor_x: u32,
    factor_y: u32,
) -> (Vec<u8>, u32, u32) {
    let out_w = div_ceil(width, factor_x);
    let out_h = div_ceil(height, factor_y);
    let src_w = usize::try_from(width).unwrap_or(0);
    let src_h = usize::try_from(height).unwrap_or(0);
    let out_w_usize = usize::try_from(out_w).unwrap_or(0);
    let out_h_usize = usize::try_from(out_h).unwrap_or(0);
    let mut out = vec![0u8; out_w_usize * out_h_usize * channels];
    for out_y in 0..out_h_usize {
        let y0 = out_y * usize::try_from(factor_y).unwrap_or(0);
        let y1 = (y0 + usize::try_from(factor_y).unwrap_or(0)).min(src_h);
        for out_x in 0..out_w_usize {
            let x0 = out_x * usize::try_from(factor_x).unwrap_or(0);
            let x1 = (x0 + usize::try_from(factor_x).unwrap_or(0)).min(src_w);
            let count = u64::try_from((x1 - x0) * (y1 - y0)).unwrap_or(1);
            for channel in 0..channels {
                let mut sum = 0u64;
                for y in y0..y1 {
                    let row = y * src_w * channels;
                    for x in x0..x1 {
                        sum += u64::from(src[row + x * channels + channel]);
                    }
                }
                out[(out_y * out_w_usize + out_x) * channels + channel] =
                    u8::try_from((sum + count / 2) / count).unwrap_or(255);
            }
        }
    }
    (out, out_w, out_h)
}

fn upsample(
    src: &[u8],
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
    channels: usize,
) -> Vec<u8> {
    let sw = usize::try_from(src_width).unwrap_or(0);
    let sh = usize::try_from(src_height).unwrap_or(0);
    let dw = usize::try_from(dst_width).unwrap_or(0);
    let dh = usize::try_from(dst_height).unwrap_or(0);
    let mut out = vec![0u8; dw * dh * channels];
    let x_map = axis_map(dw, sw);
    let y_map = axis_map(dh, sh);
    for y in 0..dh {
        let (y0, y1, fy) = y_map[y];
        for x in 0..dw {
            let (x0, x1, fx) = x_map[x];
            for channel in 0..channels {
                let p00 = f64::from(src[(y0 * sw + x0) * channels + channel]);
                let p01 = f64::from(src[(y0 * sw + x1) * channels + channel]);
                let p10 = f64::from(src[(y1 * sw + x0) * channels + channel]);
                let p11 = f64::from(src[(y1 * sw + x1) * channels + channel]);
                let top = p00 + (p01 - p00) * fx;
                let bottom = p10 + (p11 - p10) * fx;
                out[(y * dw + x) * channels + channel] = round_to_u8(top + (bottom - top) * fy);
            }
        }
    }
    out
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "插值位置已夹到 [0, src_len - 1]，floor 后是非负整数"
)]
fn axis_map(dst_len: usize, src_len: usize) -> Vec<(usize, usize, f64)> {
    let max = src_len.saturating_sub(1);
    let mut map = Vec::with_capacity(dst_len);
    for index in 0..dst_len {
        let position = ((index as f64 + 0.5) * src_len as f64 / dst_len.max(1) as f64 - 0.5)
            .clamp(0.0, max as f64);
        let low = position.floor() as usize;
        let high = (low + 1).min(max);
        map.push((low, high, position - low as f64));
    }
    map
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "inputs 与 interpolated 都被夹到 0.0 到 255.0 的闭区间后再取整"
)]
fn round_to_u8(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn mirror_index(index: isize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let period = (len - 1) * 2;
    let period_i = isize::try_from(period).unwrap_or(1);
    if period_i <= 0 {
        return 0;
    }
    let folded = index.rem_euclid(period_i);
    let len_i = isize::try_from(len).unwrap_or(1);
    if folded < len_i {
        usize::try_from(folded).unwrap_or(0)
    } else {
        usize::try_from(period_i - folded).unwrap_or(0)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "调用前 σ 已被缩放到不超过 8 像素，±3σ 的半径最多 24，可安全转成整数"
)]
fn gaussian_kernel(sigma: f64) -> Vec<f64> {
    let radius = (sigma * 3.0).ceil() as isize;
    let mut weights = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut total = 0.0;
    for offset in -radius..=radius {
        let x = offset as f64 / sigma;
        let weight = (-0.5 * x * x).exp();
        weights.push(weight);
        total += weight;
    }
    for weight in &mut weights {
        *weight /= total;
    }
    weights
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

fn blur_axis(
    src: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    sigma: f64,
    axis: Axis,
) -> Vec<u8> {
    let width_usize = usize::try_from(width).unwrap_or(0);
    let height_usize = usize::try_from(height).unwrap_or(0);
    let kernel = gaussian_kernel(sigma);
    let radius = isize::try_from(kernel.len() / 2).unwrap_or(0);
    let mut out = vec![0u8; src.len()];
    if width_usize == 0 || height_usize == 0 || channels == 0 {
        return out;
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(height_usize)
        .max(1);
    let rows_per = height_usize.div_ceil(threads).max(1);
    let row_bytes = width_usize * channels;
    std::thread::scope(|scope| {
        for (chunk_idx, out_chunk) in out.chunks_mut(rows_per * row_bytes).enumerate() {
            let first_row = chunk_idx * rows_per;
            let rows = out_chunk.len() / row_bytes;
            let kernel = &kernel;
            scope.spawn(move || {
                for yy in 0..rows {
                    let y = first_row + yy;
                    let row_out = &mut out_chunk[yy * row_bytes..(yy + 1) * row_bytes];
                    for x in 0..width_usize {
                        let mut acc = [0.0f64; 3];
                        for (tap, weight) in kernel.iter().enumerate() {
                            let offset = isize::try_from(tap).unwrap_or(0) - radius;
                            let (sample_x, sample_y) = match axis {
                                Axis::Horizontal => (
                                    mirror_index(
                                        isize::try_from(x).unwrap_or(0) + offset,
                                        width_usize,
                                    ),
                                    y,
                                ),
                                Axis::Vertical => (
                                    x,
                                    mirror_index(
                                        isize::try_from(y).unwrap_or(0) + offset,
                                        height_usize,
                                    ),
                                ),
                            };
                            let base = (sample_y * width_usize + sample_x) * channels;
                            for channel in 0..channels {
                                acc[channel] += f64::from(src[base + channel]) * weight;
                            }
                        }
                        let dst = x * channels;
                        for channel in 0..channels {
                            row_out[dst + channel] = round_to_u8(acc[channel]);
                        }
                    }
                }
            });
        }
    });
    out
}
