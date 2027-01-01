//! 设置页：左侧子导航（模板设置 / 参数设置 / 高级）+ 右侧滚动内容 + 模态对话框。

pub mod auto;
mod advanced;
mod dialog_select;
mod field_dialog;
mod field_image;
mod fields;
mod font_dialog;
mod fonts;
mod template_dialog;
mod templates;

use rune::{Color, El, ScrollSpec, col, row, text};
use rune_kit::{ControlSize, Kit};

use crate::app::{AUTO_IMPORT_ENABLED, FONT_SETTINGS_ENABLED, State};
use crate::drafts::{DialogState, SettingsTab};
use crate::theme;
use crate::ui::widgets;

fn nav_item(s: &State, k: &Kit, tab: SettingsTab, label: &'static str, key: &'static str) -> El {
    let selected = s.settings_tab == tab;
    let button = widgets::nav_button(label, selected, k)
        .on_press(move |s: &mut State| s.select_settings_tab(tab))
        .build(k)
        .key(key)
        .grow(1.0);
    row()
        .key(format!("{key}-row"))
        .w_full()
        .h(36.0)
        .gap(4.0)
        .center_y()
        .child(
            rune::el()
                .key(format!("{key}-indicator"))
                .w(2.0)
                .h(18.0)
                .radius(1.0)
                .fill(if selected {
                    theme::accent()
                } else {
                    Color::TRANSPARENT
                })
                .a11y_hidden(),
        )
        .child(button)
}

fn nav(s: &State, k: &Kit) -> El {
    let back = widgets::secondary_button("← 返回", k, ControlSize::Regular)
        .on_press(|s: &mut State| s.go_home())
        .build(k)
        .key("settings-back-button");
    let mut nav = col()
        .key("settings-nav")
        .w(theme::SUBNAV_W)
        .shrink()
        .h_full()
        .gap(4.0)
        .child(nav_item(
            s,
            k,
            SettingsTab::Templates,
            "模板设置",
            "settings-nav-templates",
        ))
        .child(nav_item(
            s,
            k,
            SettingsTab::Fields,
            "参数设置",
            "settings-nav-fields",
        ));
    nav = nav.child(nav_item(
        s,
        k,
        SettingsTab::Advanced,
        "高级",
        "settings-nav-advanced",
    ));
    if FONT_SETTINGS_ENABLED {
        nav = nav.child(nav_item(
            s,
            k,
            SettingsTab::Fonts,
            "字体",
            "settings-nav-fonts",
        ));
    }
    if AUTO_IMPORT_ENABLED {
        nav = nav.child(nav_item(
            s,
            k,
            SettingsTab::Auto,
            "自动导入",
            "settings-nav-auto",
        ));
    }
    nav.child(rune::el().grow(1.0)).child(back)
}

fn top_bar(s: &State, k: &Kit) -> El {
    let _ = (s, k);
    row()
        .key("settings-top")
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .key("settings-heading")
                .gap(1.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    text("设置")
                        .key("settings-title")
                        .font(theme::font(theme::PAGE_TITLE, 600.0))
                        .color(theme::text()),
                )
                .child(
                    text("管理模板、参数与高级选项；修改会保存到本机配置。")
                        .key("settings-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .truncate(),
                ),
        )
}

fn alerts(s: &State) -> Vec<El> {
    let mut items = Vec::new();
    if let Some(error) = &s.config_error {
        items.push(
            text(error)
                .key("settings-config-error")
                .role("alert")
                .font(theme::font(theme::AUX, 500.0))
                .color(theme::danger())
                .wrap(),
        );
    }
    for (index, warning) in s.config_warnings.iter().enumerate() {
        items.push(
            text(format!("配置告警：{warning}"))
                .key(format!("settings-config-warning-{index}"))
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .wrap(),
        );
    }
    items
}

fn active_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    match s.settings_tab {
        SettingsTab::Templates => templates::templates_page(s, k),
        SettingsTab::Fields => fields::fields_page(s, k),
        SettingsTab::Fonts if !FONT_SETTINGS_ENABLED => templates::templates_page(s, k),
        SettingsTab::Fonts => fonts::fonts_page(s, k, layer),
        SettingsTab::Advanced => advanced::advanced_page(s, k),
        SettingsTab::Auto if !AUTO_IMPORT_ENABLED => templates::templates_page(s, k),
        SettingsTab::Auto => col()
            .key("settings-auto-page")
            .w_full()
            .gap(8.0)
            .child(
                text("自动导入")
                    .key("auto-title")
                    .font(theme::font(theme::SECTION, 600.0))
                    .color(theme::text()),
            )
            .child(
                text("自动导入仅在本机处理；先预览确认再保存。")
                    .key("auto-desc")
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::text_2())
                    .wrap(),
            )
            .child(auto::auto_panel(s, k)),
    }
}

fn build_dialogs(s: &State, k: &Kit, layer: &mut Vec<El>) {
    match &s.dialog {
        Some(DialogState::TemplateEdit(_)) => template_dialog::build(s, k, layer),
        Some(DialogState::TemplateDelete { .. }) => template_dialog::build_delete(s, k, layer),
        Some(DialogState::FieldEdit(_)) => field_dialog::build(s, k, layer),
        Some(DialogState::FieldDelete { .. }) => field_dialog::build_delete(s, k, layer),
        Some(DialogState::FontAdd(_)) => font_dialog::build(s, k, layer),
        Some(DialogState::FontDelete { .. }) => font_dialog::build_delete(s, k, layer),
        Some(DialogState::Help) | None => {}
    }
    match &s.dialog {
        Some(DialogState::TemplateEdit(_)) => template_dialog::build_overlays(s, k, layer),
        Some(DialogState::FieldEdit(_)) => field_dialog::build_overlays(s, k, layer),
        _ => {}
    }
}

/// 设置页内容区（同窗口，Header 与 Footer 之间）。
pub fn settings_page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let mut content = col().key("settings-content").w_full().gap(12.0);
    for alert in alerts(s) {
        content = content.child(alert);
    }
    content = content.child(active_page(s, k, layer));
    let scroll = col()
        .key("settings-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pr(4.0)
        .scroll(ScrollSpec::default())
        .child(content);
    let main = col()
        .key("settings-main")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0)
        .child(top_bar(s, k))
        .child(scroll);
    let page = row()
        .key("settings-page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(theme::PAGE_PX)
        .pt(10.0)
        .pb(6.0)
        .gap(theme::COLUMN_GAP)
        .child(nav(s, k))
        .child(main);
    build_dialogs(s, k, layer);
    page
}
