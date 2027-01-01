//! Optional wgpu main-plane compositor.
//!
//! The CPU path stays the reference. The runtime switch is `options.gpu_accel`
//! for the desktop app; `FRAMING_FFI_WGPU=1` remains an override for FFI/tests.
//! Any missing adapter or GPU failure falls back to the CPU implementation.

use std::sync::OnceLock;
use std::sync::mpsc::channel;
use std::time::Duration;

use bytemuck::{Pod, Zeroable};

use crate::geom::{MaskGeometry, Position};
use crate::render::composite::premultiply;
use crate::render::image::{GrayImage, RgbImage, RgbaImage};
use crate::render::resize::resize_rgba;

const WORKGROUP: u32 = 8;
const SHADER: &str = include_str!("wgpu_compositor.wgsl");
const FULL_SHADER: &str = include_str!("wgpu_full_compositor.wgsl");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GpuRequest {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Params {
    img_w: u32,
    img_h: u32,
    img_left: i32,
    img_top: i32,
    main_at_left: i32,
    main_at_top: i32,
    pic_w: i32,
    pic_h: i32,
    bg_w: u32,
    bg_h: u32,
    has_bg: u32,
    bg_dst_w: u32,
    bg_dst_h: u32,
    solid_r: i32,
    solid_g: i32,
    solid_b: i32,
    dim: u32,
    gray: u32,
    shadow_w: u32,
    shadow_h: u32,
    mask_w: u32,
    mask_h: u32,
    has_shadow: u32,
    rect_x: f32,
    rect_y: f32,
    rect_w: f32,
    rect_h: f32,
    radius: f32,
    mask_fx: f32,
    mask_fy: f32,
    region_left: i32,
    region_top: i32,
    out_w: u32,
    out_h: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FullParams {
    out_w: u32,
    out_h: u32,
    img_w: u32,
    img_h: u32,
    main_left: i32,
    main_top: i32,
    has_mask: u32,
}

struct Wgpu {
    _instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    full_pipeline: wgpu::ComputePipeline,
    full_layout: wgpu::BindGroupLayout,
}

impl Wgpu {
    fn new() -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .ok()?;
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("framing-wgpu"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            default_queue: wgpu::QueueDescriptor {
                label: Some("framing-wgpu"),
            },
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).ok()?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("framing-wgpu"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("framing-wgpu"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        let full_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("framing-wgpu-full"),
            source: wgpu::ShaderSource::Wgsl(FULL_SHADER.into()),
        });
        let full_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("framing-wgpu-full"),
            layout: None,
            module: &full_shader,
            entry_point: Some("main_full"),
            compilation_options: Default::default(),
            cache: None,
        });
        let full_layout = full_pipeline.get_bind_group_layout(0);
        Some(Self {
            _instance: instance,
            device,
            queue,
            pipeline,
            layout,
            full_pipeline,
            full_layout,
        })
    }
}

fn instance() -> Option<&'static Wgpu> {
    static INSTANCE: OnceLock<Option<Wgpu>> = OnceLock::new();
    INSTANCE.get_or_init(Wgpu::new).as_ref()
}

pub(super) fn enabled(request: GpuRequest) -> bool {
    if request == GpuRequest::Enabled {
        return true;
    }
    match std::env::var("FRAMING_FFI_WGPU") {
        Ok(value) => matches!(value.as_str(), "1" | "true" | "on" | "yes"),
        Err(_) => false,
    }
}

pub(super) fn warmup() -> bool {
    enabled(GpuRequest::Disabled) && instance().is_some()
}

