//! 设置页子页：自动导入（原 T9b 设置页内容，键名/校验/文案保持不变）。

use rune::{El, FileDialogOptions, ScrollSpec, Tx, col, row, text};
use rune_kit::{ControlSize, IconButtonVariant, Kit, Progress, Switch, TextInput, glyphs};

use crate::app::State;
use crate::theme;
use crate::ui::widgets;

fn rule_list(s: &State, k: &Kit, include: bool) -> El {
    let (items, prefix, empty_key, empty_text) = if include {
        (
            &s.auto_includes,
            "auto-include",
            "auto-include-empty",
            "尚未添加规则",
        )
    } else {
        (
            &s.auto_excludes,
            "auto-exclude",
            "auto-exclude-empty",
            "尚未排除任何路径",
        )
    };
    if items.is_empty() {
        return text(empty_text)
            .key(empty_key)
            .font(theme::font(theme::AUX, 400.0))
            .color(theme::text_3());
    }
    let mut list = col().key(format!("{prefix}-list")).w_full().gap(4.0);
    for (index, item) in items.iter().enumerate() {
        let remove = widgets::icon_button(&glyphs::CLOSE, format!("删除 {item}"), k)
            .variant(IconButtonVariant::GhostMuted)
            .on_press(move |s: &mut State| {
                if include {
                    s.remove_include(index);
                } else {
                    s.remove_exclude(index);
                }
            })
            .build(k)
            .key(format!("{prefix}-remove-{index}"));
        list = list.child(
            row()
                .key(format!("{prefix}-{index}"))
                .w_full()
                .h(32.0)
                .gap(6.0)
                .center_y()
                .pl(10.0)
                .pr(2.0)
                .radius(theme::RADIUS_CONTROL)
                .fill(theme::field())
                .border(1.0, theme::border_subtle())
                .child(
                    text(item.clone())
                        .key(format!("{prefix}-text-{index}"))
                        .font(theme::font(theme::BODY, 400.0))
                        .color(theme::text())
                        .truncate()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(remove),
        );
    }
    list
}

fn add_row(s: &State, k: &Kit, include: bool) -> El {
    let (edit, input_key, add_key, placeholder, label, submit) = if include {
        (
            &s.auto_include_edit,
            "auto-include-input",
            "auto-include-add",
            "规则，如 TIFF-PC/*.tif",
            "包含规则",
            State::add_include as fn(&mut State),
        )
    } else {
        (
            &s.auto_exclude_edit,
            "auto-exclude-input",
            "auto-exclude-add",
            "路径，如 TIFF-PC/draft.jpg 或 inbox-old",
            "排除路径",
            State::add_exclude as fn(&mut State),
        )
    };
    let input = TextInput::new(edit)
        .label(label)
        .placeholder(placeholder)
        .width(None)
        .on_edit(move |s: &mut State| {
            if include {
                &mut s.auto_include_edit
            } else {
                &mut s.auto_exclude_edit
            }
        })
        .on_submit(move |s: &mut State, _tx| submit(s))
        .build(k)
        .key(input_key)
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let add = widgets::secondary_button("添加", k, ControlSize::Regular)
        .on_press(move |s: &mut State| submit(s))
        .build(k)
        .key(add_key);
    row()
        .key(format!("{input_key}-row"))
        .w_full()
        .gap(8.0)
        .center_y()
        .child(input)
        .child(add)
}

fn include_block(s: &State, k: &Kit) -> El {
    col()
        .key("auto-include-block")
        .w_full()
        .gap(5.0)
        .child(
            text("包含规则")
                .key("auto-include-label")
                .font(theme::font(theme::BODY, 600.0))
                .color(theme::text()),
        )
        .child(
            text("相对根目录的 glob，例如 TIFF-PC/*.tif")
                .key("auto-include-desc")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2()),
        )
        .child(rule_list(s, k, true))
        .child(add_row(s, k, true))
}

fn exclude_block(s: &State, k: &Kit) -> El {
    col()
        .key("auto-exclude-block")
        .w_full()
        .gap(5.0)
        .child(
            text("排除路径")
                .key("auto-exclude-label")
                .font(theme::font(theme::BODY, 600.0))
                .color(theme::text()),
        )
        .child(
            text("相对根目录的文件或文件夹（不是 glob）")
                .key("auto-exclude-desc")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2()),
        )
        .child(rule_list(s, k, false))
        .child(add_row(s, k, false))
}

fn actions_row(s: &State, k: &Kit) -> El {
    let preview = widgets::secondary_button("预览", k, ControlSize::ExtraLarge)
        .disabled(s.auto_preview_scanning)
        .on_press(|s: &mut State| s.preview_auto())
        .build(k)
        .key("auto-preview-button")
        .min_w(96.0);
    let save = widgets::primary_button("保存设置", k)
        .on_press(|s: &mut State| s.save_auto())
        .build(k)
        .key("auto-save-button")
        .min_w(124.0);
    row()
        .key("auto-actions")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(rune::el().grow(1.0))
        .child(preview)
        .child(save)
}

