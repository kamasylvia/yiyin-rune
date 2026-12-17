//! 文字栅格对照测试的公共辅助函数。

use std::path::{Path, PathBuf};

use serde_json::Value;
use framing_core::exif::model::Exif;
use framing_core::font::parse_font;
use framing_core::text::layout::SegmentType;

pub fn sorted_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

#[expect(
    clippy::expect_used,
    reason = "对照测试辅助函数读取固定黄金语料，字段缺失或类型不符时应直接失败"
)]
pub fn read_exif(path: &Path) -> Exif {
    let text = std::fs::read_to_string(path).expect("读取 exif.json 失败");
    let value: Value = serde_json::from_str(&text).expect("解析 exif.json 失败");
    if value.is_null() {
        return Exif::default();
    }
    let object = value.as_object().expect("exif.json 不是对象");
    let field = |key: &str| -> String {
        let text = match object.get(key) {
            Some(Value::String(text)) => Some(text.as_str()),
            None => Some(""),
            Some(_) => None,
        };
        let message = format!("exif.json 的 {key} 不是字符串");
        text.expect(&message).to_string()
    };
    Exif {
        make: field("Make"),
        model: field("Model"),
        lens_make: field("LensMake"),
        lens_model: field("LensModel"),
        exposure_time: field("ExposureTime"),
        f_number: field("FNumber"),
        iso: field("ISO"),
        focal_length: field("FocalLength"),
        equivalent_focal_length: field("FocalLengthIn35mmFormat"),
        exposure_program: field("ExposureProgram"),
        date_time_original: field("DateTimeOriginal"),
        exposure_compensation: field("ExposureCompensation"),
        metering_mode: field("MeteringMode"),
        white_balance: field("WhiteBalance"),
    }
}

#[expect(
    clippy::expect_used,
    reason = "对照测试读取固定黄金 PNG，解码失败应直接失败"
)]
pub fn decode_png_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).expect("打开黄金 PNG 失败");
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().expect("读取 PNG 头失败");
    let mut buffer = vec![0_u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).expect("解码 PNG 失败");
    assert_eq!(info.color_type, png::ColorType::Rgba, "黄金 PNG 应为 RGBA");
    assert_eq!(info.bit_depth, png::BitDepth::Eight, "黄金 PNG 应为 8 位");
    (info.width, info.height, buffer)
}

pub fn alpha_metrics(
    golden: &[u8],
    golden_w: u32,
    golden_h: u32,
    rust: &[u8],
    rust_w: u32,
    rust_h: u32,
) -> (f64, f64) {
    let golden_w = usize::try_from(golden_w).unwrap_or(0);
    let golden_h = usize::try_from(golden_h).unwrap_or(0);
    let rust_w = usize::try_from(rust_w).unwrap_or(0);
    let rust_h = usize::try_from(rust_h).unwrap_or(0);
    let width = golden_w.max(rust_w);
    let height = golden_h.max(rust_h);
    let mut intersection = 0_u64;
    let mut union = 0_u64;
    let mut diff_sum = 0_u64;
    let golden_at = |x: usize, y: usize| -> u8 {
        if x < golden_w && y < golden_h {
            golden[(y * golden_w + x) * 4 + 3]
        } else {
            0
        }
    };
    let rust_at = |x: usize, y: usize| -> u8 {
        if x < rust_w && y < rust_h {
            rust[(y * rust_w + x) * 4 + 3]
        } else {
            0
        }
    };
    for y in 0..height {
        for x in 0..width {
            let g = u32::from(golden_at(x, y));
            let r = u32::from(rust_at(x, y));
            let gm = g >= 128;
            let rm = r >= 128;
            union += u64::from(gm || rm);
            intersection += u64::from(gm && rm);
            diff_sum += u64::from(g.abs_diff(r));
        }
    }
    let iou = if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    };
    let pixels = (width * height) as f64;
    let mad = if pixels == 0.0 {
        0.0
    } else {
        diff_sum as f64 / pixels
    };
    (iou, mad)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "测试辅助函数把图标段坐标裁到画布范围内后取整"
)]
pub fn icon_region(
    layer: &framing_core::text::layers::LayerGeometry,
    width: usize,
    height: usize,
) -> Vec<bool> {
    let mut region = vec![false; width * height];
    let max_x = width as f64;
    let max_y = height as f64;
    for segment in &layer.segments {
        if segment.kind == SegmentType::Text {
            continue;
        }
        let left = segment.x.floor().clamp(0.0, max_x) as usize;
        let top = segment.y.floor().clamp(0.0, max_y) as usize;
        let right = (segment.x + segment.w).ceil().clamp(0.0, max_x) as usize;
        let bottom = (segment.y + segment.h).ceil().clamp(0.0, max_y) as usize;
        for y in top..bottom {
            for x in left..right {
                region[y * width + x] = true;
            }
        }
    }
    region
}

