//! 模板编辑/新增对话框（`设置文字模板`）。

use rune::{El, TextEdit, col, row, text};
use rune_kit::{ControlSize, Dialog, Kit, Switch, TextInput};

use crate::app::State;
use crate::drafts::{DialogState, TemplateDraft};
use crate::settings_model::{
    ALIGN_LABELS, CASE_LABELS, all_fields, case_type_label, parse_case_type, parse_vertical_align,
    vertical_align_label,
};
use crate::theme;
use crate::ui::font_picker::{self, FontPickerSpec};
use crate::ui::settings::dialog_select::{self, SelectSpec};
use crate::ui::widgets;

const LABEL_W: f32 = 84.0;

fn template_draft(s: &mut State) -> Option<&mut TemplateDraft> {
    match &mut s.dialog {
        Some(DialogState::TemplateEdit(draft)) => Some(draft),
        _ => None,
    }
}

/// 对话框字体选择器规格：跟随默认 + 内置 + 用户 + 系统族（可搜索）。
fn font_spec<'a>(s: &'a State, current: &'a str) -> FontPickerSpec<'a> {
    FontPickerSpec {
        key: "tpl-font-select",
        label: "字体",
        follow_default: true,
        current,
        state: &s.template_font_combo,
        access: |s| &mut s.template_font_combo,
        on_choose: |s, family| {
            if let Some(draft) = template_draft(s) {
                draft.font = family.unwrap_or("").to_string();
            }
        },
    }
}

fn clear_error(s: &mut State) {
    if let Some(draft) = template_draft(s) {
        draft.error = None;
    }
}

fn name_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::TemplateEdit(draft)) => &mut draft.name,
        _ => &mut s.output_edit,
    }
}

fn content_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::TemplateEdit(draft)) => &mut draft.content,
        _ => &mut s.output_edit,
    }
}

fn size_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::TemplateEdit(draft)) => &mut draft.size,
        _ => &mut s.output_edit,
    }
}

fn color_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::TemplateEdit(draft)) => &mut draft.color,
        _ => &mut s.output_edit,
    }
}

fn label_row(key: &'static str, label: &'static str, control: El) -> El {
    row()
        .key(key)
        .w_full()
        .gap(10.0)
        .child(
            text(label)
                .key(format!("{key}-label"))
                .w(LABEL_W)
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .truncate(),
        )
        .child(
            col()
                .key(format!("{key}-control"))
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(control),
        )
}

fn section_label(key: &'static str, label: &'static str) -> El {
    text(label)
        .key(key)
        .w_full()
        .font(theme::font(theme::SECTION, 600.0))
        .color(theme::text())
}

fn show_row(s: &State, k: &Kit) -> El {
    let Some(DialogState::TemplateEdit(draft)) = &s.dialog else {
        return col().key("tpl-missing");
    };
    let switch = Switch::new(draft.use_flag)
        .label("是否显示")
        .hide_label()
        .on_toggle(|s: &mut State| {
            if let Some(draft) = template_draft(s) {
                draft.use_flag = !draft.use_flag;
                draft.error = None;
            }
        })
        .build(k)
        .key("tpl-use-switch");
    label_row("tpl-use-row", "是否显示", row().child(switch))
}

