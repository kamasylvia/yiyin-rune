//! 字段图片素材选择：本地上传 + 内置 Logo 网格 + 当前文件展示。

use rune::{El, FileDialogOptions, ScrollSpec, Tx, col, row, text};
use rune_kit::{Button, ControlSize, Kit};

use crate::app::State;
use crate::drafts::{DialogState, FieldDraft, ImageSlot};
use crate::settings_model::file_name_of;
use crate::theme;
use crate::ui::widgets;

const IMAGE_FILTER: [&str; 6] = ["svg", "png", "jpg", "jpeg", "webp", "gif"];

fn field_draft(s: &mut State) -> Option<&mut FieldDraft> {
    match &mut s.dialog {
        Some(DialogState::FieldEdit(draft)) => Some(draft),
        _ => None,
    }
}

fn pick_image(slot: ImageSlot, title: &'static str) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |_s: &mut State, tx: &mut Tx| {
        let options = FileDialogOptions {
            title: title.to_string(),
            ..Default::default()
        }
        .filter("图片", &IMAGE_FILTER);
        tx.open_file(options, move |s: &mut State, result, _tx| match result {
            Ok(Some(path)) => s.field_set_image_path(slot, &path),
            Ok(None) => {}
            Err(error) => s.field_dialog_error(format!("选择图片失败：{error}")),
        });
    }
}

fn toggle_logo(slot: ImageSlot) -> impl Fn(&mut State) + 'static {
    move |s: &mut State| {
        if let Some(draft) = field_draft(s) {
            draft.open_logo = if draft.open_logo == Some(slot) {
                None
            } else {
                Some(slot)
            };
            draft.error = None;
        }
    }
}

fn logo_grid(s: &State, k: &Kit, slot: ImageSlot, prefix: &'static str) -> Option<El> {
    let Some(DialogState::FieldEdit(draft)) = &s.dialog else {
        return None;
    };
    if draft.open_logo != Some(slot) {
        return None;
    }
    let selected = draft.image_path(slot).to_string();
    let mut rows = col()
        .key(format!("field-{prefix}-logo-grid"))
        .w_full()
        .h(132.0)
        .gap(4.0)
        .scroll(ScrollSpec::default());
    for (row_index, chunk) in s.logo_files.chunks(3).enumerate() {
        let mut line = row()
            .key(format!("field-{prefix}-logo-row-{row_index}"))
            .w_full()
            .gap(4.0);
        for (offset, name) in chunk.iter().enumerate() {
            let index = row_index * 3 + offset;
            let path = s.logos_dir.join(name);
            let is_current = path.to_string_lossy() == selected;
            let file = name.clone();
            let button = Button::new(name.clone())
                .control_size(ControlSize::Small)
                .skin(theme::secondary_skin(is_current))
                .on_press(move |s: &mut State| s.field_pick_logo(slot, &file))
                .build(k)
                .key(format!("field-{prefix}-logo-option-{index}"))
                .grow(1.0)
                .min_w(0.0);
            line = line.child(button);
        }
        for _ in chunk.len()..3 {
            line = line.child(rune::el().grow(1.0));
        }
        rows = rows.child(line);
    }
    Some(rows)
}

/// 模糊背景/纯色背景图片块。
pub fn image_block(s: &State, k: &Kit, slot: ImageSlot) -> El {
    let (prefix, title, desc, file_title) = match slot {
        ImageSlot::Blurred => (
            "w",
            "模糊背景",
            "模糊背景下使用的图片，一般使用白色字体图片",
            "选择模糊背景图片",
        ),
        ImageSlot::Solid => (
            "b",
            "纯色背景",
            "纯色背景下使用的图片，一般使用黑色字体图片",
            "选择纯色背景图片",
        ),
    };
    let current = match &s.dialog {
        Some(DialogState::FieldEdit(draft)) => draft.image_path(slot).to_string(),
        _ => String::new(),
    };
    let display = if current.trim().is_empty() {
        "尚未选择".to_string()
    } else {
        format!("当前：{}", file_name_of(current.trim()))
    };
    let pick = widgets::secondary_button("选择文件", k, ControlSize::Small)
        .on_press(pick_image(slot, file_title))
        .build(k)
        .key(format!("field-{prefix}-pick"));
    let toggle = widgets::secondary_button("从内置 Logo 选择", k, ControlSize::Small)
        .on_press(toggle_logo(slot))
        .build(k)
        .key(format!("field-{prefix}-logo-toggle"));
    let mut block = col()
        .key(format!("field-{prefix}-block"))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .fill(theme::field())
        .border(1.0, theme::border_subtle())
        .radius(theme::RADIUS_CONTROL)
        .child(
            text(title)
                .key(format!("field-{prefix}-title"))
                .font(theme::font(theme::BODY, 600.0))
                .color(theme::text()),
        )
        .child(
            text(desc)
                .key(format!("field-{prefix}-desc"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .wrap(),
        )
        .child(
            row()
                .key(format!("field-{prefix}-actions"))
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(display)
                        .key(format!("field-{prefix}-current"))
                        .font(theme::font(theme::AUX, 500.0))
                        .color(theme::text_2())
                        .truncate()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(pick)
                .child(toggle),
        );
    if let Some(grid) = logo_grid(s, k, slot, prefix) {
        block = block.child(grid);
    }
    block
}
