#![forbid(unsafe_code)]

//! T1c 同屏对比屏（rune 侧）：900×730 白色画布，四张图、六行字体、一行控件。
//! 该文件是新的 `src/bin/compare.rs` 可执行目标，不改变 T1b 的 M1–M10 探针行为。

use std::path::{Path, PathBuf};

use rune::{
    App, AppSpec, Color, El, Family, ImageFilter, ImageLimits, Pixels, TextEdit, TextStyle, Tx,
    WindowOptions, el, probe_raster, raster_rgba_contain, row, text,
};
use rune_kit::{Button, Kit, Select, SelectAppearance, Slider, Switch, TextInput, root};

const ASSETS_DEFAULT: &str = ".work/rust-migration/runs/t1c-prep/assets";
const FONT_CANDIDATES: [&str; 3] = [
    "../../web/assets/font/",
    "web/assets/font/",
    "../../../web/assets/font/",
];

/// 对比屏状态：三张已解码位图、字体族名与控件初值。
struct State {
    sonoma: Pixels,
    native: Pixels,
    preview: Pixels,
    asset_error: Option<String>,
    chunfeng: &'static str,
    fredericka: &'static str,
    fonts_loaded: bool,
    font_note: String,
    hq: bool,
    input: TextEdit,
    slider: f32,
    switch_on: bool,
}

/// 解析 `--assets <目录>`，与 rune 自己的 CLI 参数互不冲突（未知参数进 extra_args）。
fn assets_dir() -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--assets" {
            if let Some(value) = args.get(i + 1) {
                return PathBuf::from(value);
            }
        }
        i += 1;
    }
    PathBuf::from(ASSETS_DEFAULT)
}

/// 用 rune 自带 PNG 解码器解码，再包装成 `rune::Pixels`，不预先缩放。
fn load_pixels(path: &Path) -> Result<Pixels, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取图片 {} 失败：{e}", path.display()))?;
    let info = probe_raster(&bytes, ImageLimits::new())
        .map_err(|e| format!("探测图片 {} 失败：{e}", path.display()))?;
    let [width, height] = info.upright_size.unwrap_or(info.encoded_size);
    let (w, h, rgba) = raster_rgba_contain(&bytes, width, height, ImageLimits::new())
        .map_err(|e| format!("解码图片 {} 失败：{e}", path.display()))?;
    Ok(Pixels::from_rgba(w, h, rgba))
}

impl Default for State {
    fn default() -> Self {
        let dir = assets_dir();
        let mut errors: Vec<String> = Vec::new();
        let mut load = |name: &str| match load_pixels(&dir.join(name)) {
            Ok(pixels) => pixels,
            Err(error) => {
                errors.push(error);
                Pixels::new()
            }
        };
        let sonoma = load("sonoma-6016.png");
        let native = load("native-240x160.png");
        let preview = load("preview-3576.png");
        Self {
            sonoma,
            native,
            preview,
            asset_error: if errors.is_empty() {
                None
            } else {
                Some(errors.join("；"))
            },
            chunfeng: "Sans",
            fredericka: "Sans",
            fonts_loaded: false,
            font_note: String::new(),
            hq: false,
            input: TextEdit::new(""),
            slider: 40.0,
            switch_on: true,
        }
    }
}

/// 从运行时路径读取字体并注册，返回实际注册的字体族名。
fn load_family(tx: &mut Tx, file: &str) -> Result<String, String> {
    let path = FONT_CANDIDATES
        .iter()
        .map(|dir| Path::new(dir).join(file))
        .find(|path| path.is_file())
        .ok_or_else(|| format!("未找到字体文件：{file}"))?;
    let bytes = std::fs::read(&path).map_err(|e| format!("读取字体失败：{e}"))?;
    let families = tx.add_font(bytes);
    families
        .first()
        .cloned()
        .ok_or_else(|| format!("字体无法解析：{}", path.display()))
}

/// 第一帧加载两款自定义字体；不改动默认 sans 槽，保证第 1/6 行仍是默认字体。
fn poll(s: &mut State, _t: f64, tx: &mut Tx) -> bool {
    if s.fonts_loaded {
        return false;
    }
    s.fonts_loaded = true;
    let mut notes = Vec::new();
    match load_family(tx, "春风楷.ttf") {
        Ok(family) => {
            s.chunfeng = Box::leak(family.clone().into_boxed_str());
            notes.push(format!("春风楷.ttf → \"{family}\""));
        }
        Err(error) => notes.push(error),
    }
    match load_family(tx, "FrederickatheGreat.ttf") {
        Ok(family) => {
            s.fredericka = Box::leak(family.clone().into_boxed_str());
            notes.push(format!("FrederickatheGreat.ttf → \"{family}\""));
        }
        Err(error) => notes.push(error),
    }
    s.font_note = notes.join("；");
    eprintln!("[runes-compare] {}", s.font_note);
    true
}

fn image_el(key: &'static str, left: f32, top: f32, width: f32, height: f32, pixels: &Pixels, hq: bool) -> El {
    let mut image = el()
        .key(key)
        .absolute(left, top)
        .size(width, height)
        .pixels(pixels);
    if hq {
        image = image.image_filter(ImageFilter::Linear);
    }
    image
}

fn font_row(
    key: &'static str,
    top: f32,
    size: f32,
    family: Family,
    content: &'static str,
) -> El {
    text(content)
        .key(key)
        .absolute(500.0, top)
        .font(TextStyle::new(size, 400.0).family(family))
        .color(Color::BLACK)
}

