#![no_main]
#![forbid(unsafe_code)]

use framing_core::codec::{JpegScale, Limits, decode_jpeg_scaled};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let selector = data.first().copied().unwrap_or(0);
    let scale = match selector & 0b11 {
        0 => JpegScale::Half,
        1 => JpegScale::Quarter,
        2 => JpegScale::Eighth,
        _ => JpegScale::Half,
    };
    let _ = decode_jpeg_scaled(data, scale, Limits::new(16_000_000));
});
