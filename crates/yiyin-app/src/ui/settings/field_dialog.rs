//! 参数编辑/新增对话框（`设置{名称}` / `添加参数`）与图片素材选择。

use rune::{El, TextEdit, col, row, text};
use rune_kit::{ControlSize, Dialog, Kit, Switch, TextInput};

use crate::app::State;
use crate::drafts::{DialogState, FieldDraft, ImageSlot};
use crate::settings_model::{CASE_LABELS, case_type_label, parse_case_type};
use crate::theme;
use crate::ui::font_picker::{self, FontPickerSpec};
use crate::ui::settings::dialog_select::{self, SelectSpec};
use crate::ui::settings::field_image;
use crate::ui::widgets;

const LABEL_W: f32 = 84.0;

fn field_draft(s: &mut State) -> Option<&mut FieldDraft> {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => Some(draft),
        _ => None,
    }
}

/// 对话框字体选择器规格：跟随默认 + 内置 + 用户 + 系统族（可搜索）。
fn font_spec<'a>(s: &'a State, current: &'a str) -> FontPickerSpec<'a> {
    FontPickerSpec {
        key: "field-font-select",
        label: "字体",
        follow_default: true,
        current,
        state: &s.field_font_combo,
        access: |s| &mut s.field_font_combo,
        on_choose: |s, family| {
            if let Some(draft) = field_draft(s) {
                draft.font = family.unwrap_or("").to_string();
            }
        },
    }
}

fn clear_error(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.error = None;
    }
}

fn name_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => &mut draft.name,
        _ => &mut s.output_edit,
    }
}

fn size_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => &mut draft.size,
        _ => &mut s.output_edit,
    }
}

fn color_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => &mut draft.color,
        _ => &mut s.output_edit,
    }
}

fn value_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => &mut draft.value,
        _ => &mut s.output_edit,
    }
}

fn label_row(key: &str, label: &'static str, control: El) -> El {
    let key_text = key.to_string();
    row()
        .key(key_text.clone())
        .w_full()
        .gap(10.0)
        .child(
            text(label)
                .key(format!("{key_text}-label"))
                .w(LABEL_W)
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .truncate(),
        )
        .child(
            col()
                .key(format!("{key_text}-control"))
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

fn switch_row(
    s: &State,
    k: &Kit,
    key: &'static str,
    label: &'static str,
    checked: bool,
    toggle: fn(&mut State),
) -> El {
    let _ = s;
    let switch = Switch::new(checked)
        .label(label)
        .hide_label()
        .on_toggle(toggle)
        .build(k)
        .key(key);
    let row_key = key.trim_end_matches("-switch").to_string();
    label_row(
        &row_key,
        label,
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                text(if checked { "已开启" } else { "未开启" })
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::text_2()),
            )
            .child(switch),
    )
}

fn toggle_show(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.show = !draft.show;
        draft.error = None;
    }
}

fn toggle_font_use(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.font_use = !draft.font_use;
        draft.error = None;
    }
}

fn toggle_bold(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.bold = !draft.bold;
        draft.error = None;
    }
}

fn toggle_italic(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.italic = !draft.italic;
        draft.error = None;
    }
}

fn toggle_use(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.use_flag = !draft.use_flag;
        draft.error = None;
    }
}

fn toggle_force(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.force_use = !draft.force_use;
        draft.error = None;
    }
}

fn toggle_type(s: &mut State) {
    if let Some(draft) = field_draft(s) {
        draft.type_img = !draft.type_img;
        draft.open_logo = None;
        draft.error = None;
    }
}

