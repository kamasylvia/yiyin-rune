//! 设置页子页：模板设置列表（开关、排序、编辑、删除）。

use rune::{El, col, row, text};
use rune_kit::{ControlSize, Kit, Switch, glyphs};

use crate::app::State;
use crate::theme;
use crate::ui::widgets;

fn header(s: &State, k: &Kit) -> El {
    let add = widgets::secondary_button("＋ 添加模板", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.open_template_new())
        .build(k)
        .key("templates-add-button");
    row()
        .key("templates-header")
        .w_full()
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .key("templates-heading")
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    row()
                        .key("templates-title-row")
                        .gap(8.0)
                        .center_y()
                        .child(
                            text("模板设置")
                                .key("templates-title")
                                .font(theme::font(theme::SECTION, 600.0))
                                .color(theme::text()),
                        )
                        .child(
                            text(format!("{} 个模板", s.config.temps.len()))
                                .key("templates-count")
                                .font(theme::font(theme::AUX, 400.0))
                                .color(theme::text_3()),
                        ),
                )
                .child(
                    text("导出时使用所有已启用的模板；可调整顺序、编辑内容与字体参数。")
                        .key("templates-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .wrap(),
                ),
        )
        .child(add)
}

fn template_row(s: &State, k: &Kit, index: usize, count: usize) -> El {
    let Some(temp) = s.config.temps.get(index) else {
        return col().key(format!("template-missing-{index}"));
    };
    let name = temp.name.clone();
    let is_system = temp.type_ == "system";
    let enabled = Switch::new(temp.use_flag)
        .label(format!("启用模板 {name}"))
        .hide_label()
        .on_toggle(move |s: &mut State| s.toggle_template_use(index))
        .build(k)
        .key(format!("template-{index}-use"));
    let type_label = if is_system { "系统" } else { "自定义" };
    let info = col()
        .key(format!("template-{index}-info"))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            row()
                .key(format!("template-{index}-name-row"))
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(name.clone())
                        .key(format!("template-{index}-name"))
                        .font(theme::font(theme::BODY, 600.0))
                        .color(theme::text())
                        .truncate()
                        .shrink()
                        .min_w(0.0),
                )
                .child(
                    text(type_label)
                        .key(format!("template-{index}-type"))
                        .font(theme::font(theme::FOOTER, 500.0))
                        .color(theme::text_2())
                        .fill(theme::bg())
                        .radius(4.0)
                        .px(5.0)
                        .py(1.0),
                ),
        )
        .child(
            text(temp.temp.clone())
                .key(format!("template-{index}-temp"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .truncate(),
        );
    let up = widgets::icon_button(&glyphs::CHEVRON_UP, format!("上移「{name}」"), k)
        .disabled(index == 0)
        .on_press(move |s: &mut State| s.move_template(index, -1))
        .build(k)
        .key(format!("template-{index}-up"));
    let down = widgets::icon_button(&glyphs::CHEVRON_DOWN, format!("下移「{name}」"), k)
        .disabled(index + 1 >= count)
        .on_press(move |s: &mut State| s.move_template(index, 1))
        .build(k)
        .key(format!("template-{index}-down"));
    let edit = widgets::secondary_button("编辑", k, ControlSize::Small)
        .on_press(move |s: &mut State| s.open_template_edit(index))
        .build(k)
        .key(format!("template-{index}-edit"))
        .w(56.0);
    let mut actions = row()
        .key(format!("template-{index}-actions"))
        .gap(2.0)
        .center_y()
        .child(up)
        .child(down)
        .child(edit);
    if !is_system {
        let delete = widgets::danger_button("删除", k, ControlSize::Small)
            .on_press(move |s: &mut State| s.request_template_delete(index))
            .build(k)
            .key(format!("template-{index}-delete"))
            .w(56.0);
        actions = actions.child(delete);
    } else {
        actions = actions.child(
            rune::el()
                .key(format!("template-{index}-delete-slot"))
                .w(56.0)
                .h(1.0)
                .a11y_hidden(),
        );
    }
    let mut item = col().key(format!("template-{index}-block")).w_full().child(
        row()
            .key(format!("template-{index}-row"))
            .w_full()
            .min_h(theme::ROW_H)
            .px(12.0)
            .py(6.0)
            .gap(10.0)
            .center_y()
            .child(enabled)
            .child(info)
            .child(actions),
    );
    if index + 1 < count {
        item = item.child(
            rune::hairline(theme::border_subtle())
                .key(format!("template-{index}-sep"))
                .w_full(),
        );
    }
    item
}

/// 模板设置子页。
pub fn templates_page(s: &State, k: &Kit) -> El {
    let mut list = col()
        .key("templates-panel")
        .w_full()
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .padding(6.0);
    let count = s.config.temps.len();
    if count == 0 {
        list = list.child(
            text("尚未添加模板")
                .key("templates-empty")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_3())
                .padding(10.0),
        );
    } else {
        for index in 0..count {
            list = list.child(template_row(s, k, index, count));
        }
    }
    col()
        .key("settings-templates-page")
        .w_full()
        .gap(10.0)
        .child(header(s, k))
        .child(list)
}
