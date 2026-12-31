//! `framing-ffi`：把 [`framing_core`] 的印框版面、文字、背景、阴影与合成暴露成 C ABI。
//!
//! 给 C 宿主（darktable 的 borders 模块）用：宿主自己解码像素、自己管 EXIF 文字，
//! 这里只负责把宿主的浮点参数翻译成核心配置、调版面与分块渲染、再把像素交回。
//! 所有入口都不 panic：出错时返回非零并在线程局部的 `framing_ffi_last_error()` 里留消息。

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use framing_core::config::{BgRate, Config, Options};
use framing_core::exif::model::Exif;
use framing_core::fields::CaseType;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::geom::{TextLayer, bg_size, layout, reset_size};
use framing_core::pipeline::{
    PreparedText, Region, RegionInput, prepare_text, render_region_with_backdrop,
};
use framing_core::render::image::RgbImage;
use framing_core::template::{Position, Template, TemplateFont};
use framing_core::text::layers::build_layers_with_canvas;
use framing_core::text::layout::create_text_img;
use framing_core::text::segment::TextItem;

/// 信息行上限（与 darktable borders 的 FRAMING_MAX_ROWS 一致）。
pub const FRAMING_FFI_MAX_ROWS: usize = 3;

/// 一条信息行：已由宿主展开好的字面量文本与字号（占第一遍画布宽的百分比）。
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FramingRow {
    /// UTF-8 字面量文本，不再做 `{字段}` 展开；空串或空指针表示不画这一行。
    pub text: *const c_char,
    /// 字号，占第一遍画布宽度的百分比（darktable 的 text_size1/2/3 语义）。
    pub size_percent: f64,
}

/// 一次印框的全部参数（darktable borders blur 模式的参数映射）。
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FramingParams {
    /// 转正后的整图宽
    pub full_width: i32,
    /// 转正后的整图高
    pub full_height: i32,
    /// 主图宽度占画布宽度的百分比（20..100）
    pub main_image_width_rate: f64,
    /// 主图上下最小边距百分比
    pub mini_top_bottom_margin: f64,
    /// 画布宽高比分子；与 `aspect_h` 都为正才生效
    pub aspect_w: i32,
    /// 画布宽高比分母
    pub aspect_h: i32,
    /// 非零时把竖幅画布转成横幅
    pub landscape_output: i32,
    /// 主图圆角半径，占主图高度的百分比；0 表示不圆角
    pub corner_radius: f64,
    /// 阴影宽度，占主图高度的百分比；0 表示不投影
    pub shadow: f64,
    /// 底部信息行给画布底边留的比例（占画布高度）
    pub text_bottom_offset: f64,
    /// 模糊强度（核心的 bg_blur）
    pub blur_amount: f64,
    /// 0 纯色背景，1 模糊图片背景
    pub backdrop: i32,
    /// 非零时对模糊背景做亮度分档的提亮/压暗
    pub adaptive_backdrop: i32,
    /// 纯色背景/边框的线性 RGB（0..1）
    pub solid_color: [f32; 3],
    /// 要画的信息行数（0..=3）
    pub text_rows: i32,
    /// 信息行字体（darktable 存的字体描述或 PostScript 名）
    pub text_font: *const c_char,
    /// 信息行不透明度百分比（0..100）
    pub text_opacity: f64,
    /// 信息行文本与字号
    pub rows: [FramingRow; FRAMING_FFI_MAX_ROWS],
}

/// 版面结果（整图坐标，scale = 1）。
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FramingLayout {
    /// 画布宽
    pub canvas_width: i32,
    /// 画布高
    pub canvas_height: i32,
    /// 主图左上角横坐标
    pub main_left: i32,
    /// 主图左上角纵坐标
    pub main_top: i32,
}

/// 一块区域的渲染结果；`rgb` 与 `coverage` 由本库分配，用 [`framing_ffi_image_free`] 释放。
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FramingImage {
    /// 区域宽（等于请求的 region_width）
    pub width: i32,
    /// 区域高（等于请求的 region_height）
    pub height: i32,
    /// 缩放后主图左上角在画布里的横向坐标
    pub main_left: i32,
    /// 缩放后主图左上角在画布里的纵向坐标
    pub main_top: i32,
    /// 缩放后主图宽度
    pub picture_width: i32,
    /// 缩放后主图高度
    pub picture_height: i32,
    /// sRGB RGB8 合成像素，长 `width * height * 3`
    pub rgb: *mut u8,
    /// 主图覆盖率（255 在主图内，0 在圆角外），长 `width * height`
    pub coverage: *mut u8,
}

