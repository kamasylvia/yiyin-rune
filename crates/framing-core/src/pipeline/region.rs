//! 分块渲染：只算出画布上一块区域的合成像素与主图覆盖率。
//!
//! 版面与整图管线同源（同样的 `geom` 计算与文字图层）；背景与阴影从不超过 2048 的
//! 低频代理按画布坐标取样，主图与文字按 `scale` 栅格化后只在窗口内合成。内存与耗时
//! 只随窗口大小增长，宿主可用它给高倍缩放的视口出图。

use super::{at_step, scale_mask_geometry, scaled_dim};
use crate::config::Config;
use crate::error::Error;
use crate::exif::model::Exif;
use crate::font::FontBook;
use crate::geom::{
    BgSize, TextLayer, TextPlacement, bg_size, content_height, mask_geometry, place_main,
    reset_size,
};
use crate::render::bg::{blurred_background_proxy, parse_color};
use crate::render::image::{GrayImage, RgbImage};
use crate::render::mask::{
    average_brightness, overlay_gray, round_to_u8, rounded_rect_coverage, shadow_indicator_proxy,
};
use crate::text::layers::{LayerGeometry, build_layers_with_canvas};
use crate::text::raster::{RasterImage, Rasterizer};

/// 要绘制的画布区域（缩放后的画布像素坐标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// 区域左上角的横向坐标
    pub left: u32,
    /// 区域左上角的纵向坐标
    pub top: u32,
    /// 区域宽度
    pub width: u32,
    /// 区域高度
    pub height: u32,
}

/// 分块渲染的输入。
pub struct RegionInput<'a> {
    /// 主图像素：已在 sRGB 的 RGB8，是按 `scale` 缩放的整图，或它的一块窗口
    /// （窗口在缩放后主图里的原点由 `main_left`、`main_top` 给出）。
    pub image: &'a RgbImage,
    /// `image` 在缩放后主图里的横向原点。
    pub main_left: u32,
    /// `image` 在缩放后主图里的纵向原点。
    pub main_top: u32,
    /// 转正后的整图宽度。
    pub full_width: u32,
    /// 转正后的整图高度。
    pub full_height: u32,
    /// 输出比例：缩放后主图宽度 = round(full_width × scale)。
    pub scale: f64,
    /// 模板展开用的 EXIF；只用字面量模板时可为 `None`。
    pub exif: Option<Exif>,
    /// 生效配置。
    pub config: &'a Config,
    /// 字体簿。
    pub book: &'a FontBook,
    /// 按图标地址或文件名读取 SVG 文本的回调；读不到返回 `None`。
    pub read_logo: &'a dyn Fn(&str) -> Option<String>,
    /// 已排好并栅格化的文字图层；`None` 时在本次调用内重新构建。
    pub prepared_text: Option<&'a PreparedText>,
}

impl std::fmt::Debug for RegionInput<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RegionInput")
            .field("image", &(self.image.width, self.image.height))
            .field("main_left", &self.main_left)
            .field("main_top", &self.main_top)
            .field("full_width", &self.full_width)
            .field("full_height", &self.full_height)
            .field("scale", &self.scale)
            .field("exif", &self.exif)
            .finish()
    }
}

/// 分块渲染的产出。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionOutput {
    /// 区域合成结果（sRGB RGB8），尺寸等于请求的区域。
    pub composite: RgbImage,
    /// 主图覆盖率（255 在主图内，0 在圆角外，边线附近平滑过渡），供宿主用全精度
    /// 原像素回贴主图区域。
    pub coverage: GrayImage,
    /// 缩放后主图左上角在画布里的横向坐标。
    pub main_left: u32,
    /// 缩放后主图左上角在画布里的纵向坐标。
    pub main_top: u32,
    /// 缩放后主图宽度（round(full_width × scale)）。
    pub picture_width: u32,
    /// 缩放后主图高度（round(full_height × scale)）。
    pub picture_height: u32,
}

