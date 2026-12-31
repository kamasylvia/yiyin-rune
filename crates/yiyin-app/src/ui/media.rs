//! Home 右列：图片/任务列表、空状态、拖入高亮、汇总与底部按钮行。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rune::{El, FileDialogOptions, ScrollSpec, Tx, col, row, text};
use rune_kit::{ControlSize, IconButtonVariant, Kit, glyphs};

use crate::app::State;
use crate::drafts::SettingsTab;
use crate::model::{TaskItem, TaskSource, TaskStatus, display_name};
use crate::theme;
use crate::ui::widgets;

const IMAGE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "tif", "tiff"];

fn pick_files(_s: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "添加图片".to_string(),
        ..Default::default()
    }
    .filter("图片", &IMAGE_EXTENSIONS);
    tx.open_files(options, |s: &mut State, result, _tx| match result {
        Ok(Some(files)) => s.add_paths(&files),
        Ok(None) => s.files_note = "已取消选择照片".to_string(),
        Err(error) => s.files_note = format!("打开文件对话框失败：{error}"),
    });
}

fn source_chip(label: &str, key: String, _k: &Kit) -> El {
    text(label)
        .key(key)
        .font(theme::font(11.0, 600.0))
        .color(theme::text_2())
        .fill(theme::bg())
        .radius(4.0)
        .px(5.0)
        .py(1.0)
}

fn queue_row(s: &State, k: &Kit, index: usize, path: &Path) -> El {
    let name = display_name(path);
    let full = path.display().to_string();
    let selected = s.preview_path.as_deref() == Some(path);
    let preview_path = path.to_path_buf();
    let preview_path_body = preview_path.clone();
    let remove = widgets::icon_button(&glyphs::CLOSE, format!("移除 {name}"), k)
        .on_press(move |s: &mut State| s.remove_file(index))
        .build(k)
        .key(format!("queue-remove-{index}"));
    let preview = widgets::ghost_button("预览", k, ControlSize::Small)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.select_preview(preview_path.clone(), tx);
        })
        .build(k)
        .key(format!("queue-preview-{index}"));
    row()
        .key(format!("queue-{index}-row"))
        .w_full()
        .gap(8.0)
        .fill(if selected {
            theme::accent_soft()
        } else {
            theme::field()
        })
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected {
                theme::accent()
            } else {
                theme::border_subtle()
            },
        )
        .radius(theme::RADIUS_CONTROL)
        .px(10.0)
        .py(8.0)
        .child(
            col()
                .key(format!("queue-{index}-body"))
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(3.0)
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.select_preview(preview_path_body.clone(), tx);
                })
                .child(
                    row()
                        .key(format!("queue-{index}-head"))
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(name)
                                .key(format!("queue-name-{index}"))
                                .font(theme::font(theme::BODY, 600.0))
                                .color(theme::text())
                                .truncate()
                                .grow(1.0)
                                .shrink()
                                .min_w(0.0),
                        )
                        .child(source_chip("手动", format!("queue-source-{index}"), k))
                        .child(
                            text("等待")
                                .key(format!("queue-status-{index}"))
                                .font(theme::font(theme::AUX, 500.0))
                                .color(theme::text_2()),
                        )
                        .child(preview),
                )
                .child(
                    text(format!("路径：{full}"))
                        .key(format!("queue-path-{index}"))
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .truncate(),
                ),
        )
        .child(remove)
}

