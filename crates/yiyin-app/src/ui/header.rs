//! 48pt Header：品牌 + Header 设置入口 + 最小化 / 关闭。

use rune::{Color, El, Tx, el, row, text};
use rune_kit::{Kit, glyphs};

use crate::app::{Page, State};
use crate::drafts::DialogState;
use crate::theme;
use crate::ui::widgets;

fn header_window_button(
    key: &'static str,
    icon: &'static rune::Icon,
    label: &'static str,
    k: &Kit,
    action: fn(&mut State, &mut Tx),
) -> El {
    widgets::icon_button(icon, label, k)
        .on_press(action)
        .build(k)
        .key(key)
}

/// 整窗顶部 Header（Home 与 Settings 共用）。
pub fn header(s: &State, k: &Kit) -> El {
    let selected = s.page == Page::Settings;
    let help_selected = matches!(s.dialog, Some(DialogState::Help));
    let brand_mark = el()
        .key("brand-mark")
        .size(26.0, 26.0)
        .radius(7.0)
        .center()
        .fill(theme::accent())
        .child(
            text("印")
                .font(theme::font(13.0, 700.0))
                .color(Color::WHITE)
                .a11y_hidden(),
        );
    let line = row()
        .key("header-row")
        .w_full()
        .h(theme::HEADER_H - 1.0)
        .px(theme::PAGE_PX)
        .center_y()
        .justify_between()
        .window_drag()
        .child(
            row()
                .key("header-brand")
                .gap(9.0)
                .center_y()
                .child(brand_mark)
                .child(
                    text("壹印")
                        .key("header-title")
                        .font(theme::font(theme::BRAND, 600.0))
                        .color(theme::text()),
                )
                .child(
                    text("照片印框")
                        .key("header-subtitle")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2()),
                ),
        )
        .child(
            row()
                .key("header-actions")
                .gap(8.0)
                .center_y()
                .child(
                    widgets::help_button(help_selected, k)
                        .on_press(|s: &mut State| s.open_dialog(DialogState::Help))
                        .build(k)
                        .key("header-help-button"),
                )
                .child(
                    widgets::settings_button(selected, k)
                        .on_press(|s: &mut State| s.toggle_settings_page())
                        .build(k)
                        .key("header-settings-button"),
                )
                .child(
                    el().key("header-sep")
                        .w(1.0)
                        .h(22.0)
                        .fill(theme::border_subtle()),
                )
                .child(header_window_button(
                    "titlebar-minimize",
                    &glyphs::MINUS,
                    "最小化",
                    k,
                    |_s, tx| tx.minimize(),
                ))
                .child(header_window_button(
                    "titlebar-close",
                    &glyphs::CLOSE,
                    "关闭",
                    k,
                    |_s, tx| tx.close_window(),
                )),
        );
    rune::col()
        .key("header")
        .w_full()
        .h(theme::HEADER_H)
        .fill(theme::bg())
        .child(line)
        .child(
            el().key("header-line")
                .w_full()
                .h(1.0)
                .fill(theme::border_subtle()),
        )
}
