//! 文字图层几何：把文本项列表排成段、画布尺寸与基线（对应遗留 `TextTool.createTextImg` 前半段）。

use crate::config::Options;
use crate::error::Error;
use crate::font::FontBook;
use crate::jsnum::round_decimal_places;
use crate::template::{Template, TemplateFont};

use super::measure::measure;
use super::segment::{SlotValue, TextItem};
use super::{apply_case, js_trim};

pub use super::font_param::{get_font, get_max_font_param, merge_font_param};
pub use super::icon::svg_natural_size;

/// 段的类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentType {
    /// 文本段。
    Text,
    /// 图标段。
    Img,
}

impl SegmentType {
    /// 转成 `geometry.json` 里的字符串。
    ///
    /// ```
    /// assert_eq!(framing_core::text::layout::SegmentType::Img.as_str(), "img");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Img => "img",
        }
    }
}

/// 图层内的一段（文本或图标）的几何与绘制参数。
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    /// 段类型。
    pub kind: SegmentType,
    /// 文本内容；图标段为空串。
    pub value: String,
    /// 图标文件名；文本段为空串。
    pub src: String,
    /// 段左沿（像素，不取整）。
    pub x: f64,
    /// 段上沿（像素，两位小数）。
    pub y: f64,
    /// 段宽度（像素，可能带小数）。
    pub w: f64,
    /// 段高度（像素，整数）。
    pub h: f64,
    /// 段使用的 CSS font 字符串。
    pub font: String,
    /// 段的颜色；文本段缺失时回退模板颜色或 `#000`，图标段取模板颜色。
    pub color: String,
}

/// 一个文字图层的测量结果（排版后、在背景上定位前）。
#[derive(Debug, Clone, PartialEq)]
pub struct TextGeometry {
    /// 图层宽度（`trunc(30 + Σw) + 30`，像素）。
    pub canvas_w: u32,
    /// 图层高度（画布高，整数像素）。
    pub canvas_h: u32,
    /// 基线（`ceil(ascent)`，像素）。
    pub baseline: f64,
    /// 段列表，顺序与输入文本项一致。
    pub segments: Vec<TextSegment>,
}

/// JavaScript `Math.max`：任一参数为 `NaN` 时结果为 `NaN`。
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// 画布整数属性的赋值语义：非有限值或非正值取 0，其余向零截断。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "已排除非有限值与非正值，截断后的范围由上游图片尺寸与字号约束"
)]
fn canvas_dim(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        0
    } else {
        value.trunc() as u32
    }
}

/// 量一段文本并算出它的宽、高与上沿（对应遗留文本段分支里的三行）。
///
/// 返回 `(w, h, y)`。
fn measure_text_segment(
    book: &FontBook,
    font: &str,
    value: &str,
    baseline: f64,
    canvas_h: f64,
    vertical_align: &str,
) -> (f64, f64, f64) {
    let info = measure(book, font, value);
    let h = (f64::from(info.ascent) + f64::from(info.descent)).ceil();
    let sides = (f64::from(info.left) + f64::from(info.right)).ceil();
    let w = js_max(sides, f64::from(info.width));
    let y = if vertical_align == "center" {
        round_decimal_places(h + (canvas_h - h) / 2.0, Some(2.0))
    } else {
        round_decimal_places(baseline + (canvas_h - baseline) / 2.0, Some(2.0))
    };
    (w, h, y)
}