fn task_row(s: &State, task: &TaskItem, k: &Kit) -> El {
    let active = task.status.is_active();
    let selected = s.preview_path.as_deref() == Some(Path::new(&task.key));
    let preview_path = PathBuf::from(&task.key);
    let preview_path_body = preview_path.clone();
    let status_color = match task.status {
        TaskStatus::Done => theme::success(),
        TaskStatus::Skipped => theme::text_2(),
        TaskStatus::Failed => theme::danger(),
        TaskStatus::Processing => theme::accent(),
        TaskStatus::Waiting => theme::text_2(),
    };
    let id = task.id;
    let path_text = if task.key.trim().is_empty() {
        "—".to_string()
    } else {
        task.key.clone()
    };
    let detail = task.detail.trim().to_string();
    let remove = widgets::icon_button(&glyphs::CLOSE, format!("移除 {}", task.name), k)
        .variant(IconButtonVariant::GhostMuted)
        .disabled(active)
        .on_press(move |s: &mut State| s.remove_task(id))
        .build(k)
        .key(format!("task-{id}-remove"));
    let preview = widgets::ghost_button("预览", k, ControlSize::Small)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.select_preview(preview_path.clone(), tx);
        })
        .build(k)
        .key(format!("task-{id}-preview"));
    let mut body = col()
        .key(format!("task-{id}-body"))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(3.0)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.select_preview(preview_path_body.clone(), tx);
        })
        .child(
            row()
                .key(format!("task-{id}-head"))
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(&task.name)
                        .key(format!("task-{id}-name"))
                        .font(theme::font(theme::BODY, 600.0))
                        .color(theme::text())
                        .truncate()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(source_chip(
                    task.source.label(),
                    format!("task-{id}-source"),
                    k,
                ))
                .child(
                    text(task.status.label())
                        .key(format!("task-{id}-status"))
                        .font(theme::font(theme::AUX, 600.0))
                        .color(status_color),
                )
                .child(preview),
        )
        .child(
            text(format!("路径：{path_text}"))
                .key(format!("task-{id}-path"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    if task.status == TaskStatus::Done {
        body = body.child(
            text(format!("输出：{detail}"))
                .key(format!("task-{id}-detail"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    } else if task.status == TaskStatus::Failed {
        body = body.child(
            text(format!("原因：{detail}"))
                .key(format!("task-{id}-detail"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::danger())
                .truncate(),
        );
    } else if task.status == TaskStatus::Skipped {
        body = body.child(
            text(format!("已存在：{detail}"))
                .key(format!("task-{id}-detail"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    }
    row()
        .key(format!("task-{id}-row"))
        .w_full()
        .gap(8.0)
        .fill(if selected {
            theme::accent_soft()
        } else {
            theme::field()
        })
        .border(
            if selected { 1.5 } else { 1.0 },
            if selected {
                theme::accent()
            } else {
                theme::border_subtle()
            },
        )
        .radius(theme::RADIUS_CONTROL)
        .px(10.0)
        .py(8.0)
        .child(body)
        .child(remove)
}

fn empty_state(k: &Kit) -> El {
    let _ = k;
    col()
        .key("media-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .child(
            text("把照片或文件夹拖到这里，或点击下方「添加图片」；点击图片行或「预览」查看大图")
                .key("media-empty")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .wrap(),
        )
}

fn media_list(s: &State, k: &Kit, visible: &[(usize, &PathBuf)]) -> El {
    let total = visible.len() + s.tasks.len();
    if total == 0 {
        return empty_state(k);
    }
    let mut list = col()
        .key("media-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .scroll(ScrollSpec::default());
    for (index, path) in visible {
        list = list.child(queue_row(s, k, *index, path));
    }
    for task in &s.tasks {
        list = list.child(task_row(s, task, k));
    }
    list
}

fn actions_row(s: &State, k: &Kit) -> El {
    let active = s.manual_export_active();
    let blocked = s.validation_error().is_some() || s.files.is_empty() || active;
    let label = if active {
        "生成中…"
    } else {
        "生成印框"
    };
    let add = widgets::secondary_button("添加图片", k, ControlSize::ExtraLarge)
        .on_press(|s: &mut State, tx: &mut Tx| pick_files(s, tx))
        .build(k)
        .key("pick-files")
        .min_w(110.0);
    let generate = widgets::primary_button(label, k)
        .disabled(blocked)
        .on_press(|s: &mut State| s.start_export())
        .build(k)
        .key("generate-button")
        .min_w(124.0);
    let params = widgets::secondary_button("参数设置", k, ControlSize::ExtraLarge)
        .on_press(|s: &mut State| s.open_settings_tab(SettingsTab::Fields))
        .build(k)
        .key("param-settings-button")
        .min_w(92.0);
    let templates = widgets::secondary_button("模板设置", k, ControlSize::ExtraLarge)
        .on_press(|s: &mut State| s.open_settings_tab(SettingsTab::Templates))
        .build(k)
        .key("template-settings-button")
        .min_w(92.0);
    let buttons = row()
        .key("home-actions-buttons")
        .gap(10.0)
        .center_y()
        .child(add)
        .child(generate)
        .child(params)
        .child(templates);
    let mut column = col()
        .key("home-actions")
        .w_full()
        .h(theme::ACTION_ROW_H)
        .gap(2.0)
        .center()
        .child(buttons);
    if !s.export_note.is_empty() {
        column = column.child(
            text(&s.export_note)
                .key("export-note")
                .role("status")
                .font(theme::font(theme::AUX, 400.0))
                .color(if s.export_note_is_error {
                    theme::danger()
                } else {
                    theme::text_2()
                })
                .truncate(),
        );
    }
    column
}

/// 右列：标题/计数 + 列表面板 + 提示 + 汇总/清空 + 底部按钮行；整列接收拖入。
pub fn media_column(s: &State, k: &Kit) -> El {
    let covered: HashSet<String> = s
        .tasks
        .iter()
        .filter(|task| task.source == TaskSource::Manual)
        .map(|task| task.key.clone())
        .collect();
    let visible: Vec<(usize, &PathBuf)> = s
        .files
        .iter()
        .enumerate()
        .filter(|(_, path)| !covered.contains(&path.display().to_string()))
        .collect();
    let total = visible.len() + s.tasks.len();
    let done = s
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Done)
        .count();
    let failed = s
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Failed)
        .count();
    let skipped = s
        .tasks
        .iter()
        .filter(|task| task.status == TaskStatus::Skipped)
        .count();

    let title = row()
        .key("media-title")
        .w_full()
        .h(28.0)
        .gap(8.0)
        .center_y()
        .child(
            text("图片")
                .key("media-heading")
                .font(theme::font(14.0, 600.0))
                .color(theme::text()),
        )
        .child(
            text(format!("{total} 张"))
                .key("media-count")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2()),
        )
        .child(
            // 预览入口提示：让用户知道可以点开大图弹窗。
            text("点击图片行或「预览」查看大图")
                .key("media-preview-hint")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2()),
        );
    let panel = col()
        .key("media-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(theme::RADIUS_PANEL)
        .fill(if s.drop_hover {
            theme::accent_soft()
        } else {
            theme::surface()
        })
        .border(
            if s.drop_hover { 1.5 } else { 1.0 },
            if s.drop_hover {
                theme::accent()
            } else {
                theme::border()
            },
        )
        .padding(12.0)
        .child(media_list(s, k, &visible));

    let summary_text = if total == 0 {
        "暂无任务".to_string()
    } else if skipped > 0 {
        format!("完成 {done} · 跳过 {skipped} / {total} · 失败 {failed}")
    } else {
        format!("完成 {done} / {total} · 失败 {failed}")
    };
    let summary = row()
        .key("summary-row")
        .w_full()
        .h(28.0)
        .center_y()
        .justify_between()
        .child(
            text(summary_text)
                .key("tasks-summary")
                .role("status")
                .font(theme::font(theme::AUX, 500.0))
                .color(theme::text_2()),
        )
        .child(
            widgets::ghost_button("清空", k, ControlSize::Small)
                .disabled(total == 0)
                .on_press(|s: &mut State| s.clear_list())
                .build(k)
                .key("clear-tasks"),
        );

    let mut column = col()
        .key("home-right")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .gap(8.0)
        .child(title);
    column = column.child(panel);
    if !s.files_note.is_empty() {
        column = column.child(
            text(&s.files_note)
                .key("files-note")
                .role("status")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    }
    column
        .child(summary)
        .child(actions_row(s, k))
        .on_drop_hover(|s: &mut State, over, _tx| s.drop_hover = over)
        .on_drop_files(|s: &mut State, files, _tx| {
            s.drop_hover = false;
            s.add_paths(files);
        })
}
