//! 文字测量、分段与图层几何。

mod font_param;
mod icon;
pub mod layers;
pub mod layout;
pub mod measure;
pub mod raster;
pub mod segment;
pub(crate) mod shape;
mod word;

use crate::fields::CaseType;

pub use measure::{Metrics, measure};

/// 判断字符是否属于 JavaScript `String.prototype.trim` 去掉的空白集合。
fn is_js_trim_char(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// 按 JavaScript `String.prototype.trim` 的字符集去掉首尾空白。
///
/// 与 Rust 的 [`str::trim`] 的差别只有两个字符：U+FEFF 在 JS 里算空白，U+0085 不算。
///
/// ```
/// assert_eq!(framing_core::text::js_trim("\u{FEFF} a \u{3000}"), "a");
/// assert_eq!(framing_core::text::js_trim("\u{0085}a\u{0085}"), "\u{0085}a\u{0085}");
/// ```
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_trim_char)
}

/// 按字段或模版的大小写类型转换文本。
pub(crate) fn apply_case(text: &str, case_type: CaseType) -> String {
    match case_type {
        CaseType::Lowcase => text.to_lowercase(),
        CaseType::Upcase => text.to_uppercase(),
        CaseType::Default => text.to_string(),
    }
}
