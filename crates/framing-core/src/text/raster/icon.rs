//! SVG 图标的解析、坐标映射、光栅化与根视口裁剪。
//!
//! 规则来自 Chromium 112 `SVGImage::DrawInternal`：把改写后的 SVG 直接在目标坐标
//! 空间里交给 resvg 画到 `rows × w` 的透明 pixmap，再按根视口的小数覆盖率裁剪上下
//! 两行（以及左右两列）。

use resvg::tiny_skia;
use resvg::usvg;

use crate::error::Error;
use crate::text::layout::svg_natural_size;

/// 图标从 SVG 用户坐标到设备坐标的线性映射。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mapping {
    origin_x: f64,
    origin_y: f64,
    scale_x: f64,
    scale_y: f64,
}

impl Mapping {
    /// 无 `viewBox`：把根元素的宽高当成视口，非均匀拉伸到目标 `w × h`。
    ///
    /// ```
    /// use framing_core::text::raster::icon::Mapping;
    /// let mapping = Mapping::stretch(100.0, 50.0, 200.0, 100.0);
    /// assert_eq!(mapping.map(0.0, 0.0), (0.0, 0.0));
    /// assert_eq!(mapping.map(100.0, 50.0), (200.0, 100.0));
    /// ```
    pub fn stretch(natural_w: f64, natural_h: f64, w: f64, h: f64) -> Self {
        Self {
            origin_x: 0.0,
            origin_y: 0.0,
            scale_x: w / natural_w,
            scale_y: h / natural_h,
        }
    }

    /// 有 `viewBox` 且 `preserveAspectRatio` 是缺省 `xMidYMid meet`：按比例缩放并居中。
    ///
    /// ```
    /// use framing_core::text::raster::icon::Mapping;
    /// let mapping = Mapping::meet((0.0, 0.0, 10.0, 20.0), 100.0, 100.0, 50.0, 50.0);
    /// assert_eq!(mapping.map(5.0, 10.0), (25.0, 25.0));
    /// ```
    pub fn meet(
        view_box: (f64, f64, f64, f64),
        natural_w: f64,
        natural_h: f64,
        w: f64,
        h: f64,
    ) -> Self {
        let (vb_x, vb_y, vb_w, vb_h) = view_box;
        let scale = (natural_w / vb_w).min(natural_h / vb_h);
        let off_x = (natural_w - vb_w * scale) / 2.0;
        let off_y = (natural_h - vb_h * scale) / 2.0;
        Self {
            origin_x: (-vb_x * scale + off_x) * w / natural_w,
            origin_y: (-vb_y * scale + off_y) * h / natural_h,
            scale_x: scale * w / natural_w,
            scale_y: scale * h / natural_h,
        }
    }

    /// 有 `viewBox` 且 `preserveAspectRatio="none"`：横纵各自拉伸到目标尺寸。
    pub fn none(view_box: (f64, f64, f64, f64), w: f64, h: f64) -> Self {
        let (vb_x, vb_y, vb_w, vb_h) = view_box;
        Self {
            origin_x: -vb_x * w / vb_w,
            origin_y: -vb_y * h / vb_h,
            scale_x: w / vb_w,
            scale_y: h / vb_h,
        }
    }

    /// 把 SVG 用户坐标 `(u, v)` 映射到设备坐标 `(px, py)`。
    pub fn map(&self, u: f64, v: f64) -> (f64, f64) {
        (
            self.origin_x + u * self.scale_x,
            self.origin_y + v * self.scale_y,
        )
    }
}

/// 根视口上下两行的裁剪覆盖率（1/4 步长）；`f = 0` 时返回 `(1.0, 0.0)` 表示不裁剪。
///
/// ```
/// use framing_core::text::raster::icon::clip_fractions;
/// assert_eq!(clip_fractions(0.0), (1.0, 0.0));
/// assert_eq!(clip_fractions(0.5), (0.5, 0.5));
/// ```
pub fn clip_fractions(fraction: f64) -> (f64, f64) {
    if fraction <= 0.0 {
        (1.0, 0.0)
    } else {
        (
            ((1.0 - fraction) * 4.0).round() / 4.0,
            (fraction * 4.0).round() / 4.0,
        )
    }
}

/// 一个图标的预乘 RGBA 小图及其在图层上的整数落点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IconPatch {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
}

#[derive(Debug, Clone)]
struct RootAttribute {
    name: String,
    value: String,
    quote: Option<char>,
}

fn find_root_tag(svg: &str) -> Option<(usize, usize)> {
    let bytes = svg.as_bytes();
    let mut search = 0_usize;
    while let Some(relative) = svg[search..].find("<svg") {
        let start = search + relative;
        let after = start + 4;
        let boundary = svg[after..]
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || c == '>' || c == '/');
        if !boundary {
            search = after;
            continue;
        }
        let mut index = after;
        let mut quote = 0_u8;
        while index < bytes.len() {
            let byte = bytes[index];
            if quote != 0 {
                if byte == quote {
                    quote = 0;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = byte;
            } else if byte == b'>' {
                return Some((start, index + 1));
            }
            index += 1;
        }
        return None;
    }
    None
}

