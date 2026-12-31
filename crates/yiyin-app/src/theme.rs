//! 壹印设计 token：冷灰蓝工作台 + 唯一强调色 `#1C4E9A`。
//!
//! 颜色、字号、间距、圆角、窗口尺寸都集中在这里；界面组件只引用 token，不写魔法色值。

use rune::{Color, TextStyle, hex};
use rune_kit::{
    ButtonMetrics, ButtonSkin, ButtonVariant, BySize, Elevation, FieldMetrics, IconButtonMetrics,
    Kit, Radius, SwitchLook, SwitchMetrics,
};

/// 编译期字面量 `#rrggbb` 转颜色；非法字面量退化为透明（不 panic）。
fn h(value: &str) -> Color {
    hex(value).unwrap_or(Color::TRANSPARENT)
}

// ── 颜色 ───────────────────────────────────────────────────────────────
/// 画布背景。
pub fn bg() -> Color {
    h("#E7EAF3")
}
/// 面板 / 列表底。
pub fn surface() -> Color {
    h("#F7F9FC")
}
/// 输入 / 行底。
pub fn field() -> Color {
    h("#FCFDFF")
}
/// 主边框。
pub fn border() -> Color {
    h("#D2DAE8")
}
/// 轻边框。
pub fn border_subtle() -> Color {
    h("#DFE5F0")
}
/// 主文字。
pub fn text() -> Color {
    h("#0E223F")
}
/// 次要文字。
pub fn text_2() -> Color {
    h("#556273")
}
/// 弱文字。
pub fn text_3() -> Color {
    h("#7C889A")
}
/// 唯一强调色。
pub fn accent() -> Color {
    h("#1C4E9A")
}
/// 强调色 hover。
pub fn accent_hover() -> Color {
    h("#163F7E")
}
/// 强调色 pressed。
pub fn accent_pressed() -> Color {
    h("#123366")
}
/// 强调色浅底（选中 / focus 环 / 拖入高亮）。
pub fn accent_soft() -> Color {
    h("#E3EBF8")
}
/// 成功色。
pub fn success() -> Color {
    h("#2E7D52")
}
/// 危险色（错误文案 / 失败状态）。
pub fn danger() -> Color {
    h("#B23F3F")
}
/// 中性 hover 底。
pub fn hover() -> Color {
    h("#EDF1F7")
}
/// 中性 pressed 底。
pub fn pressed() -> Color {
    h("#E1E7F1")
}

// ── 尺寸 / 间距 / 圆角 ─────────────────────────────────────────────────
/// 默认与最小窗口宽。
pub const WINDOW_W: f32 = 900.0;
/// 默认与最小窗口高。
pub const WINDOW_H: f32 = 730.0;
/// Header 高。
pub const HEADER_H: f32 = 48.0;
/// Footer 高。
pub const FOOTER_H: f32 = 28.0;
/// Home 底部按钮行高。
pub const ACTION_ROW_H: f32 = 56.0;
/// Home 左参数栏宽。
pub const PARAM_W: f32 = 320.0;
/// 页面左右边距。
pub const PAGE_PX: f32 = 20.0;
/// 两栏间距。
pub const COLUMN_GAP: f32 = 16.0;
/// 设置页左子导航宽。
pub const SUBNAV_W: f32 = 164.0;
/// 设置列表行最小高度。
pub const ROW_H: f32 = 44.0;
/// 模板/参数对话框宽。
pub const DIALOG_W: f32 = 520.0;
/// 字体添加对话框宽。
pub const FONT_DIALOG_W: f32 = 400.0;
/// 对话框距窗口边缘的最小留白（避开 Header/Footer）。
pub const DIALOG_MARGIN: f32 = 56.0;
/// 按钮高（主按钮行）。
pub const BUTTON_H: f32 = 36.0;
/// 常规控件高。
pub const CONTROL_H: f32 = 32.0;
/// 控件圆角。
pub const RADIUS_CONTROL: f32 = 6.0;
/// 面板 / 输入圆角。
pub const RADIUS_PANEL: f32 = 8.0;

