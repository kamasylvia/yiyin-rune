#![no_main]
#![forbid(unsafe_code)]

use framing_core::codec::{
    ChromaSubsampling, JpegOptions, Limits, WebpOptions, decode, encode_jpeg, encode_webp,
};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let limits = Limits::new(16_000_000);
    let image = match decode(data, limits) {
        Ok(image) => image,
        Err(_) => return,
    };
    let selector = data.first().copied().unwrap_or(0);
    let quality = 1 + (data.get(1).copied().unwrap_or(0) % 100);
    let encoded = if selector & 1 == 0 {
        encode_jpeg(
            &image.pixels,
            image.width,
            image.height,
            JpegOptions {
                quality,
                chroma: ChromaSubsampling::F420,
            },
            None,
        )
    } else {
        encode_webp(
            &image.pixels,
            image.width,
            image.height,
            WebpOptions { quality },
            None,
        )
    };
    let encoded = match encoded {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    if let Err(error) = decode(&encoded, limits) {
        panic!("编码结果必须能解回来：{error}");
    }
});
