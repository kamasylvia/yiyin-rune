//! `Geometry`：与遗留 `geometry.json` 同形的版面数据结构与 JSON 转换。
//!
//! 本模块只做结构与序列化；数值来自 [`crate::geom::layout`] 的各步骤与管线的
//! 像素统计。因为工作区要求根 `Cargo.lock` 不变，不能新增 `serde` 依赖，所以这里
//! 提供 [`Geometry::to_json_value`] 与 [`Geometry::to_json_string`] 直接产出
//! `serde_json::Value`（键序与遗留转储一致）。

use serde_json::{Map, Number, Value};

use crate::exif::model::Exif;
use crate::geom::{BgSize, MainPlacement, MaskGeometry, ResetSize};
use crate::text::layout::TextSegment;

/// 输入图片的元信息（`geometry.json` 的 `input`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GeometryInput {
    /// 转正前的宽度（像素）。
    pub width: u32,
    /// 转正前的高度（像素）。
    pub height: u32,
    /// EXIF 方向（1 到 8）。
    pub orientation: u16,
    /// 每英寸像素数；未知时为 `None`。
    pub density: Option<u32>,
    /// 转正后的宽度（像素）。
    pub oriented_width: u32,
    /// 转正后的高度（像素）。
    pub oriented_height: u32,
}

/// 一个文字图层的版面几何与段列表（`geometry.json` 的 `texts` 元素）。
#[derive(Debug, Clone, PartialEq)]
pub struct GeometryText {
    /// 左边距（整图像素）。
    pub left: u32,
    /// 上边距（整图像素）。
    pub top: u32,
    /// 图层宽度（整图像素）。
    pub w: u32,
    /// 图层高度（整图像素，最后一层含文字底部间距）。
    pub h: f64,
    /// 图层内各段，顺序与排版一致。
    pub segments: Vec<TextSegment>,
}

/// 遮罩几何与像素统计（`geometry.json` 的 `mask`）。
#[derive(Debug, Clone)]
pub struct GeometryMask {
    /// 遮罩画布宽度（像素）。
    pub canvas_width: u32,
    /// 遮罩画布高度（像素）。
    pub canvas_height: u32,
    /// 背景宽超过 10240 时的缩放比例，否则为 1。
    pub rate: f64,
    /// 阴影矩形左沿（像素）。
    pub rect_x: f64,
    /// 阴影矩形上沿（像素）。
    pub rect_y: f64,
    /// 阴影矩形宽度（像素）。
    pub rect_width: u32,
    /// 阴影矩形高度（像素）。
    pub rect_height: u32,
    /// 圆角半径（像素）。
    pub corner_radius: f64,
    /// 阴影模糊量（像素）。
    pub blur: f64,
    /// 蒙层颜色串；纯色背景为 `None`。
    pub overlay_color: Option<String>,
    /// 背景平均亮度；纯色背景为 `None`。
    pub average_brightness: Option<f64>,
}

impl GeometryMask {
    /// 从 T5 的几何参数构造，并把像素统计置空。
    ///
    /// ```
    /// use framing_core::geom::MaskGeometry;
    /// use framing_core::pipeline::GeometryMask;
    /// let mask = GeometryMask::from_geometry(&MaskGeometry::default());
    /// assert_eq!(mask.canvas_width, 0);
    /// assert!(mask.overlay_color.is_none());
    /// ```
    pub fn from_geometry(geometry: &MaskGeometry) -> Self {
        Self {
            canvas_width: geometry.canvas_width,
            canvas_height: geometry.canvas_height,
            rate: geometry.rate,
            rect_x: geometry.rect_x,
            rect_y: geometry.rect_y,
            rect_width: geometry.rect_width,
            rect_height: geometry.rect_height,
            corner_radius: geometry.corner_radius,
            blur: geometry.blur,
            overlay_color: None,
            average_brightness: None,
        }
    }
}