impl Default for FramingImage {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            main_left: 0,
            main_top: 0,
            picture_width: 0,
            picture_height: 0,
            rgb: std::ptr::null_mut(),
            coverage: std::ptr::null_mut(),
        }
    }
}

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
    static TEXT_CACHE: RefCell<Option<(TextCacheKey, PreparedText)>> =
        const { RefCell::new(None) };
}

/// 文字图层缓存键：只保留会改变版面、文字内容或颜色的配置。
#[derive(Debug, Clone, PartialEq)]
struct TextCacheKey {
    config: Config,
    full_width: u32,
    full_height: u32,
    scale: f64,
}

fn text_cache_config(config: &Config) -> Config {
    let mut normalized = config.clone();
    let options = &mut normalized.options;
    options.bg_blur = 0.0;
    options.dim_blurred_backdrop = false;
    options.quality = 0.0;
    options.output_format.clear();
    options.preview_show = false;
    options.preview_pane_width_ratio = 0.0;
    options.preview_pane_height_ratio = 0.0;
    normalized
}

fn clear_error() {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

fn set_error(message: String) {
    LAST_ERROR.with(|slot| {
        *slot.borrow_mut() = CString::new(message.replace('\0', " ")).ok();
    });
}

/// 最近一次失败的消息（线程局部，UTF-8）；没有错误时返回空串。
///
/// 返回的指针在下一次本线程调用 framing-ffi 之前有效。
#[unsafe(no_mangle)]
pub extern "C" fn framing_ffi_last_error() -> *const c_char {
    LAST_ERROR.with(|slot| match slot.borrow().as_ref() {
        Some(message) => message.as_ptr(),
        None => c"".as_ptr(),
    })
}

/// 预热：扫描系统字体并建好字体簿（首次要几百毫秒到一秒）。成功返回 0。
#[unsafe(no_mangle)]
pub extern "C" fn framing_ffi_warmup() -> c_int {
    clear_error();
    let _ = framing_core::pipeline::warmup_opencl();
    match font_book() {
        Ok(_) => 0,
        Err(message) => {
            set_error(message);
            1
        }
    }
}

/// `framing-core` 要求的字体目录：宿主只用系统字体与 PingFang SC，不读内置字体文件。
const BUILTIN_FONT_DIR: &str = "/nonexistent/framing-ffi-builtin-fonts";

fn font_book() -> Result<&'static FontBook, String> {
    static BOOK: OnceLock<Result<FontBook, String>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let system = SystemFonts::scan();
        if system.is_empty() {
            return Err("系统字体扫描结果为空".to_string());
        }
        Ok(FontBook::load(Path::new(BUILTIN_FONT_DIR), &system))
    })
    .as_ref()
    .map_err(|message| message.clone())
}

/// 宿主参数字符串的只读视图；指针只在调用期间借用。
struct RawParams {
    full_width: u32,
    full_height: u32,
    main_image_width_rate: f64,
    mini_top_bottom_margin: f64,
    aspect_w: i32,
    aspect_h: i32,
    landscape_output: bool,
    corner_radius: f64,
    shadow: f64,
    text_bottom_offset: f64,
    blur_amount: f64,
    solid_bg: bool,
    adaptive_backdrop: bool,
    solid_color: [f32; 3],
    text_font: String,
    text_opacity: f64,
    rows: Vec<(String, f64)>,
}

fn read_c_string(pointer: *const c_char, what: &str) -> Result<String, String> {
    if pointer.is_null() {
        return Ok(String::new());
    }
    // SAFETY: 调用方保证非空指针指向以 NUL 结尾、在本次调用期间有效的 UTF-8 串。
    let text = unsafe { CStr::from_ptr(pointer) };
    text.to_str()
        .map(str::to_owned)
        .map_err(|_| format!("{what}不是合法的 UTF-8"))
}

fn read_u32(value: i32, what: &str) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| format!("{what}为负数"))
}

fn read_params(params: *const FramingParams) -> Result<RawParams, String> {
    if params.is_null() {
        return Err("params 为空指针".to_string());
    }
    // SAFETY: 上面判过空；调用方按 FramingParams 的布局传入只读结构，调用期间不释放。
    let p = unsafe { &*params };
    let rows_count = usize::try_from(
        p.text_rows
            .clamp(0, i32::try_from(FRAMING_FFI_MAX_ROWS).unwrap_or(0)),
    )
    .unwrap_or(0);
    let mut rows = Vec::with_capacity(rows_count);
    for row in p.rows.iter().take(rows_count) {
        let text = read_c_string(row.text, "信息行文本")?;
        rows.push((text, row.size_percent));
    }
    Ok(RawParams {
        full_width: read_u32(p.full_width, "full_width")?,
        full_height: read_u32(p.full_height, "full_height")?,
        main_image_width_rate: p.main_image_width_rate,
        mini_top_bottom_margin: p.mini_top_bottom_margin,
        aspect_w: p.aspect_w,
        aspect_h: p.aspect_h,
        landscape_output: p.landscape_output != 0,
        corner_radius: p.corner_radius,
        shadow: p.shadow,
        text_bottom_offset: p.text_bottom_offset,
        blur_amount: p.blur_amount,
        solid_bg: p.backdrop == 0,
        adaptive_backdrop: p.adaptive_backdrop != 0,
        solid_color: p.solid_color,
        text_font: read_c_string(p.text_font, "text_font")?,
        text_opacity: p.text_opacity,
        rows,
    })
}