pub(super) struct Job<'a> {
    pub(super) image: &'a RgbImage,
    pub(super) img_left: i64,
    pub(super) img_top: i64,
    pub(super) main_at_left: i64,
    pub(super) main_at_top: i64,
    pub(super) pic_w: i64,
    pub(super) pic_h: i64,
    pub(super) bg_proxy: Option<&'a RgbImage>,
    pub(super) scaled_bg_w: u32,
    pub(super) scaled_bg_h: u32,
    pub(super) solid: Option<[u8; 3]>,
    pub(super) dim: bool,
    pub(super) gray: u8,
    pub(super) indicator: Option<&'a GrayImage>,
    pub(super) mask_w: u32,
    pub(super) mask_h: u32,
    pub(super) mask: &'a MaskGeometry,
    pub(super) mask_fx: f64,
    pub(super) mask_fy: f64,
    pub(super) region_left: u32,
    pub(super) region_top: u32,
    pub(super) out_w: u32,
    pub(super) out_h: u32,
}

fn pack_rgb(bytes: &[u8]) -> Option<Vec<u32>> {
    if !bytes.len().is_multiple_of(3) {
        return None;
    }
    let (chunks, _) = bytes.as_chunks::<3>();
    Some(
        chunks
            .iter()
            .map(|pixel| {
                u32::from(pixel[0]) | (u32::from(pixel[1]) << 8) | (u32::from(pixel[2]) << 16)
            })
            .collect(),
    )
}

fn pack_gray(bytes: &[u8]) -> Vec<u32> {
    bytes.iter().map(|&value| u32::from(value)).collect()
}

fn pack_rgba(bytes: &[u8]) -> Option<Vec<u32>> {
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let (chunks, _) = bytes.as_chunks::<4>();
    Some(
        chunks
            .iter()
            .map(|pixel| {
                u32::from(pixel[0])
                    | (u32::from(pixel[1]) << 8)
                    | (u32::from(pixel[2]) << 16)
                    | (u32::from(pixel[3]) << 24)
            })
            .collect(),
    )
}

fn pixel_count(width: u32, height: u32) -> Option<usize> {
    let count = u64::from(width).checked_mul(u64::from(height))?;
    usize::try_from(count).ok()
}

fn make_buffer(
    wgpu: &Wgpu,
    label: &str,
    data: &[u32],
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    let bytes = bytemuck::cast_slice(data);
    let size = u64::try_from(bytes.len()).ok()?;
    let buffer = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    wgpu.queue.write_buffer(&buffer, 0, bytes);
    Some(buffer)
}

fn read_words(wgpu: &Wgpu, buffer: &wgpu::Buffer) -> Option<Vec<u32>> {
    let (sender, receiver) = channel();
    wgpu::util::DownloadBuffer::read_buffer(
        &wgpu.device,
        &wgpu.queue,
        &buffer.slice(..),
        move |result| {
            let _ = sender.send(result);
        },
    );
    wgpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(60)),
        })
        .ok()?;
    let result = receiver.recv_timeout(Duration::from_secs(60)).ok()?;
    let download = result.ok()?;
    let bytes: &[u8] = &download;
    let words = bytemuck::try_cast_slice::<u8, u32>(bytes).ok()?;
    Some(words.to_vec())
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the WGSL kernel uses f32 geometry parameters within image coordinate range"
)]
fn params_for(job: &Job<'_>) -> Option<Params> {
    let (solid_r, solid_g, solid_b) = match job.solid {
        Some(color) => (
            i32::from(color[0]),
            i32::from(color[1]),
            i32::from(color[2]),
        ),
        None => (-1, -1, -1),
    };
    Some(Params {
        img_w: job.image.width,
        img_h: job.image.height,
        img_left: i32::try_from(job.img_left).ok()?,
        img_top: i32::try_from(job.img_top).ok()?,
        main_at_left: i32::try_from(job.main_at_left).ok()?,
        main_at_top: i32::try_from(job.main_at_top).ok()?,
        pic_w: i32::try_from(job.pic_w).ok()?,
        pic_h: i32::try_from(job.pic_h).ok()?,
        bg_w: job.bg_proxy.map_or(0, |bg| bg.width),
        bg_h: job.bg_proxy.map_or(0, |bg| bg.height),
        has_bg: u32::from(job.bg_proxy.is_some()),
        bg_dst_w: job.scaled_bg_w,
        bg_dst_h: job.scaled_bg_h,
        solid_r,
        solid_g,
        solid_b,
        dim: u32::from(job.dim),
        gray: u32::from(job.gray),
        shadow_w: job.indicator.map_or(0, |indicator| indicator.width),
        shadow_h: job.indicator.map_or(0, |indicator| indicator.height),
        mask_w: job.mask_w,
        mask_h: job.mask_h,
        has_shadow: u32::from(job.indicator.is_some()),
        rect_x: job.mask.rect_x as f32,
        rect_y: job.mask.rect_y as f32,
        rect_w: job.mask.rect_width as f32,
        rect_h: job.mask.rect_height as f32,
        radius: job.mask.corner_radius as f32,
        mask_fx: job.mask_fx as f32,
        mask_fy: job.mask_fy as f32,
        region_left: i32::try_from(job.region_left).ok()?,
        region_top: i32::try_from(job.region_top).ok()?,
        out_w: job.out_w,
        out_h: job.out_h,
    })
}

