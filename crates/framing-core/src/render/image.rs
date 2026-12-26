//! 像素容器：RGB8、灰度 8 位与非预乘 RGBA8888。

use crate::codec::{DecodedImage, encode::encode_png as encode_rgb_png};
use crate::error::Error;
use crate::text::raster::canvas::encode_png as encode_rgba_png;

/// 校验尺寸非零且 `width × height × channels` 不溢出，返回像素字节数。
pub(crate) fn checked_len(
    width: u32,
    height: u32,
    channels: usize,
    what: &str,
) -> Result<usize, Error> {
    if width == 0 || height == 0 {
        return Err(Error::invalid_data(format!("{what}的宽高不能为零")));
    }
    let w = usize::try_from(width).map_err(|_| Error::invalid_data(format!("{what}宽度溢出")))?;
    let h = usize::try_from(height).map_err(|_| Error::invalid_data(format!("{what}高度溢出")))?;
    w.checked_mul(h)
        .and_then(|n| n.checked_mul(channels))
        .ok_or_else(|| Error::invalid_data(format!("{what}的像素字节数溢出")))
}

/// 分配并填充一段缓冲区，分配失败时返回错误而不是 panic。
pub(crate) fn alloc_filled(
    len: usize,
    channels: usize,
    fill: &[u8],
    what: &str,
) -> Result<Vec<u8>, Error> {
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(len)
        .map_err(|_| Error::invalid_data(format!("{what}内存分配失败")))?;
    pixels.resize(len, 0);
    if channels == 1 {
        pixels.fill(fill[0]);
    } else {
        for chunk in pixels.chunks_exact_mut(channels) {
            chunk.copy_from_slice(fill);
        }
    }
    Ok(pixels)
}

/// RGB8 行主序图像。
///
/// `pixels` 的长度是 `width × height × 3`；公开字段允许直接构造，但各函数会校验长度。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RgbImage {
    /// 宽度（像素）。
    pub width: u32,
    /// 高度（像素）。
    pub height: u32,
    /// RGB 像素字节，行主序，每像素 3 字节。
    pub pixels: Vec<u8>,
}

impl RgbImage {
    /// 新建单色 RGB8 图像；宽高为零或字节数溢出时返回错误。
    ///
    /// ```
    /// use framing_core::render::image::RgbImage;
    /// let image = RgbImage::new(2, 1, [10, 20, 30]).unwrap();
    /// assert_eq!(image.pixels, vec![10, 20, 30, 10, 20, 30]);
    /// assert!(RgbImage::new(0, 1, [0, 0, 0]).is_err());
    /// ```
    pub fn new(width: u32, height: u32, fill: [u8; 3]) -> Result<Self, Error> {
        let len = checked_len(width, height, 3, "RGB 图像")?;
        let pixels = alloc_filled(len, 3, &fill, "RGB 图像")?;
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// 从 T7a 的解码结果复制出 RGB8 图像。
    ///
    /// 解码结果宽高为零或像素长度与尺寸不符时返回错误。
    ///
    /// ```
    /// use framing_core::codec::{DecodedImage, Format};
    /// use framing_core::render::image::RgbImage;
    /// let decoded = DecodedImage {
    ///     format: Format::Png,
    ///     width: 1,
    ///     height: 1,
    ///     pixels: vec![1, 2, 3],
    ///     orientation: 1,
    ///     density: None,
    ///     icc: None,
    ///     icc_applied: false,
    ///     exif: None,
    ///     xmp: None,
    ///     iptc: None,
    /// };
    /// let image = RgbImage::from_decoded(&decoded).unwrap();
    /// assert_eq!(image.pixels, vec![1, 2, 3]);
    /// ```
    pub fn from_decoded(image: &DecodedImage) -> Result<Self, Error> {
        let len = checked_len(image.width, image.height, 3, "RGB 图像")?;
        if image.pixels.len() != len {
            return Err(Error::invalid_data("解码结果的像素长度与尺寸不符"));
        }
        Ok(Self {
            width: image.width,
            height: image.height,
            pixels: image.pixels.clone(),
        })
    }

    /// 校验像素缓冲区长度与宽高一致。
    pub(crate) fn validate(&self) -> Result<usize, Error> {
        let len = checked_len(self.width, self.height, 3, "RGB 图像")?;
        if self.pixels.len() != len {
            return Err(Error::invalid_data("RGB 图像像素长度与尺寸不符"));
        }
        Ok(len)
    }

    /// 把图像编码成 8 位 RGB PNG。
    ///
    /// 像素长度与尺寸不符或编码失败时返回错误。
    ///
    /// ```
    /// use framing_core::render::image::RgbImage;
    /// let png = RgbImage::new(1, 1, [1, 2, 3]).unwrap().encode_png().unwrap();
    /// assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    /// ```
    pub fn encode_png(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        encode_rgb_png(&self.pixels, self.width, self.height)
    }
}

/// 单通道 8 位灰度图像。
///
/// `pixels` 的长度是 `width × height`。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrayImage {
    /// 宽度（像素）。
    pub width: u32,
    /// 高度（像素）。
    pub height: u32,
    /// 灰度像素字节，行主序，每像素 1 字节。
    pub pixels: Vec<u8>,
}

