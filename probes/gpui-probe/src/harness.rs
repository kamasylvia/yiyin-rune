//! 无头运行器：用 gpui 的 `HeadlessAppContext` 出 PNG，用 `VisualTestContext` 出元素树与输入脚本证据。

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::component::{Root, Theme, ThemeMode, WindowExt as _, dialog::DialogEntrance};
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::*;
use serde_json::{json, Map, Value};

use crate::compare_view::CompareView;
use crate::fonts::load_fonts;
use crate::images::load_compare_images;
use crate::probe_view::ProbeView;

const SNAPSHOT_SELECTORS: &[&str] = &[
    "titlebar",
    "titlebar-title",
    "titlebar-minimize",
    "titlebar-close",
    "font-sample",
    "probe-input",
    "probe-submitted",
    "probe-color-value",
    "probe-slider",
    "probe-slider-value",
    "probe-switch",
    "probe-select",
    "probe-select-value",
    "probe-accordion",
    "drop-zone",
    "probe-dropped-summary",
    "probe-open-files",
    "probe-picked-summary",
    "probe-font-note",
    "probe-popover-content",
    "probe-tooltip",
    "probe-dialog-trigger",
];

const COMPARE_SELECTORS: &[&str] = &[
    "titlebar",
    "titlebar-title",
    "titlebar-minimize",
    "titlebar-close",
    "img-sonoma-16",
    "img-sonoma-32",
    "img-native",
    "img-preview",
    "font-row-1",
    "font-row-2",
    "font-row-3",
    "font-row-4",
    "font-row-5",
    "font-row-6",
    "control-slider",
    "control-switch",
    "control-select",
    "control-input",
    "control-button",
];

fn bounds_json(bounds: Bounds<Pixels>) -> Value {
    json!([
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height)
    ])
}

