//! 原始 EXIF 标签值到遗留 14 字段的规范化。
//!
//! 分两步：先把标签原始值转换成 exiftool 默认输出的打印串，再应用遗留
//! `formatExiftoolParseInfo` 的规整规则（`electron/src/modules/exiftool/index.ts:64-168`）。
//! 枚举值的名称表与打印格式在子模块 [`print`] 中。

mod print;

pub use print::{
    exposure_program_name, metering_mode_name, print_date_time, print_exposure_compensation,
    print_exposure_time, print_f_number, print_focal_length, print_focal_length_35mm,
    white_balance_name,
};

use super::date::{format_date, parse_strict};
use super::model::Exif;
use crate::jsnum::{number_to_string, unary_plus};

/// 从 EXIF 标签读取到的原始值集合。
///
/// 每个字段为 `None` 表示标签缺失；字符串保留原始内容（首尾空白在打印阶段去除）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawTags {
    /// `Make` 标签。
    pub make: Option<String>,
    /// `Model` 标签。
    pub model: Option<String>,
    /// `LensMake` 标签。
    pub lens_make: Option<String>,
    /// `LensModel` 标签。
    pub lens_model: Option<String>,
    /// `FNumber` 原始数值。
    pub f_number: Option<f64>,
    /// `ISO`（`PhotographicSensitivity`）原始整数值。
    pub iso: Option<u32>,
    /// `FocalLength` 原始数值（毫米）。
    pub focal_length: Option<f64>,
    /// 35mm 等效焦距原始整数值（毫米）。
    pub focal_length_35mm: Option<u32>,
    /// `ExposureTime` 原始数值（秒）。
    pub exposure_time: Option<f64>,
    /// `DateTimeOriginal` 原始字符串。
    pub date_time_original: Option<String>,
    /// `SubSecTimeOriginal` 原始字符串。
    pub sub_sec_time_original: Option<String>,
    /// `OffsetTimeOriginal` 原始字符串。
    pub offset_time_original: Option<String>,
    /// `ExposureCompensation` 原始数值（EV）。
    pub exposure_compensation: Option<f64>,
    /// `WhiteBalance` 原始整数值。
    pub white_balance: Option<u32>,
    /// `ExposureProgram` 原始整数值。
    pub exposure_program: Option<u32>,
    /// `MeteringMode` 原始整数值。
    pub metering_mode: Option<u32>,
}

/// exiftool 默认输出的打印串集合（对应遗留解析出的 `record`）。
///
/// 使用 `Option` 保留「标签缺失」与「标签存在但内容为空」的区别，因为 `FNumber`
/// 对 `undefined` 与空串的一元加号结果不同。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrintedRecord {
    /// `Make` 打印串。
    pub make: Option<String>,
    /// `Model` 打印串。
    pub model: Option<String>,
    /// `LensMake` 打印串。
    pub lens_make: Option<String>,
    /// `LensModel` 打印串。
    pub lens_model: Option<String>,
    /// `FNumber` 打印串。
    pub f_number: Option<String>,
    /// `ISO` 打印串。
    pub iso: Option<String>,
    /// `FocalLength` 打印串。
    pub focal_length: Option<String>,
    /// 35mm 等效焦距打印串。
    pub focal_length_35mm: Option<String>,
    /// `ExposureTime` 打印串。
    pub exposure_time: Option<String>,
    /// `DateTimeOriginal` 打印串。
    pub date_time_original: Option<String>,
    /// `ExposureCompensation` 打印串。
    pub exposure_compensation: Option<String>,
    /// `WhiteBalance` 打印串。
    pub white_balance: Option<String>,
    /// `ExposureProgram` 打印串。
    pub exposure_program: Option<String>,
    /// `MeteringMode` 打印串。
    pub metering_mode: Option<String>,
}

fn trimmed(value: &Option<String>) -> Option<String> {
    value.as_deref().map(|text| text.trim().to_string())
}

/// 把原始标签值转换成 exiftool 风格打印串集合。
///
/// ```
/// use framing_core::exif::normalize::{RawTags, print_tags};
/// let tags = RawTags {
///     f_number: Some(4.0),
///     metering_mode: Some(5),
///     ..RawTags::default()
/// };
/// let record = print_tags(&tags);
/// assert_eq!(record.f_number.as_deref(), Some("4.0"));
/// assert_eq!(record.metering_mode.as_deref(), Some("Multi-segment"));
/// ```
pub fn print_tags(tags: &RawTags) -> PrintedRecord {
    PrintedRecord {
        make: trimmed(&tags.make),
        model: trimmed(&tags.model),
        lens_make: trimmed(&tags.lens_make),
        lens_model: trimmed(&tags.lens_model),
        f_number: tags.f_number.map(print_f_number),
        iso: tags.iso.map(|value| value.to_string()),
        focal_length: tags.focal_length.map(print_focal_length),
        focal_length_35mm: tags.focal_length_35mm.map(print_focal_length_35mm),
        exposure_time: tags.exposure_time.map(print_exposure_time),
        date_time_original: tags.date_time_original.as_deref().map(|original| {
            print_date_time(
                original,
                tags.sub_sec_time_original.as_deref(),
                tags.offset_time_original.as_deref(),
            )
        }),
        exposure_compensation: tags.exposure_compensation.map(print_exposure_compensation),
        white_balance: tags.white_balance.map(white_balance_name),
        exposure_program: tags.exposure_program.map(exposure_program_name),
        metering_mode: tags.metering_mode.map(metering_mode_name),
    }
}