/// 按画布坐标对代理做中心对齐的双线性取样。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "取样坐标夹在源图范围内，插值结果落在 0..=255 内取整"
)]
fn sample_rgb(src: &RgbImage, dst_w: u32, dst_h: u32, x: u32, y: u32) -> [u8; 3] {
    let w = src.width;
    let h = src.height;
    let fx = ((f64::from(x) + 0.5) * f64::from(w) / f64::from(dst_w) - 0.5)
        .clamp(0.0, f64::from(w.saturating_sub(1)));
    let fy = ((f64::from(y) + 0.5) * f64::from(h) / f64::from(dst_h) - 0.5)
        .clamp(0.0, f64::from(h.saturating_sub(1)));
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(w.saturating_sub(1));
    let y1 = (y0 + 1).min(h.saturating_sub(1));
    let dx = fx - f64::from(x0);
    let dy = fy - f64::from(y0);
    let mut out = [0u8; 3];
    for (c, slot) in out.iter_mut().enumerate() {
        let px = |xx: u32, yy: u32| {
            f64::from(src.pixels[((yy as usize) * (w as usize) + xx as usize) * 3 + c])
        };
        let top = px(x0, y0) * (1.0 - dx) + px(x1, y0) * dx;
        let bottom = px(x0, y1) * (1.0 - dx) + px(x1, y1) * dx;
        *slot = round_to_u8(top * (1.0 - dy) + bottom * dy);
    }
    out
}

/// 在 `dst_w × dst_h` 的目的画布坐标 `(mx, my)` 处对灰度代理双线性取样，返回 0..=255。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "取样坐标夹在源图范围内，插值结果落在 0..=255 内"
)]
fn sample_gray_at(src: &GrayImage, dst_w: u32, dst_h: u32, mx: f64, my: f64) -> f64 {
    let fx = (mx * f64::from(src.width) / f64::from(dst_w) - 0.5)
        .clamp(0.0, f64::from(src.width.saturating_sub(1)));
    let fy = (my * f64::from(src.height) / f64::from(dst_h) - 0.5)
        .clamp(0.0, f64::from(src.height.saturating_sub(1)));
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(src.width.saturating_sub(1));
    let y1 = (y0 + 1).min(src.height.saturating_sub(1));
    let dx = fx - f64::from(x0);
    let dy = fy - f64::from(y0);
    let px = |xx: u32, yy: u32| {
        f64::from(src.pixels[(yy as usize) * (src.width as usize) + xx as usize])
    };
    let top = px(x0, y0) * (1.0 - dx) + px(x1, y0) * dx;
    let bottom = px(x0, y1) * (1.0 - dx) + px(x1, y1) * dx;
    top * (1.0 - dy) + bottom * dy
}

/// 已排好并栅格化的文字图层，可在同一版面被反复渲染时复用。
#[derive(Debug, Clone)]
pub struct PreparedText {
    /// 每个文字图层在整图坐标里的几何与它第一遍画布高。
    pub layered: Vec<(LayerGeometry, u32)>,
    /// 已按 `scale` 栅格化的文字图层及其在缩放后画布上的位置。
    pub texts: Vec<(TextPlacement, RasterImage)>,
}

/// 预先构建并栅格化文字图层。版面只由配置、EXIF、整图尺寸与 `scale` 决定，
/// 与要绘制的窗口无关；宿主可把结果缓存在连续帧之间。
///
/// # Errors
///
/// 缩放比例非正、尺寸溢出或文字无法栅格化时返回错误。
pub fn prepare_text(
    config: &Config,
    exif: &Exif,
    full_width: u32,
    full_height: u32,
    book: &FontBook,
    read_logo: &dyn Fn(&str) -> Option<String>,
    scale: f64,
) -> Result<PreparedText, Error> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Error::invalid_data("缩放比例必须为正的有限数"));
    }
    let logo_exists = |url: &str| read_logo(url).is_some();
    let layered = build_layers_with_canvas(
        config,
        exif,
        full_width,
        full_height,
        book,
        "",
        &logo_exists,
        read_logo,
    )
    .map_err(|error| at_step("文字图层", error))?;
    let mut rasterizer = Rasterizer::new(book);
    let mut texts: Vec<(TextPlacement, RasterImage)> = Vec::with_capacity(layered.len());
    for (layer, canvas_height) in &layered {
        let placement = TextPlacement {
            left: scaled_dim(layer.left, scale),
            top: scaled_dim(layer.top, scale),
            w: scaled_dim(layer.w, scale),
            h: layer.h * scale,
        };
        let image = rasterizer
            .render_layer_scaled(layer, *canvas_height, read_logo, scale)
            .map_err(|error| at_step("文字图层", error))?;
        texts.push((placement, image));
    }
    Ok(PreparedText { layered, texts })
}

