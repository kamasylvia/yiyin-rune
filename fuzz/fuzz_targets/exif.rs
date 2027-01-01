#![no_main]
#![forbid(unsafe_code)]

use framing_core::exif::{image_meta, parse};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = parse::read(data);
    let _ = image_meta::read(data);
});
