//! 预乘 RGBA8888 画布：低精度 src-over 合成、反预乘与 PNG 编码。

use crate::error::Error;

/// 预乘 RGBA8888 画布，初始全透明。
#[derive(Debug, Clone)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    /// 新建指定尺寸的透明画布；尺寸乘法溢出时返回 `None`。
    ///
    /// ```
    /// use framing_core::text::raster::canvas::Canvas;
    /// let canvas = Canvas::new(2, 3).unwrap();
    /// assert_eq!((canvas.width(), canvas.height()), (2, 3));
    /// assert!(canvas.to_rgba().iter().all(|&byte| byte == 0));
    /// assert!(Canvas::new(u32::MAX, u32::MAX).is_none());
    /// ```
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let width_usize = usize::try_from(width).ok()?;
        let height_usize = usize::try_from(height).ok()?;
        let len = width_usize.checked_mul(height_usize)?.checked_mul(4)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(len).ok()?;
        pixels.resize(len, 0);
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// 画布宽度（像素）。
    pub fn width(&self) -> u32 {
        self.width
    }

    /// 画布高度（像素）。
    pub fn height(&self) -> u32 {
        self.height
    }

    /// 把一块预乘 RGBA 的源合成到 `(x, y)`（可落在画布外，自动裁剪）。
    ///
    /// 源按行主序，长度应为 `src_width × src_height × 4`；长度不符时不做任何事。
    ///
    /// ```
    /// use framing_core::text::raster::canvas::Canvas;
    /// let mut canvas = Canvas::new(1, 1).unwrap();
    /// canvas.composite(0, 0, 1, 1, &[255, 0, 0, 128]);
    /// assert_eq!(&canvas.to_rgba(), &[255, 0, 0, 128]);
    /// canvas.composite(0, 0, 1, 1, &[0, 0, 0, 0]);
    /// assert_eq!(&canvas.to_rgba(), &[255, 0, 0, 128]);
    /// ```
    pub fn composite(&mut self, x: i32, y: i32, src_width: u32, src_height: u32, src: &[u8]) {
        let expected = usize::try_from(src_width)
            .ok()
            .and_then(|w| w.checked_mul(usize::try_from(src_height).ok()?))
            .and_then(|pixels| pixels.checked_mul(4));
        if expected != Some(src.len()) {
            return;
        }
        let left = i64::from(x);
        let top = i64::from(y);
        let right = left + i64::from(src_width);
        let bottom = top + i64::from(src_height);
        let canvas_w = i64::from(self.width);
        let canvas_h = i64::from(self.height);
        let dst_x0 = left.max(0);
        let dst_y0 = top.max(0);
        let dst_x1 = right.min(canvas_w);
        let dst_y1 = bottom.min(canvas_h);
        if dst_x0 >= dst_x1 || dst_y0 >= dst_y1 {
            return;
        }
        let src_stride = usize::try_from(src_width).unwrap_or(0) * 4;
        let dst_stride = usize::try_from(self.width).unwrap_or(0) * 4;
        for dst_y in dst_y0..dst_y1 {
            let src_y = usize::try_from(dst_y - top).unwrap_or(0);
            let dst_row = usize::try_from(dst_y).unwrap_or(0) * dst_stride;
            let src_row = src_y * src_stride;
            for dst_x in dst_x0..dst_x1 {
                let src_x = i64::from(src_width) - (right - dst_x);
                let src_index = src_row + usize::try_from(src_x).unwrap_or(0) * 4;
                let dst_index = dst_row + usize::try_from(dst_x).unwrap_or(0) * 4;
                let source = [
                    src[src_index],
                    src[src_index + 1],
                    src[src_index + 2],
                    src[src_index + 3],
                ];
                let destination = &mut self.pixels[dst_index..dst_index + 4];
                blend_premultiplied(destination, &source);
            }
        }
    }

    /// 把预乘像素反预乘成非预乘 RGBA（行主序）。
    ///
    /// ```
    /// use framing_core::text::raster::canvas::Canvas;
    /// let mut canvas = Canvas::new(1, 1).unwrap();
    /// canvas.composite(0, 0, 1, 1, &[255, 128, 0, 255]);
    /// assert_eq!(&canvas.to_rgba(), &[255, 128, 0, 255]);
    /// ```
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = self.pixels.clone();
        for pixel in out.as_chunks_mut::<4>().0.iter_mut() {
            let alpha = pixel[3];
            pixel[0] = unpremultiply(pixel[0], alpha);
            pixel[1] = unpremultiply(pixel[1], alpha);
            pixel[2] = unpremultiply(pixel[2], alpha);
        }
        out
    }
}

