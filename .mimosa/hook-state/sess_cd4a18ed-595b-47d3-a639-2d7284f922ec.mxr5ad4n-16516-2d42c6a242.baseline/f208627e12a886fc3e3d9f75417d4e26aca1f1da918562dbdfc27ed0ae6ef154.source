//! JS bindings for `electron/src/modules/exiftool/index.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// Class `ExifTool`.
#[napi(js_name = "ExifTool")]
pub struct ExifTool {
    inner: port::ExifTool,
}

#[napi]
impl ExifTool {
    #[napi(constructor)]
    pub fn new(path: String) -> napi::Result<Self> {
        run(move || {
            let out = port::ExifTool::new(path)?;
            Ok(Self { inner: out })
        })
    }

    #[napi(js_name = "parse")]
    pub fn parse(&mut self) -> napi::Result<String> {
        let inner = &mut self.inner;
        run(move || {
            let out = inner.parse()?;
            crate::js::to_json(&out)
        })
    }
}
