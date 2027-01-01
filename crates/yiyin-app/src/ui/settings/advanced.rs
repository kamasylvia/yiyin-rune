//! 设置页子页：高级（渲染/排障开关）。

use rune::{El, col, row, text};
use rune_kit::{Kit, Switch};

use crate::app::State;
use crate::theme;

fn gpu_accel_row(s: &State, k: &Kit) -> El {
    let switch = Switch::new(s.gpu_accel)
        .label("启用 GPU 加速")
        .hide_label()
        .on_toggle(|s: &mut State| s.toggle_gpu_accel())
        .build(k)
        .key("gpu-accel-switch");
    row()
        .key("gpu-accel-row")
        .w_full()
        .min_h(theme::ROW_H)
        .px(12.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .child(
            col()
                .key("gpu-accel-copy")
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text("GPU 加速")
                        .key("gpu-accel-label")
                        .font(theme::font(theme::BODY, 500.0))
                        .color(theme::text()),
                )
                .child(
                    text("使用 wgpu 合成主图与背景；默认关闭，失败时自动回退 CPU。")
                        .key("gpu-accel-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .wrap(),
                ),
        )
        .child(switch)
}

/// 高级设置子页。
pub fn advanced_page(s: &State, k: &Kit) -> El {
    col()
        .key("settings-advanced-page")
        .w_full()
        .gap(12.0)
        .child(
            col()
                .key("advanced-heading")
                .gap(2.0)
                .child(
                    text("高级")
                        .key("advanced-title")
                        .font(theme::font(theme::SECTION, 600.0))
                        .color(theme::text()),
                )
                .child(
                    text("影响渲染实现的选项；普通导出不需要修改。")
                        .key("advanced-desc")
                        .font(theme::font(theme::AUX, 400.0))
                        .color(theme::text_2())
                        .wrap(),
                ),
        )
        .child(
            col()
                .key("advanced-list")
                .w_full()
                .radius(theme::RADIUS_PANEL)
                .fill(theme::surface())
                .border(1.0, theme::border())
                .padding(6.0)
                .child(gpu_accel_row(s, k)),
        )
}