/// 线性光 RGB（0..1）转 sRGB 十六进制颜色串。
fn linear_to_hex(rgb: [f32; 3]) -> String {
    fn encode(channel: f32) -> u8 {
        let value = f64::from(channel).clamp(0.0, 1.0);
        let encoded = if value <= 0.003_130_8 {
            12.92 * value
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round().clamp(0.0, 255.0) as u8
    }
    format!(
        "#{:02x}{:02x}{:02x}",
        encode(rgb[0]),
        encode(rgb[1]),
        encode(rgb[2])
    )
}

fn build_options(raw: &RawParams) -> Options {
    let mut options = Options::default();
    options.landscape = raw.landscape_output;
    options.solid_bg = raw.solid_bg;
    options.solid_color = linear_to_hex(raw.solid_color);
    options.radius = raw.corner_radius;
    options.radius_show = raw.corner_radius > 0.0;
    options.shadow = raw.shadow;
    options.shadow_show = raw.shadow > 0.0;
    options.bg_rate_show = raw.aspect_w > 0 && raw.aspect_h > 0;
    options.bg_rate = BgRate {
        w: f64::from(raw.aspect_w),
        h: f64::from(raw.aspect_h),
    };
    options.main_img_w_rate = raw.main_image_width_rate;
    options.mini_top_bottom_margin = raw.mini_top_bottom_margin;
    options.text_bottom_offset = raw.text_bottom_offset;
    options.bg_blur = raw.blur_amount;
    options.dim_blurred_backdrop = raw.adaptive_backdrop;
    options.quality = 100.0;
    options.output_format = "jpeg".to_string();
    options
}

/// darktable 字体串解析结果：CSS 家族名（空串表示用核心默认家族）+ 粗/斜。
struct FontSpec {
    family: String,
    bold: bool,
    italic: bool,
}

fn parse_font_spec(spec: &str) -> FontSpec {
    let mut tokens: Vec<&str> = spec.split_whitespace().collect();
    let mut bold = false;
    let mut italic = false;
    loop {
        let Some(last) = tokens.last() else { break };
        let lower = last.to_ascii_lowercase();
        let is_number = lower.parse::<f64>().is_ok();
        let is_style = matches!(
            lower.as_str(),
            "bold"
                | "italic"
                | "oblique"
                | "light"
                | "medium"
                | "semibold"
                | "demibold"
                | "heavy"
                | "extrabold"
                | "ultrabold"
                | "ultralight"
                | "thin"
                | "black"
                | "regular"
                | "book"
                | "normal"
        );
        if !is_number && !is_style {
            break;
        }
        if matches!(
            lower.as_str(),
            "bold" | "semibold" | "demibold" | "heavy" | "extrabold" | "ultrabold" | "black"
        ) {
            bold = true;
        }
        if matches!(lower.as_str(), "italic" | "oblique") {
            italic = true;
        }
        tokens.pop();
    }
    let family = tokens.join(" ");
    let generic = matches!(
        family.to_ascii_lowercase().as_str(),
        "" | "sans"
            | "sans-serif"
            | "sans serif"
            | "sansserif"
            | "system-ui"
            | "serif"
            | "monospace"
    );
    FontSpec {
        family: if generic { String::new() } else { family },
        bold,
        italic,
    }
}

/// 把宿主参数翻成核心配置：选项 + 字面量信息行模板（含 darktable 的缩字号适配）。
fn build_config(raw: &RawParams, book: &FontBook) -> Result<Config, String> {
    let options = build_options(raw);
    let reset = reset_size(raw.full_width, raw.full_height, &options);
    let first_bg = bg_size(
        raw.full_width,
        raw.full_height,
        reset,
        Some(raw.full_height),
        &options,
    );
    if first_bg.w == 0 || first_bg.h == 0 {
        return Err("第一遍画布尺寸为零".to_string());
    }
    let first_h = f64::from(first_bg.h);
    let font = parse_font_spec(&raw.text_font);
    let opacity = (raw.text_opacity / 100.0).clamp(0.0, 1.0);
    let color = format!("rgba(255,255,255,{opacity})");
    // darktable 的行宽上限：文字墨迹宽不超过主图宽（至少 64px）；yiyin 的图层画布
    // 在墨迹两侧共留 60px（左侧 x=30 起排、右侧再留 30），所以图层宽上限再加 58。
    let cap = f64::from(raw.full_width.max(64)) + 58.0;
    let mut temps = Vec::new();
    for (index, (text, size_percent)) in raw.rows.iter().enumerate() {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut px = (f64::from(first_bg.w) * size_percent / 100.0).clamp(2.0, 20_000.0);
        let mut template = Template {
            key: format!("row{index}"),
            name: format!("row{index}"),
            temp: trimmed.to_string(),
            use_flag: true,
            type_: "literal".to_string(),
            height: None,
            vertical_align: "baseline".to_string(),
            font: TemplateFont {
                size: px,
                font: font.family.clone(),
                bold: font.bold,
                italic: font.italic,
                color: color.clone(),
                case_type: CaseType::Default,
            },
            position: Position::default(),
        };
        let read_logo = |_: &str| -> Option<String> { None };
        for _ in 0..8 {
            let geometry = create_text_img(
                book,
                &template,
                &[TextItem::Text(trimmed.to_string())],
                first_h,
                &options,
                &read_logo,
            )
            .map_err(|error| format!("量文字宽度失败：{error}"))?;
            let Some(geometry) = geometry else { break };
            let layer_w = f64::from(geometry.canvas_w);
            if layer_w <= cap || layer_w <= 0.0 {
                break;
            }
            let next = (px * (cap / layer_w * 0.98)).max(2.0);
            if (next - px).abs() < 1e-9 {
                break;
            }
            px = next;
            template.font.size = px;
        }
        // get_text_temp_list 把字号当“占第一遍画布高的百分比”，这里换算成同样的单位，
        // 让最终像素字号等于 darktable 的 first_bg.w × size_percent / 100。
        template.font.size = px * 100.0 / first_h;
        temps.push(template);
    }
    let mut config = Config::default();
    config.version = "1".to_string();
    config.options = options;
    config.temps = temps;
    Ok(config)
}

fn no_logo(_: &str) -> Option<String> {
    None
}

fn logo_missing(_: &str) -> bool {
    true
}

/// 算整图画布尺寸与主图落点（scale = 1）。成功返回 0。
///
/// 与 [`framing_ffi_render`] 用同一套版面：宿主拿它定 ROI、做坐标系变换。
#[unsafe(no_mangle)]
pub extern "C" fn framing_ffi_layout(
    params: *const FramingParams,
    out: *mut FramingLayout,
) -> c_int {
    clear_error();
    match layout_inner(params, out) {
        Ok(()) => 0,
        Err(message) => {
            set_error(message);
            1
        }
    }
}

fn layout_inner(params: *const FramingParams, out: *mut FramingLayout) -> Result<(), String> {
    if out.is_null() {
        return Err("out 为空指针".to_string());
    }
    let raw = read_params(params)?;
    let book = font_book()?;
    let config = build_config(&raw, book)?;
    let exif = Exif::default();
    let layered = build_layers_with_canvas(
        &config,
        &exif,
        raw.full_width,
        raw.full_height,
        book,
        "",
        &logo_missing,
        &no_logo,
    )
    .map_err(|error| format!("文字图层：{error}"))?;
    let text_layers: Vec<TextLayer> = layered
        .iter()
        .map(|(layer, canvas_height)| TextLayer {
            w: layer.w,
            h: f64::from(*canvas_height),
        })
        .collect();
    let result = layout(
        raw.full_width,
        raw.full_height,
        &config.options,
        &text_layers,
    );
    let to_i32 = |value: u32, what: &str| -> Result<i32, String> {
        i32::try_from(value).map_err(|_| format!("{what}超出范围"))
    };
    let value = FramingLayout {
        canvas_width: to_i32(result.bg.w, "画布宽")?,
        canvas_height: to_i32(result.bg.h, "画布高")?,
        main_left: to_i32(result.main.left, "主图横坐标")?,
        main_top: to_i32(result.main.top, "主图纵坐标")?,
    };
    // SAFETY: out 已判空，按 C ABI 写入一块 FramingLayout。
    unsafe {
        *out = value;
    }
    Ok(())
}

/// 渲染缩放后画布上的一块区域。成功返回 0，结果写进 `out`（像素由本库分配）。
///
/// `image_rgb` 是主图在 `scale` 下的 sRGB RGB8 窗口（或在整图模式下是整张缩放图）：
/// 宽高 `image_width × image_height`，原点 `(image_left, image_top)` 在缩放后主图坐标系。
/// `scale` 为 `round(full_width × scale)` 是缩放后主图宽度。区域坐标 `(region_left,
/// region_top, region_width, region_height)` 在缩放后画布坐标系。
///
/// # Safety
///
/// `image_rgb` 必须指向至少 `image_width × image_height × 3` 字节的只读缓冲，
/// `out` 必须指向可写的 [`FramingImage`]。
#[unsafe(no_mangle)]
pub extern "C" fn framing_ffi_render(
    params: *const FramingParams,
    image_rgb: *const u8,
    image_width: i32,
    image_height: i32,
    image_left: i32,
    image_top: i32,
    scale: f64,
    region_left: i32,
    region_top: i32,
    region_width: i32,
    region_height: i32,
    out: *mut FramingImage,
) -> c_int {
    clear_error();
    let result = render_inner(
        params,
        image_rgb,
        image_width,
        image_height,
        image_left,
        image_top,
        scale,
        region_left,
        region_top,
        region_width,
        region_height,
        out,
    );
    match result {
        Ok(()) => 0,
        Err(message) => {
            set_error(message);
            1
        }
    }
}

/// whole scaled pictures seen so far (most recent last), keyed by full dimensions:
/// a windowed render takes the entry of its own full dimensions as its backdrop source
struct BackdropSource {
    full_width: u32,
    full_height: u32,
    scale: f64,
    image: RgbImage,
}

static BACKDROP_SOURCES: OnceLock<Mutex<Vec<BackdropSource>>> = OnceLock::new();

fn backdrop_for(
    full_width: u32,
    full_height: u32,
    scale: f64,
    whole: bool,
    image: &RgbImage,
) -> Option<(RgbImage, f64)> {
    let cache = BACKDROP_SOURCES.get_or_init(|| Mutex::new(Vec::new()));
    let mut entries = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if whole {
        let entry = BackdropSource {
            full_width,
            full_height,
            scale,
            image: image.clone(),
        };
        if let Some(pos) = entries
            .iter()
            .position(|e| e.full_width == full_width && e.full_height == full_height)
        {
            entries.remove(pos);
        }
        entries.push(entry);
        if entries.len() > 4 {
            entries.remove(0);
        }
        None
    } else {
        entries
            .iter()
            .find(|e| e.full_width == full_width && e.full_height == full_height)
            .map(|e| (e.image.clone(), e.scale))
    }
}

#[expect(clippy::too_many_arguments, reason = "C ABI 平铺参数")]
fn render_inner(
    params: *const FramingParams,
    image_rgb: *const u8,
    image_width: i32,
    image_height: i32,
    image_left: i32,
    image_top: i32,
    scale: f64,
    region_left: i32,
    region_top: i32,
    region_width: i32,
    region_height: i32,
    out: *mut FramingImage,
) -> Result<(), String> {
    if out.is_null() {
        return Err("out 为空指针".to_string());
    }
    // SAFETY: out 已判空；先写回一个空结果，失败时调用方看到的是一张空图。
    unsafe {
        *out = FramingImage::default();
    }
    let raw = read_params(params)?;
    if image_rgb.is_null() {
        return Err("image_rgb 为空指针".to_string());
    }
    let img_w = read_u32(image_width, "image_width")?;
    let img_h = read_u32(image_height, "image_height")?;
    if img_w == 0 || img_h == 0 {
        return Err("主图窗口宽高不能为零".to_string());
    }
    let len = usize::try_from(img_w)
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(img_h).ok()?))
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(|| "主图窗口像素数溢出".to_string())?;
    // SAFETY: 调用方按 # Safety 约定传入至少 len 字节的只读缓冲。
    let pixels = unsafe { std::slice::from_raw_parts(image_rgb, len) }.to_vec();
    let image = RgbImage {
        width: img_w,
        height: img_h,
        pixels,
    };
    let book = font_book()?;
    let config = build_config(&raw, book)?;
    let region = Region {
        left: read_u32(region_left, "region_left")?,
        top: read_u32(region_top, "region_top")?,
        width: read_u32(region_width, "region_width")?,
        height: read_u32(region_height, "region_height")?,
    };
    let exif = Exif::default();
    let main_left = read_u32(image_left, "image_left")?;
    let main_top = read_u32(image_top, "image_top")?;
    // a whole-picture call refreshes the backdrop cache; a windowed call reuses it
    // so the blurred backdrop is blurred from the whole picture, not from the window
    let whole_w = (f64::from(raw.full_width) * scale).round() as u32;
    let whole_h = (f64::from(raw.full_height) * scale).round() as u32;
    let is_whole = main_left == 0 && main_top == 0 && img_w >= whole_w && img_h >= whole_h;
    let backdrop = backdrop_for(raw.full_width, raw.full_height, scale, is_whole, &image);
    let backdrop_ref = backdrop
        .as_ref()
        .map(|(image, bg_scale)| (image, *bg_scale));
    let scaled_pixels = f64::from(raw.full_width) * scale * f64::from(raw.full_height) * scale;
    let rendered = if scaled_pixels < 24_000_000.0 {
        TEXT_CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            let key = TextCacheKey {
                config: text_cache_config(&config),
                full_width: raw.full_width,
                full_height: raw.full_height,
                scale,
            };
            if slot.as_ref().map_or(true, |(cached, _)| cached != &key) {
                let prepared = prepare_text(
                    &config,
                    &exif,
                    raw.full_width,
                    raw.full_height,
                    book,
                    &no_logo,
                    scale,
                )
                .map_err(|error| error.to_string())?;
                *slot = Some((key, prepared));
            }
            let prepared = &slot.as_ref().map_or_else(
                || unreachable!("cache was just filled"),
                |(_, prepared)| prepared,
            );
            let input = RegionInput {
                image: &image,
                main_left,
                main_top,
                full_width: raw.full_width,
                full_height: raw.full_height,
                scale,
                exif: Some(exif.clone()),
                config: &config,
                book,
                read_logo: &no_logo,
                prepared_text: Some(prepared),
            };
            render_region_with_backdrop(&input, &region, backdrop_ref)
                .map_err(|error| error.to_string())
        })
    } else {
        let input = RegionInput {
            image: &image,
            main_left,
            main_top,
            full_width: raw.full_width,
            full_height: raw.full_height,
            scale,
            exif: Some(exif),
            config: &config,
            book,
            read_logo: &no_logo,
            prepared_text: None,
        };
        render_region_with_backdrop(&input, &region, backdrop_ref)
            .map_err(|error| error.to_string())
    };
    let rendered = rendered?;
    let width =
        i32::try_from(rendered.composite.width).map_err(|_| "区域宽超出范围".to_string())?;
    let height =
        i32::try_from(rendered.composite.height).map_err(|_| "区域高超出范围".to_string())?;
    let main_left =
        i32::try_from(rendered.main_left).map_err(|_| "主图横坐标超出范围".to_string())?;
    let main_top =
        i32::try_from(rendered.main_top).map_err(|_| "主图纵坐标超出范围".to_string())?;
    let picture_width =
        i32::try_from(rendered.picture_width).map_err(|_| "主图宽超出范围".to_string())?;
    let picture_height =
        i32::try_from(rendered.picture_height).map_err(|_| "主图高超出范围".to_string())?;
    let mut rgb = rendered.composite.pixels.into_boxed_slice();
    let rgb_ptr = rgb.as_mut_ptr();
    std::mem::forget(rgb);
    let mut coverage = rendered.coverage.pixels.into_boxed_slice();
    let coverage_ptr = coverage.as_mut_ptr();
    std::mem::forget(coverage);
    // SAFETY: out 已判空，按 C ABI 写入结果。
    unsafe {
        *out = FramingImage {
            width,
            height,
            main_left,
            main_top,
            picture_width,
            picture_height,
            rgb: rgb_ptr,
            coverage: coverage_ptr,
        };
    }
    Ok(())
}

