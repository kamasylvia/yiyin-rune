//! 字体数据、字面选择、缺字回退与字形墨迹框。

pub mod book;
pub mod glyph;
pub mod resolve;
mod sfnt;

pub use book::{FontBook, FontData};
pub use resolve::{CssFont, parse_font};
