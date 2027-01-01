#![no_main]
#![forbid(unsafe_code)]

use framing_core::codec::probe;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = probe(data);
});
