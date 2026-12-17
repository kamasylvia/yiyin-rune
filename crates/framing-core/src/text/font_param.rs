//! 字体参数三件事：拼 CSS font 字符串、合并槽位字体、求最高字体参数。
//!
//! 对应遗留 `TextTool.getFont`、`mergeFontParam` 与 `getMaxFontParam`。

use crate::fields::FontParam;
use crate::jsnum::number_to_string;
use crate::template::TemplateFont;

/// JavaScript 数值真值：`0` 与 `NaN` 为假，其余为真。
fn truthy_number(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// 按遗留 `TextTool.getFont` 拼 CSS font 字符串。
///
/// `extra` 的 `use_flag` 为真时用它的 `bold`、`italic`、`size`、`font` 覆盖模板字体；
/// 若模板字号为假值（`0` 或 `NaN`），字号仍会被模板的假值覆盖，字段字号不能顶替
/// 未配置的模板字号。拼串顺序为可选的 `bold `、`italic `、`<size>px `、
/// `<font>, `，最后固定追加 `PingFang SC`；字号按 JavaScript 数值转字符串输出。
///
/// ```
/// use framing_core::fields::FontParam;
/// use framing_core::template::TemplateFont;
/// use framing_core::text::layout::get_font;
/// let tpl = TemplateFont { size: 100.0, bold: true, ..TemplateFont::default() };
/// assert_eq!(get_font(&tpl, None), "bold 100px PingFang SC");
/// let extra = FontParam { use_flag: true, bold: true, size: 50.0, ..FontParam::default() };
/// assert_eq!(get_font(&tpl, Some(&extra)), "bold 50px PingFang SC");
/// ```
pub fn get_font(tpl: &TemplateFont, extra: Option<&FontParam>) -> String {
    let mut bold = tpl.bold;
    let mut italic = tpl.italic;
    let mut size = tpl.size;
    let mut family = tpl.font.clone();
    if let Some(extra) = extra
        && extra.use_flag
    {
        bold = extra.bold;
        italic = extra.italic;
        size = extra.size;
        family = extra.font.clone();
        if !truthy_number(tpl.size) {
            size = tpl.size;
        }
    }
    let mut font = String::new();
    if bold {
        font.push_str("bold ");
    }
    if italic {
        font.push_str("italic ");
    }
    if truthy_number(size) {
        font.push_str(&number_to_string(size));
        font.push_str("px ");
    }
    if !family.is_empty() {
        font.push_str(&family);
        font.push_str(", ");
    }
    font.push_str("PingFang SC");
    font
}

/// 合并模板字体与槽位字体，返回字段字体参数（对应遗留 `mergeFontParam`）。
///
/// `slot` 不存在或 `use_flag` 为假时返回模板字体的副本并把 `use_flag` 置为 `false`。
/// 否则以槽位为底，对模板字体的每个键（`size`、`font`、`bold`、`italic`、`color`、
/// `case_type`）做 JavaScript 真值判断：槽位上的值非假就用槽位的，否则用模板的。
/// `bold: false`、空串与 `0` 都是假值，因此字段关不掉模板的粗体与字号。大小写类型在
/// Rust 里是枚举，每个变体对应非空字符串，故恒取槽位的。
///
/// ```
/// use framing_core::fields::{CaseType, FontParam};
/// use framing_core::template::TemplateFont;
/// use framing_core::text::layout::merge_font_param;
/// let tpl = TemplateFont { size: 10.0, bold: true, ..TemplateFont::default() };
/// let slot = FontParam { use_flag: true, size: 0.0, color: "#f00".into(), ..FontParam::default() };
/// let merged = merge_font_param(&tpl, Some(&slot));
/// assert!(merged.use_flag);
/// assert!(merged.bold);
/// assert_eq!(merged.size, 10.0);
/// assert_eq!(merged.color, "#f00");
/// assert_eq!(merged.case_type, CaseType::Default);
/// ```
pub fn merge_font_param(tpl: &TemplateFont, slot: Option<&FontParam>) -> FontParam {
    let Some(slot) = slot.filter(|slot| slot.use_flag) else {
        return FontParam {
            use_flag: false,
            bold: tpl.bold,
            italic: tpl.italic,
            size: tpl.size,
            font: tpl.font.clone(),
            case_type: tpl.case_type,
            color: tpl.color.clone(),
        };
    };
    FontParam {
        use_flag: true,
        bold: slot.bold || tpl.bold,
        italic: slot.italic || tpl.italic,
        size: if truthy_number(slot.size) {
            slot.size
        } else {
            tpl.size
        },
        font: if slot.font.is_empty() {
            tpl.font.clone()
        } else {
            slot.font.clone()
        },
        case_type: slot.case_type,
        color: if slot.color.is_empty() {
            tpl.color.clone()
        } else {
            slot.color.clone()
        },
    }
}

/// 汇总所有启用槽位字体的最大字号与粗体标记（对应遗留 `getMaxFontParam`）。
///
/// 从模板字体副本开始；对每个 `use_flag` 为真的槽位字体：结果不粗而它粗则置粗，
/// 它的字号大于结果字号则取它的字号。斜体、族名、颜色与大小写不变。
///
/// ```
/// use framing_core::fields::FontParam;
/// use framing_core::template::TemplateFont;
/// use framing_core::text::layout::get_max_font_param;
/// let tpl = TemplateFont { size: 12.0, ..TemplateFont::default() };
/// let slot = FontParam { use_flag: true, bold: true, size: 20.0, ..FontParam::default() };
/// let max = get_max_font_param(&[slot], &tpl);
/// assert!(max.bold);
/// assert_eq!(max.size, 20.0);
/// ```
pub fn get_max_font_param(slot_fonts: &[FontParam], tpl: &TemplateFont) -> FontParam {
    let mut max = FontParam {
        use_flag: false,
        bold: tpl.bold,
        italic: tpl.italic,
        size: tpl.size,
        font: tpl.font.clone(),
        case_type: tpl.case_type,
        color: tpl.color.clone(),
    };
    for font in slot_fonts {
        if font.use_flag {
            if !max.bold && font.bold {
                max.bold = true;
            }
            if max.size < font.size {
                max.size = font.size;
            }
        }
    }
    max
}
