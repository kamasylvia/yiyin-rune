//! 界面装配：48px Header → 内容（Home / 设置页）→ 28px Footer。

pub mod font_picker;
pub mod header;
pub mod help;
pub mod home;
pub mod media;
pub mod params;
pub mod preview_window;
pub mod settings;
pub mod widgets;

use rune::{Cx, El, col, row, text};
use rune_kit::{Kit, root};

use crate::app::{Page, State};
use crate::theme;

fn footer(s: &State, k: &Kit) -> El {
    let _ = (s, k);
    row()
        .key("footer")
        .w_full()
        .h(theme::FOOTER_H)
        .center()
        .fill(theme::bg())
        .child(
            text(format!(
                "壹印 v{} · 图片仅在本机处理",
                env!("CARGO_PKG_VERSION")
            ))
            .key("footer-text")
            .font(theme::font(theme::FOOTER, 400.0))
            .color(theme::text_3()),
        )
}

/// 视图入口（rune 每帧按状态重算）。
pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let k = &s.kit;
    let mut layer: Vec<El> = Vec::new();
    let content = match s.page {
        Page::Home => home::home_page(s, k, &mut layer),
        Page::Settings => settings::settings_page(s, k, &mut layer),
    };
    let page = col()
        .key("page")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .child(header::header(s, k))
        .child(content)
        .child(footer(s, k));
    help::build(s, k, &mut layer);
    root(page, layer)
}
