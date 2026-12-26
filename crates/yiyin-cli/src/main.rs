//! yiyin 命令行程序：提供默认配置输出、EXIF 读取与几何计算入口。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use framing_core::config::{Config, ConfigPaths, Options, parse_config};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::geom::{Layout as GeometryLayout, TextLayer, bg_size, layout, reset_size};
use framing_core::text::measure::measure;
use serde_json::{Value, json};

mod bench;
mod codec;
mod inbox;
mod job;
mod render_steps;
mod render_text;
mod run;
mod text_geometry;
mod watch;

/// yiyin 命令行入口。
#[derive(Debug, Parser)]
#[command(name = "yiyin-cli", version = env!("CARGO_PKG_VERSION"))]
struct Cli {
    /// 子命令。
    #[command(subcommand)]
    command: Command,
}

/// 顶层子命令。
#[derive(Debug, Subcommand)]
enum Command {
    /// 配置相关操作。
    Config {
        /// 配置操作。
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// 读取图片 EXIF 并按遗留格式输出 14 个字段的 JSON。
    Exif {
        /// 按顺序处理的图片路径。
        #[arg(required = true)]
        images: Vec<PathBuf>,
    },
    /// 从黄金 geometry.json 与 effective-config.json 计算版面几何并输出 JSON。
    Layout {
        /// 黄金转储的 geometry.json 路径。
        #[arg(long)]
        geometry: PathBuf,
        /// 当次运行的 effective-config.json 路径。
        #[arg(long)]
        config: PathBuf,
    },
    /// 量一批 CSS font 字符串与文本，输出与 measureText 黄金表对齐的 JSON。
    Measure {
        /// 字体目录（含四个内置字体文件）。
        #[arg(long)]
        font_dir: PathBuf,
        /// 输入 JSON 路径：数组元素为 {"font": ..., "text": ...}。
        #[arg(long)]
        inputs: PathBuf,
    },
    /// 按黄金几何尺寸与生效配置计算文字图层几何并输出 JSON。
    TextGeometry {
        /// 黄金转储的 geometry.json 路径（只读取 input 尺寸）。
        #[arg(long)]
        geometry: PathBuf,
        /// 当次运行的 effective-config.json 路径。
        #[arg(long)]
        config: PathBuf,
        /// 14 个字符串字段的 EXIF JSON 路径。
        #[arg(long)]
        exif: PathBuf,
        /// 字体目录（含四个内置字体文件）。
        #[arg(long)]
        font_dir: PathBuf,
        /// 品牌图标目录。
        #[arg(long)]
        logo_dir: PathBuf,
    },
    /// 计算文字图层几何并把每个图层栅格化成 PNG。
    RenderText {
        /// 黄金转储的 geometry.json 路径（只读取 input 尺寸）。
        #[arg(long)]
        geometry: PathBuf,
        /// 当次运行的 effective-config.json 路径。
        #[arg(long)]
        config: PathBuf,
        /// 14 个字符串字段的 EXIF JSON 路径。
        #[arg(long)]
        exif: PathBuf,
        /// 字体目录（含四个内置字体文件）。
        #[arg(long)]
        font_dir: PathBuf,
        /// 品牌图标目录。
        #[arg(long)]
        logo_dir: PathBuf,
        /// 输出目录（不存在时创建）。
        #[arg(long)]
        out: PathBuf,
    },
    /// 按阶段跑背景、遮罩、文字与合成并写出中间图（开发用）。
    RenderSteps {
        /// 黄金用例目录（含 effective-config.json 与 dump/<夹具>/）。
        #[arg(long)]
        golden: PathBuf,
        /// 夹具名（dump 下的目录名，也是缺省照片文件名）。
        #[arg(long)]
        fixture: String,
        /// 输出目录（不存在时创建）。
        #[arg(long)]
        out: PathBuf,
        /// 照片路径；缺省是 .work/rust-migration/fixtures/<夹具名>.jpg。
        #[arg(long)]
        image: Option<PathBuf>,
    },
    /// 探测图片文件头，可选解码成 PNG（开发用）。
    Probe {
        /// 输入图片文件路径。
        #[arg(long = "in", value_name = "文件")]
        input: PathBuf,
        /// 读到文件头后再解码像素并输出耗时。
        #[arg(long)]
        decode: bool,
        /// JPEG 缩小解码比例：half、quarter 或 eighth。
        #[arg(long)]
        scale: Option<String>,
        /// 把转正后的 RGB8 像素存成 PNG。
        #[arg(long = "save-png")]
        save_png: Option<PathBuf>,
        /// 像素上限（百万像素）；缺省 512。
        #[arg(long = "max-megapixels")]
        max_megapixels: Option<u64>,
    },
    /// 按任务文件批量渲染、编码并写出输出与转储。
    Run {
        /// `run` 子命令参数。
        #[command(flatten)]
        args: run::RunArgs,
    },
    /// 对单张照片测量预览、刷新与导出的耗时。
    Bench {
        /// `bench` 子命令参数。
        #[command(flatten)]
        args: bench::BenchArgs,
    },
    /// 按 `autoImport` 规则试运行、写入待入队台账或列出台账。
    Inbox {
        /// `inbox` 子命令参数。
        #[command(flatten)]
        args: inbox::InboxArgs,
    },
    /// 按 `autoImport` 规则循环扫描，把稳定文件登记为待入队。
    Watch {
        /// `watch` 子命令参数。
        #[command(flatten)]
        args: watch::WatchArgs,
    },
    /// 把图片解码成 RGB8 后编码为 JPEG 或 WebP（开发用）。
    Encode {
        /// 输入图片文件路径。
        #[arg(long = "in", value_name = "文件")]
        input: PathBuf,
        /// 输出格式：jpeg 或 webp。
        #[arg(long)]
        format: String,
        /// 质量 1 到 100。
        #[arg(long)]
        quality: u8,
        /// JPEG 色度采样：420（缺省）或 444。
        #[arg(long)]
        chroma: Option<String>,
        /// 输出文件路径。
        #[arg(long)]
        out: PathBuf,
        /// 提供元数据的原图路径。
        #[arg(long)]
        source: Option<PathBuf>,
        /// 像素上限（百万像素）；缺省 512。
        #[arg(long = "max-megapixels")]
        max_megapixels: Option<u64>,
    },
}

/// `config` 子命令。
#[derive(Debug, Subcommand)]
enum ConfigAction {
    /// 打印默认配置 JSON。
    Default {
        /// 写入配置与版本更新信息的版本号。
        #[arg(long)]
        version: String,
    },
}

fn default_config_text(version: &str) -> String {
    let paths = ConfigPaths::new(
        "<dir>",
        "<output>",
        "<cacheDir>",
        "<staticDir>",
        "<font.path>",
        "<font.dir>",
    );
    Config::default_for(version, paths).to_json_string()
}

fn data_error(message: impl Into<String>) -> framing_core::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into()).into()
}

