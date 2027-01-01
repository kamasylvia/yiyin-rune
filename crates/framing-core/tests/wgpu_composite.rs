//! Compare the optional wgpu compositor against the CPU reference.

use framing_core::config::Config;
use framing_core::font::FontBook;
use framing_core::pipeline::{
    Region, RegionInput, RenderInput, RenderOptions, render, render_region, warmup_wgpu,
};
use framing_core::render::image::RgbImage;

#[test]
#[allow(
    unsafe_code,
    reason = "single-test binary toggles the wgpu runtime switch"
)]
fn wgpu_composite_matches_cpu_reference() {
    let width = 48;
    let height = 32;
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
    let input = RenderInput {
        image: &image,
        full_width: width,
        full_height: height,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
    };
    let progress = |_: u8| {};
    let cancelled = || false;
    let options = RenderOptions {
        progress: &progress,
        cancelled: &cancelled,
    };

    // SAFETY: single-test binary; no other test reads this process-wide switch concurrently.
    unsafe {
        std::env::remove_var("FRAMING_FFI_WGPU");
    }
    let geometry = render(&input, &options).expect("geometry render").geometry;
    let region = Region {
        left: 0,
        top: 0,
        width: geometry.bg.w,
        height: geometry.bg.h,
    };
    let region_input = RegionInput {
        image: &image,
        main_left: 0,
        main_top: 0,
        full_width: width,
        full_height: height,
        scale: 1.0,
        exif: None,
        config: &config,
        book: &book,
        read_logo: &read_logo,
        prepared_text: None,
    };
    let cpu = render_region(&region_input, &region).expect("CPU region render");
    // SAFETY: single-test binary; no other test reads this process-wide switch concurrently.
    unsafe {
        std::env::set_var("FRAMING_FFI_WGPU", "1");
    }
    if !warmup_wgpu() {
        eprintln!("wgpu adapter unavailable; skipping optional backend comparison");
        return;
    }
    let gpu = render_region(&region_input, &region).expect("wgpu region render");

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
        "wgpu compositor diverged from CPU reference by {max_diff} channel levels"
    );
    assert_eq!(cpu.coverage.pixels, gpu.coverage.pixels);
}
