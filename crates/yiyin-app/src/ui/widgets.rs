//! 共享按钮 / 图标按钮构造：统一皮肤与可访问名称，不散落颜色。

use rune::{Icon, TextStyle, text};
use rune_kit::{
    Button, ButtonSkin, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit,
};

use crate::theme;

/// 主操作按钮（36pt，唯一 accent 实心按钮）。
pub fn primary_button(label: impl Into<String>, _k: &Kit) -> Button {
    Button::new(label)
        .control_size(ControlSize::ExtraLarge)
        .skin(theme::primary_skin())
}

/// 次要按钮（浅底 + 1px 边框）。
pub fn secondary_button(label: impl Into<String>, _k: &Kit, size: ControlSize) -> Button {
    Button::new(label)
        .control_size(size)
        .skin(theme::secondary_skin(false))
}

/// 无底色的弱按钮（清空 / 轻量文本动作）。
pub fn ghost_button(label: impl Into<String>, _k: &Kit, size: ControlSize) -> Button {
    let mut skin = ButtonSkin::for_variant(_k, ButtonVariant::GhostMuted);
    skin.fill = rune::Color::TRANSPARENT;
    skin.sheen = None;
    skin.shadows = Vec::new();
    skin.ring = None;
    skin.hover = theme::hover();
    skin.pressed = theme::pressed();
    skin.ink = theme::text_2();
    skin.icon = theme::text_2();
    skin.disabled_opacity = 0.45;
    Button::new(label).control_size(size).skin(skin)
}

/// Header 的「设置」入口（带齿轮，设置页选中态为 accent-soft）。
pub fn settings_button(selected: bool, _k: &Kit) -> Button {
    let ink = if selected {
        theme::accent()
    } else {
        theme::text()
    };
    Button::new("设置")
        .control_size(ControlSize::Regular)
        .skin(theme::secondary_skin(selected))
        .leading(
            text("⚙")
                .font(TextStyle::new(13.0, 400.0))
                .color(ink)
                .a11y_hidden(),
        )
}

/// Header 的「帮助」入口（带问号，帮助弹窗打开时显示选中态）。
pub fn help_button(selected: bool, _k: &Kit) -> Button {
    let ink = if selected {
        theme::accent()
    } else {
        theme::text()
    };
    Button::new("帮助")
        .control_size(ControlSize::Regular)
        .skin(theme::secondary_skin(selected))
        .leading(
            text("?")
                .font(TextStyle::new(13.0, 600.0))
                .color(ink)
                .a11y_hidden(),
        )
}

/// 危险文本按钮（删除确认 / 行内删除），不使用主强调实心。
pub fn danger_button(label: impl Into<String>, _k: &Kit, size: ControlSize) -> Button {
    Button::new(label)
        .control_size(size)
        .skin(theme::danger_ghost_skin())
}

/// 设置页子导航按钮（高 36，选中 accent-soft，文本左对齐）。
pub fn nav_button(label: impl Into<String>, selected: bool, _k: &Kit) -> Button {
    let text_label = label.into();
    let shown = text_label.clone();
    Button::new(text_label)
        .control_size(ControlSize::ExtraLarge)
        .skin(theme::nav_skin(selected))
        .label_with(move |font, ink| text(shown.clone()).font(font).color(ink).grow(1.0))
}

/// 32×32 图标按钮（关闭 / 最小化 / 删除 / 移除），必须带可访问名称。
pub fn icon_button(icon: &'static Icon, label: impl Into<String>, _k: &Kit) -> IconButton {
    IconButton::new(icon)
        .label(label)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
}
