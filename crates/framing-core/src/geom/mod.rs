//! 几何计算：背景尺寸、主图定位、文字定位与阴影遮罩几何。
//!
//! 本模块全部是纯函数，不读盘、不开线程。算式逐条对应遗留
//! `electron/src/modules/image-tool/index.ts` 与 `web/modules/image-tool/index.ts`，
//! 全程使用 `f64` 并保持与遗留相同的运算顺序与取整节点。
//!
//! 典型用法是由 [`layout`] 一次算出整套版面；需要单步调试时也可以分别调用
//! [`reset_size`]、[`bg_size`]、[`content_height`]、[`place_main`]、[`place_texts`]
//! 与 [`mask_geometry`]。

mod bg;
mod content;
mod layout;
mod mask;
mod place;
mod reset;
mod types;

pub use bg::bg_size;
pub use content::content_height;
pub use layout::layout;
pub use mask::mask_geometry;
pub use place::{place_main, place_texts};
pub use reset::reset_size;
pub use types::{
    BgSize, ContentMetrics, Layout, MainPlacement, MaskGeometry, Position, ResetSize, TextLayer,
    TextPlacement,
};

/// JavaScript 真值判断（仅针对数值）：`0` 与 `NaN` 为假，其余为真。
fn truthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// 把取整后的非负坐标或尺寸转成 `u32`。
///
/// 调用点保证输入是由正数尺寸与有限选项算出的非负值；越界时按 Rust 浮点转整数
/// 规则饱和到 `0` 或 `u32::MAX`，不会 panic。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "坐标与尺寸由有限正数取整得到，转换结果由上游输入尺寸与比例约束"
)]
fn to_u32(value: f64) -> u32 {
    value as u32
}