impl GrayImage {
    /// 新建单色灰度图；宽高为零或字节数溢出时返回错误。
    ///
    /// ```
    /// use framing_core::render::image::GrayImage;
    /// let image = GrayImage::new(2, 1, 7).unwrap();
    /// assert_eq!(image.pixels, vec![7, 7]);
    /// ```
    pub fn new(width: u32, height: u32, fill: u8) -> Result<Self, Error> {
        let len = checked_len(width, height, 1, "灰度图像")?;
        let pixels = alloc_filled(len, 1, &[fill], "灰度图像")?;
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

/// 非预乘 RGBA8888 行主序图像。
///
/// 与文字栅格化用的 [`RasterImage`](crate::text::raster::RasterImage) 同形，但各留一个类型：
/// 这里的容器服务于背景、遮罩与合成，不依赖文字栈。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RgbaImage {
    /// 宽度（像素）。
    pub width: u32,
    /// 高度（像素）。
    pub height: u32,
    /// 非预乘 RGBA 像素字节，行主序，每像素 4 字节。
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// 新建单色非预乘 RGBA 图像；宽高为零或字节数溢出时返回错误。
    ///
    /// ```
    /// use framing_core::render::image::RgbaImage;
    /// let image = RgbaImage::new(1, 1, [1, 2, 3, 128]).unwrap();
    /// assert_eq!(image.pixels, vec![1, 2, 3, 128]);
    /// ```
    pub fn new(width: u32, height: u32, fill: [u8; 4]) -> Result<Self, Error> {
        let len = checked_len(width, height, 4, "RGBA 图像")?;
        let pixels = alloc_filled(len, 4, &fill, "RGBA 图像")?;
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// 校验像素缓冲区长度与宽高一致。
    pub(crate) fn validate(&self) -> Result<usize, Error> {
        let len = checked_len(self.width, self.height, 4, "RGBA 图像")?;
        if self.pixels.len() != len {
            return Err(Error::invalid_data("RGBA 图像像素长度与尺寸不符"));
        }
        Ok(len)
    }

    /// 把非预乘 RGBA 像素编码成 8 位 RGBA PNG。
    ///
    /// 像素长度与尺寸不符或编码失败时返回错误。
    ///
    /// ```
    /// use framing_core::render::image::RgbaImage;
    /// let png = RgbaImage::new(1, 1, [1, 2, 3, 255]).unwrap().encode_png().unwrap();
    /// assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    /// ```
    pub fn encode_png(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        encode_rgba_png(self.width, self.height, &self.pixels)
    }
}
