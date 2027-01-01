//! 整图管线：按遗留 `genWatermark()` 的顺序把版面、文字、背景、遮罩、合成与编码串起来。
//!
//! 版面与文字几何始终按整图坐标（`full_width × full_height`）计算；传给管线的
//! [`RgbImage`] 可以是整图，也可以是按比例缩小的预览图。渲染时各尺寸、落点与字号
//! 乘 `scale = image.width / full_width`，[`Rendered::geometry`] 永远保持整图坐标。
//!
//! 本模块是纯函数：不读文件、不起线程，图标内容通过调用方的 `read_logo` 回调取得。

mod geometry;
mod region;
mod wgpu_compositor;

pub use geometry::{Geometry, GeometryComposite, GeometryInput, GeometryMask, GeometryText};
pub use region::{
    PreparedText, Region, RegionInput, RegionOutput, prepare_text, render_region,
    render_region_with_backdrop,
};

/// 预热可选的 wgpu 后端；未启用或设备不可用返回 `false`。
pub fn warmup_wgpu() -> bool {
    wgpu_compositor::warmup()
}

use crate::codec::{
    ChromaSubsampling, DecodedImage, HeicOptions, JpegOptions, OutputMetadata, WebpOptions,
    encode_heic, encode_jpeg, encode_webp,
};
use crate::config::Config;
use crate::error::Error;
use crate::exif::model::Exif;
use crate::font::FontBook;
use crate::geom::{
    BgSize, MainPlacement, MaskGeometry, Position, TextLayer, TextPlacement, bg_size,
    content_height, mask_geometry, place_main, place_texts, reset_size,
};
use crate::render::bg::{background_blur, background_solid};
use crate::render::composite::{TextOverlay, composite};
use crate::render::image::RgbImage;
use crate::render::mask::{
    ShadowMask, apply_overlay, average_brightness, overlay_gray, shadow_mask_over,
};
use crate::render::resize::resize_rgb;
use crate::text::layers::build_layers_with_canvas;
use crate::text::raster::{RasterImage, Rasterizer};

/// 输出格式（编码管线支持 JPEG、WebP 与 HEIC）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    /// JPEG。
    #[default]
    Jpeg,
    /// WebP。
    Webp,
    /// HEIC（HEIF 容器 + HEVC，由 libheif 编码）。
    Heic,
}

impl OutputFormat {
    /// 该格式是否能无损编码：WebP（VP8L）与 HEIC（x265 lossless）可以，JPEG 不行。
    pub fn supports_lossless(self) -> bool {
        matches!(self, OutputFormat::Webp | OutputFormat::Heic)
    }

    /// 返回小写格式名（`"jpeg"`、`"webp"` 或 `"heic"`）。
    ///
    /// ```
    /// assert_eq!(framing_core::pipeline::OutputFormat::Jpeg.as_str(), "jpeg");
    /// assert_eq!(framing_core::pipeline::OutputFormat::Webp.as_str(), "webp");
    /// assert_eq!(framing_core::pipeline::OutputFormat::Heic.as_str(), "heic");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Heic => "heic",
        }
    }

    /// 按配置里的 `options.output_format` 取格式；`heif` 视为 `heic`，其余归一化为 JPEG。
    ///
    /// ```
    /// use framing_core::pipeline::OutputFormat;
    /// assert_eq!(OutputFormat::from_config("webp"), OutputFormat::Webp);
    /// assert_eq!(OutputFormat::from_config("heif"), OutputFormat::Heic);
    /// assert_eq!(OutputFormat::from_config("png"), OutputFormat::Jpeg);
    /// ```
    pub fn from_config(value: &str) -> Self {
        match value {
            "webp" => Self::Webp,
            "heic" | "heif" => Self::Heic,
            _ => Self::Jpeg,
        }
    }
}

