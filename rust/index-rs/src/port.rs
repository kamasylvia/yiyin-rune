//! The Rust port of `electron/src/modules/exiftool/index.ts`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of class `ExifTool` (`electron/src/modules/exiftool/index.ts:14`): holds the instance state.
pub struct ExifTool {}

impl ExifTool {
    /// Port of `ExifTool` constructor (`electron/src/modules/exiftool/index.ts:14`).
    pub fn new(path: String) -> Result<Self, String> {
        let _ = &path;
        unimplemented!("port the `ExifTool` constructor")
    }

    /// Port of `ExifTool.parse` (`electron/src/modules/exiftool/index.ts:37`).
    pub fn parse(&mut self) -> Result<serde_json::Value, String> {
        unimplemented!("port `ExifTool.parse`")
    }
}