#[expect(
    clippy::too_many_arguments,
    reason = "两幅图各自的指针、宽高与区域掩码需要同时传入才能按区比较"
)]
pub fn alpha_metrics_in(
    golden: &[u8],
    golden_w: u32,
    golden_h: u32,
    rust: &[u8],
    rust_w: u32,
    rust_h: u32,
    region: &[bool],
    width: usize,
    height: usize,
) -> (f64, f64) {
    let golden_w = usize::try_from(golden_w).unwrap_or(0);
    let golden_h = usize::try_from(golden_h).unwrap_or(0);
    let rust_w = usize::try_from(rust_w).unwrap_or(0);
    let rust_h = usize::try_from(rust_h).unwrap_or(0);
    let mut intersection = 0_u64;
    let mut union = 0_u64;
    let mut diff_sum = 0_u64;
    let mut pixels = 0_u64;
    for y in 0..height {
        for x in 0..width {
            if !region[y * width + x] {
                continue;
            }
            pixels += 1;
            let g = if x < golden_w && y < golden_h {
                u32::from(golden[(y * golden_w + x) * 4 + 3])
            } else {
                0
            };
            let r = if x < rust_w && y < rust_h {
                u32::from(rust[(y * rust_w + x) * 4 + 3])
            } else {
                0
            };
            let gm = g >= 128;
            let rm = r >= 128;
            union += u64::from(gm || rm);
            intersection += u64::from(gm && rm);
            diff_sum += u64::from(g.abs_diff(r));
        }
    }
    let iou = if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    };
    let mad = if pixels == 0 {
        0.0
    } else {
        diff_sum as f64 / pixels as f64
    };
    (iou, mad)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    Text,
    Bold,
    Icon,
    Mixed,
}

impl LayerKind {
    fn label(self) -> &'static str {
        match self {
            Self::Text => "PingFang 纯文字",
            Self::Bold => "含合成粗体",
            Self::Icon => "含图标",
            Self::Mixed => "混合",
        }
    }

    fn thresholds(self) -> (f64, f64) {
        match self {
            Self::Text => (0.995, 0.2),
            Self::Bold => (0.90, 8.0),
            Self::Icon => (0.985, 2.0),
            Self::Mixed => (0.0, f64::INFINITY),
        }
    }
}

pub fn first_family(font: &str) -> String {
    let css = parse_font(font);
    css.families
        .first()
        .map(|family| family.trim().trim_matches(['"', '\'']).to_string())
        .unwrap_or_default()
}

pub fn classify(layer: &framing_core::text::layers::LayerGeometry) -> LayerKind {
    let has_icon = layer
        .segments
        .iter()
        .any(|segment| segment.kind != SegmentType::Text);
    let has_synthetic_bold = layer.segments.iter().any(|segment| {
        segment.kind == SegmentType::Text
            && parse_font(&segment.font).bold
            && first_family(&segment.font) != "PingFang SC"
    });
    match (has_icon, has_synthetic_bold) {
        (true, true) => LayerKind::Mixed,
        (true, false) => LayerKind::Icon,
        (false, true) => LayerKind::Bold,
        (false, false) => LayerKind::Text,
    }
}

#[derive(Debug)]
pub struct Extremes {
    pub min_iou: f64,
    pub max_mad: f64,
    pub min_iou_label: String,
    pub max_mad_label: String,
}

impl Extremes {
    fn new() -> Self {
        Self {
            min_iou: 1.0,
            max_mad: 0.0,
            min_iou_label: String::new(),
            max_mad_label: String::new(),
        }
    }

