//! 帮助弹窗：直接渲染仓库 `README.md`（单一内容源），从 Header 的「帮助」按钮打开。

use rune::{El, col, row, text};
use rune_kit::{Dialog, Kit};

use crate::app::State;
use crate::theme;
use crate::ui::widgets;

const README: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md"));
const HELP_W: f32 = 680.0;
const HELP_H: f32 = 590.0;

fn strip_inline_markdown(input: &str) -> String {
    let mut output = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('[') {
        let Some(middle_rel) = rest[start..].find("](") else {
            break;
        };
        let middle = start + middle_rel;
        let Some(end_rel) = rest[middle + 2..].find(')') else {
            break;
        };
        let end = middle + 2 + end_rel;
        output.push_str(&rest[..start]);
        output.push_str(&rest[start + 1..middle]);
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    output.replace("**", "").replace('`', "")
}

fn numbered_item(line: &str) -> Option<(&str, &str)> {
    let dot = line.find(". ")?;
    let (number, rest) = line.split_at(dot);
    if number.is_empty() || number.len() > 2 || !number.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    Some((number, rest.strip_prefix(". ")?))
}

fn body_text(key: String, value: String) -> El {
    text(value)
        .key(key)
        .font(theme::font(theme::BODY, 400.0))
        .color(theme::text())
        .wrap()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
}

fn list_item(key: String, marker: &str, body: &str) -> El {
    row()
        .key(key.clone())
        .w_full()
        .gap(6.0)
        .items_start()
        .child(
            text(marker.to_string())
                .key(format!("{key}-marker"))
                .font(theme::font(theme::BODY, 500.0))
                .color(theme::text_2())
                .min_w(16.0),
        )
        .child(body_text(
            format!("{key}-text"),
            strip_inline_markdown(body),
        ))
}

fn heading(key: String, level: usize, body: &str) -> El {
    let (size, weight) = match level {
        1 => (theme::PAGE_TITLE, 600.0),
        2 => (15.0, 600.0),
        _ => (theme::SECTION, 600.0),
    };
    text(strip_inline_markdown(body))
        .key(key)
        .font(theme::font(size, weight))
        .color(theme::text())
        .wrap()
}

fn readme_content() -> El {
    let mut content = col().key("help-content").w_full().gap(7.0);
    let mut index = 0usize;
    for raw in README.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "---" || trimmed.starts_with("<!--") {
            continue;
        }
        let key = format!("help-line-{index}");
        index += 1;
        let element = if let Some(body) = trimmed.strip_prefix("### ") {
            heading(key, 3, body)
        } else if let Some(body) = trimmed.strip_prefix("## ") {
            heading(key, 2, body)
        } else if let Some(body) = trimmed.strip_prefix("# ") {
            heading(key, 1, body)
        } else if let Some(body) = trimmed.strip_prefix("- ") {
            list_item(key, "•", body)
        } else if let Some((number, body)) = numbered_item(trimmed) {
            list_item(key, &format!("{number}."), body)
        } else if let Some(body) = trimmed.strip_prefix("> ") {
            text(strip_inline_markdown(body))
                .key(key)
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .wrap()
        } else {
            text(strip_inline_markdown(trimmed))
                .key(key)
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text())
                .wrap()
        };
        content = content.child(element);
    }
    content
}

/// 挂接帮助弹窗（在 `ui::view` 中调用，因此首页与设置页都能打开）。
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !matches!(s.dialog, Some(crate::drafts::DialogState::Help)) {
        return;
    }
    let close = widgets::primary_button("关闭", k)
        .on_press(|s: &mut State| s.close_dialog())
        .build(k)
        .key("help-close-button")
        .min_w(88.0);
    let footer = row()
        .key("help-footer")
        .w_full()
        .justify_between()
        .center_y()
        .gap(8.0)
        .child(
            text("按 Esc 也可关闭")
                .key("help-esc-hint")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3()),
        )
        .child(close);
    Dialog::new("help-dialog", "帮助")
        .open(true)
        .width(HELP_W)
        .height(HELP_H)
        .layer_margin(theme::DIALOG_MARGIN)
        .body_padded(true)
        .body_scrollable(true)
        .click_outside(false)
        .close_button(false)
        .on_close(|s: &mut State| s.close_dialog())
        .child(readme_content())
        .footer(footer)
        .build(k, layer);
}
