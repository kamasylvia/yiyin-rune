//! Rust port of `web/util/util.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

/// Port of `toRoman` (`web/util/util.ts:3`).
pub fn to_roman(num: f64) -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::String(
        yiyin_core::exif::format::to_roman(num),
    ))
}

/// Port of `charToNumberChar` (`web/util/util.ts:32`).
pub fn char_to_number_char(
    origin_str: String,
    mathematical_font_start: Option<f64>,
) -> Result<serde_json::Value, String> {
    let units =
        yiyin_core::template::char_to_number_char_units(&origin_str, mathematical_font_start)
            .map_err(|error| format!("RangeError: {error}"))?;
    Ok(crate::js::utf16_string(&units))
}
