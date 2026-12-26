//! 文本分段：把模板、字段与 EXIF 展开成文本项列表（对应遗留 `TextTool.genTextImg`）。

use crate::config::Options;
use crate::error::Error;
use crate::exif::model::Exif;
use crate::fields::{FieldItem, FieldType, FontParam};
use crate::template::{Template, get_field_temp_info, get_text_temp_list, match_fields};

use super::{apply_case, js_trim};

/// 槽位的取值：文本或图标地址。
#[derive(Debug, Clone, PartialEq)]
pub enum SlotValue {
    /// 文本槽位（已去掉首尾 JS 空白）。
    Text(String),
    /// 图标槽位，值为图标的 `file://` 地址。
    Image(String),
}

/// 一个槽位项：取值与字段字体。
#[derive(Debug, Clone, PartialEq)]
pub struct SlotItem {
    /// 槽位取值。
    pub value: SlotValue,
    /// 字段字体参数。
    pub font: FontParam,
}

/// 一个文本项：公共文本或槽位。
#[derive(Debug, Clone, PartialEq)]
pub enum TextItem {
    /// 公共文本，使用模板字体。
    Text(String),
    /// 槽位项（文本或图标），带字段字体。
    Slot(SlotItem),
}

/// 一个已展开模板的文本项列表。
#[derive(Debug, Clone, PartialEq)]
pub struct TextPlan {
    /// 经 `get_text_temp_list` 缩放字号、补齐默认字体与颜色后的模板。
    pub template: Template,
    /// 公共文本与槽位交替的文本项列表。
    pub items: Vec<TextItem>,
}

/// 把启用的模板展开成文本项列表。
///
/// 对应遗留 `genTextImg` 的分段阶段：先用 `get_field_temp_info` 计算字段表、用
/// `get_text_temp_list` 缩放并过滤启用模板，再逐个模板做字段匹配与替换、构造槽位
/// 列表、按 `{---}` 切分公共文本并套用模板大小写。字段表里找不到模板引用的字段时
/// 返回「模板引用了未定义的字段」错误。返回的列表只包含启用且非空的模板，每个模板
/// 的文本项列表可能全为空串条目，交由后续图层排布过滤。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::exif::model::Exif;
/// use framing_core::template::{Template, TemplateFont};
/// use framing_core::text::segment::gen_text_img;
/// let template = Template {
///     use_flag: true,
///     temp: "{Model}".to_string(),
///     font: TemplateFont { size: 100.0, ..TemplateFont::default() },
///     ..Template::default()
/// };
/// let fields = vec![framing_core::fields::FieldItem::default_option("Model", "型号", "")];
/// let exif = Exif { model: "X1".to_string(), ..Exif::default() };
/// let plans = gen_text_img(&exif, &Options::default(), &fields, &[template], 100.0, "/logo", &|_| false).unwrap();
/// assert_eq!(plans.len(), 1);
/// ```
pub fn gen_text_img(
    exif: &Exif,
    options: &Options,
    fields: &[FieldItem],
    temps: &[Template],
    bg_height: f64,
    logo_path: &str,
    logo_exists: &dyn Fn(&str) -> bool,
) -> Result<Vec<TextPlan>, Error> {
    let field_temps = get_field_temp_info(exif, fields, logo_path, bg_height, logo_exists);
    let color = if options.solid_bg { "#000" } else { "#fff" };
    let text_temps = get_text_temp_list(temps, bg_height, color, &options.font);
    let mut plans = Vec::new();

    for template in text_temps {
        let mut text = js_trim(&template.temp).to_string();
        if text.is_empty() {
            continue;
        }

        let mut items: Vec<TextItem> = Vec::new();
        let mut slots: Vec<Option<SlotItem>> = Vec::new();

        if template.type_ == "literal" {
            items.push(TextItem::Text(text));
        } else if let Some(matched) = match_fields(&text) {
            for (field_key, field_match) in &matched {
                let Some(field_temp) = field_temps.get(field_key) else {
                    return Err(Error::invalid_data("模板引用了未定义的字段"));
                };
                let replacement = if field_temp.show { "{---}" } else { "" };
                text = text.replacen(&field_match.temp, replacement, 1);

                if !field_temp.show {
                    continue;
                }

                let slot = if field_temp.type_ == FieldType::Text {
                    let value = js_trim(&field_temp.value).to_string();
                    if value.is_empty() {
                        None
                    } else {
                        Some(SlotItem {
                            value: SlotValue::Text(value),
                            font: field_temp.font.clone(),
                        })
                    }
                } else {
                    let url = if options.solid_bg {
                        &field_temp.b_img
                    } else {
                        &field_temp.w_img
                    };
                    if !url.is_empty() && url != "false" {
                        Some(SlotItem {
                            value: SlotValue::Image(url.clone()),
                            font: field_temp.font.clone(),
                        })
                    } else {
                        None
                    }
                };
                slots.push(slot);
            }

            let parts: Vec<&str> = js_trim(&text).split("{---}").collect();
            let has_slot = slots.iter().any(Option::is_some);
            if (parts.len() == 1 && js_trim(parts[0]).is_empty()) || (parts.len() > 1 && !has_slot)
            {
                continue;
            }

            for (index, common) in parts.iter().enumerate() {
                items.push(TextItem::Text(apply_case(common, template.font.case_type)));
                if let Some(Some(slot)) = slots.get(index) {
                    items.push(TextItem::Slot(slot.clone()));
                }
            }
        } else {
            items.push(TextItem::Text(text));
        }

        // 两条分支都至少压入一个文本项，遗留的 `if (textList.length)` 恒真。
        plans.push(TextPlan { template, items });
    }

    Ok(plans)
}
