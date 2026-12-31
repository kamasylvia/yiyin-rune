//! 字体添加对话框（400px）：名称实时过滤、原生字体文件选择、校验与错误提示。

use rune::{El, FileDialogOptions, TextEdit, Tx, col, row, text};
use rune_kit::{ControlSize, Dialog, Kit, TextInput};

use crate::app::State;
use crate::drafts::DialogState;
use crate::settings_model::file_name_of;
use crate::theme;
use crate::ui::widgets;

const FONT_FILTER: [&str; 3] = ["ttf", "otf", "ttc"];

fn name_input(s: &mut State) -> &mut TextEdit {
    match &mut s.dialog {
        Some(DialogState::FontAdd(draft)) => &mut draft.name,
        _ => &mut s.output_edit,
    }
}

fn body(s: &State, k: &Kit) -> El {
    let Some(DialogState::FontAdd(draft)) = &s.dialog else {
        return col().key("font-missing");
    };
    let name_field = TextInput::new(&draft.name)
        .label("字体名称")
        .placeholder("输入字体名称")
        .width(None)
        .max_len(40)
        .on_edit(name_input)
        .on_change(|s: &mut State, _tx| s.font_name_changed())
        .invalid(draft.error.is_some())
        .build(k)
        .key("font-name-input");
    let pick = widgets::secondary_button("选择文件", k, ControlSize::Regular)
        .on_press(|_s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "选择字体文件".to_string(),
                ..Default::default()
            }
            .filter("字体文件", &FONT_FILTER);
            tx.open_file(options, |s: &mut State, result, _tx| match result {
                Ok(Some(path)) => s.set_font_dialog_file(&path),
                Ok(None) => {}
                Err(error) => s.font_dialog_error(format!("选择字体文件失败：{error}")),
            });
        })
        .build(k)
        .key("font-file-pick");
    let file_text = match &draft.path {
        Some(path) => format!("已选：{}", file_name_of(&path.to_string_lossy())),
        None => "尚未选择字体文件".to_string(),
    };
    let mut container = col()
        .key("font-dialog-body")
        .w_full()
        .gap(10.0)
        .child(
            col()
                .key("font-name-block")
                .w_full()
                .gap(4.0)
                .child(
                    text("字体名称")
                        .key("font-name-label")
                        .font(theme::font(theme::BODY, 400.0))
                        .color(theme::text_2()),
                )
                .child(name_field)
                .child(
                    text("仅支持中文、字母与下划线；名称不能与内置或已添加字体重复。")
                        .key("font-name-hint")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(if draft.name_hint.is_some() {
                            theme::danger()
                        } else {
                            theme::text_3()
                        })
                        .wrap(),
                ),
        )
        .child(
            col()
                .key("font-file-block")
                .w_full()
                .gap(6.0)
                .child(
                    text("字体文件")
                        .key("font-file-label")
                        .font(theme::font(theme::BODY, 400.0))
                        .color(theme::text_2()),
                )
                .child(
                    row()
                        .key("font-file-row")
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(pick)
                        .child(
                            text(file_text)
                                .key("font-file-current")
                                .font(theme::font(theme::AUX, 400.0))
                                .color(theme::text_2())
                                .truncate()
                                .grow(1.0)
                                .shrink()
                                .min_w(0.0),
                        ),
                )
                .child(
                    text("支持 .ttf / .otf / .ttc；文件会复制到本机配置目录的 font/ 下。")
                        .key("font-file-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_3())
                        .wrap(),
                ),
        );
    if let Some(error) = &draft.error {
        container = container.child(
            text(error)
                .key("font-dialog-error")
                .role("alert")
                .font(theme::font(theme::AUX, 500.0))
                .color(theme::danger())
                .wrap(),
        );
    }
    container
}

fn footer(k: &Kit) -> El {
    let cancel = widgets::secondary_button("取消", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.close_dialog())
        .build(k)
        .key("font-cancel-button");
    let add = widgets::primary_button("添加", k)
        .on_press(|s: &mut State| s.save_font_dialog())
        .build(k)
        .key("font-confirm-button")
        .min_w(88.0);
    row()
        .key("font-dialog-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(cancel)
        .child(add)
}

/// 挂接字体添加对话框。
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !matches!(&s.dialog, Some(DialogState::FontAdd(_))) {
        return;
    }
    Dialog::new("font-dialog", "添加字体")
        .open(true)
        .width(theme::FONT_DIALOG_W)
        .fit()
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(body(s, k))
        .footer(footer(k))
        .build(k, layer);
}

/// 删除字体确认对话框。
pub fn build_delete(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(DialogState::FontDelete { name }) = &s.dialog else {
        return;
    };
    let footer = row()
        .key("font-delete-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            widgets::secondary_button("取消", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.close_dialog())
                .build(k)
                .key("font-delete-cancel"),
        )
        .child(
            widgets::danger_button("删除", k, ControlSize::Regular)
                .on_press(|s: &mut State| s.confirm_delete_font())
                .build(k)
                .key("font-delete-confirm"),
        );
    Dialog::new("font-delete-dialog", "删除字体")
        .open(true)
        .width(400.0)
        .fit()
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(
            text(format!(
                "删除字体「{name}」？字体文件也会从本机配置目录移除。"
            ))
            .key("font-delete-message")
            .font(theme::font(theme::BODY, 400.0))
            .color(theme::text())
            .wrap(),
        )
        .footer(footer)
        .build(k, layer);
}
