//! 错误类型定义。
//!
//! 汇总各模块对外暴露的具体错误类型。

/// yiyin 核心库的错误枚举。
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// 读写文件失败。
    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),
    /// EXIF 解析或图片元数据读取失败。
    #[error("EXIF 处理失败：{0}")]
    Exif(#[from] crate::exif::parse::ExifError),
    /// 图片像素解码失败。
    #[error("图片解码失败：{0}")]
    Decode(String),
    /// 图片格式或其中某项特性不受支持。
    #[error("不支持的图片：{0}")]
    Unsupported(String),
    /// 图片的像素总数超过了解码上限。
    #[error("图片过大：{width}×{height} 超过 {max_pixels} 像素上限")]
    TooLarge {
        /// 图片宽度（像素）。
        width: u32,
        /// 图片高度（像素）。
        height: u32,
        /// 允许的最大像素总数。
        max_pixels: u64,
    },
    /// 图片像素编码失败。
    #[error("图片编码失败：{0}")]
    Encode(String),
    /// 操作已被取消。
    #[error("操作已取消")]
    Cancelled,
    /// 管线某一步失败，携带步骤名与原始错误。
    #[error("管线步骤「{step}」失败：{source}")]
    Pipeline {
        /// 出错的步骤名称。
        step: &'static str,
        /// 该步骤返回的原始错误。
        #[source]
        source: Box<Error>,
    },
}

impl Error {
    /// 构造一个数据格式或业务约束错误，沿用 IO 错误通道以保持错误类型的公开形状不变。
    pub(crate) fn invalid_data(message: impl Into<String>) -> Self {
        Self::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message.into(),
        ))
    }
}
