//! 探针的界面层：自绘标题栏、左右两列正文、浮层挂载点，以及无头场景表。

use rune::{
    Cursor, Cx, El, Family, FileDialogOptions, TextStyle, Tx, col, el, row, text,
};
use rune_kit::{
    Accordion, AccordionItem, Button, ColorPicker, Dialog, Kit, Popover, Select, Slider, Switch,
    TextInput, Tooltip, root,
};

use crate::titlebar::titlebar;
use crate::{PRESETS, State};

/// 左侧列：中文标题、自定义字体混排行、单行输入框、ColorPicker、Slider、Switch、Select、Accordion。
fn left_column(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = &k.c;
    // `Family::Named` 只接受 `&'static str`，运行时注册的字体族通过 `Family::Sans`
    // 生效：`poll` 已用 `Tx::set_font_families` 把 `<loaded family>, Inter` 放进 sans 槽。
    let font_line = TextStyle::new(24.0, 600.0).family(Family::Sans);

    let title = text("必打通的控件都在这里")
        .key("heading-left")
        .font(k.ty.ui_medium)
        .color(t.text_base);

    let font_sample = text("ILCE-7M4 f/1.8 ISO100 春风楷")
        .key("font-sample")
        .font(font_line)
        .color(t.text_base);

    let input = TextInput::new(&s.input)
        .label("标签文本")
        .placeholder("输入 ASCII 或中文，然后回车")
        .width(Some(340.0))
        .on_edit(|s: &mut State| &mut s.input)
        .on_submit(|s: &mut State, _tx| s.submitted = Some(s.input.text.clone()))
        .build(k)
        .key("text-input");
    let submitted = text(match &s.submitted {
        Some(v) => format!("已提交：{v}"),
        None => "尚未提交（回车提交）".to_owned(),
    })
    .key("submitted")
    .role("status")
    .font(k.ty.small)
    .color(t.text_muted);

    let picker = ColorPicker::new(s.color)
        .label("强调色 ColorPicker")
        .size(240.0, 120.0)
        .hex_field(&s.hex_edit, |s: &mut State| &mut s.hex_edit)
        .on_change(|s: &mut State, hsv, _tx| {
            s.color = hsv;
            ColorPicker::sync_hex(&mut s.hex_edit, hsv);
        })
        .on_commit(|s: &mut State, hsv, _tx| s.color = hsv)
        .build(k)
        .key("color-picker");

    let slider = Slider::new("exposure-slider", s.slider)
        .range(0.0..=100.0)
        .step(1.0)
        .label("滑块 Slider")
        .value_text(format!("{:.0}", s.slider))
        .on_change(|s: &mut State, v, _done| s.slider = v)
        .build(k)
        .key("slider");

    let switch = Switch::new(s.switch_on)
        .label("开关 Switch")
        .on_toggle(|s: &mut State| s.switch_on = !s.switch_on)
        .build(k)
        .key("switch");

    let select = Select::new("preset-select", &PRESETS)
        .label("预设 Select")
        .placeholder("请选择预设")
        .current(s.preset.as_deref())
        .open(s.select_open)
        .on_toggle(|s: &mut State| s.select_open = !s.select_open)
        .on_close(|s: &mut State| s.select_open = false)
        .on_choose(|s: &mut State, v: &str, _tx| {
            s.preset = Some(v.to_owned());
            s.select_open = false;
        })
        .build(k, layer)
        .key("select");

    let accordion = Accordion::new()
        .item(
            AccordionItem::new("基础设置 Accordion")
                .expanded(s.accordion_first)
                .child(
                    text("手风琴展开的内容：中文与 ASCII 混排 test 123")
                        .key("accordion-first-body")
                        .font(k.ty.small)
                        .color(t.text_muted),
                )
                .on_toggle(|s: &mut State| s.accordion_first = !s.accordion_first),
        )
        .item(
            AccordionItem::new("高级设置 Accordion")
                .expanded(s.accordion_second)
                .child(
                    text("高级设置内容")
                        .key("accordion-second-body")
                        .font(k.ty.small)
                        .color(t.text_muted),
                )
                .on_toggle(|s: &mut State| s.accordion_second = !s.accordion_second),
        )
        .build(k)
        .key("accordion");

    col()
        .key("column-left")
        .w(430.0)
        .h_full()
        .gap(10.0)
        .child(title)
        .child(font_sample)
        .child(input)
        .child(submitted)
        .child(picker)
        .child(slider)
        .child(switch)
        .child(select)
        .child(accordion)
}