// ── 字号 ───────────────────────────────────────────────────────────────
/// 行内文本样式。
pub fn font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}
/// 指定字体族的文本样式（缺失字体回退系统 sans）。
pub fn font_family(size: f32, weight: f32, family: &str) -> TextStyle {
    TextStyle::new(size, weight).family(rune::Family::intern(family))
}
/// 页标题。
pub const PAGE_TITLE: f32 = 20.0;
/// 品牌名。
pub const BRAND: f32 = 15.0;
/// 区块标题。
pub const SECTION: f32 = 13.5;
/// 正文 / 控件。
pub const BODY: f32 = 13.0;
/// 辅助文字。
pub const AUX: f32 = 12.0;
/// Footer / 最小辅助字号。
pub const FOOTER: f32 = 11.0;

/// 构造浅色产品主题。
pub fn kit() -> Kit {
    let mut k = Kit::neutral(false);
    let c = &mut k.c;
    c.page = bg();
    c.bg_base = field();
    c.bg_deep = bg();
    c.layer_01 = surface();
    c.layer_02 = field();
    c.layer_03 = border_subtle();
    c.layer_04 = border();
    c.bg_button_neutral = field();
    c.bg_icon_button_contrast = accent();
    c.bg_accent = accent();
    c.bg_inverse = text();
    c.bg_contrast = text();
    c.submit_fg = Color::WHITE;
    c.submit_icon = Color::WHITE;
    c.submit_highlight = accent_hover();
    c.submit_hover = accent_hover();
    c.contrast_hover = accent_hover();
    c.contrast_pressed = accent_pressed();
    c.text_base = text();
    c.text_muted = text_2();
    c.text_faint = text_3();
    c.text_accent = accent();
    c.icon_base = text();
    c.icon_muted = text_2();
    c.icon_faint = text_3();
    c.icon_accent = accent();
    c.border_muted = border_subtle();
    c.border_base = border();
    c.border_strong = text_3();
    c.border_focus = accent();
    c.hover = hover();
    c.pressed = pressed();
    c.knob = Color::WHITE;
    c.knob_on = Color::WHITE;
    c.danger.bg = h("#FBECEC");
    c.danger.fg = danger();
    c.danger.border = h("#ECC7C7");
    c.danger.icon = danger();
    c.success.bg = h("#EAF4EE");
    c.success.fg = success();
    c.success.border = h("#BBDCC7");
    c.success.icon = success();
    c.warning.bg = h("#FFF4E5");
    c.warning.fg = h("#8A5A10");
    c.warning.border = h("#EED3A8");
    c.warning.icon = h("#8A5A10");
    k.radius = Radius {
        xs: 3.0,
        sm: 4.0,
        md: 6.0,
        lg: 8.0,
        xl: 10.0,
    };
    // 无渐变、无投影：输入框只用 1px 内嵌描边（inset ring）形成清晰边框。
    k.elevation = Elevation::default().with_input(vec![rune::Shadow {
        spread: 1.0,
        color: border(),
        inset: true,
        ..rune::Shadow::default()
    }]);
    // 控件高度对齐设计规格：常规 32 / 底部主操作 36。
    let bm = |height, padding_x, radius, icon| ButtonMetrics {
        height,
        padding_x,
        radius,
        icon,
    };
    k.metrics.button = Some(BySize {
        mini: bm(24.0, 8.0, 6.0, 12.0),
        small: bm(28.0, 10.0, 6.0, 14.0),
        regular: bm(CONTROL_H, 12.0, RADIUS_CONTROL, 16.0),
        large: bm(34.0, 14.0, RADIUS_CONTROL, 16.0),
        extra_large: bm(BUTTON_H, 18.0, RADIUS_PANEL, 16.0),
    });
    let ib = |size, radius, icon| IconButtonMetrics { size, radius, icon };
    k.metrics.icon_button = Some(BySize {
        mini: ib(24.0, 6.0, 12.0),
        small: ib(28.0, 6.0, 14.0),
        regular: ib(32.0, 6.0, 16.0),
        large: ib(36.0, 6.0, 18.0),
        extra_large: ib(36.0, 8.0, 18.0),
    });
    let sw = |track_width, track_height, knob_width, knob_height, inset| SwitchMetrics {
        track_width,
        track_height,
        knob_width,
        knob_height,
        inset,
    };
    k.metrics.switch = Some(BySize {
        mini: sw(34.0, 20.0, 16.0, 16.0, 2.0),
        small: sw(34.0, 20.0, 16.0, 16.0, 2.0),
        regular: sw(34.0, 20.0, 16.0, 16.0, 2.0),
        large: sw(34.0, 20.0, 16.0, 16.0, 2.0),
        extra_large: sw(34.0, 20.0, 16.0, 16.0, 2.0),
    });
    k.metrics.switch_look = Some(SwitchLook {
        sheen: false,
        knob_depth: false,
        track_border: 1.0,
        track_border_off: border(),
        track_border_on: accent(),
    });
    k.metrics.field = Some(FieldMetrics {
        height: CONTROL_H,
        large_height: CONTROL_H,
        padding_x: 9.0,
        radius: RADIUS_PANEL,
        focus_width: 1.0,
        focus_offset: -1.0,
    });
    k
}

