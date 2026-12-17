//! Rust port of `common/utils/calc.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

/// Port of `roundDecimalPlaces` (`common/utils/calc.ts:1`).
pub fn round_decimal_places(n: f64, place: Option<f64>) -> Result<serde_json::Value, String> {
    Ok(crate::js::number(
        yiyin_core::jsnum::round_decimal_places(n, place),
    ))
}