fn body(s: &State, k: &Kit) -> El {
    let Some(DialogState::TemplateEdit(draft)) = &s.dialog else {
        return col().key("tpl-missing");
    };
    let fields = all_fields(&s.config);
    let field_names: Vec<String> = fields.iter().map(|field| field.name.clone()).collect();
    let content_input_el = TextInput::new(&draft.content)
        .label("模板内容")
        .placeholder("例如 {型号} · {快门} {光圈}")
        .width(None)
        .max_len(300)
        .on_edit(content_input)
        .on_change(|s: &mut State, _tx| clear_error(s))
        .invalid(draft.error.is_some())
        .build(k)
        .key("tpl-content-input");
    let field_select = dialog_select::trigger(
        s,
        k,
        &SelectSpec {
            key: "tpl-field-select",
            label: "插入字段",
            placeholder: "插入字段",
            options: field_names,
            current: None,
            on_choose: |s: &mut State, label: &str| s.template_insert_field(label),
        },
    )
    .key("tpl-field-select-trigger");
    let content_block = col()
        .key("tpl-content-block")
        .w_full()
        .gap(6.0)
        .child(content_input_el)
        .child(
            row()
                .key("tpl-content-tools")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text("存储为 {Key}，界面显示字段名；可手输 {Model} 或使用插入字段。")
                        .key("tpl-content-hint")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_3())
                        .wrap()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(
                    col()
                        .key("tpl-field-select-wrap")
                        .w(148.0)
                        .child(field_select),
                ),
        );
    let align_select = dialog_select::trigger(
        s,
        k,
        &SelectSpec {
            key: "tpl-align-select",
            label: "图片对齐",
            placeholder: "选择对齐方式",
            options: ALIGN_LABELS.iter().map(|s| (*s).to_string()).collect(),
            current: Some(vertical_align_label(&draft.vertical_align).to_string()),
            on_choose: |s: &mut State, label: &str| {
                if let Some(draft) = template_draft(s) {
                    draft.vertical_align = parse_vertical_align(label);
                }
            },
        },
    )
    .key("tpl-align-select-trigger");
    let bold_switch = Switch::new(draft.bold)
        .label("粗体")
        .hide_label()
        .on_toggle(|s: &mut State| {
            if let Some(draft) = template_draft(s) {
                draft.bold = !draft.bold;
                draft.error = None;
            }
        })
        .build(k)
        .key("tpl-bold-switch");
    let italic_switch = Switch::new(draft.italic)
        .label("斜体")
        .hide_label()
        .on_toggle(|s: &mut State| {
            if let Some(draft) = template_draft(s) {
                draft.italic = !draft.italic;
                draft.error = None;
            }
        })
        .build(k)
        .key("tpl-italic-switch");
    let size_field = TextInput::new(&draft.size)
        .label("字体大小")
        .placeholder("2.2")
        .width(Some(80.0))
        .max_len(12)
        .on_edit(size_input)
        .on_change(|s: &mut State, _tx| clear_error(s))
        .build(k)
        .key("tpl-size-input");
    let color_field = TextInput::new(&draft.color)
        .label("字体颜色")
        .placeholder("留空默认；支持 #rrggbbaa / rgba")
        .width(None)
        .max_len(64)
        .on_edit(color_input)
        .on_change(|s: &mut State, _tx| clear_error(s))
        .build(k)
        .key("tpl-color-input")
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let font_select =
        font_picker::trigger(s, k, &font_spec(s, &draft.font)).key("tpl-font-select-trigger");
    let case_select = dialog_select::trigger(
        s,
        k,
        &SelectSpec {
            key: "tpl-case-select",
            label: "格式化",
            placeholder: "格式化",
            options: CASE_LABELS.iter().map(|s| (*s).to_string()).collect(),
            current: Some(case_type_label(draft.case_type).to_string()),
            on_choose: |s: &mut State, label: &str| {
                if let Some(draft) = template_draft(s) {
                    draft.case_type = parse_case_type(label);
                }
            },
        },
    )
    .key("tpl-case-select-trigger");

    let mut body = col()
        .key("tpl-body")
        .w_full()
        .gap(10.0)
        .child(show_row(s, k))
        .child(label_row(
            "tpl-name-row",
            "名称",
            TextInput::new(&draft.name)
                .label("模板名称")
                .placeholder("模板名称")
                .width(None)
                .max_len(80)
                .on_edit(name_input)
                .on_change(|s: &mut State, _tx| clear_error(s))
                .build(k)
                .key("tpl-name-input"),
        ))
        .child(label_row("tpl-content-row", "模板内容", content_block))
        .child(label_row("tpl-align-row", "图片对齐", align_select))
        .child(section_label("tpl-font-section", "字体参数"))
        .child(
            row()
                .key("tpl-style-row")
                .w_full()
                .gap(18.0)
                .center_y()
                .child(
                    row()
                        .key("tpl-bold-wrap")
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("粗体")
                                .font(theme::font(theme::BODY, 400.0))
                                .color(theme::text_2()),
                        )
                        .child(bold_switch),
                )
                .child(
                    row()
                        .key("tpl-italic-wrap")
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("斜体")
                                .font(theme::font(theme::BODY, 400.0))
                                .color(theme::text_2()),
                        )
                        .child(italic_switch),
                ),
        )
        .child(label_row(
            "tpl-size-row",
            "字体大小",
            row().w_full().gap(6.0).center_y().child(size_field).child(
                text("%（背景高度的百分比，允许小数）")
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::text_3()),
            ),
        ))
        .child(label_row("tpl-font-row", "字体", font_select))
        .child(label_row("tpl-color-row", "字体颜色", color_field))
        .child(label_row("tpl-case-row", "格式化", case_select));
    if let Some(error) = &draft.error {
        body = body.child(
            text(error)
                .key("template-dialog-error")
                .role("alert")
                .font(theme::font(theme::AUX, 500.0))
                .color(theme::danger())
                .wrap(),
        );
    }
    body
}

