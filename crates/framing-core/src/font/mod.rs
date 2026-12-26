//! 字体数据、字面选择、缺字回退与字形墨迹框。

pub mod book;
pub mod glyph;
pub mod resolve;
mod sfnt;
pub mod system;

pub use book::{FontBook, FontData};
pub use resolve::{CssFont, parse_font};
pub use system::{FallbackFont, SystemFonts};

/// 字形字体来源：系统字体按 PostScript 名，文件字体按完整字体字节。
#[derive(Debug, Clone, Copy)]
pub enum FontSource<'a> {
    /// 系统字体，用 PostScript 名经 [`SystemFonts`] 取字面。
    System(&'a str),
    /// 字体文件字节（单字体文件的第 0 号字面）。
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
    /// 每像素的 8 位覆盖率（alpha），行主序，长度 `width * height`。
    pub luma: Vec<u8>,
}

/// 字形轮廓的一条路径命令；坐标是字体坐标（y 向上），已按字号缩放的 f64，曲线不拉直。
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