fn titlebar() -> El {
    let button = |key: &'static str, label: &'static str, glyph: &'static str| {
        el().key(key)
            .role("button")
            .label(label)
            .size(26.0, 24.0)
            .center()
            .radius(4.0)
            .fill(rune::hex("#eeeeee").unwrap_or(Color::WHITE))
            .child(
                text(glyph)
                    .font(TextStyle::new(16.0, 500.0))
                    .color(Color::BLACK),
            )
    };
    row()
        .key("titlebar")
        .absolute(0.0, 0.0)
        .size(900.0, 40.0)
        .px(12.0)
        .center_y()
        .justify_between()
        .fill(Color::WHITE)
        .child(
            text("壹印")
                .key("titlebar-title")
                .font(TextStyle::new(18.0, 600.0))
                .color(Color::BLACK),
        )
        .child(
            row()
                .key("titlebar-actions")
                .gap(6.0)
                .child(button("titlebar-minimize", "最小化", "-"))
                .child(button("titlebar-close", "关闭", "x")),
        )
}

fn controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let slider = Slider::new("compare-slider", s.slider)
        .range(0.0..=100.0)
        .step(1.0)
        .value_text(format!("{:.0}", s.slider))
        .width(176.0)
        .build(k);

    let switch = Switch::new(s.switch_on)
        .label("")
        .hide_label()
        .build(k);

    let mut select_layer = Vec::new();
    let select = Select::new("compare-select", &["JPEG"])
        .label("格式")
        .placeholder("JPEG")
        .current(Some("JPEG"))
        .appearance(SelectAppearance::Field)
        .width(76.0)
        .open(false)
        .on_toggle(|_s: &mut State| {})
        .on_close(|_s: &mut State| {})
        .on_choose(|_s: &mut State, _v: &str, _tx: &mut Tx| {})
        .build(k, &mut select_layer);
    layer.extend(select_layer);

    let input = TextInput::new(&s.input)
        .label("ISO 输入框")
        .placeholder("ISO 100")
        .width(Some(200.0))
        .on_edit(|s: &mut State| &mut s.input)
        .on_submit(|_s: &mut State, _tx: &mut Tx| {})
        .build(k);

    let button = Button::new("导出").build(k);

    vec![
        el().key("control-slider").absolute(24.0, 640.0).child(slider),
        el().key("control-switch").absolute(240.0, 640.0).child(switch),
        el().key("control-select").absolute(320.0, 640.0).child(select),
        el().key("control-input").absolute(400.0, 640.0).child(input),
        el().key("control-button").absolute(640.0, 640.0).child(button),
    ]
}

/// 对比屏视图：全部元素绝对定位到规格坐标，背景纯白。
fn view(s: &State, cx: &mut rune::Cx<State>) -> El {
    let dark = cx.system_dark();
    let k = Kit::neutral(dark);
    let mut layer: Vec<El> = Vec::new();

    let mut page = el().key("page").w_full().h_full().fill(Color::WHITE).child(titlebar());

    page = page
        .child(image_el("img-sonoma-16", 24.0, 64.0, 376.0, 376.0, &s.sonoma, s.hq))
        .child(image_el("img-sonoma-32", 24.0, 456.0, 188.0, 188.0, &s.sonoma, s.hq))
        .child(image_el("img-native", 232.0, 456.0, 240.0, 160.0, &s.native, s.hq))
        .child(image_el("img-preview", 424.0, 64.0, 357.0, 357.0, &s.preview, s.hq))
        .child(font_row("font-row-1", 440.0, 16.0, Family::Sans, "中文界面 默认 Aa 123"))
        .child(font_row(
            "font-row-2",
            466.0,
            16.0,
            Family::Named(leak_static("PingFang SC")),
            "中文界面 PingFang SC 冬天的雪",
        ))
        .child(font_row(
            "font-row-3",
            492.0,
            16.0,
            Family::Named(s.chunfeng),
            "中文界面 春风楷 ILCE-7M4 f/1.8 ISO100",
        ))
        .child(font_row(
            "font-row-4",
            518.0,
            16.0,
            Family::Named(s.fredericka),
            "ILCE-7M4 f/1.8 ISO100 1/125",
        ))
        .child(font_row(
            "font-row-5",
            544.0,
            16.0,
            Family::Named(leak_static("Menlo")),
            "Menlo 0123456789 f/1.8",
        ))
        .child(font_row("font-row-6", 570.0, 28.0, Family::Sans, "壹印 印框 冬天的雪"));

    for control in controls(s, &k, &mut layer) {
        page = page.child(control);
    }
    if let Some(error) = &s.asset_error {
        page = page.child(
            text(format!("素材加载失败：{error}"))
                .key("asset-error")
                .absolute(24.0, 704.0)
                .font(TextStyle::new(11.0, 400.0))
                .color(Color::BLACK),
        );
    }
    root(page, layer)
}

fn leak_static(value: &'static str) -> &'static str {
    value
}

const SCENES: &[(&str, fn(&mut State))] = &[
    ("default", |_s| {}),
    ("hq", |s| s.hq = true),
];

fn main() {
    let spec = AppSpec::<State> {
        scenes: SCENES,
        poll: Some(poll),
        ..AppSpec::new("壹印 对比屏（rune）", (900.0, 730.0), State::default, view)
    };
    App::new(spec)
        .window_options(WindowOptions::default().borderless(true))
        .run();
}
