//! 非 macOS 平台的空实现：没有系统字体服务，全部查询视为不可用。

use crate::{FallbackFont, FontSource, GlyphMask, OutlineCommand};

/// 非 macOS 上的空字形字体句柄：所有方法都返回 `None`。
#[derive(Debug)]
pub struct GlyphFont {
    _private: (),
}

impl GlyphFont {
    /// 非 macOS 上拿不到平台字体，恒返回 `None`。
    pub fn new(_source: FontSource<'_>, _size: f64) -> Option<Self> {
        None
    }

    /// 非 macOS 上没有字形掩码，恒返回 `None`。
    pub fn mask(&self, _gid: u16, _sub_x: f64, _sub_y: f64, _skew: f64) -> Option<GlyphMask> {
        None
    }

    /// 非 macOS 上没有字形轮廓，恒返回 `None`。
    pub fn outline(&self, _gid: u16, _skew: f64) -> Option<Vec<OutlineCommand>> {
        None
    }
}

/// 非 macOS 上取字形掩码恒返回 `None`。
#[expect(
    clippy::too_many_arguments,
    reason = "接口按任务书接收字形来源、字号、字形号、两个亚像素偏移与错切"
)]
pub fn glyph_mask(
    _source: FontSource<'_>,
    _size: f64,
    _gid: u16,
    _sub_x: f64,
    _sub_y: f64,
    _skew: f64,
) -> Option<GlyphMask> {
    None
}

/// 非 macOS 上取字形轮廓恒返回 `None`。
pub fn glyph_outline(
    _source: FontSource<'_>,
    _size: f64,
    _gid: u16,
    _skew: f64,
) -> Option<Vec<OutlineCommand>> {
    None
}

/// 这个 PostScript 名的字体在不在系统里；非 macOS 恒为 `false`。
pub fn has_font(_postscript_name: &str) -> bool {
    false
}

/// 取这个字面的表数据；非 macOS 恒为 `None`。
pub fn font_tables(_postscript_name: &str) -> Option<Vec<(u32, Vec<u8>)>> {
    None
}

/// 缺字时系统会选哪个字体；非 macOS 恒为 `None`。
pub fn fallback_font(_base_postscript_name: &str, _text: &str) -> Option<FallbackFont> {
    None
}

/// 按字族与粗斜向系统要一个变体；非 macOS 恒为 `None`。
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "对外接口按任务书固定为 bold、italic 两个布尔参数"
)]
pub fn font_in_family(
    _family: &str,
    _bold: bool,
    _italic: bool,
    _weight: f64,
    _text: &str,
) -> Option<String> {
    None
}
