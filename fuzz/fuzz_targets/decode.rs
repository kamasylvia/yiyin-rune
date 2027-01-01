#![no_main]
#![forbid(unsafe_code)]

use framing_core::codec::{Limits, decode};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = decode(data, Limits::new(16_000_000));
});
