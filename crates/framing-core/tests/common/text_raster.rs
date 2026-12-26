//! 文字栅格对照测试的公共辅助函数。

use std::path::{Path, PathBuf};

use framing_core::exif::model::Exif;
use serde_json::Value;

pub fn sorted_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_dir())
        .collect();
    dirs.sort();
    dirs
}

#[expect(
    clippy::expect_used,
    reason = "对照测试辅助函数读取固定黄金语料，字段缺失或类型不符时应直接失败"
)]
pub fn read_exif(path: &Path) -> Exif {
    let text = std::fs::read_to_string(path).expect("读取 exif.json 失败");
    let value: Value = serde_json::from_str(&text).expect("解析 exif.json 失败");
    if value.is_null() {
        return Exif::default();
    }
    let object = value.as_object().expect("exif.json 不是对象");
    let field = |key: &str| -> String {
        let text = match object.get(key) {
            Some(Value::String(text)) => Some(text.as_str()),
            None => Some(""),
            Some(_) => None,
        };
        let message = format!("exif.json 的 {key} 不是字符串");
        text.expect(&message).to_string()
    };
    Exif {
        make: field("Make"),
        model: field("Model"),
        lens_make: field("LensMake"),
        lens_model: field("LensModel"),
        exposure_time: field("ExposureTime"),
        f_number: field("FNumber"),
        iso: field("ISO"),
        focal_length: field("FocalLength"),
        equivalent_focal_length: field("FocalLengthIn35mmFormat"),
        exposure_program: field("ExposureProgram"),
        date_time_original: field("DateTimeOriginal"),
        exposure_compensation: field("ExposureCompensation"),
        metering_mode: field("MeteringMode"),
        white_balance: field("WhiteBalance"),
    }
}