fn read_json(path: &Path) -> Result<Value, framing_core::Error> {
    let text = std::fs::read_to_string(path)?;
    serde_json::from_str(&text)
        .map_err(|error| data_error(format!("{} 不是合法 JSON：{error}", path.display())))
}

fn object_u32(object: &Value, key: &str, context: &str) -> Result<u32, framing_core::Error> {
    let value = object
        .get(key)
        .ok_or_else(|| data_error(format!("{context} 缺少 {key}")))?;
    let number = value
        .as_u64()
        .ok_or_else(|| data_error(format!("{context}.{key} 不是非负整数")))?;
    u32::try_from(number).map_err(|_| data_error(format!("{context}.{key} 超出 u32 范围")))
}

fn object_f64(object: &Value, key: &str, context: &str) -> Result<f64, framing_core::Error> {
    let value = object
        .get(key)
        .ok_or_else(|| data_error(format!("{context} 缺少 {key}")))?;
    value
        .as_f64()
        .ok_or_else(|| data_error(format!("{context}.{key} 不是数值")))
}

fn layout_from_files(
    geometry_path: &Path,
    config_path: &Path,
) -> Result<GeometryLayout, framing_core::Error> {
    let geometry = read_json(geometry_path)?;
    let input = geometry
        .get("input")
        .ok_or_else(|| data_error("geometry.json 缺少 input"))?;
    let width = object_u32(input, "orientedWidth", "input")?;
    let height = object_u32(input, "orientedHeight", "input")?;

    let config_text = std::fs::read_to_string(config_path)?;
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    let (config, _warnings) = parse_config(Some(&config_text), &defaults);
    let options: Options = config.options;

    let empty: Vec<Value> = Vec::new();
    let raw_texts = match geometry.get("texts") {
        Some(Value::Array(items)) => items,
        Some(Value::Null) | None => &empty,
        Some(_) => return Err(data_error("geometry.json 的 texts 不是数组")),
    };
    let mut layers = Vec::with_capacity(raw_texts.len());
    for (index, item) in raw_texts.iter().enumerate() {
        let context = format!("texts[{index}]");
        let w = object_u32(item, "w", &context)?;
        let h = object_f64(item, "h", &context)?;
        layers.push(TextLayer { w, h });
    }

    // 转储里最后一层的 h 已加过底部间距，先按第一次估出的背景高还原成测量高度。
    let reset = reset_size(width, height, &options);
    let first_bg = bg_size(width, height, reset, Some(height), &options);
    let bottom_offset = f64::from(first_bg.h) * 0.027;
    if let Some(last) = layers.last_mut() {
        last.h -= bottom_offset;
    }
    Ok(layout(width, height, &options, &layers))
}

