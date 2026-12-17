//! Rust port of `normalize-entry.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

/// Port of `normalizeConfig` (`normalize-entry.ts:11`).
pub fn normalize_config(
    origin: serde_json::Value,
    model: serde_json::Value,
) -> Result<serde_json::Value, String> {
    Ok(yiyin_core::config::normalize(&origin, &model))
}