/// 管线输入。
pub struct RenderInput<'a> {
    /// 主图像素，已转正、已在 sRGB；可以是整图，也可以是按比例缩小的预览。
    pub image: &'a RgbImage,
    /// 原图转正后的完整宽度（像素）。
    pub full_width: u32,
    /// 原图转正后的完整高度（像素）。
    pub full_height: u32,
    /// 14 个字段的 EXIF；没有或全空时为 `None`。
    pub exif: Option<Exif>,
    /// 生效配置。
    pub config: &'a Config,
    /// 字体簿。
    pub book: &'a FontBook,
    /// 按图标地址或文件名读取 SVG 文本的回调；读不到返回 `None`。
    pub read_logo: &'a dyn Fn(&str) -> Option<String>,
}

impl std::fmt::Debug for RenderInput<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RenderInput")
            .field("image", &(self.image.width, self.image.height))
            .field("full_width", &self.full_width)
            .field("full_height", &self.full_height)
            .field("exif", &self.exif)
            .field("config", &self.config)
            .field("book", &self.book)
            .field("read_logo", &"<callback>")
            .finish()
    }
}

/// 管线控制回调。
pub struct RenderOptions<'a> {
    /// 进度回调，里程碑为 1、10、20、30、50、60、70、90、100。
    pub progress: &'a dyn Fn(u8),
    /// 取消标志；每个里程碑之间检查，返回真时以 [`Error::Cancelled`] 结束。
    pub cancelled: &'a dyn Fn() -> bool,
}

impl std::fmt::Debug for RenderOptions<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RenderOptions")
            .field("progress", &"<callback>")
            .field("cancelled", &"<callback>")
            .finish()
    }
}

/// 一次渲染的产出；各图像与 `texts` 的栅格图都是当前比例的尺寸。
#[derive(Debug)]
pub struct Rendered {
    /// 成品相对整图的比例：`image.width / full_width`。
    pub scale: f64,
    /// 当前比例的背景图。
    pub bg: RgbImage,
    /// 当前比例的阴影遮罩。
    pub mask: Option<ShadowMask>,
    /// 每个文字图层的当前比例落点与栅格图，顺序与 `geometry.texts` 一致。
    pub texts: Vec<(TextPlacement, RasterImage)>,
    /// 当前比例的合成结果（编码前）。
    pub composite: RgbImage,
    /// 整图坐标的版面数据，与遗留 `geometry.json` 同形。
    pub geometry: Geometry,
    /// 14 个字段的 EXIF；原始输入为空或全空时为 `None`。
    pub exif: Option<Exif>,
    metadata: Option<OutputMetadata>,
}

/// 编码参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncodeOptions {
    /// 输出格式。
    pub format: OutputFormat,
    /// 编码质量（1 到 100）；`max_size_bytes` 为 `Some` 时忽略。
    pub quality: u8,
    /// JPEG 色度采样；WebP 忽略此字段。
    pub chroma: ChromaSubsampling,
    /// 输出大小上限（字节）。`Some` 时忽略 `quality`，在 1 到 100 里二分取
    /// 满足上限的最高质量；最低质量仍超限时输出最低质量结果并标记未达标。
    pub max_size_bytes: Option<u64>,
    /// 无损编码：忽略 `quality` 与 `max_size_bytes`；JPEG 不支持（返回错误）。
    pub lossless: bool,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            format: OutputFormat::Jpeg,
            quality: 100,
            chroma: ChromaSubsampling::F420,
            max_size_bytes: None,
            lossless: false,
        }
    }
}

/// 把 MB 上限换算成字节数（1 MB = 1 000 000 字节）；非正数或非有限值返回 `None`。
pub fn size_limit_bytes(max_size_mb: f64) -> Option<u64> {
    if !max_size_mb.is_finite() || max_size_mb <= 0.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "上限已钳制在正的 u64 可表示范围内"
    )]
    let bytes = (max_size_mb * 1_000_000.0).round().clamp(1.0, 1.0e15) as u64;
    Some(bytes)
}

/// 一次编码的产出与结果说明。
#[derive(Debug)]
pub struct EncodedImage {
    /// 成品字节。
    pub bytes: Vec<u8>,
    /// 实际使用的质量（1 到 100）。
    pub quality: u8,
    /// 未设大小上限时恒为 `true`；设了上限表示成品是否真的不大于上限。
    pub limit_met: bool,
}

