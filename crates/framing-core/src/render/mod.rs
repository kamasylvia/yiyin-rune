//! 像素管线的显示准备与合成：EXIF 方向转正、ICC 配置转 sRGB、像素容器、缩放、
//! 高斯模糊、背景、压暗蒙层与阴影遮罩、合成。

pub mod bg;
pub mod blur;
pub mod composite;
pub mod icc;
pub mod image;
pub mod mask;
pub mod orient;
pub mod resize;
