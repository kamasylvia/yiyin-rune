//! 印框核心（`framing-core`）：给照片加相框的纯函数库。
//!
//! 本库读取字体文件的入口只有两个：`FontBook::load` 读字体目录，`SystemFonts::scan` 与
//! `load_dir` 读系统字体目录；除此之外不触碰文件系统，不开线程，不放数据库，不写缓存文件。
//! 读取照片由调用方负责。
//! 它目前提供配置与字段模型、模板展开、EXIF 解析与格式化、字体簿与文字的测量、
//! 分段、排版以及光栅。像素管线提供编解码（`codec`）、转正、ICC 转 sRGB、缩放、
//! 高斯模糊、背景、压暗蒙层与阴影遮罩、合成（`render`）；整图管线在 `pipeline`，
//! 按遗留顺序串联版面、文字、背景、遮罩、合成与编码，并支持按比例渲染预览。
//!
//! 目前调用本库的宿主是 `yiyin-cli`；之后原生 GUI 与 Lap 分叉也会依赖它，
//! 其他项目同样可以直接依赖 `framing-core`。

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod codec;
pub mod config;
pub mod error;
pub mod exif;
pub mod fields;
pub mod font;
pub mod geom;
pub mod jsnum;
pub mod naming;
pub mod pipeline;
pub mod render;
pub mod template;
pub mod text;

pub use error::Error;
