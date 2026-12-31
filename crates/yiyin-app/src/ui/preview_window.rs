//! 独立预览弹窗：rune `SharedWindowSpec` 副窗口，共享主窗口的 `State`。
//! 主窗口点选图片行后由 `Tx::open_shared_window` 打开；窗口内容随预览像素/加载/错误状态更新。
//! 头部是自绘标题栏（`Titlebar::new` + `cx.chrome_insets()`）：交通灯由系统画在左侧，
//! 标题文字按 insets 让位，头部整行可拖动窗口。

use rune::{Chrome, Cx, El, SharedWindowSpec, SurfaceFit, Titlebar, Tx, col, el, row, text};

use crate::app::State;
use crate::model::display_name;
use crate::theme;

/// 副窗口 key（headless `--window` 用）。
pub const PREVIEW_WINDOW_KEY: &str = "yiyin-preview";
/// 窗口标题。
const PREVIEW_WINDOW_TITLE: &str = "壹印 · 图片预览";
const WIDTH: f32 = 960.0;
const HEIGHT: f32 = 780.0;
/// 自绘标题栏高度（与主窗口 Header 48 接近，44 与紧凑标题栏一致）。
const TITLEBAR_H: f32 = 44.0;

/// 预览弹窗规格：独立原生窗口（可缩放），居中打开；自定义标题栏避开交通灯；
/// 窗口关闭即清掉预览选中态。
pub fn spec() -> SharedWindowSpec<State> {
    SharedWindowSpec::new(
        PREVIEW_WINDOW_KEY,
        PREVIEW_WINDOW_TITLE,
        (WIDTH, HEIGHT),
        view,
    )
    .min_size((480.0, 360.0))
    .centered()
    .titlebar(Titlebar::new(TITLEBAR_H))
    .chrome(Chrome {
        full_size_content: true,
        traffic_lights: None,
        drag_regions: true,
    })
    .on_close(|s: &mut State, _tx: &mut Tx| {
        s.preview_window = None;
        s.preview_path = None;
    })
}

fn message(key: &'static str, message: &str, color: rune::Color) -> El {
    el().key(key).w_full().grow(1.0).min_h(0.0).center().child(
        text(message)
            .key("preview-window-message-text")
            .font(theme::font(theme::BODY, 400.0))
            .color(color)
            .wrap(),
    )
}

/// 预览弹窗视图。
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let insets = cx.chrome_insets();
    let name = s
        .preview_path
        .as_deref()
        .map(display_name)
        .unwrap_or_default();
    let titlebar_h = insets.height.max(TITLEBAR_H);
    let header = row()
        .key("preview-window-head")
        .w_full()
        .h(titlebar_h)
        .pl(insets.leading + 12.0)
        .pr(insets.trailing + 12.0)
        .gap(8.0)
        .center()
        .window_drag()
        .child(
            text("预览")
                .key("preview-window-title")
                .font(theme::font(theme::SECTION, 600.0))
                .color(theme::text()),
        )
        .child(
            text(name)
                .key("preview-window-name")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2())
                .truncate()
                .min_w(0.0),
        );
    let body = if s.preview_loading {
        message("preview-window-loading", "正在生成预览…", theme::text_2())
    } else if let Some(error) = &s.preview_error {
        message("preview-window-error", error, theme::danger())
    } else if let Some(pixels) = &s.preview_pixels {
        el().key("preview-window-image")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .radius(theme::RADIUS_PANEL)
            .pixels_fit(pixels, SurfaceFit::Fit)
    } else {
        message("preview-window-loading", "正在生成预览…", theme::text_2())
    };
    col()
        .key("preview-window-root")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .child(header)
        .child(
            col()
                .key("preview-window-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(10.0)
                .child(body)
                .child(
                    text("在首页继续点击其他图片行或「预览」可切换；关闭本窗口收起预览")
                        .key("preview-window-hint")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_3()),
                ),
        )
}