/// 低精度 src-over 的一个通道：`min(255, src + ((dst × (256 − src_a)) >> 8))`。
fn blend_premultiplied(destination: &mut [u8], source: &[u8]) {
    let source_alpha = u32::from(source[3]);
    let factor = 256 - source_alpha;
    for (dst, &src) in destination.iter_mut().zip(source.iter()) {
        let value = (u32::from(src) + ((u32::from(*dst) * factor) >> 8)).min(255);
        *dst = u8::try_from(value).unwrap_or(255);
    }
}

/// `SkUnPreMultiply::Scale`：`a == 255` 取原值，`a == 0` 取 0，否则四舍五入并夹到 255。
fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    if alpha == 255 {
        return channel;
    }
    if alpha == 0 {
        return 0;
    }
    let value = (u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha);
    u8::try_from(value.min(255)).unwrap_or(255)
}

/// 把非预乘 RGBA 像素编码成 8 位 RGBA PNG。
///
/// `rgba.len()` 必须等于 `width × height × 4`，否则返回错误。
///
/// ```
/// use framing_core::text::raster::canvas::encode_png;
/// let png = encode_png(1, 1, &[255, 0, 0, 128]).unwrap();
/// assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
/// assert!(encode_png(1, 1, &[0, 0, 0]).is_err());
/// ```
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, Error> {
    let expected = usize::try_from(width)
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(height).ok()?))
        .and_then(|pixels| pixels.checked_mul(4));
    if expected != Some(rgba.len()) {
        return Err(Error::invalid_data("PNG 像素字节数与尺寸不符"));
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| Error::invalid_data(format!("PNG 编码失败：{error}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|error| Error::invalid_data(format!("PNG 写入失败：{error}")))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{Canvas, encode_png, unpremultiply};

    #[test]
    fn composite_lowp_formula_and_clipping() {
        let mut canvas = Canvas::new(2, 2).unwrap();
        canvas.composite(0, 0, 1, 1, &[255, 0, 0, 255]);
        assert_eq!(&canvas.to_rgba()[0..4], &[255, 0, 0, 255]);
        canvas.composite(0, 0, 1, 1, &[0, 0, 255, 128]);
        let pixels = canvas.to_rgba();
        let alpha = u32::from(pixels[3]);
        let red = u32::from(pixels[0]);
        let blue = u32::from(pixels[2]);
        assert_eq!(alpha, 255);
        assert_eq!(red, 127);
        assert_eq!(blue, 255);
        let mut outside = Canvas::new(2, 2).unwrap();
        outside.composite(-5, -5, 1, 1, &[255, 255, 255, 255]);
        assert!(outside.to_rgba().iter().all(|&b| b == 0));
        outside.composite(0, 5, 1, 1, &[255, 255, 255, 255]);
        assert!(outside.to_rgba().iter().all(|&b| b == 0));
        outside.composite(0, 0, 1, 1, &[1, 2, 3]);
        assert!(outside.to_rgba().iter().all(|&b| b == 0));
        outside.composite(1, 1, 2, 2, &[255; 16]);
        assert_eq!(outside.to_rgba()[12..16], [255, 255, 255, 255]);
    }

    #[test]
    fn unpremultiply_edges() {
        assert_eq!(unpremultiply(100, 255), 100);
        assert_eq!(unpremultiply(100, 0), 0);
        assert_eq!(unpremultiply(128, 128), 255);
        assert_eq!(unpremultiply(255, 1), 255);
        assert_eq!(unpremultiply(64, 128), 128);
    }

    #[test]
    fn png_roundtrip_size() {
        let png = encode_png(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert!(png.len() > 8);
        assert!(encode_png(2, 1, &[0; 4]).is_err());
        assert!(encode_png(u32::MAX, u32::MAX, &[]).is_err());
    }

    #[test]
    fn canvas_new_rejects_overflow_and_huge_allocation() {
        assert!(Canvas::new(u32::MAX, u32::MAX).is_none());
        assert!(Canvas::new(1 << 30, 1 << 31).is_none());
    }
}