fn layout_json(result: &GeometryLayout) -> Value {
    let texts: Vec<Value> = result
        .texts
        .iter()
        .map(|text| {
            json!({
                "left": text.left,
                "top": text.top,
                "w": text.w,
                "h": text.h,
            })
        })
        .collect();
    json!({
        "reset": {
            "resetW": result.reset.reset_w,
            "resetH": result.reset.reset_h,
        },
        "bg": {"w": result.bg.w, "h": result.bg.h},
        "contentHeight": result.content_height,
        "main": {
            "left": result.main.left,
            "top": result.main.top,
            "w": result.main.w,
            "h": result.main.h,
        },
        "texts": texts,
        "mask": {
            "canvasWidth": result.mask.canvas_width,
            "canvasHeight": result.mask.canvas_height,
            "rate": result.mask.rate,
            "rectX": text_geometry::json_number(result.mask.rect_x),
            "rectY": text_geometry::json_number(result.mask.rect_y),
            "rectWidth": result.mask.rect_width,
            "rectHeight": result.mask.rect_height,
            "cornerRadius": result.mask.corner_radius,
            "blur": result.mask.blur,
        },
    })
}

fn measure_json(font_dir: &Path, inputs_path: &Path) -> Result<Value, framing_core::Error> {
    let inputs = read_json(inputs_path)?;
    let pairs = inputs
        .as_array()
        .ok_or_else(|| data_error("measure 输入不是数组"))?;
    let system = SystemFonts::scan();
    let book = FontBook::load(font_dir, &system);
    let mut out = Vec::with_capacity(pairs.len());
    for (index, pair) in pairs.iter().enumerate() {
        let context = format!("输入[{index}]");
        let font = pair
            .get("font")
            .and_then(Value::as_str)
            .ok_or_else(|| data_error(format!("{context} 缺少字符串 font")))?;
        let text = pair
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| data_error(format!("{context} 缺少字符串 text")))?;
        let metrics = measure(&book, font, text);
        out.push(json!({
            "width": f64::from(metrics.width),
            "left": f64::from(metrics.left),
            "right": f64::from(metrics.right),
            "ascent": f64::from(metrics.ascent),
            "descent": f64::from(metrics.descent),
        }));
    }
    Ok(json!({ "out": out }))
}

/// 解析命令行并执行对应动作。
fn main() -> Result<(), framing_core::Error> {
    let cli = Cli::parse();
    match cli.command {
        Command::Run { args } => {
            if !run::run(&args)? {
                return Err(data_error("有输入文件处理失败"));
            }
        }
        Command::Bench { args } => {
            bench::run(&args)?;
        }
        Command::Config {
            action: ConfigAction::Default { version },
        } => {
            println!("{}", default_config_text(&version));
        }
        Command::Exif { images } => {
            for path in images {
                let bytes = std::fs::read(&path)?;
                match framing_core::exif::parse::read(&bytes)? {
                    Some(exif) => println!("{}", exif.to_json_string()),
                    None => println!("null"),
                }
            }
        }
        Command::Layout { geometry, config } => {
            let result = layout_from_files(&geometry, &config)?;
            let text = serde_json::to_string(&layout_json(&result))
                .map_err(|error| data_error(format!("序列化布局失败：{error}")))?;
            println!("{text}");
        }
        Command::Measure { font_dir, inputs } => {
            let value = measure_json(&font_dir, &inputs)?;
            let text = serde_json::to_string(&value)
                .map_err(|error| data_error(format!("序列化测量结果失败：{error}")))?;
            println!("{text}");
        }
        Command::TextGeometry {
            geometry,
            config,
            exif,
            font_dir,
            logo_dir,
        } => {
            let value = text_geometry::run(&geometry, &config, &exif, &font_dir, &logo_dir)?;
            let text = serde_json::to_string(&value)
                .map_err(|error| data_error(format!("序列化文字几何失败：{error}")))?;
            println!("{text}");
        }
        Command::RenderText {
            geometry,
            config,
            exif,
            font_dir,
            logo_dir,
            out,
        } => {
            render_text::run(&geometry, &config, &exif, &font_dir, &logo_dir, &out)?;
        }
        Command::RenderSteps {
            golden,
            fixture,
            out,
            image,
        } => {
            render_steps::run(&golden, &fixture, &out, image.as_deref())?;
        }
        Command::Probe {
            input,
            decode,
            scale,
            save_png,
            max_megapixels,
        } => {
            codec::run_probe(
                &input,
                if decode {
                    codec::ProbeMode::Decode
                } else {
                    codec::ProbeMode::HeaderOnly
                },
                scale.as_deref(),
                save_png.as_deref(),
                max_megapixels,
            )?;
        }
        Command::Encode {
            input,
            format,
            quality,
            chroma,
            out,
            source,
            max_megapixels,
        } => {
            codec::run_encode(
                &input,
                &format,
                quality,
                chroma.as_deref(),
                &out,
                source.as_deref(),
                max_megapixels,
            )?;
        }
        Command::Inbox { args } => inbox::run(&args)?,
        Command::Watch { args } => watch::run(&args)?,
    }
    Ok(())
}
