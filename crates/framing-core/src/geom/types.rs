//! 几何模块的数据类型，字段命名与 `geometry.json` 对齐。

/// 重置宽高比后的画布尺寸（对应 `geometry.json` 的 `reset`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResetSize {
    /// 重置后的宽度（像素，`resetW`）。
    pub reset_w: u32,
    /// 重置后的高度（像素，`resetH`）。
    pub reset_h: u32,
}

/// 背景尺寸（对应 `geometry.json` 的 `bg`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BgSize {
    /// 背景宽度（像素）。
    pub w: u32,
    /// 背景高度（像素）。
    pub h: u32,
}

/// 内容高度计算的产出（对应 `calcContentHeight()`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentMetrics {
    /// 内容总高度（像素，已经 `ceil`）。
    pub content_height: u32,
    /// 主图上边距（像素，已经 `ceil`），也就是主图二次定位前的 `top`。
    pub main_top: u32,
    /// 文字底部间距（像素，`bgHeight * 0.027`，不取整）。
    pub text_bottom_offset: f64,
}

/// 坐标（`left`、`top`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    /// 左边距（像素）。
    pub left: u32,
    /// 上边距（像素）。
    pub top: u32,
}

/// 主图在最终背景上的位置与尺寸（对应 `geometry.json` 的 `main`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MainPlacement {
    /// 主图左边距（像素）。
    pub left: u32,
    /// 主图上边距（像素）。
    pub top: u32,
    /// 主图宽度（像素，等于转正后的原图宽）。
    pub w: u32,
    /// 主图高度（像素，等于转正后的原图高）。
    pub h: u32,
}

/// 输入文字图层的尺寸。
///
/// `h` 是文本测量的高度；[`layout`](super::layout) 会在内部把文字底部间距加到
/// 最后一层的输出 `h` 上，与遗留 `calcContentHeight()` 末尾的行为一致。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextLayer {
    /// 文字图层宽度（像素）。
    pub w: u32,
    /// 文字图层高度（像素），允许小数。
    pub h: f64,
}

/// 文字图层在最终背景上的位置与尺寸（对应 `geometry.json` 的 `texts` 元素）。
///
/// 顺序与输入图层顺序一致。最后一层的 `h` 包含文字底部间距，可能是小数。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextPlacement {
    /// 文字图层左边距（像素）。
    pub left: u32,
    /// 文字图层上边距（像素）。
    pub top: u32,
    /// 文字图层宽度（像素）。
    pub w: u32,
    /// 文字图层高度（像素，可能为小数）。
    pub h: f64,
}

/// 阴影遮罩的几何参数（对应 `geometry.json` 的 `mask` 的九个几何字段）。
///
/// `canvas_width`/`canvas_height`、`rect_width`/`rect_height` 是整数画布尺寸；
/// `rect_x`/`rect_y`、`rate`、`corner_radius`、`blur` 保留浮点结果（偏移量为 0 时
/// 退回的阴影模糊量可以是小数）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MaskGeometry {
    /// 遮罩画布宽度（像素，`floor(bg.w * rate)`）。
    pub canvas_width: u32,
    /// 遮罩画布高度（像素，`floor(bg.h * rate)`）。
    pub canvas_height: u32,
    /// 缩放比例：背景宽超过 10240 时为 `10240 / bg.w`，否则为 1。
    pub rate: f64,
    /// 阴影矩形左上角 X（像素，可能为小数）。
    pub rect_x: f64,
    /// 阴影矩形左上角 Y（像素，可能为小数）。
    pub rect_y: f64,
    /// 阴影矩形宽度（像素，`floor(main.w * rate) - 2`）。
    pub rect_width: u32,
    /// 阴影矩形高度（像素，`floor(main.h * rate) - 2`）。
    pub rect_height: u32,
    /// 圆角半径（像素，可能为小数）。
    pub corner_radius: f64,
    /// 阴影模糊量（像素，可能为小数）。
    pub blur: f64,
}

/// 一次完整版面计算的产出，字段与 `geometry.json` 的几何部分对齐。
///
/// 不包含 `input`、`mask.overlayColor`、`mask.averageBrightness`、`exif` 与
/// `composite` 等非几何信息。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// 重置宽高比后的画布尺寸。
    pub reset: ResetSize,
    /// 最终背景尺寸。
    pub bg: BgSize,
    /// 内容高度（像素）。
    pub content_height: u32,
    /// 主图在最终背景上的位置与尺寸。
    pub main: MainPlacement,
    /// 各文字图层的位置与尺寸，顺序与输入一致。
    pub texts: Vec<TextPlacement>,
    /// 阴影遮罩几何。
    pub mask: MaskGeometry,
}