/// 把输入错误包上步骤名；取消错误保持原样。
fn at_step(step: &'static str, error: Error) -> Error {
    Error::Pipeline {
        step,
        source: Box::new(error),
    }
}

fn checkpoint(progress: &dyn Fn(u8), cancelled: &dyn Fn() -> bool, value: u8) -> Result<(), Error> {
    progress(value);
    if cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn validate_input(input: &RenderInput<'_>) -> Result<(), Error> {
    if input.full_width == 0 || input.full_height == 0 {
        return Err(Error::invalid_data("整图宽高不能为零"));
    }
    input.image.validate().map(|_| ())
}

/// 把尺寸乘比例后四舍五入为像素数；缩放比例已在入口校验为正的有限数。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "比例为正有限数，结果转为像素数时按 Rust 浮点转整数规则饱和"
)]
fn scaled_dim(value: u32, scale: f64) -> u32 {
    (f64::from(value) * scale).round() as u32
}

/// 把整图坐标的遮罩几何乘比例：整数尺寸取整，浮点字段按比例缩放。
fn scale_mask_geometry(geometry: &MaskGeometry, scale: f64) -> MaskGeometry {
    MaskGeometry {
        canvas_width: scaled_dim(geometry.canvas_width, scale),
        canvas_height: scaled_dim(geometry.canvas_height, scale),
        rate: geometry.rate,
        rect_x: geometry.rect_x * scale,
        rect_y: geometry.rect_y * scale,
        rect_width: scaled_dim(geometry.rect_width, scale),
        rect_height: scaled_dim(geometry.rect_height, scale),
        corner_radius: geometry.corner_radius * scale,
        blur: geometry.blur * scale,
    }
}

/// 用原图解码结果与整图成品尺寸生成写进成品的元数据。
fn metadata_for(source: &DecodedImage, size: BgSize) -> OutputMetadata {
    let patched = DecodedImage {
        format: source.format,
        width: size.w,
        height: size.h,
        pixels: Vec::new(),
        bit_depth: source.bit_depth,
        orientation: source.orientation,
        density: source.density,
        icc: None,
        icc_applied: source.icc_applied,
        exif: source.exif.clone(),
        xmp: source.xmp.clone(),
        iptc: source.iptc.clone(),
    };
    OutputMetadata::from_decoded(&patched)
}

/// 按遗留管线顺序渲染一次。
///
/// 进度依次回调 1、10、20、30、50、60、70、90、100；每两个里程碑之间检查一次
/// `cancelled()`，取消时返回 [`Error::Cancelled`]。任何步骤的错误都带步骤名包成
/// [`Error::Pipeline`]。`geometry` 始终是整图坐标；背景、遮罩、文字图层、合成图是
/// `image.width / full_width` 比例的尺寸。
///
/// 没有原图解码结果时用 [`render_with_decoded`] 以保留原图 EXIF/XMP/IPTC 并改写
/// 成品像素尺寸；本函数等价于传入 `None`（编码时只写 sRGB 配置）。
///
/// ```
/// use framing_core::config::Config;
/// use framing_core::font::FontBook;
/// use framing_core::pipeline::{RenderInput, RenderOptions, render};
/// use framing_core::render::image::RgbImage;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let image = RgbImage::new(4, 4, [10, 20, 30]).unwrap();
/// let progress = |_| {};
/// let cancelled = || false;
/// let input = RenderInput {
///     image: &image,
///     full_width: 4,
///     full_height: 4,
///     exif: None,
///     config: &config,
///     book: &book,
///     read_logo: &|_| None,
/// };
/// let rendered = render(&input, &RenderOptions { progress: &progress, cancelled: &cancelled }).unwrap();
/// assert_eq!(rendered.scale, 1.0);
/// assert_eq!(rendered.composite.width, rendered.geometry.bg.w);
/// ```
pub fn render(input: &RenderInput<'_>, options: &RenderOptions<'_>) -> Result<Rendered, Error> {
    render_with_decoded(input, options, None)
}