pub(super) fn composite(
    job: &Job<'_>,
    pixels: &mut [u8],
    cover: &mut [u8],
    request: GpuRequest,
) -> bool {
    if !enabled(request) {
        return false;
    }
    let Some(wgpu) = instance() else {
        return false;
    };
    let ok = composite_with(wgpu, job, pixels, cover);
    if std::env::var_os("FRAMING_DEBUG_WGPU").is_some() {
        eprintln!("[framing-wgpu] composite: {ok}");
    }
    ok
}

fn composite_with(wgpu: &Wgpu, job: &Job<'_>, pixels: &mut [u8], cover: &mut [u8]) -> bool {
    let Some(out_pixels) = pixel_count(job.out_w, job.out_h) else {
        return false;
    };
    if out_pixels == 0 || pixels.len() != out_pixels.saturating_mul(3) || cover.len() != out_pixels
    {
        return false;
    }
    let Some(params) = params_for(job) else {
        return false;
    };
    let Some(img_words) = pack_rgb(&job.image.pixels) else {
        return false;
    };
    let Some(img_pixels) = pixel_count(job.image.width, job.image.height) else {
        return false;
    };
    if img_words.len() != img_pixels {
        return false;
    }

    let limits = wgpu.device.limits();
    let max_words =
        usize::try_from(limits.max_storage_buffer_binding_size / 4).unwrap_or(usize::MAX);
    if img_words.len() > max_words || out_pixels > max_words {
        return false;
    }
    let groups_x = job.out_w.div_ceil(WORKGROUP);
    let groups_y = job.out_h.div_ceil(WORKGROUP);
    if groups_x > limits.max_compute_workgroups_per_dimension
        || groups_y > limits.max_compute_workgroups_per_dimension
    {
        return false;
    }

    let Some(img_buf) = make_buffer(
        wgpu,
        "framing-wgpu-img",
        &img_words,
        wgpu::BufferUsages::STORAGE,
    ) else {
        return false;
    };
    let bg_buf = match job.bg_proxy {
        Some(bg) => {
            let Some(words) = pack_rgb(&bg.pixels) else {
                return false;
            };
            if pixel_count(bg.width, bg.height).is_none_or(|count| words.len() != count)
                || words.len() > max_words
            {
                return false;
            }
            let Some(buffer) =
                make_buffer(wgpu, "framing-wgpu-bg", &words, wgpu::BufferUsages::STORAGE)
            else {
                return false;
            };
            buffer
        }
        None => wgpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("framing-wgpu-dummy"),
            size: 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
    };
    let shadow_buf = match job.indicator {
        Some(indicator) => {
            let words = pack_gray(&indicator.pixels);
            if pixel_count(indicator.width, indicator.height)
                .is_none_or(|count| words.len() != count)
                || words.len() > max_words
            {
                return false;
            }
            let Some(buffer) = make_buffer(
                wgpu,
                "framing-wgpu-shadow",
                &words,
                wgpu::BufferUsages::STORAGE,
            ) else {
                return false;
            };
            buffer
        }
        None => wgpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("framing-wgpu-dummy"),
            size: 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
    };
    let out_size = match u64::try_from(out_pixels)
        .ok()
        .and_then(|count| count.checked_mul(4))
    {
        Some(size) => size,
        None => return false,
    };
    let out_buf = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("framing-wgpu-out"),
        size: out_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let params_bytes = bytemuck::bytes_of(&params);
    let params_buf = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("framing-wgpu-params"),
        size: match u64::try_from(params_bytes.len()) {
            Ok(size) => size,
            Err(_) => return false,
        },
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    wgpu.queue.write_buffer(&params_buf, 0, params_bytes);

    let bind_group = wgpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("framing-wgpu"),
        layout: &wgpu.layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: img_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bg_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: shadow_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: out_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: params_buf.as_entire_binding(),
            },
        ],
    });
    let mut encoder = wgpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("framing-wgpu"),
        });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("framing-wgpu"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&wgpu.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(groups_x, groups_y, 1);
    }
    let _ = wgpu.queue.submit(Some(encoder.finish()));
    let Some(words) = read_words(wgpu, &out_buf) else {
        return false;
    };
    if words.len() < out_pixels {
        return false;
    }
    for (index, word) in words.iter().take(out_pixels).enumerate() {
        pixels[index * 3] = (word & 255) as u8;
        pixels[index * 3 + 1] = ((word >> 8) & 255) as u8;
        pixels[index * 3 + 2] = ((word >> 16) & 255) as u8;
        cover[index] = ((word >> 24) & 255) as u8;
    }
    true
}

