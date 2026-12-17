//! Rust port of `common/utils/translate.ts`, delegating to `framing-core`.

#![forbid(unsafe_code)]

/// Port of `toRoman` (`common/utils/translate.ts:1`).
pub fn to_roman(num: f64) -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::String(
        framing_core::exif::format::to_roman(num),
    ))
}
