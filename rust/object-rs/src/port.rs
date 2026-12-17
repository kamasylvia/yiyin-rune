//! Rust port of `common/utils/object.ts`, delegating to `framing-core`.

#![forbid(unsafe_code)]

/// Port of `cpObj` (`common/utils/object.ts:36`).
pub fn cp_obj(obj: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(framing_core::config::cp_obj(&obj))
}
