//! 平台字体事实：系统字体是否存在、表数据、缺字回退与字族变体。
//!
//! macOS 上通过 CoreText 实现；其它平台所有查询都返回 `None` 或 `false`。

#![deny(unsafe_code)]
#![deny(missing_docs)]

/// 字形字体来源：系统字体按 PostScript 名，文件字体按完整字体字节。
#[derive(Debug, Clone, Copy)]
pub enum FontSource<'a> {
    /// 系统字体，用 PostScript 名创建。
    System(&'a str),
    /// 字体文件字节（单字体文件）。
    Data(&'a [u8]),
}

/// 一个小位图字形掩码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphMask {
    /// 小位图左上角相对字形原点的横向整像素偏移（y 向下）。
    pub left: i32,
    /// 小位图左上角相对字形原点的纵向整像素偏移（y 向下）。
    pub top: i32,
    /// 小位图宽度（像素）。
    pub width: u32,
    /// 小位图高度（像素）。
    pub height: u32,
    /// 每像素的 alpha 亮度，行主序，长度 `width * height`。
    pub luma: Vec<u8>,
}

/// 字形轮廓的一条路径命令；坐标是字体坐标（y 向上，f64），曲线不拉直。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineCommand {
    /// 移动到点并开始新子路径。
    MoveTo(f64, f64),
    /// 直线到点。
    LineTo(f64, f64),
    /// 二次贝塞尔曲线：控制点与终点。
    QuadTo(f64, f64, f64, f64),
    /// 三次贝塞尔曲线：两个控制点与终点。
    CurveTo(f64, f64, f64, f64, f64, f64),
    /// 闭合当前子路径。
    Close,
}

/// 缺字时 CoreText 选出的系统字体及其粗斜特征。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackFont {
    /// 字族名，例如 `"Menlo"`。
    pub family: String,
    /// 该字面的 PostScript 名，例如 `"Menlo-Regular"`。
    pub postscript_name: String,
    /// 符号特征里是否带粗体位。
    pub bold: bool,
    /// 符号特征里是否带斜体位。
    pub italic: bool,
}

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{
    GlyphFont, fallback_font, font_in_family, font_tables, glyph_mask, glyph_outline, has_font,
};

#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(not(target_os = "macos"))]
pub use stub::{
    GlyphFont, fallback_font, font_in_family, font_tables, glyph_mask, glyph_outline, has_font,
};