/// 扫描进度条：不定进度（总量未知）+ 已看文件/目录计数。
fn scan_progress(s: &State, k: &Kit) -> Option<El> {
    if !s.auto_preview_scanning {
        return None;
    }
    let value_text = match s.auto_scan_progress {
        Some((files, dirs)) => format!("已扫描 {files} 个文件 / {dirs} 个目录…"),
        None => "正在扫描…".to_string(),
    };
    Some(
        Progress::new(None)
            .label("正在扫描根目录")
            .value_text(value_text)
            .show_value()
            .build(k)
            .key("auto-scan-progress"),
    )
}

fn feedback(s: &State) -> Option<El> {
    if s.auto_msg.is_empty() {
        return None;
    }
    let color = if s.auto_msg_is_error {
        theme::danger()
    } else if s.auto_msg == "已保存" {
        theme::success()
    } else {
        theme::text()
    };
    Some(
        text(&s.auto_msg)
            .key("auto-feedback")
            .role("status")
            .font(theme::font(theme::AUX, 500.0))
            .color(color)
            .wrap(),
    )
}

fn preview_results(s: &State) -> Option<El> {
    let items = s.auto_preview.as_ref()?;
    if items.is_empty() {
        return Some(
            text("没有匹配的新文件")
                .key("auto-preview-empty")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3()),
        );
    }
    let height = ((items.len() as f32) * 18.0).min(72.0);
    let mut list = col()
        .key("auto-preview-list")
        .w_full()
        .h(height)
        .gap(2.0)
        .scroll(ScrollSpec::default());
    for (index, item) in items.iter().enumerate() {
        list = list.child(
            text(item.clone())
                .key(format!("auto-preview-item-{index}"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    }
    Some(list)
}

/// 自动导入设置面板（不含页面外壳）。
pub fn auto_panel(s: &State, k: &Kit) -> El {
    let status_color = if s.auto_worker_error.is_some() {
        theme::danger()
    } else if s.auto_running {
        theme::success()
    } else {
        theme::text_2()
    };
    let enable_row = row()
        .key("auto-enable-row")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            text("启用自动导入")
                .key("auto-enable-label")
                .font(theme::font(theme::BODY, 600.0))
                .color(theme::text()),
        )
        .child(
            row()
                .key("auto-enable-controls")
                .gap(8.0)
                .center_y()
                .child(
                    text(s.auto_status_badge())
                        .key("auto-status-badge")
                        .font(theme::font(theme::AUX, 600.0))
                        .color(status_color),
                )
                .child(
                    Switch::new(s.auto_enabled)
                        .label("启用自动导入")
                        .hide_label()
                        .on_toggle(|s: &mut State| s.toggle_auto_draft())
                        .build(k)
                        .key("auto-enabled"),
                ),
        );
    let root_input = TextInput::new(&s.auto_root_edit)
        .label("根目录")
        .placeholder("选择自动导入根目录（绝对路径）")
        .width(None)
        .on_edit(|s: &mut State| &mut s.auto_root_edit)
        .on_change(|s: &mut State, _tx| {
            s.clear_auto_preview();
            s.auto_msg.clear();
            s.auto_msg_is_error = false;
        })
        .build(k)
        .key("auto-root-input")
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let pick_root = widgets::secondary_button("选择文件夹", k, ControlSize::Regular)
        .on_press(|_s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "选择自动导入根目录".to_string(),
                ..Default::default()
            };
            tx.open_folder(options, |s: &mut State, result, _tx| match result {
                Ok(Some(path)) => s.set_auto_root(&path),
                Ok(None) => {}
                Err(error) => {
                    s.auto_msg = format!("选择根目录失败：{error}");
                    s.auto_msg_is_error = true;
                }
            });
        })
        .build(k)
        .key("auto-pick-root");
    let root_row = row()
        .key("auto-root-row")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text("根目录")
                .key("auto-root-label")
                .w(52.0)
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .truncate(),
        )
        .child(root_input)
        .child(pick_root);
    let since = text(s.auto_since_text())
        .key("auto-since")
        .font(theme::font(theme::AUX, 400.0))
        .color(theme::text_2());

    let mut content = col()
        .key("auto-section")
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .child(enable_row)
        .child(root_row)
        .child(since)
        .child(include_block(s, k))
        .child(exclude_block(s, k))
        .child(rune::col().w_full().pt(8.0).child(actions_row(s, k)));
    if let Some(el) = scan_progress(s, k) {
        content = content.child(el);
    }
    if let Some(el) = feedback(s) {
        content = content.child(el);
    }
    if let Some(el) = preview_results(s) {
        content = content.child(el);
    }
    if let Some(error) = &s.auto_worker_error {
        content = content.child(
            text(error)
                .key("auto-worker-error")
                .role("alert")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::danger())
                .wrap(),
        );
    }
    content.child(
        text(format!("台账：{}", s.ledger_path.display()))
            .key("ledger-path")
            .font(theme::font(theme::AUX, 400.0))
            .color(theme::text_3())
            .truncate(),
    )
}