/// 只渲染画布上的一个区域。
///
/// 版面（画布尺寸、主图落点、字号、文字落点）与整图 [`render`](super::render) 相同，
/// 所以整图管线与分块管线可以混着用：预览用整图，高倍视口用分块。背景叠层与阴影的
/// 亮度取自模糊代理（整图路径取自放大后的画布，两者只差重采样误差）；
/// 其余逐像素步骤与整图路径同一套取整。
///
/// # Errors
///
/// 输入尺寸为零、比例非正、尺寸溢出或文字图层无法栅格化时返回错误，错误带步骤名。
pub fn render_region(input: &RegionInput<'_>, region: &Region) -> Result<RegionOutput, Error> {
    render_region_with_backdrop(input, region, None)
}

/// 同 [`render_region`]，但背景的低频代理可以从 `backdrop` 取得整张主图。
///
/// 分块渲染只拿到 `input.image` 时（主图窗口），模糊背景只能从这块窗口推出，
/// 与整图渲染不同；宿主若另有整张缩放主图（`backdrop` 为该图与它的 `scale`），
/// 背景及取自背景平均亮度的叠层就按整张主图来算，与整图路径一致。
///
/// # Errors
///
/// 与 [`render_region`] 相同。
pub fn render_region_with_backdrop(
    input: &RegionInput<'_>,
    region: &Region,
    backdrop: Option<(&RgbImage, f64)>,
) -> Result<RegionOutput, Error> {
    let scale = input.scale;
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Error::invalid_data("缩放比例必须为正的有限数"));
    }
    if input.full_width == 0 || input.full_height == 0 {
        return Err(Error::invalid_data("整图宽高不能为零"));
    }
    if region.width == 0 || region.height == 0 {
        return Err(Error::invalid_data("区域宽高不能为零"));
    }
    input.image.validate()?;
    let settings = &input.config.options;
    let full_w = input.full_width;
    let full_h = input.full_height;
    let template_exif = input.exif.clone().unwrap_or_default();

    let reset = reset_size(full_w, full_h, settings);
    let first_bg = bg_size(full_w, full_h, reset, Some(full_h), settings);
    let prepared_owned = if input.prepared_text.is_none() {
        Some(prepare_text(
            input.config,
            &template_exif,
            full_w,
            full_h,
            input.book,
            input.read_logo,
            scale,
        )?)
    } else {
        None
    };
    let prepared = input
        .prepared_text
        .or(prepared_owned.as_ref())
        .ok_or_else(|| Error::invalid_data("文字图层缓存缺失"))?;
    let layered = &prepared.layered;
    let texts = &prepared.texts;
    let measured: Vec<TextLayer> = layered
        .iter()
        .map(|(layer, canvas_height)| TextLayer {
            w: layer.w,
            h: f64::from(*canvas_height),
        })
        .collect();
    let heights: Vec<f64> = measured.iter().map(|layer| layer.h).collect();
    let metrics = content_height(first_bg.h, full_h, &heights, settings);
    let final_bg = bg_size(
        full_w,
        full_h,
        reset,
        Some(metrics.content_height),
        settings,
    );
    let main_position = place_main(final_bg, full_w, metrics.content_height, metrics.main_top);
    let mask_full = mask_geometry(final_bg, full_w, full_h, main_position.top, settings);
    let scaled_bg = BgSize {
        w: scaled_dim(final_bg.w, scale),
        h: scaled_dim(final_bg.h, scale),
    };
    if scaled_bg.w == 0 || scaled_bg.h == 0 {
        return Err(Error::invalid_data("缩放后的画布尺寸为零"));
    }
    let scaled_mask = scale_mask_geometry(&mask_full, scale);
    if scaled_mask.canvas_width == 0 || scaled_mask.canvas_height == 0 {
        return Err(Error::invalid_data("缩放后的遮罩画布尺寸为零"));
    }

    let solid = if settings.solid_bg {
        let color = if settings.solid_color.is_empty() {
            "#fff"
        } else {
            settings.solid_color.as_str()
        };
        Some(parse_color(color).map_err(|error| at_step("背景", error))?)
    } else {
        None
    };
    let bg_proxy = if settings.solid_bg {
        None
    } else {
        let (bg_source, bg_scale) = match backdrop {
            Some((image, bg_scale)) if bg_scale.is_finite() && bg_scale > 0.0 => (image, bg_scale),
            _ => (input.image, scale),
        };
        let bg_dims = BgSize {
            w: scaled_dim(final_bg.w, bg_scale),
            h: scaled_dim(final_bg.h, bg_scale),
        };
        Some(
            blurred_background_proxy(bg_source, bg_dims, settings.bg_blur)
                .map_err(|error| at_step("背景", error))?,
        )
    };
    let dim = !settings.solid_bg && settings.dim_blurred_backdrop;
    let gray = if dim {
        match &bg_proxy {
            Some(proxy) => overlay_gray(average_brightness(proxy)),
            None => 0,
        }
    } else {
        0
    };
    let shadow_sigma = if scaled_mask.blur > 0.0 {
        scaled_mask.blur / 2.0
    } else {
        0.0
    };
    let indicator = if shadow_sigma > 0.0 {
        Some(
            shadow_indicator_proxy(&scaled_mask, shadow_sigma)
                .map_err(|error| at_step("阴影遮罩", error))?,
        )
    } else {
        None
    };

    let out_w = region.width;
    let out_h = region.height;
    let pixel_count = usize::try_from(out_w)
        .ok()
        .and_then(|w| w.checked_mul(usize::try_from(out_h).ok()?))
        .ok_or_else(|| Error::invalid_data("区域像素数溢出"))?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(pixel_count * 3)
        .map_err(|_| Error::invalid_data("区域像素缓冲区分配失败"))?;
    pixels.resize(pixel_count * 3, 0);
    let mut cover = Vec::new();
    cover
        .try_reserve_exact(pixel_count)
        .map_err(|_| Error::invalid_data("覆盖率缓冲区分配失败"))?;
    cover.resize(pixel_count, 0);

    let main_at_left = i64::from(scaled_dim(main_position.left, scale));
    let main_at_top = i64::from(scaled_dim(main_position.top, scale));
    let pic_w = i64::from(scaled_dim(full_w, scale));
    let pic_h = i64::from(scaled_dim(full_h, scale));
    let img_left = i64::from(input.main_left);
    let img_top = i64::from(input.main_top);
    let img_w = i64::from(input.image.width);
    let img_h = i64::from(input.image.height);
    let mask_w = scaled_mask.canvas_width;
    let mask_h = scaled_mask.canvas_height;
    let mask_fx = f64::from(mask_w) / f64::from(scaled_bg.w);
    let mask_fy = f64::from(mask_h) / f64::from(scaled_bg.h);
    // pixels safely inside the rounded rect have coverage 1: skip backdrop
    // sampling, SDF and shadow entirely and copy the full-precision picture
    let mask_radius = scaled_mask
        .corner_radius
        .max(0.0)
        .min(f64::from(scaled_mask.rect_width) * 0.5)
        .min(f64::from(scaled_mask.rect_height) * 0.5);
    let inner_inset = mask_radius.max(0.5) + 1.0;
    let inner_x0 = scaled_mask.rect_x + inner_inset;
    let inner_x1 = scaled_mask.rect_x + f64::from(scaled_mask.rect_width) - inner_inset;
    let inner_y0 = scaled_mask.rect_y + inner_inset;
    let inner_y1 = scaled_mask.rect_y + f64::from(scaled_mask.rect_height) - inner_inset;
    let fx0 = ((inner_x0 / mask_fx - 0.5).ceil() as i64)
        .max(main_at_left)
        .max(main_at_left + img_left)
        .max(i64::from(region.left));
    let mut fx1 = ((inner_x1 / mask_fx - 0.5).floor() as i64 + 1)
        .min(main_at_left + pic_w)
        .min(main_at_left + img_left + img_w)
        .min(i64::from(region.left) + i64::from(out_w));
    if fx1 < fx0 {
        fx1 = fx0;
    }
    let fy0 = ((inner_y0 / mask_fy - 0.5).ceil() as i64)
        .max(main_at_top)
        .max(main_at_top + img_top)
        .max(i64::from(region.top));
    let mut fy1 = ((inner_y1 / mask_fy - 0.5).floor() as i64 + 1)
        .min(main_at_top + pic_h)
        .min(main_at_top + img_top + img_h)
        .min(i64::from(region.top) + i64::from(out_h));
    if fy1 < fy0 {
        fy1 = fy0;
    }
    let fast_i0 = (fx0 - i64::from(region.left)).max(0) as usize;
    let fast_i1 = (fx1 - i64::from(region.left)).min(i64::from(out_w)) as usize;
    let fast_src_x0 = fx0 - main_at_left - img_left;

    let row_stride = out_w as usize;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(out_h as usize)
        .max(1);
    let rows_per = (out_h as usize).div_ceil(threads).max(1);
    let solid_ref = solid;
    let bg_ref = bg_proxy.as_ref();
    let indicator_ref = indicator.as_ref();
    let img_pixels: &[u8] = &input.image.pixels;
    let scaled_mask_ref = &scaled_mask;
    let scaled_bg_ref = &scaled_bg;
    let gpu_request = if input.config.options.gpu_accel {
        super::wgpu_compositor::GpuRequest::Enabled
    } else {
        super::wgpu_compositor::GpuRequest::Disabled
    };
    let gpu_done = if super::wgpu_compositor::enabled(gpu_request) {
        let job = super::wgpu_compositor::Job {
            image: input.image,
            img_left,
            img_top,
            main_at_left,
            main_at_top,
            pic_w,
            pic_h,
            bg_proxy: bg_ref,
            scaled_bg_w: scaled_bg.w,
            scaled_bg_h: scaled_bg.h,
            solid: solid_ref,
            dim,
            gray,
            indicator: indicator_ref,
            mask_w,
            mask_h,
            mask: scaled_mask_ref,
            mask_fx,
            mask_fy,
            region_left: region.left,
            region_top: region.top,
            out_w,
            out_h,
        };
        super::wgpu_compositor::composite(&job, &mut pixels, &mut cover, gpu_request)
    } else {
        false
    };
    if !gpu_done {
        std::thread::scope(|scope| {
            for (chunk_idx, (pix_chunk, cov_chunk)) in pixels
                .chunks_mut(rows_per * row_stride * 3)
                .zip(cover.chunks_mut(rows_per * row_stride))
                .enumerate()
            {
                let first_row = (chunk_idx * rows_per) as u32;
                let rows = (cov_chunk.len() / row_stride) as u32;
                scope.spawn(move || {
                    for jj in 0..rows {
                        let j = first_row + jj;
                        let y_canvas = region.top + j;
                        let row_pix = &mut pix_chunk
                            [(jj as usize) * row_stride * 3..(jj as usize + 1) * row_stride * 3];
                        let row_cov = &mut cov_chunk
                            [(jj as usize) * row_stride..(jj as usize + 1) * row_stride];
                        let y_i64 = i64::from(y_canvas);
                        let fast_row = fast_i1 > fast_i0 && y_i64 >= fy0 && y_i64 < fy1;
                        let fast_src_y = y_i64 - main_at_top - img_top;
                        let fast_src = if fast_row {
                            ((fast_src_y as usize) * (img_w as usize)) * 3
                        } else {
                            0
                        };
                        for i in 0..row_stride {
                            if fast_row && i >= fast_i0 && i < fast_i1 {
                                let ix = fast_src_x0 as usize + (i - fast_i0);
                                let src = fast_src + ix * 3;
                                row_pix[i * 3..i * 3 + 3]
                                    .copy_from_slice(&img_pixels[src..src + 3]);
                                row_cov[i] = 255;
                                continue;
                            }
                            let x_canvas = region.left + i as u32;
                            let dst = i * 3;
                            let mut rgb: [u8; 3] = match (solid_ref, bg_ref) {
                                (Some(color), _) => color,
                                (None, Some(proxy)) => sample_rgb(
                                    proxy,
                                    scaled_bg_ref.w,
                                    scaled_bg_ref.h,
                                    x_canvas,
                                    y_canvas,
                                ),
                                (None, None) => [255, 255, 255],
                            };
                            if dim {
                                for channel in &mut rgb {
                                    *channel = round_to_u8(
                                        f64::from(*channel) * 0.8 + f64::from(gray) * 0.2,
                                    );
                                }
                            }
                            let mx = (f64::from(x_canvas) + 0.5) * mask_fx;
                            let my = (f64::from(y_canvas) + 0.5) * mask_fy;
                            let inside = rounded_rect_coverage(mx, my, scaled_mask_ref, 1.0);
                            let alpha = round_to_u8((1.0 - inside) * 255.0);
                            let mut mask_rgb = [0u8; 3];
                            if alpha > 0 {
                                let opacity = match indicator_ref {
                                    Some(ind) => {
                                        sample_gray_at(ind, mask_w, mask_h, mx, my) / 255.0
                                    }
                                    None => 0.0,
                                };
                                for (slot, channel) in mask_rgb.iter_mut().zip(rgb.iter()) {
                                    *slot = round_to_u8(f64::from(*channel) * (1.0 - opacity));
                                }
                            }
                            let px = i64::from(x_canvas) - main_at_left;
                            let py = i64::from(y_canvas) - main_at_top;
                            let mut under = [255u8; 3];
                            if px >= 0 && px < pic_w && py >= 0 && py < pic_h {
                                let ix = px - img_left;
                                let iy = py - img_top;
                                if ix >= 0 && iy >= 0 && ix < img_w && iy < img_h {
                                    let src = ((iy as usize) * (img_w as usize) + ix as usize) * 3;
                                    under.copy_from_slice(&img_pixels[src..src + 3]);
                                }
                            }
                            let a = f64::from(alpha) / 255.0;
                            for c in 0..3 {
                                row_pix[dst + c] = round_to_u8(
                                    f64::from(mask_rgb[c]) * a + f64::from(under[c]) * (1.0 - a),
                                );
                            }
                            row_cov[i] = round_to_u8(inside.clamp(0.0, 1.0) * 255.0);
                        }
                    }
                });
            }
        });
    }

    // 文字图层：与整图合成同样的“预乘 + 覆盖”混合，只在落进区域的部分上做
    for (placement, image) in texts {
        if image.width == 0 || image.height == 0 {
            continue;
        }
        let dx = i64::from(placement.left) - i64::from(region.left);
        let dy = i64::from(placement.top) - i64::from(region.top);
        let x0 = (-dx).max(0);
        let y0 = (-dy).max(0);
        let x1 = (i64::from(out_w) - dx).min(i64::from(image.width));
        let y1 = (i64::from(out_h) - dy).min(i64::from(image.height));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        for sy in y0..y1 {
            let oy = dy + sy;
            for sx in x0..x1 {
                let ox = dx + sx;
                let si = ((sy as usize) * (image.width as usize) + sx as usize) * 4;
                let alpha = f64::from(image.pixels[si + 3]);
                if alpha == 0.0 {
                    continue;
                }
                let di = ((oy as usize) * (out_w as usize) + ox as usize) * 3;
                for c in 0..3 {
                    let premul = (f64::from(image.pixels[si + c]) * alpha / 255.0).round();
                    pixels[di + c] =
                        round_to_u8(premul + f64::from(pixels[di + c]) * (1.0 - alpha / 255.0));
                }
            }
        }
    }

    Ok(RegionOutput {
        composite: RgbImage {
            width: out_w,
            height: out_h,
            pixels,
        },
        coverage: GrayImage {
            width: out_w,
            height: out_h,
            pixels: cover,
        },
        main_left: scaled_dim(main_position.left, scale),
        main_top: scaled_dim(main_position.top, scale),
        picture_width: scaled_dim(full_w, scale),
        picture_height: scaled_dim(full_h, scale),
    })
}