/// 主按钮皮肤：纯色强调底、白字、无渐变/无阴影。
pub fn primary_skin() -> ButtonSkin {
    let mut skin = ButtonSkin::for_variant(&kit(), ButtonVariant::Submit);
    skin.fill = accent();
    skin.hover = accent_hover();
    skin.pressed = accent_pressed();
    skin.ink = Color::WHITE;
    skin.icon = Color::WHITE;
    skin.sheen = None;
    skin.shadows = Vec::new();
    skin.ring = None;
    skin.disabled_opacity = 0.45;
    skin
}

/// 危险浅底（删除/hover）。
pub fn danger_soft() -> Color {
    h("#FBECEC")
}

/// 设置页子导航项皮肤：选中 accent-soft + accent 文字，未选中透明底。
pub fn nav_skin(selected: bool) -> ButtonSkin {
    let mut skin = ButtonSkin::for_variant(&kit(), ButtonVariant::GhostMuted);
    skin.fill = if selected {
        accent_soft()
    } else {
        Color::TRANSPARENT
    };
    skin.hover = if selected { accent_soft() } else { hover() };
    skin.pressed = if selected { accent_soft() } else { pressed() };
    skin.ring = None;
    skin.ink = if selected { accent() } else { text_2() };
    skin.icon = if selected { accent() } else { text_2() };
    skin.sheen = None;
    skin.shadows = Vec::new();
    skin.disabled_opacity = 0.45;
    skin
}

/// 危险文本按钮皮肤（删除确认，不使用主强调实心）。
pub fn danger_ghost_skin() -> ButtonSkin {
    let mut skin = ButtonSkin::for_variant(&kit(), ButtonVariant::GhostMuted);
    skin.fill = Color::TRANSPARENT;
    skin.hover = danger_soft();
    skin.pressed = danger_soft();
    skin.ring = None;
    skin.ink = danger();
    skin.icon = danger();
    skin.sheen = None;
    skin.shadows = Vec::new();
    skin.disabled_opacity = 0.45;
    skin
}

/// 次要按钮皮肤：浅底 + 1px 边框、无渐变/无阴影。
pub fn secondary_skin(selected: bool) -> ButtonSkin {
    let mut skin = ButtonSkin::for_variant(&kit(), ButtonVariant::Outline);
    skin.fill = if selected { accent_soft() } else { surface() };
    skin.hover = if selected { accent_soft() } else { hover() };
    skin.pressed = if selected { accent_soft() } else { pressed() };
    skin.ring = Some((1.0, if selected { accent() } else { border() }));
    skin.ink = if selected { accent() } else { text() };
    skin.icon = if selected { accent() } else { text_2() };
    skin.sheen = None;
    skin.shadows = Vec::new();
    skin.disabled_opacity = 0.45;
    skin
}