/// 释放 [`framing_ffi_render`] 分配的输出像素；指针为空或已被释放的后果由调用方负责。
///
/// # Safety
///
/// `image` 必须为空，或指向由本库 `framing_ffi_render` 填写、尚未释放的 [`FramingImage`]。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn framing_ffi_image_free(image: *mut FramingImage) {
    if image.is_null() {
        return;
    }
    // SAFETY: 调用方按 # Safety 约定传入有效指针。
    let target = unsafe { &mut *image };
    let count = usize::try_from(target.width.max(0))
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(target.height.max(0)).ok()?))
        .unwrap_or(0);
    if !target.rgb.is_null() && count > 0 {
        // SAFETY: rgb 来自本库的 into_boxed_slice（长度 count*3），这里把所有权收回。
        let slice = std::ptr::slice_from_raw_parts_mut(target.rgb, count * 3);
        // SAFETY: slice 与分配时的长度一致。
        drop(unsafe { Box::from_raw(slice) });
    }
    if !target.coverage.is_null() && count > 0 {
        // SAFETY: coverage 来自本库的 into_boxed_slice（长度 count），这里把所有权收回。
        let slice = std::ptr::slice_from_raw_parts_mut(target.coverage, count);
        // SAFETY: slice 与分配时的长度一致。
        drop(unsafe { Box::from_raw(slice) });
    }
    *target = FramingImage::default();
}
#[cfg(test)]
mod tests {
    use super::*;
    use framing_core::pipeline::render_region;
    use framing_core::pipeline::{RenderInput, RenderOptions, render};

