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
