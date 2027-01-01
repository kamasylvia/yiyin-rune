//! Home 左参数栏（320px，可纵向滚动）：输出 / 画面两组，共 10 个参数行（含字体）。

use rune::{El, FileDialogOptions, ScrollSpec, Tx, col, row, text};
use rune_kit::{ControlSize, Kit, Select, SelectAppearance, Slider, Switch, TextInput};

use crate::app::{State, to_f32};
use crate::settings_model::DEFAULT_FONT;
use crate::theme;
use crate::ui::font_picker::{self, FontPickerSpec};
use crate::ui::widgets;
use framing_core::pipeline::OutputFormat;

const LABEL_W: f32 = 76.0;

fn label_el(key: &'static str, label: &'static str) -> El {
    text(label)
        .key(key)
        .w(LABEL_W)
        .font(theme::font(theme::BODY, 400.0))
        .color(theme::text_2())
        .truncate()
}

fn error_el(key: &'static str, message: Option<&str>) -> Option<El> {
    let message = message?;
    Some(
        row()
            .key(format!("{key}-row"))
            .w_full()
            .gap(8.0)
            .child(rune::el().w(LABEL_W))
            .child(
                text(message)
                    .key(key)
                    .role("alert")
                    .font(theme::font(theme::AUX, 400.0))
                    .color(theme::danger())
                    .truncate()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0),
            ),
    )
}

fn control_row(key: &'static str, label_key: &'static str, label: &'static str, control: El) -> El {
    row()
        .key(key)
        .w_full()
        .gap(8.0)
        .center_y()
        .child(label_el(label_key, label))
        .child(control)
}

fn grow_col(key: &'static str, child: El) -> El {
    col().key(key).grow(1.0).shrink().min_w(0.0).child(child)
}

/// 输出目录：路径输入 + 原生目录选择（Home 唯一输入输出目录的地方）。
fn output_row(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.output_edit)
        .label("输出目录")
        .placeholder("选择输出目录")
        .width(None)
        .on_edit(|s: &mut State| &mut s.output_edit)
        .on_change(|s: &mut State, _tx| {
            s.export_note.clear();
            s.export_note_is_error = false;
        })
        .on_submit(|s: &mut State, _tx| s.commit_output_input())
        .on_blur(|s: &mut State, _tx| s.commit_output_input())
        .invalid(s.output_error().is_some())
        .build(k)
        .key("output-input")
        .grow(1.0)
        .shrink()
        .min_w(0.0);
    let pick = widgets::secondary_button("选择", k, ControlSize::Regular)
        .on_press(|_s: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions {
                title: "选择输出目录".to_string(),
                ..Default::default()
            };
            tx.open_folder(options, |s: &mut State, result, _tx| match result {
                Ok(Some(path)) => s.set_output_dir(&path),
                Ok(None) => {}
                Err(error) => {
                    s.export_note = format!("选择输出目录失败：{error}");
                    s.export_note_is_error = true;
                }
            });
        })
        .build(k)
        .key("pick-output");
    let line = row()
        .key("output-line")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .child(input)
        .child(pick);
    let error = s.output_error();
    let mut block = col().key("output-row").w_full().gap(3.0).child(control_row(
        "output-field",
        "output-label",
        "输出目录",
        line,
    ));
    if let Some(err) = error_el("output-error", error.as_deref()) {
        block = block.child(err);
    }
    block
}

/// 输出格式：JPEG / WebP / HEIC（Field 外观 Select）。
fn format_row(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let options = ["JPEG", "WebP", "HEIC"];
    let current = match s.format {
        OutputFormat::Jpeg => "JPEG",
        OutputFormat::Webp => "WebP",
        OutputFormat::Heic => "HEIC",
    };
    let select = Select::new("format-select", &options)
        .label("输出格式")
        .placeholder("选择输出格式")
        .current(Some(current))
        .open(s.format_open)
        .on_toggle(|s: &mut State| s.format_open = !s.format_open)
        .on_close(|s: &mut State| s.format_open = false)
        .on_choose(|s: &mut State, label: &str, _tx| s.choose_format(label))
        .appearance(SelectAppearance::Field)
        .fill()
        .build(k, layer);
    control_row(
        "format-row",
        "format-label",
        "输出格式",
        grow_col("format-control", select),
    )
}