/// 按遗留 `createTextImg` 把文本项列表排成一个文字图层的几何。
///
/// 先去掉空串文本项，空列表返回 `Ok(None)`。随后按模板字体与各槽位字体测量样例文本
/// 得到基线与画布高（模板 `height` 为真值时直接使用，赋值时向零截断），再逐项生成
/// 文本段或图标段（图标固有尺寸由 `read_logo` 读到的 SVG 文本解析）。图标的读取或
/// 固有尺寸解析失败时返回错误。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::font::FontBook;
/// use framing_core::template::Template;
/// use framing_core::text::layout::create_text_img;
/// use framing_core::text::segment::TextItem;
/// let book = FontBook::empty();
/// let template = Template { height: Some(40.0), ..Template::default() };
/// let items = [TextItem::Text("abc".to_string())];
/// let geometry = create_text_img(&book, &template, &items, 100.0, &Options::default(), &|_| None).unwrap().unwrap();
/// assert_eq!(geometry.canvas_h, 40);
/// assert_eq!(geometry.segments[0].x, 30.0);
/// ```
pub fn create_text_img(
    book: &FontBook,
    template: &Template,
    items: &[TextItem],
    bg_height: f64,
    options: &Options,
    read_logo: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<TextGeometry>, Error> {
    let filtered: Vec<&TextItem> = items
        .iter()
        .filter(|item| !matches!(item, TextItem::Text(text) if text.is_empty()))
        .collect();
    if filtered.is_empty() {
        return Ok(None);
    }

    let mut total_text = String::new();
    let mut all_text = true;
    let mut slot_fonts = Vec::new();
    for item in &filtered {
        match item {
            TextItem::Text(text) => total_text.push_str(text),
            TextItem::Slot(slot) => {
                slot_fonts.push(slot.font.clone());
                match &slot.value {
                    SlotValue::Text(value) => {
                        if slot.font.use_flag {
                            total_text.push_str(&apply_case(value, slot.font.case_type));
                        } else {
                            total_text.push_str(value);
                        }
                    }
                    SlotValue::Image(_) => all_text = false,
                }
            }
        }
    }

    let def_font = get_font(&template.font, None);
    let max_font = get_max_font_param(&slot_fonts, &template.font);
    // 遗留 `getFont(maxFontParam)` 把汇总结果直接当成一份模板字体来拼串
    // （不是作为 `extra` 传入，`max_font.use_flag` 为假时不覆盖任何字段）。
    let max_template = TemplateFont {
        size: max_font.size,
        font: max_font.font.clone(),
        bold: max_font.bold,
        italic: max_font.italic,
        color: max_font.color.clone(),
        case_type: max_font.case_type,
    };
    let sample_font = get_font(&max_template, None);
    let sample_text = if all_text {
        total_text.as_str()
    } else {
        "QOSyYtl709"
    };
    let info = measure(book, &sample_font, sample_text);
    let ascent = f64::from(info.ascent);
    let descent = f64::from(info.descent);
    let baseline = ascent.ceil();

    let margin_rate = if options.text_margin != 0.0 && !options.text_margin.is_nan() {
        options.text_margin
    } else {
        0.0
    };
    let margin = bg_height * (margin_rate / 100.0);
    let default_height = js_max(ascent + descent + 2.0 * margin, max_font.size).ceil();
    let height_value = match template.height {
        Some(height) if height != 0.0 && !height.is_nan() => height,
        _ => default_height,
    };
    let canvas_h = canvas_dim(height_value);
    let canvas_h_f = f64::from(canvas_h);

    let mut segments = Vec::with_capacity(filtered.len());
    let mut n = 30.0_f64;
    let last_index = filtered.len() - 1;
    for (index, item) in filtered.iter().enumerate() {
        if let TextItem::Text(text) = item
            && (index == 0 || index == last_index)
            && js_trim(text).is_empty()
        {
            continue;
        }

        let mut color = template.font.color.clone();
        let mut font = def_font.clone();
        let x = n;
        let (kind, value, src, w, h, y) = match item {
            TextItem::Slot(slot) => match &slot.value {
                SlotValue::Image(url) => {
                    let merged = merge_font_param(&template.font, Some(&slot.font));
                    font = get_font(&template.font, Some(&merged));
                    let icon_info = measure(book, &font, "QSOPNYuiyl90");
                    let h = f64::from(icon_info.ascent).ceil();
                    let content = read_logo(url)
                        .ok_or_else(|| Error::invalid_data(format!("无法读取图标：{url}")))?;
                    let (natural_w, natural_h) = svg_natural_size(&content)?;
                    let w = (h * (natural_w / natural_h)).ceil();
                    let y = if template.vertical_align == "center" {
                        round_decimal_places((canvas_h_f - h) / 2.0, Some(2.0))
                    } else {
                        round_decimal_places(
                            baseline - h + h * 0.03 + (canvas_h_f - baseline) / 2.0,
                            Some(2.0),
                        )
                    };
                    let src = url.rsplit('/').next().unwrap_or(url).to_string();
                    (SegmentType::Img, String::new(), src, w, h, y)
                }
                SlotValue::Text(text) => {
                    let merged = merge_font_param(&template.font, Some(&slot.font));
                    if !slot.font.color.is_empty() {
                        color = slot.font.color.clone();
                    }
                    font = get_font(&template.font, Some(&merged));
                    let value = apply_case(text, merged.case_type);
                    let (w, h, y) = measure_text_segment(
                        book,
                        &font,
                        &value,
                        baseline,
                        canvas_h_f,
                        &template.vertical_align,
                    );
                    (SegmentType::Text, value, String::new(), w, h, y)
                }
            },
            TextItem::Text(text) => {
                let value = text.clone();
                let (w, h, y) = measure_text_segment(
                    book,
                    &font,
                    &value,
                    baseline,
                    canvas_h_f,
                    &template.vertical_align,
                );
                (SegmentType::Text, value, String::new(), w, h, y)
            }
        };

        // 段颜色已是「槽位色或模板色」；文本段再为空时按遗留回退 `#000`。
        let dump_color = if kind == SegmentType::Text && color.is_empty() {
            "#000".to_string()
        } else {
            color.clone()
        };
        let width = w;
        segments.push(TextSegment {
            kind,
            value,
            src,
            x,
            y,
            w: width,
            h,
            font,
            color: dump_color,
        });
        n += width;
    }

    let canvas_w = canvas_dim(n) + 30;
    Ok(Some(TextGeometry {
        canvas_w,
        canvas_h,
        baseline,
        segments,
    }))
}

#[cfg(test)]
mod tests {
    use super::{canvas_dim, js_max};

    #[test]
    fn js_max_nan_and_order() {
        assert!(js_max(f64::NAN, 1.0).is_nan());
        assert!(js_max(1.0, f64::NAN).is_nan());
        assert_eq!(js_max(2.0, 1.0), 2.0);
        assert_eq!(js_max(1.0, 2.0), 2.0);
        assert_eq!(js_max(2.0, 2.0), 2.0);
    }

    #[test]
    fn canvas_dim_edges() {
        assert_eq!(canvas_dim(0.0), 0);
        assert_eq!(canvas_dim(-1.0), 0);
        assert_eq!(canvas_dim(f64::NAN), 0);
        assert_eq!(canvas_dim(f64::INFINITY), 0);
        assert_eq!(canvas_dim(f64::NEG_INFINITY), 0);
        assert_eq!(canvas_dim(71.5), 71);
        assert_eq!(canvas_dim(0.9), 0);
    }
}
