//! 设置页子页：参数设置（相机参数 + 自定义参数列表）。

use framing_core::fields::{FieldItem, FieldType};
use rune::{El, col, row, text};
use rune_kit::{ControlSize, Kit, Switch};

use crate::app::State;
use crate::theme;
use crate::ui::widgets;

fn preview_el(prefix: &str, index: usize, item: &FieldItem) -> El {
    if item.type_ == FieldType::Img {
        let mut lines: Vec<El> = Vec::new();
        if !item.w_img.trim().is_empty() {
            lines.push(
                text(format!("背景图：{}", item.w_img.trim()))
                    .key(format!("field-{prefix}-{index}-wimg"))
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::text_2())
                    .truncate(),
            );
        }
        if !item.b_img.trim().is_empty() {
            lines.push(
                text(format!("纯色图：{}", item.b_img.trim()))
                    .key(format!("field-{prefix}-{index}-bimg"))
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::text_2())
                    .truncate(),
            );
        }
        if lines.is_empty() {
            return text("未设置图片")
                .key(format!("field-{prefix}-{index}-value"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3())
                .truncate();
        }
        return col()
            .key(format!("field-{prefix}-{index}-imgs"))
            .gap(1.0)
            .children(lines);
    }
    if item.value.trim().is_empty() {
        text("默认 EXIF")
            .key(format!("field-{prefix}-{index}-value"))
            .font(theme::font(theme::AUX, 400.0))
            .color(theme::text_3())
            .truncate()
    } else {
        text(item.value.trim())
            .key(format!("field-{prefix}-{index}-value"))
            .font(theme::font(theme::AUX, 400.0))
            .color(theme::text_2())
            .truncate()
    }
}

fn field_row(s: &State, k: &Kit, custom: bool, index: usize, count: usize) -> El {
    let list = if custom {
        &s.config.custom_temp_fields
    } else {
        &s.config.temp_fields
    };
    let Some(item) = list.get(index) else {
        return col().key(format!("field-missing-{index}"));
    };
    let prefix = if custom { "custom" } else { "builtin" };
    let name = item.name.clone();
    let show = Switch::new(item.show)
        .label(format!("显示参数 {name}"))
        .hide_label()
        .on_toggle(move |s: &mut State| s.toggle_field_show(custom, index))
        .build(k)
        .key(format!("field-{prefix}-{index}-show"));
    let info = col()
        .key(format!("field-{prefix}-{index}-info"))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(name.clone())
                .key(format!("field-{prefix}-{index}-name"))
                .font(theme::font(theme::BODY, 600.0))
                .color(theme::text())
                .truncate(),
        )
        .child(preview_el(prefix, index, item));
    let edit = widgets::secondary_button("编辑", k, ControlSize::Small)
        .on_press(move |s: &mut State| {
            if custom {
                s.open_field_custom(index);
            } else {
                s.open_field_builtin(index);
            }
        })
        .build(k)
        .key(format!("field-{prefix}-{index}-edit"))
        .w(56.0);
    let mut actions = row()
        .key(format!("field-{prefix}-{index}-actions"))
        .gap(2.0)
        .center_y()
        .child(edit);
    if custom {
        let delete = widgets::danger_button("删除", k, ControlSize::Small)
            .on_press(move |s: &mut State| s.request_field_delete(index))
            .build(k)
            .key(format!("field-{prefix}-{index}-delete"))
            .w(56.0);
        actions = actions.child(delete);
    } else {
        actions = actions.child(
            rune::el()
                .key(format!("field-{prefix}-{index}-delete-slot"))
                .w(56.0)
                .h(1.0)
                .a11y_hidden(),
        );
    }
    let mut block = col()
        .key(format!("field-{prefix}-{index}-block"))
        .w_full()
        .child(
            row()
                .key(format!("field-{prefix}-{index}-row"))
                .w_full()
                .min_h(theme::ROW_H)
                .px(12.0)
                .py(6.0)
                .gap(10.0)
                .center_y()
                .child(show)
                .child(info)
                .child(actions),
        );
    if index + 1 < count {
        block = block.child(
            rune::hairline(theme::border_subtle())
                .key(format!("field-{prefix}-{index}-sep"))
                .w_full(),
        );
    }
    block
}

fn group_header(
    title: &'static str,
    desc: &'static str,
    key: &'static str,
    action: Option<El>,
) -> El {
    let heading = col()
        .key(key)
        .gap(2.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(
            text(title)
                .key(format!("{key}-title"))
                .font(theme::font(theme::SECTION, 600.0))
                .color(theme::text()),
        )
        .child(
            text(desc)
                .key(format!("{key}-desc"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .wrap(),
        );
    let mut line = row()
        .key(format!("{key}-header"))
        .w_full()
        .gap(12.0)
        .center_y()
        .child(heading);
    if let Some(el) = action {
        line = line.child(el);
    }
    line
}

fn builtin_group(s: &State, k: &Kit) -> El {
    let count = s.config.temp_fields.len();
    let mut panel = col()
        .key("fields-builtin-panel")
        .w_full()
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .padding(6.0);
    if count == 0 {
        panel = panel.child(
            text("没有相机参数")
                .key("fields-builtin-empty")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_3())
                .padding(10.0),
        );
    }
    for index in 0..count {
        panel = panel.child(field_row(s, k, false, index, count));
    }
    col()
        .key("fields-builtin-group")
        .w_full()
        .gap(8.0)
        .child(group_header(
            "相机参数",
            "控制导出时显示的内置 EXIF 参数；编辑可覆盖默认内容与字体。",
            "fields-builtin",
            None,
        ))
        .child(panel)
}

fn custom_group(s: &State, k: &Kit) -> El {
    let count = s.config.custom_temp_fields.len();
    let add = widgets::secondary_button("＋ 添加参数", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.open_field_new())
        .build(k)
        .key("fields-add-button");
    let mut panel = col()
        .key("fields-custom-panel")
        .w_full()
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .padding(6.0);
    if count == 0 {
        panel = panel.child(
            text("尚未添加自定义参数")
                .key("fields-custom-empty")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_3())
                .padding(10.0),
        );
    }
    for index in 0..count {
        panel = panel.child(field_row(s, k, true, index, count));
    }
    col()
        .key("fields-custom-group")
        .w_full()
        .gap(8.0)
        .child(group_header(
            "自定义参数",
            "文本或 Logo 图片；启用并填写后可覆盖模板引用的字段。",
            "fields-custom",
            Some(add),
        ))
        .child(panel)
}

/// 参数设置子页。
pub fn fields_page(s: &State, k: &Kit) -> El {
    col()
        .key("settings-fields-page")
        .w_full()
        .gap(16.0)
        .child(builtin_group(s, k))
        .child(custom_group(s, k))
}
