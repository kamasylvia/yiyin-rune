//! M1–M10 能力探针的主界面：自绘标题栏、输入框、ColorPicker、常用控件、拖放与文件对话框。

use std::path::PathBuf;

use gpui_kit::component::{
    ActiveTheme as _,
    WindowExt as _,
    accordion::Accordion,
    button::Button,
    color_picker::{ColorPicker, ColorPickerState},
    dialog::DialogEntrance,
    input::{Input, InputEvent, InputState},
    popover::Popover,
    select::{SearchableVec, Select, SelectState},
    slider::{Slider, SliderState},
    switch::Switch,
    tooltip::Tooltip,
    IndexPath,
};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::fonts::FontSetup;

/// 探针界面持有的状态与组件实体。
pub struct ProbeView {
    input: Entity<InputState>,
    submitted: Option<String>,
    slider: Entity<SliderState>,
    switch_on: bool,
    select: Entity<SelectState<SearchableVec<&'static str>>>,
    color: Entity<ColorPickerState>,
    dropped: Vec<PathBuf>,
    picked: Vec<PathBuf>,
    dialog_note: Option<String>,
    popover_open: bool,
    accordion_open: bool,
    fonts: FontSetup,
    _subscriptions: Vec<Subscription>,
}

const ACCENT: Hsla = hsla(0.58, 0.72, 0.55, 0.75);

fn hex_rgba(color: Hsla) -> (String, f32) {
    let rgba = Rgba::from(color);
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    (
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            byte(rgba.r),
            byte(rgba.g),
            byte(rgba.b),
            byte(rgba.a)
        ),
        rgba.a,
    )
}

fn status_node(id: &'static str, text: impl Into<SharedString>) -> impl IntoElement {
    let text: SharedString = text.into();
    let label = text.clone();
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Label)
        .aria_label(label.clone())
        .aria_value(label.clone())
        .text_size(px(13.))
        .child(text)
}

fn window_button(id: &'static str, label: &'static str, glyph: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(label)
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(hsla(0.0, 0.0, 1.0, 0.08))
        .hover(|style| style.bg(hsla(0.0, 0.0, 1.0, 0.16)))
        .child(glyph)
}