/// 两个遮罩几何按九个几何字段比较；`overlay_color` 与 `average_brightness` 是像素
/// 统计量（随预览比例略有差异），不参与几何相等判断。
impl PartialEq for GeometryMask {
    fn eq(&self, other: &Self) -> bool {
        self.canvas_width == other.canvas_width
            && self.canvas_height == other.canvas_height
            && self.rate == other.rate
            && self.rect_x == other.rect_x
            && self.rect_y == other.rect_y
            && self.rect_width == other.rect_width
            && self.rect_height == other.rect_height
            && self.corner_radius == other.corner_radius
            && self.blur == other.blur
    }
}

/// 成品尺寸与编码参数（`geometry.json` 的 `composite`）。
#[derive(Debug, Clone, PartialEq)]
pub struct GeometryComposite {
    /// 成品宽度（整图像素）。
    pub width: u32,
    /// 成品高度（整图像素）。
    pub height: u32,
    /// 输出格式名：`"jpeg"` 或 `"webp"`。
    pub format: String,
    /// 编码质量（1 到 100）。
    pub quality: f64,
}

/// 一次渲染的整图坐标版面（与遗留 `geometry.json` 同形）。
///
/// ```
/// use framing_core::pipeline::{Geometry, GeometryComposite, GeometryInput, GeometryMask};
/// use framing_core::geom::{BgSize, MainPlacement, ResetSize};
/// let geometry = Geometry {
///     input: GeometryInput::default(),
///     reset: ResetSize::default(),
///     bg: BgSize::default(),
///     content_height: 0,
///     main: MainPlacement::default(),
///     texts: Vec::new(),
///     mask: GeometryMask::from_geometry(&Default::default()),
///     exif: None,
///     composite: GeometryComposite {
///         width: 0,
///         height: 0,
///         format: "jpeg".to_string(),
///         quality: 100.0,
///     },
/// };
/// assert!(geometry.to_json_value().get("bg").is_some());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    /// 输入图片元信息。
    pub input: GeometryInput,
    /// 重置宽高比后的尺寸。
    pub reset: ResetSize,
    /// 最终背景尺寸（整图像素）。
    pub bg: BgSize,
    /// 内容高度（整图像素）。
    pub content_height: u32,
    /// 主图在背景上的位置与尺寸（整图像素）。
    pub main: MainPlacement,
    /// 各文字图层的版面与段。
    pub texts: Vec<GeometryText>,
    /// 阴影遮罩几何与像素统计。
    pub mask: GeometryMask,
    /// 14 个字段的 EXIF；没有时为 `None`。
    pub exif: Option<Exif>,
    /// 成品尺寸与编码参数。
    pub composite: GeometryComposite,
}