/// 与 [`render`] 相同，同时接收原图的解码结果以构建写进成品的元数据。
///
/// 成品元数据用 `OutputMetadata::from_decoded` 改写，写入的像素宽高取整图背景尺寸
/// （`geometry.bg`）。`decoded` 为 `None` 时与 [`render`] 相同。
///
/// ```
/// use framing_core::config::Config;
/// use framing_core::font::FontBook;
/// use framing_core::pipeline::{RenderInput, RenderOptions, render_with_decoded};
/// use framing_core::render::image::RgbImage;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let image = RgbImage::new(4, 4, [10, 20, 30]).unwrap();
/// let progress = |_| {};
/// let cancelled = || false;
/// let input = RenderInput {
///     image: &image,
///     full_width: 4,
///     full_height: 4,
///     exif: None,
///     config: &config,
///     book: &book,
///     read_logo: &|_| None,
/// };
/// let rendered = render_with_decoded(&input, &RenderOptions { progress: &progress, cancelled: &cancelled }, None).unwrap();
/// assert_eq!(rendered.composite.height, rendered.geometry.bg.h);
/// ```
pub fn render_with_decoded(
    input: &RenderInput<'_>,
    options: &RenderOptions<'_>,
    decoded: Option<&DecodedImage>,
) -> Result<Rendered, Error> {
    validate_input(input).map_err(|error| at_step("输入校验", error))?;
    let config = input.config;
    let settings = &config.options;
    let full_width = input.full_width;
    let full_height = input.full_height;
    let scale = f64::from(input.image.width) / f64::from(full_width);
    let exif = input.exif.clone().filter(|exif| !exif.is_empty());
    let template_exif = exif.clone().unwrap_or_default();
    let progress = options.progress;
    let cancelled = options.cancelled;

    let reset = reset_size(full_width, full_height, settings);
    checkpoint(progress, cancelled, 1)?;

    checkpoint(progress, cancelled, 10)?;
    let first_bg = bg_size(full_width, full_height, reset, Some(full_height), settings);
    checkpoint(progress, cancelled, 20)?;

    let logo_exists = |url: &str| (input.read_logo)(url).is_some();
    let layered = build_layers_with_canvas(
        config,
        &template_exif,
        full_width,
        full_height,
        input.book,
        "",
        &logo_exists,
        input.read_logo,
    )
    .map_err(|error| at_step("文字图层", error))?;

    let mut rasterizer = Rasterizer::new(input.book);
    let mut texts: Vec<(TextPlacement, RasterImage)> = Vec::with_capacity(layered.len());
    for (layer, canvas_height) in &layered {
        let placement = TextPlacement {
            left: scaled_dim(layer.left, scale),
            top: scaled_dim(layer.top, scale),
            w: scaled_dim(layer.w, scale),
            h: layer.h * scale,
        };
        let image = rasterizer
            .render_layer_scaled(layer, *canvas_height, input.read_logo, scale)
            .map_err(|error| at_step("文字图层", error))?;
        texts.push((placement, image));
    }
    checkpoint(progress, cancelled, 30)?;

    checkpoint(progress, cancelled, 50)?;

    let measured: Vec<TextLayer> = layered
        .iter()
        .map(|(layer, canvas_height)| TextLayer {
            w: layer.w,
            h: f64::from(*canvas_height),
        })
        .collect();
    let heights: Vec<f64> = measured.iter().map(|layer| layer.h).collect();
    let metrics = content_height(first_bg.h, full_height, &heights, settings);
    checkpoint(progress, cancelled, 60)?;

    let final_bg = bg_size(
        full_width,
        full_height,
        reset,
        Some(metrics.content_height),
        settings,
    );
    let main_position = place_main(
        final_bg,
        full_width,
        metrics.content_height,
        metrics.main_top,
    );
    let mut final_layers = measured;
    if let Some(last) = final_layers.last_mut() {
        last.h += metrics.text_bottom_offset;
    }
    let placed_texts = place_texts(final_bg, &final_layers);
    let mask_full = mask_geometry(
        final_bg,
        full_width,
        full_height,
        main_position.top,
        settings,
    );

    let scaled_bg = BgSize {
        w: scaled_dim(final_bg.w, scale),
        h: scaled_dim(final_bg.h, scale),
    };
    let bg = if settings.solid_bg {
        let color = if settings.solid_color.is_empty() {
            "#fff"
        } else {
            settings.solid_color.as_str()
        };
        background_solid(scaled_bg, color).map_err(|e| at_step("背景", e))?
    } else {
        background_blur(input.image, scaled_bg, settings.bg_blur).map_err(|e| at_step("背景", e))?
    };
    checkpoint(progress, cancelled, 70)?;

    let scaled_mask = scale_mask_geometry(&mask_full, scale);
    let resized_bg;
    let mask_size_differs =
        ((scaled_bg.w ^ scaled_mask.canvas_width) | (scaled_bg.h ^ scaled_mask.canvas_height)) != 0;
    let canvas_bg = if mask_size_differs {
        resized_bg = resize_rgb(&bg, scaled_mask.canvas_width, scaled_mask.canvas_height)
            .map_err(|e| at_step("阴影遮罩", e))?;
        &resized_bg
    } else {
        &bg
    };
    let average = average_brightness(canvas_bg);
    let dim = !settings.solid_bg && settings.dim_blurred_backdrop;
    let gray = if dim { overlay_gray(average) } else { 0 };
    let overlaid;
    let mask_canvas = if dim {
        overlaid = apply_overlay(canvas_bg, gray);
        &overlaid
    } else {
        canvas_bg
    };
    let mask = shadow_mask_over(mask_canvas, &scaled_mask, average, gray)
        .map_err(|e| at_step("阴影遮罩", e))?;
    checkpoint(progress, cancelled, 90)?;

    let main_at = Position {
        left: scaled_dim(main_position.left, scale),
        top: scaled_dim(main_position.top, scale),
    };
    let overlays: Vec<TextOverlay<'_>> = texts
        .iter()
        .map(|(placement, image)| TextOverlay {
            image,
            at: Position {
                left: placement.left,
                top: placement.top,
            },
        })
        .collect();
    let composite_image = if settings.gpu_accel
        && let Some(base) = wgpu_compositor::compose_full(
            input.image,
            main_at,
            bg.width,
            bg.height,
            Some(&mask.image),
            wgpu_compositor::GpuRequest::Enabled,
        ) {
        crate::render::composite::composite_texts_over_base(base, &overlays)
            .map_err(|e| at_step("合成", e))?
    } else {
        composite(&bg, input.image, main_at, Some(&mask.image), &overlays)
            .map_err(|e| at_step("合成", e))?
    };
    progress(100);

    let geometry_texts: Vec<GeometryText> = placed_texts
        .iter()
        .zip(layered.iter())
        .map(|(placement, (layer, _))| GeometryText {
            left: placement.left,
            top: placement.top,
            w: placement.w,
            h: placement.h,
            segments: layer.segments.clone(),
        })
        .collect();
    let mut geometry_mask = GeometryMask::from_geometry(&mask_full);
    if dim {
        geometry_mask.overlay_color = Some(format!("rgba({gray}, {gray}, {gray}, 0.2)"));
        geometry_mask.average_brightness = Some(average);
    }
    let quality = if settings.quality != 0.0 && !settings.quality.is_nan() {
        settings.quality
    } else {
        100.0
    };
    let geometry = Geometry {
        input: GeometryInput {
            width: full_width,
            height: full_height,
            orientation: 1,
            density: None,
            oriented_width: full_width,
            oriented_height: full_height,
        },
        reset,
        bg: final_bg,
        content_height: metrics.content_height,
        main: MainPlacement {
            left: main_position.left,
            top: main_position.top,
            w: full_width,
            h: full_height,
        },
        texts: geometry_texts,
        mask: geometry_mask,
        exif: exif.clone(),
        composite: GeometryComposite {
            width: final_bg.w,
            height: final_bg.h,
            format: if settings.output_format == "webp" {
                "webp"
            } else {
                "jpeg"
            }
            .to_string(),
            quality,
        },
    };
    let metadata = decoded.map(|source| metadata_for(source, final_bg));
    Ok(Rendered {
        scale,
        bg,
        mask: Some(mask),
        texts,
        composite: composite_image,
        geometry,
        exif,
        metadata,
    })
}

