//! 设置页子页：字体（可搜索默认字体下拉：内置 + 用户 + 系统族；下方为内置与用户字体管理列表）。

use rune::{El, col, row, text};
use rune_kit::{ControlSize, Kit};

use crate::app::State;
use crate::settings_model::{DEFAULT_FONT, font_choices, font_source};
use crate::theme;
use crate::ui::font_picker::{self, FontPickerSpec};
use crate::ui::widgets;

fn header(k: &Kit) -> El {
    let add = widgets::secondary_button("＋ 添加字体", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.open_font_add())
        .build(k)
        .key("fonts-add-button");
    row()
        .key("fonts-header")
        .w_full()
        .gap(12.0)
        .center_y()
        .justify_between()
        .child(
            col()
                .key("fonts-heading")
                .gap(2.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    text("字体")
                        .key("fonts-title")
                        .font(theme::font(theme::SECTION, 600.0))
                        .color(theme::text()),
                )
                .child(
                    text("默认字体供留空的模板/字段使用；用户字体保存在本机配置目录。")
                        .key("fonts-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .wrap(),
                ),
        )
        .child(add)
}

fn default_font_panel(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let current = if s.config.options.font.trim().is_empty() {
        DEFAULT_FONT.to_string()
    } else {
        s.config.options.font.clone()
    };
    let select = font_picker::build(
        s,
        k,
        layer,
        &FontPickerSpec {
            key: "fonts-default-select",
            label: "默认字体",
            follow_default: false,
            current: &current,
            state: &s.default_font_combo,
            access: |s| &mut s.default_font_combo,
            on_choose: |s, family| s.choose_default_font(family.unwrap_or(DEFAULT_FONT)),
        },
    );
    col()
        .key("fonts-default-panel")
        .w_full()
        .gap(6.0)
        .padding(12.0)
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .child(
            row()
                .key("fonts-default-row")
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text("默认字体")
                        .key("fonts-default-label")
                        .w(76.0)
                        .font(theme::font(theme::BODY, 500.0))
                        .color(theme::text())
                        .truncate(),
                )
                .child(
                    col()
                        .key("fonts-default-control")
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .child(select),
                ),
        )
        .child(
            text("当前值用于字体留空的模板与字段；删除被引用的用户字体会回退。")
                .key("fonts-default-desc")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .wrap(),
        )
}

fn font_row(s: &State, k: &Kit, index: usize, name: &str, count: usize) -> El {
    let user_file = s.config.font.map.get(name);
    let mut info = col()
        .key(format!("font-{index}-info"))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            row()
                .key(format!("font-{index}-name-row"))
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(name)
                        .key(format!("font-name-{index}"))
                        .font(theme::font_family(theme::BODY, 500.0, name))
                        .color(theme::text())
                        .truncate()
                        .shrink()
                        .min_w(0.0),
                )
                .child(
                    text(font_source(name))
                        .key(format!("font-source-{index}"))
                        .font(theme::font(theme::FOOTER, 500.0))
                        .color(theme::text_2())
                        .fill(theme::bg())
                        .radius(4.0)
                        .px(5.0)
                        .py(1.0),
                ),
        );
    if let Some(file) = user_file {
        info = info.child(
            text(format!("文件：{file}"))
                .key(format!("font-file-{index}"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3())
                .truncate(),
        );
    }
    let mut line = row()
        .key(format!("font-row-{index}"))
        .w_full()
        .min_h(theme::ROW_H)
        .px(12.0)
        .py(6.0)
        .gap(10.0)
        .center_y()
        .child(info);
    if user_file.is_some() {
        let name_owned = name.to_string();
        let delete = widgets::danger_button("删除", k, ControlSize::Small)
            .on_press(move |s: &mut State| s.request_font_delete(&name_owned))
            .build(k)
            .key(format!("font-delete-{index}"));
        line = line.child(delete);
    }
    let mut block = col()
        .key(format!("font-{index}-block"))
        .w_full()
        .child(line);
    if index + 1 < count {
        block = block.child(
            rune::hairline(theme::border_subtle())
                .key(format!("font-{index}-sep"))
                .w_full(),
        );
    }
    block
}

/// 字体子页。
pub fn fonts_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let choices = font_choices(&s.config);
    let mut panel = col()
        .key("fonts-panel")
        .w_full()
        .fill(theme::surface())
        .border(1.0, theme::border())
        .radius(theme::RADIUS_PANEL)
        .padding(6.0);
    let count = choices.len();
    for (index, name) in choices.iter().enumerate() {
        panel = panel.child(font_row(s, k, index, name, count));
    }
    col()
        .key("settings-fonts-page")
        .w_full()
        .gap(12.0)
        .child(header(k))
        .child(default_font_panel(s, k, layer))
        .child(
            col()
                .key("fonts-list-group")
                .w_full()
                .gap(6.0)
                .child(
                    text("字体列表")
                        .key("fonts-list-title")
                        .font(theme::font(theme::BODY, 600.0))
                        .color(theme::text_2()),
                )
                .child(panel),
        )
}