impl ProbeView {
    /// 构造界面状态与所有受控组件实体。
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        fonts: FontSetup,
        overlays: bool,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("输入 ASCII 或中文，然后回车")
        });
        let input_sub = cx.subscribe_in(&input, window, |this: &mut Self, input, event, _window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submitted = Some(input.read(cx).value().to_string());
                cx.notify();
            }
        });
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(40.0)
        });
        let select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["标准", "人像", "风光"]),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
            .searchable(false)
        });
        let color = cx.new(|cx| {
            let mut state = ColorPickerState::new(window, cx).default_value(ACCENT);
            if overlays {
                state.set_open(true, cx);
            }
            state
        });
        Self {
            input,
            submitted: None,
            slider,
            switch_on: true,
            select,
            color,
            dropped: Vec::new(),
            picked: Vec::new(),
            dialog_note: None,
            popover_open: overlays,
            accordion_open: true,
            fonts,
            _subscriptions: vec![input_sub],
        }
    }

    fn open_files(&mut self, cx: &mut Context<Self>) {
        let options = PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("选择多个文件".into()),
        };
        let receiver = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let result = receiver.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        this.picked = paths;
                        this.dialog_note = None;
                    }
                    Ok(Ok(None)) => {
                        this.dialog_note = Some("已取消打开文件对话框".to_owned());
                    }
                    Ok(Err(error)) => {
                        this.dialog_note = Some(format!("打开文件对话框失败：{error}"));
                    }
                    Err(_) => {
                        this.dialog_note = Some("打开文件对话框通道关闭".to_owned());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 产出当前状态的可比对 JSON，供 `tree-*.json` 的 state 段使用。
    pub fn state_json(&self, cx: &App) -> serde_json::Value {
        let input = self.input.read(cx).value().to_string();
        let slider = self.slider.read(cx).value().start();
        let select = self
            .select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default()
            .to_owned();
        let color = self.color.read(cx).value().unwrap_or(ACCENT);
        let (hex, alpha) = hex_rgba(color);
        serde_json::json!({
            "input_value": input,
            "submitted": self.submitted,
            "slider_value": slider,
            "switch_on": self.switch_on,
            "select_value": select,
            "color": hex,
            "color_alpha": alpha,
            "dropped": self.dropped.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "picked": self.picked.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "dialog_note": self.dialog_note,
            "popover_open": self.popover_open,
            "font_note": self.fonts.note,
            "font_chunfeng": self.fonts.chunfeng.to_string(),
            "font_fredericka": self.fonts.fredericka.to_string(),
        })
    }

    fn titlebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("titlebar")
            .debug_selector(|| "titlebar".into())
            .h(px(44.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(14.))
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.start_window_move();
            })
            .child(
                div()
                    .id("titlebar-title")
                    .debug_selector(|| "titlebar-title".into())
                    .text_size(px(15.))
                    .child("阴音 gpui 能力探针"),
            )
            .child(
                div()
                    .id("titlebar-actions")
                    .flex()
                    .gap(px(6.))
                    .child(
                        window_button("titlebar-minimize", "最小化", "-")
                            .on_click(cx.listener(|_, _, window, _| window.minimize_window())),
                    )
                    .child(
                        window_button("titlebar-close", "关闭", "x")
                            .on_click(cx.listener(|_, _, window, _| window.remove_window())),
                    ),
            )
    }

    fn font_sample(&self) -> impl IntoElement {
        div()
            .id("font-sample")
            .debug_selector(|| "font-sample".into())
            .font_family(self.fonts.chunfeng.clone())
            .text_size(px(24.))
            .child("ILCE-7M4 f/1.8 ISO100 春风楷")
    }

    fn left_column(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (hex, alpha) = hex_rgba(self.color.read(cx).value().unwrap_or(ACCENT));
        let slider_value = self.slider.read(cx).value().start();
        let select_value = self
            .select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        div()
            .id("column-left")
            .w(px(420.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .id("heading-left")
                    .text_size(px(18.))
                    .child("必打通的控件都在这里"),
            )
            .child(self.font_sample())
            .child(
                div()
                    .id("probe-input")
                    .debug_selector(|| "probe-input".into())
                    .w(px(340.))
                    .child(
                        Input::new(&self.input)
                            .id("probe-input-field")
                            .accessibility_id("probe-input-field")
                            .aria_label("文本输入")
                            .w_full(),
                    ),
            )
            .child(status_node(
                "probe-submitted",
                match &self.submitted {
                    Some(value) => format!("已提交：{value}"),
                    None => "尚未提交（回车提交）".to_owned(),
                },
            ))
            .child(
                div().flex().flex_row().gap(px(12.)).items_center().child(
                    ColorPicker::new(&self.color)
                        .accessibility_label("强调色 ColorPicker")
                        .label("颜色 ColorPicker"),
                ),
            )
            .child(status_node(
                "probe-color-value",
                format!("ColorPicker 当前颜色：{hex}（alpha={alpha:.2}）"),
            ))
            .child(
                div()
                    .id("probe-slider")
                    .debug_selector(|| "probe-slider".into())
                    .w(px(240.))
                    .child(
                        Slider::new(&self.slider)
                            .accessibility_label("曝光滑块")
                            .w_full(),
                    ),
            )
            .child(status_node(
                "probe-slider-value",
                format!("滑块值：{slider_value:.0}"),
            ))
            .child(
                div()
                    .id("probe-switch")
                    .debug_selector(|| "probe-switch".into())
                    .w(px(200.))
                    .child(
                        Switch::new("probe-switch-control")
                            .checked(self.switch_on)
                            .label("开关 Switch")
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                this.switch_on = *checked;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("probe-select")
                    .debug_selector(|| "probe-select".into())
                    .w(px(240.))
                    .child(
                        Select::new(&self.select)
                            .id("probe-select-control")
                            .accessibility_label("预设 Select")
                            .w_full(),
                    ),
            )
            .child(status_node("probe-select-value", format!("下拉当前值：{select_value}")))
            .child(
                div()
                    .id("probe-accordion")
                    .debug_selector(|| "probe-accordion".into())
                    .w_full()
                    .child(
                        Accordion::new("probe-accordion-control")
                            .item(|item| {
                                item.title("基础设置 Accordion")
                                    .open(self.accordion_open)
                                    .child("手风琴展开的内容：中文与 ASCII 混排 test 123")
                            })
                            .item(|item| {
                                item.title("高级设置 Accordion").open(false).child("高级设置内容")
                            })
                            .on_toggle_click(cx.listener(|this, open: &[usize], _, cx| {
                                this.accordion_open = open.contains(&0);
                                cx.notify();
                            })),
                    ),
            )
    }

    fn right_column(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dropped_summary = format!(
            "拖入的文件（{} 个）：{}",
            self.dropped.len(),
            self.dropped
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(" | ")
        );
        let picked_summary = match &self.dialog_note {
            Some(note) => note.clone(),
            None => format!(
                "对话框选中的文件（{} 个）：{}",
                self.picked.len(),
                self.picked
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" | ")
            ),
        };
        let tooltip_view = Tooltip::new("提示 Tooltip：中文说明").build(window, cx);
        div()
            .id("column-right")
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .id("heading-right")
                    .text_size(px(18.))
                    .child("拖拽与原生对话框"),
            )
            .child(
                div()
                    .id("drop-zone")
                    .debug_selector(|| "drop-zone".into())
                    .w_full()
                    .h(px(92.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(4.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary)
                    .aria_label("文件拖放区")
                    .child("把文件拖到这里")
                    .child("从文件管理器拖入，路径会列在下方")
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                        this.dropped = paths.paths().to_vec();
                        cx.notify();
                    })),
            )
            .child(status_node("probe-dropped-summary", dropped_summary))
            .child(
                div()
                    .id("probe-open-files")
                    .debug_selector(|| "probe-open-files".into())
                    .w(px(200.))
                    .child(
                        Button::new("probe-open-files-button")
                            .label("打开文件（多选）")
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                    ),
            )
            .child(status_node("probe-picked-summary", picked_summary))
            .child(status_node("probe-font-note", self.fonts.note.clone()))
            .child(
                div()
                    .id("overlay-triggers")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Popover::new("probe-popover")
                            .default_open(self.popover_open)
                            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                                this.popover_open = *open;
                                cx.notify();
                            }))
                            .trigger(Button::new("probe-popover-trigger").label("打开 Popover"))
                            .content(|_, _, _| {
                                div()
                                    .id("probe-popover-content")
                                    .debug_selector(|| "probe-popover-content".into())
                                    .child("Popover 内容：中文文案")
                            }),
                    )
                    .child(
                        div()
                            .id("probe-tooltip")
                            .debug_selector(|| "probe-tooltip".into())
                            .child(tooltip_view),
                    )
                    .child(
                        div()
                            .id("probe-dialog-trigger")
                            .debug_selector(|| "probe-dialog-trigger".into())
                            .child(
                                Button::new("probe-dialog-trigger-button")
                                    .label("打开 Dialog")
                                    .on_click(cx.listener(|_, _, window, cx| {
                                        window.open_dialog(cx, |dialog, _, _| {
                                            dialog
                                                .title("对话框 Dialog")
                                                .w(px(360.))
                                                .entrance(DialogEntrance::None)
                                                .child("对话框正文：中文 + ASCII 123")
                                        });
                                    })),
                            ),
                    ),
            )
    }
}

impl Render for ProbeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .flex()
            .flex_col()
            .child(self.titlebar(cx))
            .child(
                div()
                    .id("body")
                    .flex()
                    .flex_row()
                    .gap(px(16.))
                    .p(px(16.))
                    .flex_1()
                    .child(self.left_column(cx))
                    .child(self.right_column(window, cx)),
            )
    }
}