fn collect_bounds(visual: &mut VisualTestContext, selectors: &[&'static str]) -> Map<String, Value> {
    let mut map = Map::new();
    for selector in selectors {
        if let Some(bounds) = visual.debug_bounds(selector) {
            map.insert((*selector).to_string(), bounds_json(bounds));
        }
    }
    map
}

fn parse_a11y(window_json: Option<String>) -> Value {
    window_json
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

struct ProbeSnapshotTiming {
    init_ms: u128,
    open_ms: u128,
    first_render_ms: u128,
    capture_ms: u128,
    total_ms: u128,
}

fn render_probe_snapshot(
    out_path: &Path,
    theme: ThemeMode,
    overlays: bool,
    start: Instant,
) -> Result<ProbeSnapshotTiming, String> {
    let t0 = Instant::now();
    let platform_text_system = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        platform_text_system,
        Arc::new(gpui_kit::assets::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(theme, None, cx);
    });
    let fonts = load_fonts(cx.text_system());
    let init_ms = t0.elapsed().as_millis();

    let handle = cx
        .open_window(size(px(900.), px(730.)), move |window, cx| {
            let view = cx.new(|cx| ProbeView::new(window, cx, fonts, overlays));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .map_err(|error| format!("打开无头窗口失败：{error}"))?;
    cx.simulate_window_scale_factor_change(handle.into(), 1.0);
    cx.run_until_parked();
    let open_ms = t0.elapsed().as_millis();

    let render_start = Instant::now();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        if overlays {
            window.open_dialog(cx, |dialog, _, _| {
                dialog
                    .title("对话框 Dialog")
                    .w(px(360.))
                    .entrance(DialogEntrance::None)
                    .child("对话框正文：中文 + ASCII 123")
            });
            window.render_frame(cx);
            window.render_frame(cx);
        }
    })
    .map_err(|error| format!("渲染无头窗口失败：{error}"))?;
    cx.run_until_parked();
    let first_render_ms = render_start.elapsed().as_millis();

    let capture_start = Instant::now();
    let image = cx
        .capture_screenshot(handle.into())
        .map_err(|error| format!("无头截图失败：{error}"))?;
    image
        .save(out_path)
        .map_err(|error| format!("写出 {} 失败：{error}", out_path.display()))?;
    let capture_ms = capture_start.elapsed().as_millis();
    Ok(ProbeSnapshotTiming {
        init_ms,
        open_ms,
        first_render_ms,
        capture_ms,
        total_ms: start.elapsed().as_millis(),
    })
}

fn build_tree_context(
    theme: ThemeMode,
    overlays: bool,
) -> Result<(VisualTestContext, Rc<RefCell<Option<Entity<ProbeView>>>>), String> {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(theme, None, cx);
    });
    let fonts = load_fonts(cx.text_system());
    let view_slot: Rc<RefCell<Option<Entity<ProbeView>>>> = Rc::new(RefCell::new(None));
    let slot = Rc::clone(&view_slot);
    let handle = cx.open_window(size(px(900.), px(730.)), move |window, cx| {
        let view = cx.new(|cx| ProbeView::new(window, cx, fonts, overlays));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let mut visual = VisualTestContext::from_window(handle.into(), &cx);
    visual.simulate_accessibility_activation();
    visual.simulate_scale_factor_change(1.0);
    visual.update(|window, cx| window.render_frame(cx));
    visual.run_until_parked();
    if overlays {
        visual.update(|window, cx| {
            window.open_dialog(cx, |dialog, _, _| {
                dialog
                    .title("对话框 Dialog")
                    .w(px(360.))
                    .entrance(DialogEntrance::None)
                    .child("对话框正文：中文 + ASCII 123")
            });
            window.render_frame(cx);
            window.render_frame(cx);
        });
        visual.run_until_parked();
        visual.update(|window, cx| window.render_frame(cx));
    }
    Ok((visual, view_slot))
}

fn dump_tree(
    visual: &mut VisualTestContext,
    view_slot: &Rc<RefCell<Option<Entity<ProbeView>>>>,
    scene: &str,
    theme: ThemeMode,
    selectors: &[&'static str],
) -> Value {
    let a11y = parse_a11y(visual.update(|window, _| window.debug_a11y_tree_json()));
    let bounds = collect_bounds(visual, selectors);
    let state = match view_slot.borrow().clone() {
        Some(view) => visual.cx.read(|app| view.read(app).state_json(app)),
        None => Value::Null,
    };
    json!({
        "framework": "gpui",
        "scene": scene,
        "theme": if theme.is_dark() { "dark" } else { "light" },
        "viewport": [900.0, 730.0],
        "scale_factor": 1.0,
        "bounds": bounds,
        "state": state,
        "a11y": a11y,
    })
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("序列化 {} 失败：{error}", path.display()))?;
    std::fs::write(path, text).map_err(|error| format!("写出 {} 失败：{error}", path.display()))
}

fn tree_pass(out_path: &Path, theme: ThemeMode, overlays: bool, scene: &str) -> Result<(), String> {
    let (mut visual, view_slot) = build_tree_context(theme, overlays)?;
    let value = dump_tree(&mut visual, &view_slot, scene, theme, SNAPSHOT_SELECTORS);
    write_json(out_path, &value)
}

fn script_pass(out_dir: &Path) -> Result<(), String> {
    let theme = ThemeMode::Light;
    let (mut visual, view_slot) = build_tree_context(theme, false)?;

    // 1. 点击输入框，输入 ASCII 与中文，回车提交。
    let input_bounds = visual
        .debug_bounds("probe-input")
        .ok_or_else(|| "未找到输入框 bounds".to_owned())?;
    visual.simulate_click(input_bounds.center(), Modifiers::default());
    visual.run_until_parked();
    visual.update(|window, cx| {
        window.input("Hello 123 中文输入", cx);
    });
    visual.run_until_parked();
    visual.update(|window, cx| {
        window.press("enter", cx);
        window.render_frame(cx);
    });
    visual.run_until_parked();

    // 2. 点击开关，验证点击走真实 hit testing。
    if let Some(switch_bounds) = visual.debug_bounds("probe-switch") {
        visual.simulate_click(switch_bounds.center(), Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| window.render_frame(cx));
    }
    let after_input = dump_tree(
        &mut visual,
        &view_slot,
        "after-input",
        theme,
        SNAPSHOT_SELECTORS,
    );
    write_json(&out_dir.join("tree-after-input.json"), &after_input)?;

    // 3. 点击“打开文件（多选）”，用测试平台替换原生对话框的返回结果。
    if let Some(open_bounds) = visual.debug_bounds("probe-open-files") {
        visual.simulate_click(open_bounds.center(), Modifiers::default());
        visual.run_until_parked();
        if visual.did_prompt_for_paths() {
            visual.simulate_path_prompt_response(|options| {
                if options.files && options.multiple {
                    Some(vec![
                        std::path::PathBuf::from("/tmp/picked/a.raw"),
                        std::path::PathBuf::from("/tmp/picked/b.nef"),
                        std::path::PathBuf::from("/tmp/picked/说明.txt"),
                    ])
                } else {
                    None
                }
            });
            for _ in 0..3 {
                visual.run_until_parked();
                visual.update(|window, cx| window.render_frame(cx));
            }
        }
    }

    // 4. 合成文件管理器拖入事件：Entered → Submit 走 on_drop 真实回调。
    if let Some(drop_bounds) = visual.debug_bounds("drop-zone") {
        let position = drop_bounds.center();
        let paths = ExternalPaths(
            vec![
                std::path::PathBuf::from("/tmp/from-finder/photo-01.jpg"),
                std::path::PathBuf::from("/tmp/from-finder/notes.txt"),
            ]
            .into(),
        );
        visual.simulate_event(FileDropEvent::Entered { position, paths });
        visual.update(|window, cx| window.render_frame(cx));
        visual.simulate_event(FileDropEvent::Pending { position });
        visual.update(|window, cx| window.render_frame(cx));
        visual.simulate_event(FileDropEvent::Submit { position });
        visual.update(|window, cx| window.render_frame(cx));
        visual.simulate_event(FileDropEvent::Ended);
        visual.run_until_parked();
        visual.update(|window, cx| window.render_frame(cx));
    }

    // 5. 点击 Popover 触发器（组件按钮通过 test_support 注册了 id）。
    visual.update(|window, cx| {
        window.click("probe-popover-trigger", cx);
        window.render_frame(cx);
    });
    visual.run_until_parked();
    visual.update(|window, cx| window.render_frame(cx));

    let after_script = dump_tree(
        &mut visual,
        &view_slot,
        "after-script",
        theme,
        SNAPSHOT_SELECTORS,
    );
    write_json(&out_dir.join("tree-after-script.json"), &after_script)
}

fn compare_tree_context(
    images: &crate::images::CompareImages,
) -> Result<(VisualTestContext, Rc<RefCell<Option<Entity<CompareView>>>>, crate::fonts::FontSetup), String> {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
    });
    let fonts = load_fonts(cx.text_system());
    let images = images.clone();
    let fonts_for_view = fonts.clone();
    let view_slot: Rc<RefCell<Option<Entity<CompareView>>>> = Rc::new(RefCell::new(None));
    let slot = Rc::clone(&view_slot);
    let handle = cx.open_window(size(px(900.), px(730.)), move |window, cx| {
        let view = cx.new(|cx| CompareView::new(window, cx, images, fonts_for_view));
        *slot.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    let mut visual = VisualTestContext::from_window(handle.into(), &cx);
    visual.simulate_accessibility_activation();
    visual.simulate_scale_factor_change(1.0);
    visual.update(|window, cx| window.render_frame(cx));
    visual.run_until_parked();
    Ok((visual, view_slot, fonts))
}

fn render_compare_png(
    images: &crate::images::CompareImages,
    out_path: &Path,
    scale: f32,
) -> Result<(u32, u32), String> {
    let platform_text_system = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        platform_text_system,
        Arc::new(gpui_kit::assets::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
    });
    let fonts = load_fonts(cx.text_system());
    let images = images.clone();
    let handle = cx
        .open_window(size(px(900.), px(730.)), move |window, cx| {
            let view = cx.new(|cx| CompareView::new(window, cx, images, fonts));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .map_err(|error| format!("打开对比屏窗口失败：{error}"))?;
    cx.simulate_window_scale_factor_change(handle.into(), scale);
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .map_err(|error| format!("渲染对比屏失败：{error}"))?;
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
    })
    .map_err(|error| format!("渲染对比屏第二帧失败：{error}"))?;
    let image = cx
        .capture_screenshot(handle.into())
        .map_err(|error| format!("对比屏截图失败：{error}"))?;
    let (width, height) = image.dimensions();
    image
        .save(out_path)
        .map_err(|error| format!("写出 {} 失败：{error}", out_path.display()))?;
    Ok((width, height))
}