/// 右侧列：拖拽区、拖入路径列表、原生多选打开文件对话框、弹出层触发按钮与字体状态。
fn right_column(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = &k.c;
    let title = text("拖拽与原生对话框")
        .key("heading-right")
        .font(k.ty.ui_medium)
        .color(t.text_base);

    let drop_zone = col()
        .key("drop-zone")
        .w_full()
        .h(92.0)
        .center()
        .gap(4.0)
        .radius(10.0)
        .fill(t.layer_02)
        .border(1.5, t.border_strong)
        .child(
            text("把文件拖到这里")
                .key("drop-zone-title")
                .font(k.ty.ui_medium)
                .color(t.text_base),
        )
        .child(
            text("从文件管理器拖入，路径会列在下方")
                .key("drop-zone-hint")
                .font(k.ty.small)
                .color(t.text_muted),
        )
        .on_drop_files(|s: &mut State, files, _tx| {
            s.dropped.clear();
            s.dropped.extend(files.iter().cloned());
        });

    let dropped_summary = text(format!("拖入的文件（{} 个）", s.dropped.len()))
        .key("dropped-summary")
        .role("status")
        .font(k.ty.small)
        .color(t.text_muted);

    let mut dropped_list = col().key("dropped-list").w_full().gap(2.0);
    if s.dropped.is_empty() {
        dropped_list = dropped_list.child(
            text("（暂无拖入文件）")
                .key("dropped-empty")
                .font(k.ty.small)
                .color(t.text_faint),
        );
    } else {
        for (i, path) in s.dropped.iter().enumerate() {
            dropped_list = dropped_list.child(
                text(path.display().to_string())
                    .key(format!("dropped-path-{i}"))
                    .font(k.ty.mono)
                    .color(t.text_base)
                    .truncate(),
            );
        }
    }

    let open_button = el()
        .key("open-files")
        .role("button")
        .label("打开文件（多选）")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .px(14.0)
        .py(8.0)
        .radius(8.0)
        .fill(t.layer_02)
        .border(1.0, t.border_base)
        .hover(t.hover)
        .press(t.pressed)
        .child(
            text("打开文件（多选）")
                .font(k.ty.ui_medium)
                .color(t.text_base)
                .a11y_hidden(),
        )
        .on_press(|_s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "选择多个文件".to_owned(),
                ..Default::default()
            };
            tx.open_files(options, |s: &mut State, result, _tx| match result {
                Ok(Some(files)) => {
                    s.picked = files;
                    s.dialog_note = None;
                }
                Ok(None) => s.dialog_note = Some("已取消打开文件对话框".to_owned()),
                Err(e) => s.dialog_note = Some(format!("打开文件对话框失败：{e}")),
            });
        });

    let picked_summary = text(if let Some(note) = &s.dialog_note {
        note.clone()
    } else {
        format!("对话框选中的文件（{} 个）", s.picked.len())
    })
    .key("picked-summary")
    .role("status")
    .font(k.ty.small)
    .color(t.text_muted);

    let mut picked_list = col().key("picked-list").w_full().gap(2.0);
    if s.picked.is_empty() {
        picked_list = picked_list.child(
            text("（暂无对话框结果）")
                .key("picked-empty")
                .font(k.ty.small)
                .color(t.text_faint),
        );
    } else {
        for (i, path) in s.picked.iter().enumerate() {
            picked_list = picked_list.child(
                text(path.display().to_string())
                    .key(format!("picked-path-{i}"))
                    .font(k.ty.mono)
                    .color(t.text_base)
                    .truncate(),
            );
        }
    }

    // —— 三个浮层控件：Popover / Tooltip / Dialog（Dialog 为非模态，快照里不遮挡/不裁剪其他控件）——
    // Popover/Tooltip 的返回元素就是锚点（键 `{key}-trigger`），不能再改 key，否则浮层找不到锚点。
    let popover_trigger = Popover::new("probe-popover")
        .trigger(text("打开 Popover").font(k.ty.ui_medium).color(t.text_base))
        .title("弹出层 Popover")
        .description("这是 Popover 的描述")
        .child(
            text("Popover 内容：中文文案")
                .key("popover-body")
                .font(k.ty.small)
                .color(t.text_base),
        )
        .open(s.popover_open)
        .on_close(|s: &mut State| s.popover_open = false)
        .build(k, layer)
        .role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.popover_open = !s.popover_open);

    let tooltip_trigger = Tooltip::new("probe-tooltip")
        .trigger(text("悬停显示 Tooltip").font(k.ty.ui_medium).color(t.text_base))
        .text(k, "提示 Tooltip：中文说明")
        .open(s.tooltip_open)
        .build(k, layer)
        .role("button")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut State| s.tooltip_open = !s.tooltip_open);

    Dialog::new("probe-dialog", "对话框 Dialog")
        .description("非模态对话框，用于验证 rune-kit Dialog 可用")
        .modal(false)
        .width(360.0)
        .fit()
        .open(s.dialog_open)
        .on_close(|s: &mut State| s.dialog_open = false)
        .child(
            text("对话框正文：中文 + ASCII 123")
                .key("dialog-body")
                .font(k.ty.body)
                .color(t.text_base),
        )
        .build(k, layer);

    let dialog_trigger = Button::new("打开 Dialog")
        .on_press(|s: &mut State| s.dialog_open = true)
        .build(k)
        .key("dialog-trigger");

    let font_note = text(if s.font_note.is_empty() {
        "字体尚未加载".to_owned()
    } else {
        s.font_note.clone()
    })
    .key("font-note")
    .role("status")
    .font(k.ty.small)
    .color(t.text_muted)
    .wrap();

    let overlay_row = row()
        .key("overlay-triggers")
        .w_full()
        .gap(12.0)
        .center_y()
        .child(popover_trigger)
        .child(tooltip_trigger)
        .child(dialog_trigger);

    col()
        .key("column-right")
        .w(400.0)
        .h_full()
        .gap(10.0)
        .child(title)
        .child(drop_zone)
        .child(dropped_summary)
        .child(dropped_list)
        .child(open_button)
        .child(picked_summary)
        .child(picked_list)
        .child(overlay_row)
        .child(font_note)
}

/// 视图函数：标题栏 + 左右两列正文 + 浮层挂载点。
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let k = Kit::neutral(dark);
    let mut layer: Vec<El> = Vec::new();
    let body = row()
        .key("body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(16.0)
        .fill(k.c.page)
        .child(left_column(s, &k, &mut layer))
        .child(right_column(s, &k, &mut layer));
    let page = col()
        .key("page")
        .w_full()
        .h_full()
        .fill(k.c.page)
        .child(titlebar(&k.c))
        .child(body);
    root(page, layer)
}

/// 默认场景（浅色/深色由 `--theme` 切换），以及分别打开 Popover、Tooltip、Dialog 的
/// 独立场景（供 M10 逐个目检），外加一个三者同时打开的 `overlays` 场景。
pub(crate) const SCENES: &[(&str, fn(&mut State))] = &[
    ("default", |_s| {}),
    ("popover", |s| s.popover_open = true),
    ("tooltip", |s| s.tooltip_open = true),
    ("dialog", |s| s.dialog_open = true),
    (
        "overlays",
        |s| {
            s.dialog_open = true;
            s.popover_open = true;
            s.tooltip_open = true;
        },
    ),
];
