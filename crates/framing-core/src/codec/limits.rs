//! 解码前的尺寸上限。

use crate::error::Error;

/// 解码像素数的上限，防止一次性分配过大的缓冲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// 允许打开的最大像素总数（宽 × 高）；缺省 512_000_000，约 1.5 GB 的 RGB8。
    pub max_pixels: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_pixels: 512_000_000,
        }
    }
}

impl Limits {
    /// 以像素总数上限构造；超过 `max_pixels` 的图在解码前返回 [`Error::TooLarge`]。
    pub fn new(max_pixels: u64) -> Self {
        Self { max_pixels }
    }

    /// 按文件头里的宽高检查像素上限；超出时返回 [`Error::TooLarge`]。
    pub fn check(&self, width: u32, height: u32) -> Result<(), Error> {
        let pixels = u64::from(width).saturating_mul(u64::from(height));
        if pixels > self.max_pixels {
            Err(Error::TooLarge {
                width,
                height,
                max_pixels: self.max_pixels,
            })
        } else {
            Ok(())
        }
    }

    /// 给解码器自身的缓冲上限：按每像素 4 字节再加 16 MiB 固定余量。
    pub(crate) fn allowance(&self) -> usize {
        let bytes = self
            .max_pixels
            .saturating_mul(4)
            .saturating_add(16 * 1024 * 1024);
        usize::try_from(bytes).unwrap_or(usize::MAX)
    }
}