/// 同名输出文件处理：跳过 / 重命名 / 覆盖。
fn output_conflict_row(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let options = ["跳过", "重命名", "覆盖"];
    let select = Select::new("output-conflict-select", &options)
        .label("同名文件")
        .placeholder("选择同名文件处理方式")
        .current(Some(s.conflict.label()))
        .open(s.conflict_open)
        .on_toggle(|s: &mut State| s.conflict_open = !s.conflict_open)
        .on_close(|s: &mut State| s.conflict_open = false)
        .on_choose(|s: &mut State, label: &str, _tx| s.choose_output_conflict(label))
        .appearance(SelectAppearance::Field)
        .fill()
        .build(k, layer);
    control_row(
        "output-conflict-row",
        "output-conflict-label",
        "同名文件",
        grow_col("output-conflict-control", select),
    )
}

/// 输出质量：1–100 整数数值框（失焦 / 回车校验）。
fn quality_row(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.quality_edit)
        .label("输出质量")
        .placeholder("1–100")
        .width(Some(64.0))
        .on_edit(|s: &mut State| &mut s.quality_edit)
        .on_submit(|s: &mut State, _tx| s.commit_quality_input())
        .on_blur(|s: &mut State, _tx| s.commit_quality_input())
        .invalid(s.quality_error.is_some())
        .build(k)
        .key("quality-input");
    let line = row()
        .key("quality-line")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .child(input)
        .child(
            text("1–100")
                .key("quality-range")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3()),
        );
    let mut block = col()
        .key("quality-row")
        .w_full()
        .gap(3.0)
        .child(control_row(
            "quality-field",
            "quality-label",
            "输出质量",
            line,
        ));
    if let Some(err) = error_el("quality-error", s.quality_error.as_deref()) {
        block = block.child(err);
    }
    block
}

/// 输出限制方式：按质量 / 按文件大小二选一（开启后隐藏质量行，只按大小上限编码）。
/// 压缩模式下拉：输出质量 / 最大体积 / 无损（仅 WebP、HEIC 有无损）。
fn compression_mode_row(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let all = ["输出质量", "最大体积", "无损"];
    let options: Vec<&str> = all
        .iter()
        .copied()
        .filter(|label| *label != "无损" || s.format.supports_lossless())
        .collect();
    let current = if s.lossless {
        "无损"
    } else if s.size_limit {
        "最大体积"
    } else {
        "输出质量"
    };
    let select = Select::new("compression-mode-select", &options)
        .label("压缩模式")
        .placeholder("选择压缩模式")
        .current(Some(current))
        .open(s.mode_open)
        .on_toggle(|s: &mut State| s.mode_open = !s.mode_open)
        .on_close(|s: &mut State| s.mode_open = false)
        .on_choose(|s: &mut State, label: &str, _tx| s.choose_compression_mode(label))
        .appearance(SelectAppearance::Field)
        .fill()
        .build(k, layer);
    control_row(
        "compression-mode-row",
        "compression-mode-label",
        "压缩模式",
        grow_col("compression-mode-control", select),
    )
}

/// 无损模式的说明行（无额外选项）。
fn lossless_note() -> El {
    text("不做有损压缩；输出固定为 8 位（16 位输入也会转为 8 位）")
        .key("lossless-note")
        .font(theme::font(theme::AUX, 400.0))
        .color(theme::text_2())
        .wrap()
}

/// 输出大小上限：不大于 [X] MB（开启「限制输出大小」时替代质量行）。
fn max_size_row(s: &State, k: &Kit) -> El {
    let input = TextInput::new(&s.max_size_edit)
        .label("输出大小上限")
        .placeholder("0.1–1000")
        .width(Some(64.0))
        .on_edit(|s: &mut State| &mut s.max_size_edit)
        .on_submit(|s: &mut State, _tx| s.commit_max_size_input())
        .on_blur(|s: &mut State, _tx| s.commit_max_size_input())
        .invalid(s.max_size_error.is_some())
        .build(k)
        .key("max-size-input");
    let line = row()
        .key("max-size-line")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .child(
            text("不大于")
                .key("max-size-prefix")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2()),
        )
        .child(input)
        .child(
            text("MB")
                .key("max-size-unit")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2()),
        );
    let mut block = col()
        .key("max-size-row")
        .w_full()
        .gap(3.0)
        .child(control_row(
            "max-size-field",
            "max-size-label",
            "输出大小",
            line,
        ));
    if let Some(err) = error_el("max-size-error", s.max_size_error.as_deref()) {
        block = block.child(err);
    }
    block
}