    fn record(&mut self, label: &str, iou: f64, mad: f64) {
        if iou < self.min_iou {
            self.min_iou = iou;
            self.min_iou_label = label.to_string();
        }
        if mad > self.max_mad {
            self.max_mad = mad;
            self.max_mad_label = label.to_string();
        }
    }
}

#[derive(Debug)]
pub struct ClassStats {
    pub count: usize,
    pub exact: usize,
    pub whole: Extremes,
    pub icon: Extremes,
    pub text: Extremes,
}

impl ClassStats {
    pub fn new() -> Self {
        Self {
            count: 0,
            exact: 0,
            whole: Extremes::new(),
            icon: Extremes::new(),
            text: Extremes::new(),
        }
    }

    fn record(&mut self, label: &str, iou: f64, mad: f64) {
        self.count += 1;
        if mad == 0.0 {
            self.exact += 1;
        }
        self.whole.record(label, iou, mad);
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "exact 表示混合层是否逐像素全同，与计数语义一一对应"
    )]
    fn record_mixed(&mut self, label: &str, exact: bool, icon: (f64, f64), text: (f64, f64)) {
        self.count += 1;
        if exact {
            self.exact += 1;
        }
        self.icon.record(label, icon.0, icon.1);
        self.text.record(label, text.0, text.1);
    }
}

pub fn is_special_layer(case: &str, fixture: &str, layer_index: usize) -> bool {
    case == "font-fredericka" && fixture == "dji_fc3582_small_dark3" && layer_index == 1
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "对照测试辅助函数，一个布尔参数区分是否最后一层"
)]
pub fn is_canvas_height_exception(case: &str, fixture: &str, is_last: bool) -> bool {
    is_last
        && fixture == "dji_fc3582_small_dark3"
        && (case == "font-chunfeng" || case == "font-fredericka")
}

#[expect(
    clippy::too_many_arguments,
    reason = "对照测试辅助函数，把一层的结果与两侧图像数据一并传入"
)]
pub fn record_layer(
    kind: LayerKind,
    entry: &mut ClassStats,
    layer: &framing_core::text::layers::LayerGeometry,
    golden_rgba: &[u8],
    golden_w: u32,
    golden_h: u32,
    rust_rgba: &[u8],
    rust_w: u32,
    rust_h: u32,
    label: &str,
    iou: f64,
    mad: f64,
    failures: &mut Vec<String>,
) {
    if kind == LayerKind::Mixed {
        let width = usize::try_from(golden_w.max(rust_w)).unwrap_or(0);
        let height = usize::try_from(golden_h.max(rust_h)).unwrap_or(0);
        let icon_mask = icon_region(layer, width, height);
        let icon = alpha_metrics_in(
            golden_rgba,
            golden_w,
            golden_h,
            rust_rgba,
            rust_w,
            rust_h,
            &icon_mask,
            width,
            height,
        );
        let text_mask: Vec<bool> = icon_mask.iter().map(|&value| !value).collect();
        let text = alpha_metrics_in(
            golden_rgba,
            golden_w,
            golden_h,
            rust_rgba,
            rust_w,
            rust_h,
            &text_mask,
            width,
            height,
        );
        entry.record_mixed(label, mad == 0.0, icon, text);
        let (icon_min_iou, icon_max_mad) = LayerKind::Icon.thresholds();
        let (text_min_iou, text_max_mad) = LayerKind::Bold.thresholds();
        if icon.0 < icon_min_iou || icon.1 > icon_max_mad {
            failures.push(format!(
                "{label} [混合] 图标区 IoU {:.4} < {icon_min_iou} 或平均差 {:.3} > {icon_max_mad}",
                icon.0, icon.1
            ));
        }
        if text.0 < text_min_iou || text.1 > text_max_mad {
            failures.push(format!(
                "{label} [混合] 文字区 IoU {:.4} < {text_min_iou} 或平均差 {:.3} > {text_max_mad}",
                text.0, text.1
            ));
        }
        return;
    }
    entry.record(label, iou, mad);
    let (min_iou, max_mad) = kind.thresholds();
    if iou < min_iou || mad > max_mad {
        failures.push(format!(
            "{label} [{}] IoU {iou:.4} < {min_iou} 或平均差 {mad:.3} > {max_mad}",
            kind.label()
        ));
    }
}
