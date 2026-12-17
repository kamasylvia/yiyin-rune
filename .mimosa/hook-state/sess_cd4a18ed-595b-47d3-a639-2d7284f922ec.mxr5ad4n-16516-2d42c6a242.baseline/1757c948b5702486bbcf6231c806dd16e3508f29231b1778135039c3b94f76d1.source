//! 自绘标题栏：整条拖拽区 + 最小化 / 关闭两个自绘按钮。

use rune::{Cursor, El, TextStyle, Tx, el, row, text};

use crate::State;

/// 构造自绘标题栏上的最小化 / 关闭按钮。
fn window_button(
    key: &'static str,
    glyph: &'static str,
    label: &'static str,
    t: &rune_kit::Palette,
    action: fn(&mut State, &mut Tx),
) -> El {
    el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .radius(6.0)
        .center()
        .fill(t.layer_02)
        .hover(t.hover)
        .press(t.pressed)
        .child(text(glyph).font(TextStyle::new(16.0, 500.0)).color(t.text_base).a11y_hidden())
        .on_press(action)
}

/// 构造标题栏：整条带 `.window_drag()` 拖拽区，右侧是自绘的最小化与关闭按钮。
pub(crate) fn titlebar(t: &rune_kit::Palette) -> El {
    row()
        .key("titlebar")
        .w_full()
        .h(44.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .fill(t.layer_01)
        .border(1.0, t.border_base)
        .window_drag()
        .child(
            text("阴音 Rune 能力探针")
                .key("titlebar-title")
                .font(TextStyle::new(15.0, 600.0))
                .color(t.text_base),
        )
        .child(
            row()
                .key("titlebar-actions")
                .gap(6.0)
                .child(window_button("titlebar-minimize", "-", "最小化", t, |_s, tx| {
                    tx.minimize()
                }))
                .child(window_button("titlebar-close", "x", "关闭", t, |_s, tx| {
                    tx.close_window()
                })),
        )
}