/// 圆角 / 阴影行：启用开关 + 0–50 步长 0.5 滑块 + 数值框。
fn shape_row(
    _s: &State,
    k: &Kit,
    kind: &'static str,
    show: bool,
    value: f64,
    edit: &rune::TextEdit,
    error: Option<&str>,
) -> El {
    let label = if kind == "radius" {
        "圆角大小"
    } else {
        "阴影大小"
    };
    let input_key = if kind == "radius" {
        "radius-input"
    } else {
        "shadow-input"
    };
    let error_key = if kind == "radius" {
        "radius-error"
    } else {
        "shadow-error"
    };
    let switch_key = if kind == "radius" {
        "radius-show-switch"
    } else {
        "shadow-show-switch"
    };
    let slider_key = if kind == "radius" {
        "radius-slider"
    } else {
        "shadow-slider"
    };
    let toggle: fn(&mut State) = if kind == "radius" {
        State::toggle_radius_show
    } else {
        State::toggle_shadow_show
    };
    let on_change: fn(&mut State, f32, bool) = if kind == "radius" {
        State::set_radius_with_done
    } else {
        State::set_shadow_with_done
    };
    let commit: fn(&mut State, &mut Tx) = if kind == "radius" {
        |s, _| s.commit_radius_input()
    } else {
        |s, _| s.commit_shadow_input()
    };
    let switch = Switch::new(show)
        .label(format!("启用{label}"))
        .hide_label()
        .on_toggle(toggle)
        .build(k)
        .key(switch_key);
    let slider = Slider::new(slider_key, to_f32(value))
        .range(0.0..=50.0)
        .step(0.5)
        .label(label)
        .hide_label()
        .disabled(!show)
        .width(120.0)
        .on_change(on_change)
        .build(k)
        .key(slider_key);
    let input = TextInput::new(edit)
        .label(format!("{label}数值"))
        .placeholder(label)
        .width(Some(52.0))
        .disabled(!show)
        .on_edit(move |s: &mut State| {
            if kind == "radius" {
                &mut s.radius_edit
            } else {
                &mut s.shadow_edit
            }
        })
        .on_submit(commit)
        .on_blur(commit)
        .invalid(error.is_some())
        .build(k)
        .key(input_key);
    let line = row()
        .key(format!("{kind}-line"))
        .w_full()
        .gap(6.0)
        .center_y()
        .child(label_el(
            if kind == "radius" {
                "radius-label-visible"
            } else {
                "shadow-label-visible"
            },
            label,
        ))
        .child(switch)
        .child(slider)
        .child(input);
    let mut block = col()
        .key(format!("{kind}-row"))
        .w_full()
        .gap(3.0)
        .child(line);
    if let Some(err) = error_el(error_key, error) {
        block = block.child(err);
    }
    block
}

/// 背景模糊：0–100 步长 1 滑块 + 数值框 + `%`。
fn blur_row(s: &State, k: &Kit) -> El {
    let slider = Slider::new("blur-slider", to_f32(s.bg_blur))
        .range(0.0..=100.0)
        .step(1.0)
        .label("背景模糊")
        .hide_label()
        .width(150.0)
        .on_change(|s: &mut State, value, done| s.set_bg_blur_with_done(value, done))
        .build(k)
        .key("blur-slider");
    let input = TextInput::new(&s.blur_edit)
        .label("背景模糊数值")
        .placeholder("0–100")
        .width(Some(44.0))
        .on_edit(|s: &mut State| &mut s.blur_edit)
        .on_submit(|s: &mut State, _tx| s.commit_blur_input())
        .on_blur(|s: &mut State, _tx| s.commit_blur_input())
        .invalid(s.blur_error.is_some())
        .build(k)
        .key("blur-input");
    let line = row()
        .key("blur-line")
        .w_full()
        .gap(6.0)
        .center_y()
        .child(label_el("blur-label-visible", "背景模糊"))
        .child(slider)
        .child(input)
        .child(
            text("%")
                .key("blur-percent")
                .font(theme::font(theme::BODY, 400.0))
                .color(theme::text_2()),
        );
    let mut block = col().key("blur-row").w_full().gap(3.0).child(line);
    if let Some(err) = error_el("blur-error", s.blur_error.as_deref()) {
        block = block.child(err);
    }
    block
}

fn swatch_color(text: &str) -> rune::Color {
    match framing_core::render::bg::parse_color(text.trim()) {
        Ok([r, g, b]) => rune::Color::srgb_u8(r, g, b),
        Err(_) => theme::border_subtle(),
    }
}