    fn raw(w: u32, h: u32, blur: f64, solid: bool, adaptive: bool) -> RawParams {
        RawParams {
            full_width: w,
            full_height: h,
            main_image_width_rate: 90.0,
            mini_top_bottom_margin: 10.0,
            aspect_w: 0,
            aspect_h: 0,
            landscape_output: false,
            corner_radius: 2.1,
            shadow: 6.0,
            text_bottom_offset: 0.027,
            blur_amount: blur,
            solid_bg: solid,
            adaptive_backdrop: adaptive,
            solid_color: [0.2, 0.4, 0.8],
            text_font: "Sans Bold".to_string(),
            text_opacity: 90.0,
            rows: vec![
                ("FUJIFILM X-T5".to_string(), 2.2),
                ("XF 33mm F1.4 R LM WR".to_string(), 2.2),
                ("50mm f/2.8 1/250s ISO400".to_string(), 2.2),
            ],
        }
    }

    fn image(w: u32, h: u32, dark: bool) -> RgbImage {
        let mut pixels = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let base = if dark { 18 } else { 150 };
                let wave = ((x * 255 / w + y * 255 / h) / 2) as u8;
                pixels.push(base + wave / 3);
                pixels.push(base + (255 - wave) / 4);
                pixels.push(base / 2 + wave / 5);
            }
        }
        RgbImage {
            width: w,
            height: h,
            pixels,
        }
    }

    fn whole_vs_region(w: u32, h: u32, dark: bool, blur: f64, solid: bool, adaptive: bool) {
        let raw = raw(w, h, blur, solid, adaptive);
        let book = font_book().expect("font book");
        let config = build_config(&raw, book).expect("config");
        let picture = image(w, h, dark);
        let exif = Exif::default();
        let options = RenderOptions {
            progress: &|_| {},
            cancelled: &|| false,
        };
        let input = RenderInput {
            image: &picture,
            full_width: w,
            full_height: h,
            exif: None,
            config: &config,
            book,
            read_logo: &no_logo,
        };
        let rendered = render(&input, &options).expect("render");
        let whole = rendered.composite;
        let region_input = RegionInput {
            image: &picture,
            main_left: 0,
            main_top: 0,
            full_width: w,
            full_height: h,
            scale: 1.0,
            exif: Some(exif),
            config: &config,
            book,
            read_logo: &no_logo,
            prepared_text: None,
        };
        let whole_region = Region {
            left: 0,
            top: 0,
            width: whole.width,
            height: whole.height,
        };
        let out = render_region(&region_input, &whole_region).expect("region whole");
        assert_eq!(
            (out.composite.width, out.composite.height),
            (whole.width, whole.height)
        );
        let mut total = 0u64;
        let mut large = 0u64;
        let mut max = 0i32;
        for (a, b) in out.composite.pixels.iter().zip(whole.pixels.iter()) {
            let d = (i32::from(*a) - i32::from(*b)).abs();
            total += d as u64;
            if d > 8 {
                large += 1;
            }
            max = max.max(d);
        }
        let count = whole.pixels.len() as u64;
        eprintln!(
            "whole-vs-region dark={dark} blur={blur} solid={solid} adaptive={adaptive}: canvas {}x{}, mean_abs={:.4}, max={}, >8: {:.3}%",
            whole.width,
            whole.height,
            total as f64 / count as f64,
            max,
            100.0 * large as f64 / count as f64
        );
        assert!((total as f64 / count as f64) < 3.0);
        assert!((large as f64 / count as f64) < 0.02);

        // a window of the region render must equal the same crop of the whole region render
        let win = Region {
            left: whole.width / 5,
            top: whole.height / 7,
            width: whole.width / 3,
            height: whole.height / 4,
        };
        let part = render_region(&region_input, &win).expect("region window");
        for y in 0..part.composite.height {
            for x in 0..part.composite.width {
                for c in 0..3 {
                    let a =
                        part.composite.pixels[((y * part.composite.width + x) * 3 + c) as usize];
                    let b = out.composite.pixels
                        [(((y + win.top) * out.composite.width + x + win.left) * 3 + c) as usize];
                    assert!(
                        (i32::from(a) - i32::from(b)).abs() <= 1,
                        "window pixel mismatch at {x},{y},{c}: {a} vs {b}"
                    );
                }
                let a = part.coverage.pixels[(y * part.composite.width + x) as usize];
                let b = out.coverage.pixels
                    [((y + win.top) * out.composite.width + x + win.left) as usize];
                assert_eq!(a, b);
            }
        }
    }

    #[test]
    fn region_matches_whole_render() {
        whole_vs_region(480, 320, true, 10.0, false, true);
        whole_vs_region(480, 320, false, 10.0, false, true);
        whole_vs_region(480, 320, false, 10.0, false, false);
        whole_vs_region(480, 320, true, 10.0, true, true);
    }

    #[test]
    fn preview_scale_and_timings() {
        let book = font_book().expect("font book");
        let raw = raw(6000, 4000, 10.0, false, true);
        let config = build_config(&raw, book).expect("config");
        let started = std::time::Instant::now();
        let full = image(6000, 4000, false);
        let preview = {
            let w = 1280u32;
            let h = 853u32;
            let mut pixels = Vec::with_capacity((w * h * 3) as usize);
            for y in 0..h {
                for x in 0..w {
                    let sx = x * 6000 / w;
                    let sy = y * 4000 / h;
                    let si = ((sy * 6000 + sx) * 3) as usize;
                    pixels.extend_from_slice(&full.pixels[si..si + 3]);
                }
            }
            RgbImage {
                width: w,
                height: h,
                pixels,
            }
        };
        eprintln!("fixture build: {:?}", started.elapsed());
        let options = RenderOptions {
            progress: &|_| {},
            cancelled: &|| false,
        };
        let input = RenderInput {
            image: &preview,
            full_width: 6000,
            full_height: 4000,
            exif: None,
            config: &config,
            book,
            read_logo: &no_logo,
        };
        let t = std::time::Instant::now();
        let rendered = render(&input, &options).expect("preview render");
        eprintln!(
            "whole preview 1280x853: {:?} -> {}x{}",
            t.elapsed(),
            rendered.composite.width,
            rendered.composite.height
        );

        let layout_out = rendered.geometry.bg;
        eprintln!(
            "layout: {}x{} main {}x{}",
            layout_out.w, layout_out.h, rendered.geometry.main.left, rendered.geometry.main.top
        );
        let region_input = RegionInput {
            image: &preview,
            main_left: 0,
            main_top: 0,
            full_width: 6000,
            full_height: 4000,
            scale: f64::from(preview.width) / 6000.0,
            exif: None,
            config: &config,
            book,
            read_logo: &no_logo,
            prepared_text: None,
        };
        let t = std::time::Instant::now();
        let out = render_region(
            &region_input,
            &Region {
                left: 0,
                top: 0,
                width: layout_out.w,
                height: layout_out.h,
            },
        )
        .expect("region preview");
        eprintln!(
            "region preview: {:?} -> {}x{}",
            t.elapsed(),
            out.composite.width,
            out.composite.height
        );

        // full-scale windowed render: 1600x1000 viewport at 100% zoom, input window 1400x700
        let win_w = 1400u32;
        let win_h = 700u32;
        let win_left = 2000u32;
        let win_top = 1500u32;
        let mut pixels = Vec::with_capacity((win_w * win_h * 3) as usize);
        for y in 0..win_h {
            for x in 0..win_w {
                let si = (((y + win_top) * 6000 + x + win_left) * 3) as usize;
                pixels.extend_from_slice(&full.pixels[si..si + 3]);
            }
        }
        let window = RgbImage {
            width: win_w,
            height: win_h,
            pixels,
        };
        let region_input = RegionInput {
            image: &window,
            main_left: win_left,
            main_top: win_top,
            full_width: 6000,
            full_height: 4000,
            scale: 1.0,
            exif: None,
            config: &config,
            book,
            read_logo: &no_logo,
            prepared_text: None,
        };
        let t = std::time::Instant::now();
        let out = render_region(
            &region_input,
            &Region {
                left: 3000,
                top: 1700,
                width: 1600,
                height: 1000,
            },
        )
        .expect("region zoom");
        eprintln!(
            "region zoom 1600x1000: {:?} -> {}x{}",
            t.elapsed(),
            out.composite.width,
            out.composite.height
        );
        let t = std::time::Instant::now();
        let out = render_region(
            &region_input,
            &Region {
                left: 0,
                top: 0,
                width: 1600,
                height: 1000,
            },
        )
        .expect("region zoom again");
        eprintln!(
            "region zoom again: {:?} -> {}x{}",
            t.elapsed(),
            out.composite.width,
            out.composite.height
        );
    }
}