/// 把渲染结果编码成 JPEG 或 WebP。
///
/// 只接受比例 1 的渲染结果；预览（比例小于 1）不落盘，调用时返回 [`Error::Encode`]。
/// 元数据来自 [`render_with_decoded`]：用 `OutputMetadata::from_decoded` 改写原图
/// 元数据并把像素宽高写成整图成品尺寸；未经 `render_with_decoded` 的渲染只写 sRGB
/// 配置。质量越界、尺寸超限等编码错误原样返回。
///
/// ```
/// use framing_core::config::Config;
/// use framing_core::font::FontBook;
/// use framing_core::pipeline::{EncodeOptions, RenderInput, RenderOptions, encode, render};
/// use framing_core::render::image::RgbImage;
/// let config = Config::default();
/// let book = FontBook::empty();
/// let image = RgbImage::new(4, 4, [10, 20, 30]).unwrap();
/// let progress = |_| {};
/// let cancelled = || false;
/// let input = RenderInput {
///     image: &image,
///     full_width: 4,
///     full_height: 4,
///     exif: None,
///     config: &config,
///     book: &book,
///     read_logo: &|_| None,
/// };
/// let rendered = render(&input, &RenderOptions { progress: &progress, cancelled: &cancelled }).unwrap();
/// let jpeg = encode(&rendered, &EncodeOptions::default()).unwrap();
/// assert_eq!(&jpeg[..2], &[0xff, 0xd8]);
/// ```
pub fn encode(rendered: &Rendered, options: &EncodeOptions) -> Result<Vec<u8>, Error> {
    encode_with_report(rendered, options).map(|encoded| encoded.bytes)
}