/// 纯色背景：开关 +（开启时）色块 + 颜色输入。
fn solid_row(s: &State, k: &Kit) -> El {
    let color_error = s.color_error();
    let switch = Switch::new(s.solid_bg)
        .label("启用纯色背景")
        .hide_label()
        .on_toggle(|s: &mut State| s.toggle_solid_bg())
        .build(k)
        .key("solid-switch");
    let mut line = row()
        .key("solid-line")
        .w_full()
        .gap(6.0)
        .center_y()
        .child(label_el("solid-label-visible", "纯色背景"))
        .child(switch);
    if s.solid_bg {
        let swatch = rune::el()
            .key("color-swatch")
            .size(20.0, 20.0)
            .radius(5.0)
            .fill(swatch_color(&s.color_edit.text))
            .border(1.0, theme::border())
            .a11y_hidden();
        let input = TextInput::new(&s.color_edit)
            .label("纯色背景颜色")
            .placeholder("#fff")
            .width(None)
            .on_edit(|s: &mut State| &mut s.color_edit)
            .on_change(|s: &mut State, _tx| s.color_changed())
            .invalid(color_error.is_some())
            .build(k)
            .key("color-input")
            .grow(1.0)
            .shrink()
            .min_w(0.0);
        line = line.child(swatch).child(input);
    }
    let mut block = col().key("solid-row").w_full().gap(3.0).child(line);
    if let Some(err) = error_el("color-error", color_error.as_deref()) {
        block = block.child(err);
    }
    block
}

/// wgpu GPU 合成开关。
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
        .gap(6.0)
        .center_y()
        .child(label_el("gpu-accel-label", "GPU 加速"))
        .child(switch)
}

/// 字体：可搜索下拉（内置 / 用户 / 全部系统族），选中即写 `options.font` 并刷新预览。
fn font_row(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let combo = font_picker::build(
        s,
        k,
        layer,
        &FontPickerSpec {
            key: "home-font",
            label: "字体",
            follow_default: false,
            current: &s.config.options.font,
            state: &s.font_combo,
            access: |s| &mut s.font_combo,
            on_choose: |s, family| s.choose_home_font(family.unwrap_or(DEFAULT_FONT)),
        },
    );
    let mut block = col()
        .key("home-font-row")
        .w_full()
        .gap(3.0)
        .child(control_row(
            "home-font-field",
            "home-font-label",
            "字体",
            grow_col("home-font-control", combo),
        ));
    if s.system_fonts.is_none() {
        block = block.child(
            text("系统字体扫描中…")
                .key("home-font-scanning")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_3()),
        );
    }
    block
}

fn section(key: &'static str, title: &'static str) -> El {
    text(title)
        .key(key)
        .font(theme::font(theme::SECTION, 600.0))
        .color(theme::text_2())
}

/// 左参数栏：固定 320px，内部可纵向滚动。
pub fn params_column(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let output_section = col()
        .key("params-output-section")
        .w_full()
        .gap(8.0)
        .child(section("params-output-title", "输出"))
        .child(output_row(s, k))
        .child(format_row(s, k, layer))
        .child(output_conflict_row(s, k, layer))
        .child(compression_mode_row(s, k, layer))
        .child(if s.lossless {
            lossless_note()
        } else if s.size_limit {
            max_size_row(s, k)
        } else {
            quality_row(s, k)
        });
    let picture_section = col()
        .key("params-picture-section")
        .w_full()
        .gap(8.0)
        .child(section("params-picture-title", "画面"))
        .child(shape_row(
            s,
            k,
            "radius",
            s.radius_show,
            s.radius,
            &s.radius_edit,
            s.radius_error.as_deref(),
        ))
        .child(shape_row(
            s,
            k,
            "shadow",
            s.shadow_show,
            s.shadow,
            &s.shadow_edit,
            s.shadow_error.as_deref(),
        ))
        .child(blur_row(s, k))
        .child(solid_row(s, k))
        .child(gpu_accel_row(s, k))
        .child(font_row(s, k, layer));
    let mut column = col()
        .key("params-column")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(14.0)
        .pr(6.0)
        .scroll(ScrollSpec::default());
    if let Some(error) = &s.config_error {
        column = column.child(
            text(error)
                .key("config-error")
                .role("alert")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::danger())
                .wrap(),
        );
    }
    if let Some(warning) = s.config_warnings.first() {
        column = column.child(
            text(format!("配置告警：{warning}"))
                .key("config-warning")
                .font(theme::font(theme::AUX, 400.0))
                .color(theme::text_2())
                .wrap(),
        );
    }
    column.child(output_section).child(picture_section)
}
