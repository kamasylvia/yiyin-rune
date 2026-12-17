//! Rust port of `electron/src/utils/common.ts`, delegating to `yiyin-core`.

#![forbid(unsafe_code)]

use std::io::ErrorKind;

use serde_json::Value;

fn node_error(dir: &str, error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => {
            format!("ENOENT: no such file or directory, scandir '{dir}'")
        }
        ErrorKind::NotADirectory => {
            format!("ENOTDIR: not a directory, scandir '{dir}'")
        }
        _ => format!("{}: {error}", error.kind() as u8),
    }
}

/// Port of `getFormatExt` (`electron/src/utils/common.ts:23`).
pub fn get_format_ext(fmt: Option<String>) -> Result<Value, String> {
    Ok(Value::String(
        yiyin_core::naming::format_ext(fmt.as_deref()).to_string(),
    ))
}

/// Port of `getFileName` (`electron/src/utils/common.ts:27`).
pub fn get_file_name(
    dir: String,
    file_name: String,
    ext: Option<String>,
) -> Result<Value, String> {
    let entries = match std::fs::read_dir(&dir) {
        Ok(iter) => {
            let mut names = Vec::new();
            for entry in iter {
                match entry {
                    Ok(item) => names.push(item.file_name().to_string_lossy().into_owned()),
                    Err(error) => return Err(node_error(&dir, &error)),
                }
            }
            names
        }
        Err(error) => return Err(node_error(&dir, &error)),
    };
    let output = yiyin_core::naming::output_file_name(
        &entries,
        &file_name,
        ext.as_deref().unwrap_or("jpg"),
    );
    Ok(Value::String(output))
}
