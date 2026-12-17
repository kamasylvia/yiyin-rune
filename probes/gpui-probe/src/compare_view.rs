//! 两个框架同屏对比用的 gpui 画面：900×730，白色画布，四张图、六行字体、一行控件。

use std::sync::Arc;

use gpui_kit::component::{
    button::Button,
    input::{Input, InputState},
    select::{SearchableVec, Select, SelectState},
    slider::{Slider, SliderState},
    switch::Switch,
    IndexPath,
};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::fonts::FontSetup;
use crate::images::{CompareImages, fitted_image};

/// 对比屏在 gpui 侧的视图。
pub struct CompareView {
    images: CompareImages,
    fonts: FontSetup,
    slider: Entity<SliderState>,
    select: Entity<SelectState<SearchableVec<&'static str>>>,
    input: Entity<InputState>,
}

impl CompareView {
    /// 新建对比屏状态；图片与字体已在进入前准备好。
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        images: CompareImages,
        fonts: FontSetup,
    ) -> Self {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .default_value(40.0)
        });
        let select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["JPEG"]),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
            .searchable(false)
        });
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("ISO 100"));
        Self {
            images,
            fonts,
            slider,
            select,
            input,
        }
    }

    fn titlebar(&self) -> impl IntoElement {
        div()
            .id("titlebar")
            .debug_selector(|| "titlebar".into())
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(900.))
            .h(px(40.))
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .child(
                div()
                    .id("titlebar-title")
                    .debug_selector(|| "titlebar-title".into())
                    .text_size(px(18.))
                    .child("壹印"),
            )
            .child(
                div()
                    .id("titlebar-actions")
                    .flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("titlebar-minimize")
                            .debug_selector(|| "titlebar-minimize".into())
                            .role(Role::Button)
                            .aria_label("最小化")
                            .w(px(26.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child("-"),
                    )
                    .child(
                        div()
                            .id("titlebar-close")
                            .debug_selector(|| "titlebar-close".into())
                            .role(Role::Button)
                            .aria_label("关闭")
                            .w(px(26.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child("x"),
                    ),
            )
    }

    fn image_region(
        &self,
        id: &'static str,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        image: Arc<RenderImage>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .child(fitted_image(image))
    }

    fn font_row(
        &self,
        id: &'static str,
        top: f32,
        size: f32,
        height: f32,
        family: Option<&SharedString>,
        text: &'static str,
    ) -> Stateful<Div> {
        let mut row = div()
            .id(id)
            .debug_selector(move || id.to_string())
            .absolute()
            .left(px(500.))
            .top(px(top))
            .w(px(376.))
            .h(px(height))
            .text_size(px(size))
            .child(text);
        if let Some(family) = family {
            row = row.font_family(family.clone());
        }
        row
    }

    fn images_and_text(&self) -> Vec<AnyElement> {
        let mut out: Vec<AnyElement> = Vec::new();
        out.push(
            self.image_region(
                "img-sonoma-16",
                24.,
                64.,
                376.,
                376.,
                Arc::clone(&self.images.sonoma),
            )
            .into_any_element(),
        );
        out.push(
            self.image_region(
                "img-sonoma-32",
                24.,
                456.,
                188.,
                188.,
                Arc::clone(&self.images.sonoma),
            )
            .into_any_element(),
        );
        out.push(
            self.image_region(
                "img-native",
                232.,
                456.,
                240.,
                160.,
                Arc::clone(&self.images.native),
            )
            .into_any_element(),
        );
        out.push(
            self.image_region(
                "img-preview",
                424.,
                64.,
                357.,
                357.,
                Arc::clone(&self.images.preview),
            )
            .into_any_element(),
        );

        out.push(
            self.font_row("font-row-1", 440., 16., 22., None, "中文界面 默认 Aa 123")
                .into_any_element(),
        );
        let pingfang = SharedString::from("PingFang SC");
        out.push(
            self.font_row(
                "font-row-2",
                466.,
                16.,
                22.,
                Some(&pingfang),
                "中文界面 PingFang SC 冬天的雪",
            )
            .into_any_element(),
        );
        out.push(
            self.font_row(
                "font-row-3",
                492.,
                16.,
                22.,
                Some(&self.fonts.chunfeng),
                "中文界面 春风楷 ILCE-7M4 f/1.8 ISO100",
            )
            .into_any_element(),
        );
        out.push(
            self.font_row(
                "font-row-4",
                518.,
                16.,
                22.,
                Some(&self.fonts.fredericka),
                "ILCE-7M4 f/1.8 ISO100 1/125",
            )
            .into_any_element(),
        );
        let menlo = SharedString::from("Menlo");
        out.push(
            self.font_row(
                "font-row-5",
                544.,
                16.,
                22.,
                Some(&menlo),
                "Menlo 0123456789 f/1.8",
            )
            .into_any_element(),
        );
        out.push(
            self.font_row(
                "font-row-6",
                570.,
                28.,
                34.,
                None,
                "壹印 印框 冬天的雪",
            )
            .into_any_element(),
        );
        out
    }

    fn controls(&self) -> Vec<AnyElement> {
        vec![
            div()
                .id("control-slider")
                .debug_selector(|| "control-slider".into())
                .absolute()
                .left(px(24.))
                .top(px(640.))
                .w(px(176.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(Slider::new(&self.slider).w_full())
                .into_any_element(),
            div()
                .id("control-switch")
                .debug_selector(|| "control-switch".into())
                .absolute()
                .left(px(240.))
                .top(px(640.))
                .w(px(60.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(Switch::new("compare-switch").checked(true))
                .into_any_element(),
            div()
                .id("control-select")
                .debug_selector(|| "control-select".into())
                .absolute()
                .left(px(320.))
                .top(px(640.))
                .w(px(76.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(
                    Select::new(&self.select)
                        .id("compare-select")
                        .accessibility_label("格式")
                        .w_full(),
                )
                .into_any_element(),
            div()
                .id("control-input")
                .debug_selector(|| "control-input".into())
                .absolute()
                .left(px(400.))
                .top(px(640.))
                .w(px(200.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(Input::new(&self.input).aria_label("ISO 100").w_full())
                .into_any_element(),
            div()
                .id("control-button")
                .debug_selector(|| "control-button".into())
                .absolute()
                .left(px(640.))
                .top(px(640.))
                .w(px(80.))
                .h(px(32.))
                .flex()
                .items_center()
                .child(
                    Button::new("compare-export")
                        .label("导出")
                        .w_full(),
                )
                .into_any_element(),
        ]
    }
}

impl Render for CompareView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut children = vec![self.titlebar().into_any_element()];
        children.extend(self.images_and_text());
        children.extend(self.controls());
        div()
            .id("compare-root")
            .debug_selector(|| "compare-root".into())
            .size_full()
            .bg(white())
            .text_color(black())
            .relative()
            .children(children)
    }
}