pub(super) fn compose_full(
    main: &RgbImage,
    main_at: Position,
    canvas_width: u32,
    canvas_height: u32,
    mask: Option<&RgbaImage>,
    request: GpuRequest,
) -> Option<RgbImage> {
    if !enabled(request) {
        return None;
    }
    let wgpu = instance()?;
    let result = compose_full_with(wgpu, main, main_at, canvas_width, canvas_height, mask);
    if std::env::var_os("FRAMING_DEBUG_WGPU").is_some() {
        eprintln!("[framing-wgpu] full compose: {}", result.is_some());
    }
    result
}

fn compose_full_with(
    wgpu: &Wgpu,
    main: &RgbImage,
    main_at: Position,
    canvas_width: u32,
    canvas_height: u32,
    mask: Option<&RgbaImage>,
) -> Option<RgbImage> {
    main.validate().ok()?;
    let out_pixels = pixel_count(canvas_width, canvas_height)?;
    if out_pixels == 0 {
        return None;
    }
    let main_pixels = pixel_count(main.width, main.height)?;
    let main_words = pack_rgb(&main.pixels)?;
    if main_words.len() != main_pixels {
        return None;
    }
    let mask_words = match mask {
        Some(mask) => {
            let resized;
            let view = if mask.width != canvas_width || mask.height != canvas_height {
                resized = resize_rgba(mask, canvas_width, canvas_height).ok()?;
                &resized
            } else {
                mask
            };
            let premultiplied = premultiply(&view.pixels, canvas_width, canvas_height).ok()?;
            Some(pack_rgba(&premultiplied)?)
        }
        None => None,
    };
    let limits = wgpu.device.limits();
    let max_words =
        usize::try_from(limits.max_storage_buffer_binding_size / 4).unwrap_or(usize::MAX);
    if main_words.len() > max_words || out_pixels > max_words {
        return None;
    }
    if mask_words
        .as_ref()
        .is_some_and(|words| words.len() > max_words)
    {
        return None;
    }
    let groups_x = canvas_width.div_ceil(WORKGROUP);
    let groups_y = canvas_height.div_ceil(WORKGROUP);
    if groups_x > limits.max_compute_workgroups_per_dimension
        || groups_y > limits.max_compute_workgroups_per_dimension
    {
        return None;
    }
    let main_buf = make_buffer(
        wgpu,
        "framing-wgpu-full-main",
        &main_words,
        wgpu::BufferUsages::STORAGE,
    )?;
    let mask_buf = match mask_words.as_ref() {
        Some(words) => make_buffer(
            wgpu,
            "framing-wgpu-full-mask",
            words,
            wgpu::BufferUsages::STORAGE,
        )?,
        None => wgpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("framing-wgpu-full-dummy"),
            size: 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        }),
    };
    let out_size = u64::try_from(out_pixels).ok()?.checked_mul(4)?;
    let out_buf = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("framing-wgpu-full-out"),
        size: out_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let params = FullParams {
        out_w: canvas_width,
        out_h: canvas_height,
        img_w: main.width,
        img_h: main.height,
        main_left: i32::try_from(main_at.left).ok()?,
        main_top: i32::try_from(main_at.top).ok()?,
        has_mask: u32::from(mask_words.is_some()),
    };
    let params_bytes = bytemuck::bytes_of(&params);
    let params_buf = wgpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("framing-wgpu-full-params"),
        size: u64::try_from(params_bytes.len()).ok()?,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    wgpu.queue.write_buffer(&params_buf, 0, params_bytes);
    let bind_group = wgpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("framing-wgpu-full"),
        layout: &wgpu.full_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: main_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: mask_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: out_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: params_buf.as_entire_binding(),
            },
        ],
    });
    let mut encoder = wgpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("framing-wgpu-full"),
        });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("framing-wgpu-full"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&wgpu.full_pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(groups_x, groups_y, 1);
    }
    let _ = wgpu.queue.submit(Some(encoder.finish()));
    let words = read_words(wgpu, &out_buf)?;
    if words.len() < out_pixels {
        return None;
    }
    let mut pixels = vec![0u8; out_pixels.checked_mul(3)?];
    for (index, word) in words.iter().take(out_pixels).enumerate() {
        pixels[index * 3] = (word & 255) as u8;
        pixels[index * 3 + 1] = ((word >> 8) & 255) as u8;
        pixels[index * 3 + 2] = ((word >> 16) & 255) as u8;
    }
    Some(RgbImage {
        width: canvas_width,
        height: canvas_height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgpu_composite_copies_inside_and_fills_solid_outside() {
        let Some(wgpu) = instance() else {
            eprintln!("wgpu adapter unavailable; skipping optional backend test");
            return;
        };
        let image = RgbImage::new(4, 4, [200, 100, 50]).expect("test image");
        let indicator = GrayImage::new(8, 8, 0).expect("test indicator");
        let mask = MaskGeometry {
            canvas_width: 8,
            canvas_height: 8,
            rate: 1.0,
            rect_x: 0.0,
            rect_y: 0.0,
            rect_width: 4,
            rect_height: 4,
            corner_radius: 0.0,
            blur: 0.0,
        };
        let job = Job {
            image: &image,
            img_left: 0,
            img_top: 0,
            main_at_left: 0,
            main_at_top: 0,
            pic_w: 4,
            pic_h: 4,
            bg_proxy: None,
            scaled_bg_w: 8,
            scaled_bg_h: 8,
            solid: Some([30, 60, 90]),
            dim: false,
            gray: 0,
            indicator: Some(&indicator),
            mask_w: 8,
            mask_h: 8,
            mask: &mask,
            mask_fx: 1.0,
            mask_fy: 1.0,
            region_left: 0,
            region_top: 0,
            out_w: 8,
            out_h: 8,
        };
        let mut pixels = vec![0u8; 8 * 8 * 3];
        let mut cover = vec![0u8; 8 * 8];
        assert!(composite_with(wgpu, &job, &mut pixels, &mut cover));
        for y in 0..8 {
            for x in 0..8 {
                let index = y * 8 + x;
                let expected = if x < 4 && y < 4 {
                    [200, 100, 50]
                } else {
                    [30, 60, 90]
                };
                assert_eq!(&pixels[index * 3..index * 3 + 3], &expected);
                assert_eq!(cover[index], if x < 4 && y < 4 { 255 } else { 0 });
            }
        }
    }
}
