//! 印框核心（`framing-core`）：给照片加相框的纯函数库。
//!
//! 本库不直接触碰文件系统，也不开启线程；读取照片与提供字体数据由调用方负责。
//! 它目前提供配置与字段模型、模板展开、EXIF 解析与格式化、字体簿与文字的测量、
//! 分段、排版以及光栅。把版面合成到照片上以及最终编码输出还没做，留待 T7 与 T8。
//!
//! 目前调用本库的宿主是 `yiyin-cli`；之后原生 GUI 与 Lap 分叉也会依赖它，
//! 其他项目同样可以直接依赖 `framing-core`。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod config;
pub mod error;
pub mod exif;
pub mod fields;
pub mod font;
pub mod geom;
pub mod jsnum;
pub mod naming;
pub mod template;
pub mod text;

pub use error::Error;