fn parse_root_attributes(tag: &str) -> Vec<RootAttribute> {
    let bytes = tag.as_bytes();
    let mut attrs = Vec::new();
    let mut index = 4.min(bytes.len());
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] == b'>' {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'>'
            && bytes[index] != b'/'
        {
            index += 1;
        }
        let name = tag[name_start..index].to_string();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut value = String::new();
        let mut quote = None;
        if index < bytes.len() && bytes[index] == b'=' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && (bytes[index] == b'"' || bytes[index] == b'\'') {
                let mark = bytes[index];
                quote = Some(char::from(mark));
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index] != mark {
                    index += 1;
                }
                value = tag[value_start..index].to_string();
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                let value_start = index;
                while index < bytes.len()
                    && !bytes[index].is_ascii_whitespace()
                    && bytes[index] != b'>'
                {
                    index += 1;
                }
                value = tag[value_start..index].to_string();
            }
        }
        if !name.is_empty() {
            attrs.push(RootAttribute { name, value, quote });
        }
    }
    attrs
}

fn parse_view_box(value: &str) -> Result<(f64, f64, f64, f64), Error> {
    let numbers: Vec<&str> = value
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .collect();
    if numbers.len() != 4 {
        return Err(Error::invalid_data("图标 viewBox 不是四个数"));
    }
    let parse = |text: &str| {
        text.parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| Error::invalid_data("图标 viewBox 含非法数值"))
    };
    let vb_x = parse(numbers[0])?;
    let vb_y = parse(numbers[1])?;
    let vb_w = parse(numbers[2])?;
    let vb_h = parse(numbers[3])?;
    if vb_w <= 0.0 || vb_h <= 0.0 {
        return Err(Error::invalid_data("图标 viewBox 宽高必须为正"));
    }
    Ok((vb_x, vb_y, vb_w, vb_h))
}

enum AspectRatio {
    Meet,
    None,
}

fn parse_aspect_ratio(value: Option<&str>) -> Result<AspectRatio, Error> {
    match value {
        None => Ok(AspectRatio::Meet),
        Some(text) => {
            let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if normalized == "xMidYMid meet" {
                Ok(AspectRatio::Meet)
            } else if normalized == "none" {
                Ok(AspectRatio::None)
            } else {
                Err(Error::invalid_data(format!(
                    "不支持的 preserveAspectRatio：{normalized}"
                )))
            }
        }
    }
}

fn rewrite_root(
    svg: &str,
    start: usize,
    end: usize,
    width: u32,
    rows: u32,
    view_box: (f64, f64, f64, f64),
) -> String {
    let tag = &svg[start..end];
    let self_closing = tag
        .trim_end()
        .strip_suffix('>')
        .is_some_and(|body| body.trim_end().ends_with('/'));
    let attrs = parse_root_attributes(tag);
    let mut root = String::from("<svg");
    for attr in attrs {
        if matches!(
            attr.name.as_str(),
            "viewBox" | "preserveAspectRatio" | "width" | "height"
        ) {
            continue;
        }
        root.push(' ');
        root.push_str(&attr.name);
        if let Some(quote) = attr.quote {
            root.push('=');
            root.push(quote);
            root.push_str(&attr.value);
            root.push(quote);
        }
    }
    let (u0, v0, du, dv) = view_box;
    root.push_str(&format!(
        " viewBox=\"{u0} {v0} {du} {dv}\" preserveAspectRatio=\"none\" width=\"{width}\" height=\"{rows}\""
    ));
    if self_closing {
        root.push_str("/>");
    } else {
        root.push('>');
    }
    format!("{}{}{}", &svg[..start], root, &svg[end..])
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "图标的 x、y 落在有限范围内，取整后的整数落点不越界"
)]
fn integer_dimension(value: f64, label: &str) -> Result<u32, Error> {
    if !value.is_finite() || value <= 0.0 || value.fract() != 0.0 {
        return Err(Error::invalid_data(format!("图标 {label} 不是正整数")));
    }
    let rounded = value.round();
    // 前面已排除非正数与非整数，round 后必然为正，只需检查上界。
    if rounded > f64::from(u32::MAX) {
        return Err(Error::invalid_data(format!("图标 {label} 超出范围")));
    }
    Ok(rounded as u32)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "图标的 x、y 已排除非有限值，floor 后转 i32 在画布坐标范围内"
)]
fn floor_coordinate(value: f64, label: &str) -> Result<i32, Error> {
    if !value.is_finite() {
        return Err(Error::invalid_data(format!("图标 {label} 不是有限数")));
    }
    let floor = value.floor();
    if floor < f64::from(i32::MIN) || floor > f64::from(i32::MAX) {
        return Err(Error::invalid_data(format!("图标 {label} 超出范围")));
    }
    Ok(floor as i32)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "裁剪系数已夹在 0..=255，转为 u8 不会截断有效值"
)]
fn clip_coefficient(fraction: f64) -> u8 {
    (255.0 * fraction).round().clamp(0.0, 255.0) as u8
}