/// 把有限 f64 转成 JSON 数字：整数值写成整数，其余写成浮点，非有限值写成 null。
#[expect(
    clippy::cast_possible_truncation,
    reason = "仅在有限且可精确表示为 i64 的整数范围内转换"
)]
fn json_number(value: f64) -> Value {
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0 {
        Value::Number(Number::from(value as i64))
    } else {
        Number::from_f64(value)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn opt_number(value: Option<u32>) -> Value {
    value.map_or(Value::Null, |number| Value::Number(Number::from(number)))
}

fn opt_json_number(value: Option<f64>) -> Value {
    value.map_or(Value::Null, json_number)
}

fn exif_value(exif: &Option<Exif>) -> Value {
    let Some(exif) = exif else {
        return Value::Null;
    };
    let mut map = Map::new();
    for (key, value) in [
        ("Make", &exif.make),
        ("Model", &exif.model),
        ("LensMake", &exif.lens_make),
        ("LensModel", &exif.lens_model),
        ("FNumber", &exif.f_number),
        ("ISO", &exif.iso),
        ("FocalLength", &exif.focal_length),
        ("FocalLengthIn35mmFormat", &exif.equivalent_focal_length),
        ("ExposureTime", &exif.exposure_time),
        ("DateTimeOriginal", &exif.date_time_original),
        ("ExposureCompensation", &exif.exposure_compensation),
        ("WhiteBalance", &exif.white_balance),
        ("ExposureProgram", &exif.exposure_program),
        ("MeteringMode", &exif.metering_mode),
    ] {
        map.insert(key.to_string(), Value::String(value.clone()));
    }
    Value::Object(map)
}

fn segment_value(segment: &TextSegment) -> Value {
    let mut map = Map::new();
    map.insert(
        "type".to_string(),
        Value::String(segment.kind.as_str().to_string()),
    );
    map.insert("value".to_string(), Value::String(segment.value.clone()));
    if segment.kind == crate::text::layout::SegmentType::Img {
        map.insert("src".to_string(), Value::String(segment.src.clone()));
    }
    map.insert("x".to_string(), json_number(segment.x));
    map.insert("y".to_string(), json_number(segment.y));
    map.insert("w".to_string(), json_number(segment.w));
    map.insert("h".to_string(), json_number(segment.h));
    map.insert("font".to_string(), Value::String(segment.font.clone()));
    map.insert("color".to_string(), Value::String(segment.color.clone()));
    Value::Object(map)
}

fn text_value(text: &GeometryText) -> Value {
    let mut map = Map::new();
    map.insert("left".to_string(), Value::Number(Number::from(text.left)));
    map.insert("top".to_string(), Value::Number(Number::from(text.top)));
    map.insert("w".to_string(), Value::Number(Number::from(text.w)));
    map.insert("h".to_string(), json_number(text.h));
    map.insert(
        "segments".to_string(),
        Value::Array(text.segments.iter().map(segment_value).collect()),
    );
    Value::Object(map)
}

impl Geometry {
    /// 转成与遗留 `geometry.json` 键名、嵌套一致的 `serde_json::Value`。
    ///
    /// 键序为 `input`、`reset`、`bg`、`contentHeight`、`main`、`texts`、`mask`、
    /// `exif`、`composite`；整数值的浮点字段写成整数，`exif` 为空时是 `null`。
    ///
    /// ```
    /// use framing_core::pipeline::{Geometry, GeometryComposite, GeometryInput, GeometryMask};
    /// use framing_core::geom::{BgSize, MainPlacement, ResetSize};
    /// let geometry = Geometry {
    ///     input: GeometryInput { width: 4, height: 2, orientation: 1, density: None, oriented_width: 4, oriented_height: 2 },
    ///     reset: ResetSize { reset_w: 4, reset_h: 2 },
    ///     bg: BgSize { w: 6, h: 4 },
    ///     content_height: 4,
    ///     main: MainPlacement { left: 1, top: 0, w: 4, h: 2 },
    ///     texts: Vec::new(),
    ///     mask: GeometryMask::from_geometry(&Default::default()),
    ///     exif: None,
    ///     composite: GeometryComposite { width: 6, height: 4, format: "jpeg".to_string(), quality: 100.0 },
    /// };
    /// let value = geometry.to_json_value();
    /// assert_eq!(value["reset"]["resetW"], 4);
    /// assert_eq!(value["mask"]["canvasWidth"], 0);
    /// assert!(value["exif"].is_null());
    /// assert_eq!(value["composite"]["quality"], 100);
    /// ```
    pub fn to_json_value(&self) -> Value {
        let mut root = Map::new();
        let mut input = Map::new();
        input.insert(
            "width".to_string(),
            Value::Number(Number::from(self.input.width)),
        );
        input.insert(
            "height".to_string(),
            Value::Number(Number::from(self.input.height)),
        );
        input.insert(
            "orientation".to_string(),
            Value::Number(Number::from(self.input.orientation)),
        );
        input.insert("density".to_string(), opt_number(self.input.density));
        input.insert(
            "orientedWidth".to_string(),
            Value::Number(Number::from(self.input.oriented_width)),
        );
        input.insert(
            "orientedHeight".to_string(),
            Value::Number(Number::from(self.input.oriented_height)),
        );
        root.insert("input".to_string(), Value::Object(input));

        let mut reset = Map::new();
        reset.insert(
            "resetW".to_string(),
            Value::Number(Number::from(self.reset.reset_w)),
        );
        reset.insert(
            "resetH".to_string(),
            Value::Number(Number::from(self.reset.reset_h)),
        );
        root.insert("reset".to_string(), Value::Object(reset));

        let mut bg = Map::new();
        bg.insert("w".to_string(), Value::Number(Number::from(self.bg.w)));
        bg.insert("h".to_string(), Value::Number(Number::from(self.bg.h)));
        root.insert("bg".to_string(), Value::Object(bg));
        root.insert(
            "contentHeight".to_string(),
            Value::Number(Number::from(self.content_height)),
        );

        let mut main = Map::new();
        main.insert(
            "left".to_string(),
            Value::Number(Number::from(self.main.left)),
        );
        main.insert(
            "top".to_string(),
            Value::Number(Number::from(self.main.top)),
        );
        main.insert("w".to_string(), Value::Number(Number::from(self.main.w)));
        main.insert("h".to_string(), Value::Number(Number::from(self.main.h)));
        root.insert("main".to_string(), Value::Object(main));

        root.insert(
            "texts".to_string(),
            Value::Array(self.texts.iter().map(text_value).collect()),
        );

        let mut mask = Map::new();
        mask.insert(
            "canvasWidth".to_string(),
            Value::Number(Number::from(self.mask.canvas_width)),
        );
        mask.insert(
            "canvasHeight".to_string(),
            Value::Number(Number::from(self.mask.canvas_height)),
        );
        mask.insert("rate".to_string(), json_number(self.mask.rate));
        mask.insert("rectX".to_string(), json_number(self.mask.rect_x));
        mask.insert("rectY".to_string(), json_number(self.mask.rect_y));
        mask.insert(
            "rectWidth".to_string(),
            Value::Number(Number::from(self.mask.rect_width)),
        );
        mask.insert(
            "rectHeight".to_string(),
            Value::Number(Number::from(self.mask.rect_height)),
        );
        mask.insert(
            "cornerRadius".to_string(),
            json_number(self.mask.corner_radius),
        );
        mask.insert("blur".to_string(), json_number(self.mask.blur));
        mask.insert(
            "overlayColor".to_string(),
            self.mask
                .overlay_color
                .clone()
                .map_or(Value::Null, Value::String),
        );
        mask.insert(
            "averageBrightness".to_string(),
            opt_json_number(self.mask.average_brightness),
        );
        root.insert("mask".to_string(), Value::Object(mask));

        root.insert("exif".to_string(), exif_value(&self.exif));

        let mut composite = Map::new();
        composite.insert(
            "width".to_string(),
            Value::Number(Number::from(self.composite.width)),
        );
        composite.insert(
            "height".to_string(),
            Value::Number(Number::from(self.composite.height)),
        );
        composite.insert(
            "format".to_string(),
            Value::String(self.composite.format.clone()),
        );
        composite.insert("quality".to_string(), json_number(self.composite.quality));
        root.insert("composite".to_string(), Value::Object(composite));
        Value::Object(root)
    }

    /// 转成紧凑 JSON 文本（键序与遗留 `geometry.json` 一致）。
    ///
    /// ```
    /// use framing_core::pipeline::{Geometry, GeometryComposite, GeometryInput, GeometryMask};
    /// use framing_core::geom::{BgSize, MainPlacement, ResetSize};
    /// let geometry = Geometry {
    ///     input: GeometryInput::default(),
    ///     reset: ResetSize::default(),
    ///     bg: BgSize::default(),
    ///     content_height: 0,
    ///     main: MainPlacement::default(),
    ///     texts: Vec::new(),
    ///     mask: GeometryMask::from_geometry(&Default::default()),
    ///     exif: None,
    ///     composite: GeometryComposite { width: 0, height: 0, format: "jpeg".into(), quality: 100.0 },
    /// };
    /// assert!(geometry.to_json_string().starts_with("{\"input\":{\"width\":0"));
    /// ```
    pub fn to_json_string(&self) -> String {
        self.to_json_value().to_string()
    }
}