fn or_empty(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

fn integer_part_of_focal_length(value: &Option<String>) -> String {
    value
        .as_deref()
        .unwrap_or("")
        .split('.')
        .next()
        .unwrap_or("")
        .to_string()
}

/// 把 exiftool 打印串按遗留 `formatExiftoolParseInfo` 的规则规整成 14 字段。
///
/// 包含行为规格第 1、2、3、4、5、6、7、8、9、10 条中作用于打印串的规则。
///
/// ```
/// use framing_core::exif::normalize::{PrintedRecord, format_record};
/// let record = PrintedRecord {
///     metering_mode: Some("Center-weighted average".to_string()),
///     exposure_program: Some("Not Defined".to_string()),
///     ..PrintedRecord::default()
/// };
/// let exif = format_record(&record);
/// assert_eq!(exif.metering_mode, "中央重点测光");
/// assert_eq!(exif.exposure_program, "Auto");
/// ```
pub fn format_record(record: &PrintedRecord) -> Exif {
    let f_number = match record.f_number.as_deref() {
        Some(text) => unary_plus(text).map(number_to_string).unwrap_or_default(),
        None => String::new(),
    };
    let focal_length = integer_part_of_focal_length(&record.focal_length);
    let equivalent_first = record
        .focal_length_35mm
        .as_deref()
        .unwrap_or("")
        .split(' ')
        .next()
        .unwrap_or("");
    let equivalent_focal_length = if equivalent_first.is_empty() {
        focal_length.clone()
    } else {
        equivalent_first.to_string()
    };

    let mut exposure_time = or_empty(&record.exposure_time);
    if exposure_time.contains("undef") {
        exposure_time.clear();
    }

    let mut exposure_program = or_empty(&record.exposure_program);
    if !exposure_program.is_empty() {
        exposure_program = if exposure_program == "Not Defined" {
            "Auto".to_string()
        } else {
            exposure_program
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default()
        };
    }

    let mut date_time_original = or_empty(&record.date_time_original);
    if !date_time_original.is_empty() {
        let mut parts = date_time_original.split(' ');
        let date = parts.next().unwrap_or("");
        let hour = parts.next();
        if let Some(hour) = hour
            && !date.is_empty()
            && !hour.is_empty()
        {
            let time = hour.split(['+', '-', '.']).next().unwrap_or("");
            let candidate = format!("{} {}", date.replace(':', "/"), time);
            date_time_original = match parse_strict(&candidate) {
                Some(parsed) => format_date("yyyy/MM/dd hh:mm:ss", &parsed),
                None => String::new(),
            };
        }
    }

    let mut white_balance = or_empty(&record.white_balance);
    if !white_balance.is_empty() {
        if white_balance.contains("Auto") {
            white_balance = "Auto".to_string();
        } else if white_balance == "Manual" {
            white_balance = "手动".to_string();
        }
    }

    let mut metering_mode = or_empty(&record.metering_mode);
    if !metering_mode.is_empty() {
        let lower = metering_mode.to_lowercase();
        let label = match lower.as_str() {
            "evaluative" | "multi-segment" | "multi-zone" => "评价测光",
            "spot" => "点测光",
            "partial" => "局部测光",
            "average" => "平均测光",
            "highlight-weighted" => "斑马测光",
            _ if lower.starts_with("center-weighted") => "中央重点测光",
            _ => "",
        };
        metering_mode = label.to_string();
    }

    Exif {
        make: or_empty(&record.make),
        model: or_empty(&record.model),
        lens_make: or_empty(&record.lens_make),
        lens_model: or_empty(&record.lens_model),
        exposure_time,
        f_number,
        iso: or_empty(&record.iso),
        focal_length,
        equivalent_focal_length,
        exposure_program,
        date_time_original,
        exposure_compensation: or_empty(&record.exposure_compensation),
        metering_mode,
        white_balance,
    }
}

/// 原始标签值直接规范化为遗留输出字段。
///
/// ```
/// use framing_core::exif::normalize::{RawTags, normalize};
/// let tags = RawTags {
///     white_balance: Some(1),
///     ..RawTags::default()
/// };
/// assert_eq!(normalize(&tags).white_balance, "手动");
/// ```
pub fn normalize(tags: &RawTags) -> Exif {
    format_record(&print_tags(tags))
}