fn compare_tree_json(visual: &mut VisualTestContext, fonts: &crate::fonts::FontSetup) -> Value {
    let bounds = collect_bounds(visual, COMPARE_SELECTORS);
    let region = |key: &str| bounds.get(key).cloned().unwrap_or(Value::Null);
    let mut regions = Map::new();
    regions.insert("titlebar".into(), json!({"bounds": region("titlebar")}));
    regions.insert(
        "titlebar-title".into(),
        json!({"bounds": region("titlebar-title"), "text": "壹印"}),
    );
    regions.insert(
        "titlebar-minimize".into(),
        json!({"bounds": region("titlebar-minimize"), "text": "-"}),
    );
    regions.insert(
        "titlebar-close".into(),
        json!({"bounds": region("titlebar-close"), "text": "x"}),
    );
    regions.insert(
        "img-sonoma-16".into(),
        json!({"bounds": region("img-sonoma-16"), "source": "sonoma-6016.png", "display_scale": "1/16"}),
    );
    regions.insert(
        "img-sonoma-32".into(),
        json!({"bounds": region("img-sonoma-32"), "source": "sonoma-6016.png", "display_scale": "1/32"}),
    );
    regions.insert(
        "img-native".into(),
        json!({"bounds": region("img-native"), "source": "native-240x160.png", "display_scale": "1"}),
    );
    regions.insert(
        "img-preview".into(),
        json!({"bounds": region("img-preview"), "source": "preview-3576.png", "display_scale": "约 1/10"}),
    );
    let default_actual = "默认（.SystemUIFont → .AppleSystemUIFont；中文由 CoreText 回退到 .PingFang UI SC）".to_owned();
    let rows = [
        ("font-row-1", 440., 16., "中文界面 默认 Aa 123", "默认", default_actual.clone()),
        ("font-row-2", 466., 16., "中文界面 PingFang SC 冬天的雪", "PingFang SC", "PingFang SC".to_owned()),
        ("font-row-3", 492., 16., "中文界面 春风楷 ILCE-7M4 f/1.8 ISO100", "春风楷", fonts.chunfeng.to_string()),
        ("font-row-4", 518., 16., "ILCE-7M4 f/1.8 ISO100 1/125", "FrederickatheGreat", fonts.fredericka.to_string()),
        ("font-row-5", 544., 16., "Menlo 0123456789 f/1.8", "Menlo", "Menlo".to_owned()),
        ("font-row-6", 570., 28., "壹印 印框 冬天的雪", "默认", default_actual),
    ];
    for (key, y, size, text, requested, actual) in rows {
        regions.insert(
            key.into(),
            json!({
                "bounds": region(key),
                "left": 500.0,
                "top": y,
                "text": text,
                "font_size": size,
                "requested_family": requested,
                "actual_family": actual.to_string(),
            }),
        );
    }
    regions.insert(
        "control-slider".into(),
        json!({"bounds": region("control-slider"), "range": [0, 100], "value": 40}),
    );
    regions.insert(
        "control-switch".into(),
        json!({"bounds": region("control-switch"), "checked": true}),
    );
    regions.insert(
        "control-select".into(),
        json!({"bounds": region("control-select"), "value": "JPEG"}),
    );
    regions.insert(
        "control-input".into(),
        json!({"bounds": region("control-input"), "placeholder": "ISO 100"}),
    );
    regions.insert(
        "control-button".into(),
        json!({"bounds": region("control-button"), "text": "导出"}),
    );
    json!({
        "framework": "gpui",
        "scale": 1.0,
        "canvas": [900.0, 730.0],
        "background": "#ffffff",
        "font_rendering": "Grayscale（TextRenderingMode::Grayscale，无 LCD 亚像素抗锯齿）",
        "scaling_quality_option": null,
        "regions": regions,
        "fonts": {
            "chunfeng": fonts.chunfeng.to_string(),
            "fredericka": fonts.fredericka.to_string(),
            "note": fonts.note,
        },
    })
}