/// 按 `options` 编码，并返回实际质量与大小上限是否达成。
///
/// 设了 `max_size_bytes` 时忽略 `quality`：先试质量 100，超限则在 1 到 99 里
/// 二分找满足上限的最高质量。最低质量仍超限时照常输出最低质量结果并把
/// `limit_met` 置为 `false`，由调用方决定怎么提示。
pub fn encode_with_report(
    rendered: &Rendered,
    options: &EncodeOptions,
) -> Result<EncodedImage, Error> {
    if rendered.scale != 1.0 {
        return Err(Error::Encode(format!(
            "预览（比例 {}）不能编码为成品",
            rendered.scale
        )));
    }
    let bare;
    let metadata = match &rendered.metadata {
        Some(metadata) => metadata,
        None => {
            bare = OutputMetadata::bare();
            &bare
        }
    };
    if options.lossless {
        return encode_lossless(rendered, options.format, metadata);
    }
    let encode_at = |quality: u8| -> Result<Vec<u8>, Error> {
        match options.format {
            OutputFormat::Jpeg => encode_jpeg(
                &rendered.composite.pixels,
                rendered.composite.width,
                rendered.composite.height,
                JpegOptions {
                    quality,
                    chroma: options.chroma,
                },
                Some(metadata),
            ),
            OutputFormat::Webp => encode_webp(
                &rendered.composite.pixels,
                rendered.composite.width,
                rendered.composite.height,
                WebpOptions {
                    quality,
                    lossless: false,
                },
                Some(metadata),
            ),
            OutputFormat::Heic => encode_heic(
                &rendered.composite.pixels,
                rendered.composite.width,
                rendered.composite.height,
                HeicOptions {
                    quality,
                    lossless: false,
                },
                Some(metadata),
            ),
        }
    };
    match options.max_size_bytes {
        None => Ok(EncodedImage {
            bytes: encode_at(options.quality)?,
            quality: options.quality,
            limit_met: true,
        }),
        Some(limit) => fit_to_limit(limit, &encode_at),
    }
}