fn body(s: &State, k: &Kit) -> El {
    let Some(DialogState::FieldEdit(draft)) = &s.dialog else {
        return col().key("field-missing");
    };
    let mut body = col().key("field-body").w_full().gap(10.0).child(switch_row(
        s,
        k,
        "field-show-switch",
        "是否显示",
        draft.show,
        toggle_show,
    ));
    if draft.name_editable {
        body = body.child(label_row(
            "field-name-row",
            "名称",
            TextInput::new(&draft.name)
                .label("参数名称")
                .placeholder("参数名称")
                .width(None)
                .max_len(40)
                .on_edit(name_input)
                .on_change(|s: &mut State, _tx| clear_error(s))
                .build(k)
                .key("field-name-input"),
        ));
    } else {
        body = body.child(label_row(
            "field-name-row",
            "名称",
            text(draft.original.name.clone())
                .key("field-name-readonly")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2()),
        ));
    }
    let font_select =
        font_picker::trigger(s, k, &font_spec(s, &draft.font)).key("field-font-select-trigger");
    let case_select = dialog_select::trigger(
        s,
        k,
        &SelectSpec {
            key: "field-case-select",
            label: "格式化",
            placeholder: "格式化",
            options: CASE_LABELS.iter().map(|s| (*s).to_string()).collect(),
            current: Some(case_type_label(draft.case_type).to_string()),
            on_choose: |s: &mut State, label: &str| {
                if let Some(draft) = field_draft(s) {
                    draft.case_type = parse_case_type(label);
                }
            },
        },
    )
    .key("field-case-select-trigger");

    body = body
        .child(section_label("field-font-section", "字体参数"))
        .child(switch_row(
            s,
            k,
            "field-font-use-switch",
            "生效",
            draft.font_use,
            toggle_font_use,
        ))
        .child(
            row()
                .key("field-style-row")
                .w_full()
                .gap(18.0)
                .center_y()
                .child(
                    row()
                        .key("field-bold-wrap")
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("粗体")
                                .font(theme::font(theme::BODY, 400.0))
                                .color(theme::text_2()),
                        )
                        .child(
                            Switch::new(draft.bold)
                                .label("粗体")
                                .hide_label()
                                .on_toggle(toggle_bold)
                                .build(k)
                                .key("field-bold-switch"),
                        ),
                )
                .child(
                    row()
                        .key("field-italic-wrap")
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("斜体")
                                .font(theme::font(theme::BODY, 400.0))
                                .color(theme::text_2()),
                        )
                        .child(
                            Switch::new(draft.italic)
                                .label("斜体")
                                .hide_label()
                                .on_toggle(toggle_italic)
                                .build(k)
                                .key("field-italic-switch"),
                        ),
                ),
        )
        .child(label_row(
            "field-size-row",
            "字体大小",
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    TextInput::new(&draft.size)
                        .label("字体大小")
                        .placeholder("0")
                        .width(Some(80.0))
                        .max_len(12)
                        .on_edit(size_input)
                        .on_change(|s: &mut State, _tx| clear_error(s))
                        .build(k)
                        .key("field-size-input"),
                )
                .child(
                    text("%（背景高度的百分比，允许小数）")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_3()),
                ),
        ))
        .child(label_row("field-font-row", "字体", font_select))
        .child(label_row(
            "field-color-row",
            "字体颜色",
            TextInput::new(&draft.color)
                .label("字体颜色")
                .placeholder("留空默认；支持 #rrggbbaa / rgba")
                .width(None)
                .max_len(64)
                .on_edit(color_input)
                .on_change(|s: &mut State, _tx| clear_error(s))
                .build(k)
                .key("field-color-input"),
        ))
        .child(label_row("field-case-row", "格式化", case_select))
        .child(section_label("field-custom-section", "自定义参数"))
        .child(switch_row(
            s,
            k,
            "field-use-switch",
            "是否生效",
            draft.use_flag,
            toggle_use,
        ))
        .child(switch_row(
            s,
            k,
            "field-force-switch",
            "强制替换",
            draft.force_use,
            toggle_force,
        ));
    if draft.type_editable {
        let type_switch = Switch::new(draft.type_img)
            .label("类型：图片（关闭为文本）")
            .hide_label()
            .on_toggle(toggle_type)
            .build(k)
            .key("field-type-switch");
        body = body.child(label_row(
            "field-type-row",
            "类型",
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(if draft.type_img { "图片" } else { "文本" })
                        .key("field-type-label")
                        .font(theme::font(theme::BODY, 400.0))
                        .color(theme::text()),
                )
                .child(type_switch),
        ));
    } else {
        body = body.child(label_row(
            "field-type-row",
            "类型",
            text(if draft.type_img {
                "图片（内置字段只读）"
            } else {
                "文本（内置字段只读）"
            })
            .key("field-type-readonly")
            .font(theme::font(theme::BODY, 400.0))
            .color(theme::text_2()),
        ));
    }
    if draft.type_img {
        body = body
            .child(field_image::image_block(s, k, ImageSlot::Blurred))
            .child(field_image::image_block(s, k, ImageSlot::Solid));
    } else {
        body = body.child(label_row(
            "field-value-row",
            "文本内容",
            TextInput::new(&draft.value)
                .label("文本内容")
                .placeholder("未识别到 EXIF 时显示的自定义文本")
                .width(None)
                .max_len(200)
                .on_edit(value_input)
                .on_change(|s: &mut State, _tx| clear_error(s))
                .build(k)
                .key("field-value-input"),
        ));
    }
    if let Some(error) = &draft.error {
        body = body.child(
            text(error)
                .key("field-dialog-error")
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
        .key("field-cancel-button");
    let save = widgets::primary_button("保存", k)
        .on_press(|s: &mut State| s.save_field_dialog())
        .build(k)
        .key("field-save-button")
        .min_w(96.0);
    row()
        .key("field-dialog-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(cancel)
        .child(save)
}

/// 挂接字段编辑对话框面板。
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(DialogState::FieldEdit(draft)) = &s.dialog else {
        return;
    };
    Dialog::new("field-dialog", draft.title.clone())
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
    let Some(DialogState::FieldEdit(draft)) = &s.dialog else {
        return;
    };
    let case_spec = SelectSpec {
        key: "field-case-select",
        label: "格式化",
        placeholder: "格式化",
        options: CASE_LABELS.iter().map(|s| (*s).to_string()).collect(),
        current: Some(case_type_label(draft.case_type).to_string()),
        on_choose: |s: &mut State, label: &str| {
            if let Some(draft) = field_draft(s) {
                draft.case_type = parse_case_type(label);
            }
        },
    };
    dialog_select::overlay(s, k, layer, &case_spec);
    // 字体用可搜索下拉（内置 + 用户 + 系统族），弹层同样挂到面板之后。
    font_picker::overlay(s, k, layer, &font_spec(s, &draft.font));
}

/// 删除参数确认对话框。
pub fn build_delete(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(DialogState::FieldDelete { name, .. }) = &s.dialog else {
        return;
    };
    let footer = row()
        .key("field-delete-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            widgets::secondary_button("取消", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.close_dialog())
                .build(k)
                .key("field-delete-cancel"),
        )
        .child(
            widgets::danger_button("删除", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.confirm_delete_field())
                .build(k)
                .key("field-delete-confirm"),
        );
    Dialog::new("field-delete-dialog", "删除参数")
        .open(true)
        .width(400.0)
        .fit()
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(
            text(format!("删除参数「{name}」？"))
                .key("field-delete-message")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text())
                .wrap(),
        )
        .footer(footer)
        .build(k, layer);
}