/// 执行探针模式：输出默认/深色/浮层 PNG、元素树与输入脚本后的元素树。
pub fn run_probe(out_dir: &Path, start: Instant) -> Result<(), String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("创建输出目录 {} 失败：{error}", out_dir.display()))?;
    let light = render_probe_snapshot(&out_dir.join("default.png"), ThemeMode::Light, false, start)?;
    let _dark = render_probe_snapshot(&out_dir.join("dark.png"), ThemeMode::Dark, false, start)?;
    let _overlays =
        render_probe_snapshot(&out_dir.join("overlays.png"), ThemeMode::Light, true, start)?;
    let timing = json!({
        "process_start_to_first_png_ms": light.total_ms,
        "headless_init_ms": light.init_ms,
        "open_window_ms": light.open_ms,
        "first_render_including_chinese_ms": light.first_render_ms,
        "capture_screenshot_ms": light.capture_ms,
    });
    write_json(&out_dir.join("timing.json"), &timing)?;
    tree_pass(&out_dir.join("tree.json"), ThemeMode::Light, false, "default")?;
    tree_pass(&out_dir.join("tree-dark.json"), ThemeMode::Dark, false, "default")?;
    tree_pass(&out_dir.join("overlays-tree.json"), ThemeMode::Light, true, "overlays")?;
    script_pass(out_dir)
}