fn footer(k: &Kit) -> El {
    let cancel = widgets::secondary_button("取消", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.close_dialog())
        .build(k)
        .key("template-cancel-button");
    let save = widgets::primary_button("保存", k)
        .on_press(|s: &mut State| s.save_template_dialog())
        .build(k)
        .key("template-save-button")
        .min_w(96.0);
    row()
        .key("template-dialog-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(cancel)
        .child(save)
}

/// 挂接模板对话框面板。
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !matches!(&s.dialog, Some(DialogState::TemplateEdit(_))) {
        return;
    }
    Dialog::new("template-dialog", "设置文字模板")
        .open(true)
        .width(theme::DIALOG_W)
        .fit()
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .body_scrollable(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(body(s, k))
        .footer(footer(k))
        .build(k, layer);
}

/// 对话框面板之后挂接下拉弹层。
pub fn build_overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(DialogState::TemplateEdit(draft)) = &s.dialog else {
        return;
    };
    let fields = all_fields(&s.config);
    let field_names: Vec<String> = fields.iter().map(|field| field.name.clone()).collect();
    for spec in [
        SelectSpec {
            key: "tpl-field-select",
            label: "插入字段",
            placeholder: "插入字段",
            options: field_names,
            current: None,
            on_choose: |s: &mut State, label: &str| s.template_insert_field(label),
        },
        SelectSpec {
            key: "tpl-align-select",
            label: "图片对齐",
            placeholder: "选择对齐方式",
            options: ALIGN_LABELS.iter().map(|s| (*s).to_string()).collect(),
            current: Some(vertical_align_label(&draft.vertical_align).to_string()),
            on_choose: |s: &mut State, label: &str| {
                if let Some(draft) = template_draft(s) {
                    draft.vertical_align = parse_vertical_align(label);
                }
            },
        },
        SelectSpec {
            key: "tpl-case-select",
            label: "格式化",
            placeholder: "格式化",
            options: CASE_LABELS.iter().map(|s| (*s).to_string()).collect(),
            current: Some(case_type_label(draft.case_type).to_string()),
            on_choose: |s: &mut State, label: &str| {
                if let Some(draft) = template_draft(s) {
                    draft.case_type = parse_case_type(label);
                }
            },
        },
    ] {
        dialog_select::overlay(s, k, layer, &spec);
    }
    // 字体用可搜索下拉（内置 + 用户 + 系统族），弹层同样挂到面板之后。
    font_picker::overlay(s, k, layer, &font_spec(s, &draft.font));
}

/// 删除模板确认对话框。
pub fn build_delete(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(DialogState::TemplateDelete {
        key: template_key,
        name,
    }) = &s.dialog
    else {
        return;
    };
    let dialog_key = template_key.clone();
    let footer = row()
        .key("template-delete-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            widgets::secondary_button("取消", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.close_dialog())
                .build(k)
                .key("template-delete-cancel"),
        )
        .child(
            widgets::danger_button("删除", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.confirm_delete_template())
                .build(k)
                .key("template-delete-confirm"),
        );
    let body_el = text(format!("删除模板「{name}」？删除后将从导出中移除。"))
        .key("template-delete-message")
        .font(theme::font(theme::BODY, 400.0))
        .color(theme::text())
        .wrap();
    let _ = dialog_key;
    Dialog::new("template-delete-dialog", "删除模板")
        .open(true)
        .width(400.0)
        .fit()
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(body_el)
        .footer(footer)
        .build(k, layer);
}