fn multiply_round(value: u8, coefficient: u8) -> u8 {
    let scaled = (u32::from(value) * u32::from(coefficient) + 127) / 255;
    u8::try_from(scaled).unwrap_or(255)
}

fn apply_row_clip(data: &mut [u8], row: usize, width: usize, coefficient: u8) {
    let start = row * width * 4;
    for pixel in data[start..start + width * 4]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
    {
        for channel in pixel {
            *channel = multiply_round(*channel, coefficient);
        }
    }
}

fn apply_col_clip(data: &mut [u8], rows: usize, width: usize, column: usize, coefficient: u8) {
    for row in 0..rows {
        let index = (row * width + column) * 4;
        for channel in 0..4 {
            data[index + channel] = multiply_round(data[index + channel], coefficient);
        }
    }
}

/// 按任务书的映射与根视口裁剪规则画一个 SVG 图标，返回预乘 RGBA 小块。
pub(crate) fn render_icon(svg: &str, x: f64, y: f64, w: f64, h: f64) -> Result<IconPatch, Error> {
    let (natural_w, natural_h) = svg_natural_size(svg)?;
    if natural_w <= 0.0 || natural_h <= 0.0 {
        return Err(Error::invalid_data("图标没有固有尺寸"));
    }
    let width = integer_dimension(w, "宽度")?;
    let height = integer_dimension(h, "高度")?;
    let left = floor_coordinate(x, "x")?;
    let top = floor_coordinate(y, "y")?;
    let root_range = find_root_tag(svg).ok_or_else(|| Error::invalid_data("找不到 SVG 根元素"))?;
    let root_tag = &svg[root_range.0..root_range.1];
    let attrs = parse_root_attributes(root_tag);
    let find = |name: &str| {
        attrs
            .iter()
            .find(|attr| attr.name == name)
            .map(|attr| attr.value.as_str())
    };
    let view_box = match find("viewBox") {
        Some(value) => Some(parse_view_box(value)?),
        None => None,
    };
    let mapping = match view_box {
        None => Mapping::stretch(natural_w, natural_h, w, h),
        Some(view_box) => match parse_aspect_ratio(find("preserveAspectRatio"))? {
            AspectRatio::Meet => Mapping::meet(view_box, natural_w, natural_h, w, h),
            AspectRatio::None => Mapping::none(view_box, w, h),
        },
    };
    if mapping.scale_x <= 0.0
        || mapping.scale_y <= 0.0
        || !mapping.scale_x.is_finite()
        || !mapping.scale_y.is_finite()
    {
        return Err(Error::invalid_data("图标映射比例不合法"));
    }
    let frac_x = x - f64::from(left);
    let frac_y = y - f64::from(top);
    let cols = width + u32::from(frac_x > 0.0);
    let rows = height + u32::from(frac_y > 0.0);
    let u0 = -(frac_x + mapping.origin_x) / mapping.scale_x;
    let du = f64::from(cols) / mapping.scale_x;
    let v0 = -(frac_y + mapping.origin_y) / mapping.scale_y;
    let dv = f64::from(rows) / mapping.scale_y;
    let rewritten = rewrite_root(
        svg,
        root_range.0,
        root_range.1,
        cols,
        rows,
        (u0, v0, du, dv),
    );
    let tree = usvg::Tree::from_str(&rewritten, &usvg::Options::default())
        .map_err(|error| Error::invalid_data(format!("SVG 解析失败：{error}")))?;
    let mut pixmap = tiny_skia::Pixmap::new(cols, rows)
        .ok_or_else(|| Error::invalid_data("图标画布尺寸无效"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.data().to_vec();
    let cols_usize = usize::try_from(cols).unwrap_or(0);
    let rows_usize = usize::try_from(rows).unwrap_or(0);
    if frac_y > 0.0 {
        let (top_fraction, bottom_fraction) = clip_fractions(frac_y);
        apply_row_clip(&mut pixels, 0, cols_usize, clip_coefficient(top_fraction));
        apply_row_clip(
            &mut pixels,
            rows_usize - 1,
            cols_usize,
            clip_coefficient(bottom_fraction),
        );
    }
    if frac_x > 0.0 {
        let (left_fraction, right_fraction) = clip_fractions(frac_x);
        apply_col_clip(
            &mut pixels,
            rows_usize,
            cols_usize,
            0,
            clip_coefficient(left_fraction),
        );
        apply_col_clip(
            &mut pixels,
            rows_usize,
            cols_usize,
            cols_usize - 1,
            clip_coefficient(right_fraction),
        );
    }
    Ok(IconPatch {
        left,
        top,
        width: cols,
        height: rows,
        pixels,
    })
}

#[cfg(test)]
#[path = "icon_tests.rs"]
mod tests;