/// 真实窗口入口（人工验证 M3 用）：900×730、无系统装饰（`titlebar: None`）、
/// 应用自管拖拽区（`app_owns_titlebar_drag: true`），标题栏按钮调用
/// `Window::minimize_window` 与 `Window::remove_window`。自动化验证不运行这个模式。
pub fn run_real_probe() -> Result<(), String> {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Light, None, cx);
            let fonts = load_fonts(cx.text_system());
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(730.)),
                })),
                titlebar: None,
                app_owns_titlebar_drag: true,
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ProbeView::new(window, cx, fonts, false))
            })
            .detach();
        });
    Ok(())
}

/// 执行对比屏模式：输出 compare-1x.png、compare-2x.png、compare-tree.json。
pub fn run_compare(
    assets_dir: &Path,
    out_dir: &Path,
    _start: Instant,
) -> Result<(), String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("创建输出目录 {} 失败：{error}", out_dir.display()))?;
    let images = load_compare_images(assets_dir)?;
    let (w1, h1) = render_compare_png(&images, &out_dir.join("compare-1x.png"), 1.0)?;
    let (w2, h2) = render_compare_png(&images, &out_dir.join("compare-2x.png"), 2.0)?;
    let (mut visual, _view_slot, fonts) = compare_tree_context(&images)?;
    let tree = compare_tree_json(&mut visual, &fonts);
    write_json(&out_dir.join("compare-tree.json"), &tree)?;
    let sizes = json!({"compare-1x.png": [w1, h1], "compare-2x.png": [w2, h2]});
    write_json(&out_dir.join("compare-sizes.json"), &sizes)
}
