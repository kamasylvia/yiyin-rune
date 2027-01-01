//! Compare the desktop full-canvas wgpu path with the CPU reference.

use framing_core::config::Config;
use framing_core::font::FontBook;
use framing_core::pipeline::{RenderInput, RenderOptions, render};
use framing_core::render::image::RgbImage;

#[test]
#[allow(
    unsafe_code,
    reason = "single-test binary toggles the GPU override switch"
)]
fn full_canvas_gpu_accel_matches_cpu_reference() {
    unsafe {
        std::env::remove_var("FRAMING_FFI_WGPU");
    }
    let width = 64;
    let height = 48;
    let pixels = (0..height)
        .flat_map(|y| {
            (0..width).flat_map(move |x| {
                [
                    u8::try_from((x * 5 + y * 3) % 256).unwrap_or(0),
                    u8::try_from((x * 7 + y * 11) % 256).unwrap_or(0),
                    u8::try_from((x * 13 + y * 17) % 256).unwrap_or(0),
                ]
            })
        })
        .collect();
    let image = RgbImage {
        width,
        height,
        pixels,
    };
    let config = Config::default();
    let book = FontBook::empty();
    let read_logo = |_: &str| None;
    let progress = |_: u8| {};
    let cancelled = || false;
    let options = RenderOptions {
        progress: &progress,
        cancelled: &cancelled,
    };

    let input = RenderInput {
        image: &image,
        full_width: width,
        full_height: height,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    let cpu = render(&input, &options).expect("CPU render");

    let mut gpu_config = config.clone();
    gpu_config.options.gpu_accel = true;
    let gpu_input = RenderInput {
        image: &image,
        full_width: width,
        full_height: height,
        exif: None,
        config: &gpu_config,
        book: &book,
        read_logo: &read_logo,
    };
    let gpu = render(&gpu_input, &options).expect("GPU render");

    assert_eq!(cpu.composite.width, gpu.composite.width);
    assert_eq!(cpu.composite.height, gpu.composite.height);
    let max_diff = cpu
        .composite
        .pixels
        .iter()
        .zip(&gpu.composite.pixels)
        .map(|(left, right)| left.abs_diff(*right))
        .max()
        .unwrap_or(0);
    assert!(
        max_diff <= 2,
        "full-canvas wgpu path diverged from CPU by {max_diff} channel levels"
    );
}