/// 无损编码：忽略质量与大小上限；JPEG 不支持无损，直接报错。
fn encode_lossless(
    rendered: &Rendered,
    format: OutputFormat,
    metadata: &OutputMetadata,
) -> Result<EncodedImage, Error> {
    let composite = &rendered.composite;
    let bytes = match format {
        OutputFormat::Jpeg => {
            return Err(Error::Encode(
                "JPEG 不支持无损输出，请改用 WebP 或 HEIC".to_string(),
            ));
        }
        OutputFormat::Webp => encode_webp(
            &composite.pixels,
            composite.width,
            composite.height,
            WebpOptions {
                quality: 100,
                lossless: true,
            },
            Some(metadata),
        )?,
        OutputFormat::Heic => encode_heic(
            &composite.pixels,
            composite.width,
            composite.height,
            HeicOptions {
                quality: 100,
                lossless: true,
            },
            Some(metadata),
        )?,
    };
    Ok(EncodedImage {
        bytes,
        quality: 100,
        limit_met: true,
    })
}

/// 在 1..=100 里找满足 `limit` 的最高质量：先试 100，超限则在 1..=99 二分。
/// 全都不满足时返回质量 1 的结果并标记 `limit_met = false`。
fn fit_to_limit(
    limit: u64,
    encode_at: &dyn Fn(u8) -> Result<Vec<u8>, Error>,
) -> Result<EncodedImage, Error> {
    let top = encode_at(100)?;
    if top.len() as u64 <= limit {
        return Ok(EncodedImage {
            bytes: top,
            quality: 100,
            limit_met: true,
        });
    }
    let mut best: Option<(u8, Vec<u8>)> = None;
    let (mut low, mut high) = (1u8, 99u8);
    while low <= high {
        let mid = low + (high - low) / 2;
        let bytes = encode_at(mid)?;
        if bytes.len() as u64 <= limit {
            best = Some((mid, bytes));
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }
    match best {
        Some((quality, bytes)) => Ok(EncodedImage {
            bytes,
            quality,
            limit_met: true,
        }),
        None => {
            let bytes = encode_at(1)?;
            let met = bytes.len() as u64 <= limit;
            Ok(EncodedImage {
                bytes,
                quality: 1,
                limit_met: met,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(limit: u64, size_of: impl Fn(u8) -> usize + 'static) -> EncodedImage {
        let encode_at = move |q: u8| -> Result<Vec<u8>, Error> { Ok(vec![7u8; size_of(q)]) };
        match fit_to_limit(limit, &encode_at) {
            Ok(image) => image,
            Err(error) => panic!("fit_to_limit 失败：{error}"),
        }
    }

    #[test]
    fn fit_picks_highest_quality_that_fits() {
        let out = fit(45_500, |q| q as usize * 1000);
        assert_eq!(out.quality, 45);
        assert!(out.limit_met);
        assert_eq!(out.bytes.len(), 45_000);
    }

    #[test]
    fn fit_keeps_quality_100_when_it_already_fits() {
        let out = fit(100_000, |q| q as usize * 1000);
        assert_eq!(out.quality, 100);
        assert!(out.limit_met);
        assert_eq!(out.bytes.len(), 100_000);
    }

    #[test]
    fn fit_accepts_exact_limit() {
        let out = fit(45_000, |q| q as usize * 1000);
        assert_eq!(out.quality, 45);
        assert!(out.limit_met);
    }

    #[test]
    fn fit_reports_unmet_limit_at_quality_one() {
        let out = fit(500, |q| q as usize * 1000);
        assert_eq!(out.quality, 1);
        assert!(!out.limit_met);
        assert_eq!(out.bytes.len(), 1000);
    }

    #[test]
    fn size_limit_bytes_converts_mb_to_decimal_bytes() {
        assert_eq!(size_limit_bytes(2.0), Some(2_000_000));
        assert_eq!(size_limit_bytes(0.1), Some(100_000));
        assert_eq!(size_limit_bytes(2.5), Some(2_500_000));
        assert_eq!(size_limit_bytes(0.0), None);
        assert_eq!(size_limit_bytes(-1.0), None);
        assert_eq!(size_limit_bytes(f64::NAN), None);
    }
}
