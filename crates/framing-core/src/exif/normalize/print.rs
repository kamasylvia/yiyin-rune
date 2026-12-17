//! exiftool 默认输出的打印串生成规则。
//!
//! 名称表与打印格式按 exiftool 12.79 的实测结果与 `PrintExposureTime`、
//! `PrintFNumber`、`PrintFraction` 的行为手写。

use crate::jsnum::number_to_string;

/// 白平衡取值对应的 exiftool 打印串。
///
/// ```
/// assert_eq!(framing_core::exif::normalize::white_balance_name(0), "Auto");
/// assert_eq!(framing_core::exif::normalize::white_balance_name(2), "Unknown (2)");
/// ```
pub fn white_balance_name(value: u32) -> String {
    match value {
        0 => "Auto".to_string(),
        1 => "Manual".to_string(),
        other => format!("Unknown ({other})"),
    }
}

/// 曝光程序取值对应的 exiftool 打印串。
///
/// ```
/// assert_eq!(framing_core::exif::normalize::exposure_program_name(0), "Not Defined");
/// assert_eq!(framing_core::exif::normalize::exposure_program_name(3), "Aperture-priority AE");
/// assert_eq!(framing_core::exif::normalize::exposure_program_name(42), "Unknown (42)");
/// ```
pub fn exposure_program_name(value: u32) -> String {
    match value {
        0 => "Not Defined".to_string(),
        1 => "Manual".to_string(),
        2 => "Program AE".to_string(),
        3 => "Aperture-priority AE".to_string(),
        4 => "Shutter speed priority AE".to_string(),
        5 => "Creative (Slow speed)".to_string(),
        6 => "Action (High speed)".to_string(),
        7 => "Portrait".to_string(),
        8 => "Landscape".to_string(),
        9 => "Bulb".to_string(),
        other => format!("Unknown ({other})"),
    }
}

/// 测光模式取值对应的 exiftool 打印串。
///
/// ```
/// assert_eq!(framing_core::exif::normalize::metering_mode_name(0), "Unknown");
/// assert_eq!(framing_core::exif::normalize::metering_mode_name(2), "Center-weighted average");
/// assert_eq!(framing_core::exif::normalize::metering_mode_name(255), "Other");
/// assert_eq!(framing_core::exif::normalize::metering_mode_name(7), "Unknown (7)");
/// ```
pub fn metering_mode_name(value: u32) -> String {
    match value {
        0 => "Unknown".to_string(),
        1 => "Average".to_string(),
        2 => "Center-weighted average".to_string(),
        3 => "Spot".to_string(),
        4 => "Multi-spot".to_string(),
        5 => "Multi-segment".to_string(),
        6 => "Partial".to_string(),
        255 => "Other".to_string(),
        other => format!("Unknown ({other})"),
    }
}

/// 光圈值的 exiftool 打印串（正数保留一位小数，小于 1 保留两位）。
///
/// ```
/// use framing_core::exif::normalize::print_f_number;
/// assert_eq!(print_f_number(2.8), "2.8");
/// assert_eq!(print_f_number(4.0), "4.0");
/// assert_eq!(print_f_number(0.95), "0.95");
/// ```
pub fn print_f_number(value: f64) -> String {
    if value.is_nan() {
        return "undef".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    if value > 0.0 {
        if value < 1.0 {
            format!("{value:.2}")
        } else {
            format!("{value:.1}")
        }
    } else {
        number_to_string(value)
    }
}

/// 物理焦距的 exiftool 打印串（一位小数加 ` mm`）。
///
/// ```
/// assert_eq!(framing_core::exif::normalize::print_focal_length(50.0), "50.0 mm");
/// assert_eq!(framing_core::exif::normalize::print_focal_length(12.5), "12.5 mm");
/// ```
pub fn print_focal_length(value: f64) -> String {
    if value.is_nan() {
        return "undef".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    format!("{value:.1} mm")
}

/// 35mm 等效焦距的 exiftool 打印串（整数加 ` mm`）。
///
/// ```
/// assert_eq!(framing_core::exif::normalize::print_focal_length_35mm(50), "50 mm");
/// ```
pub fn print_focal_length_35mm(value: u32) -> String {
    format!("{value} mm")
}

/// 快门时间的 exiftool 打印串（复刻 `PrintExposureTime`）。
///
/// 非有限值按 exiftool 的 rational 语义打印为 `undef` 或 `inf`；`0` 到 `0.25001`
/// 秒之间写成 `1/整数`（在 1 秒的倒数上四舍五入）；其余写成保留一位小数并去掉
/// 末尾 `.0` 的十进制数。
///
/// ```
/// use framing_core::exif::normalize::print_exposure_time;
/// assert_eq!(print_exposure_time(0.008), "1/125");
/// assert_eq!(print_exposure_time(1.0 / 60.0), "1/60");
/// assert_eq!(print_exposure_time(0.3), "0.3");
/// assert_eq!(print_exposure_time(30.0), "30");
/// ```
pub fn print_exposure_time(value: f64) -> String {
    if value.is_nan() {
        return "undef".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    if value > 0.0 && value < 0.25001 {
        let reciprocal = 0.5 + 1.0 / value;
        if reciprocal.is_finite() {
            return format!("1/{}", number_to_string(reciprocal.trunc()));
        }
    }
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_string()
}

/// 曝光补偿的 exiftool 打印串（复刻 `PrintFraction`）。
///
/// 先乘 `1.00001` 避免浮点误差；整数写带符号整数，半步写 `±n/2`，三分之一写
/// `±n/3`，其余用三位有效数字的 `%+.3g` 格式。零写作 `0`。
///
/// ```
/// use framing_core::exif::normalize::print_exposure_compensation;
/// assert_eq!(print_exposure_compensation(0.0), "0");
/// assert_eq!(print_exposure_compensation(-1.7), "-1.7");
/// assert_eq!(print_exposure_compensation(0.3), "+0.3");
/// assert_eq!(print_exposure_compensation(1.0), "+1");
/// assert_eq!(print_exposure_compensation(0.5), "+1/2");
/// ```
pub fn print_exposure_compensation(value: f64) -> String {
    if value.is_nan() {
        return "undef".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    let adjusted = value * 1.00001;
    if adjusted == 0.0 {
        return "0".to_string();
    }
    let whole = adjusted.trunc();
    if whole / adjusted > 0.999 {
        return format!("{whole:+}");
    }
    let doubled = adjusted * 2.0;
    let halves = doubled.trunc();
    if halves / doubled > 0.999 {
        return format!("{halves:+}/2");
    }
    let tripled = adjusted * 3.0;
    let thirds = tripled.trunc();
    if thirds / tripled > 0.999 {
        return format!("{thirds:+}/3");
    }
    format_plus_g3(adjusted)
}

/// 三位有效数字的 `%+.3g` 格式。
fn format_plus_g3(value: f64) -> String {
    let sign = if value.is_sign_negative() { "-" } else { "+" };
    let magnitude = value.abs();
    // Rust 的 `<f64 as LowerExp>` 固定输出 `d.dde[+-]?digits`，`e` 位于第 4 字节。
    let scientific = format!("{magnitude:.2e}");
    let exponent_negative = scientific.as_bytes().get(5) == Some(&b'-');
    let exponent_start = if exponent_negative { 6 } else { 5 };
    let order = parse_small_exponent(&scientific[exponent_start..]);
    let exponent = if exponent_negative { -order } else { order };
    let digits: String = scientific[..4].chars().filter(|c| *c != '.').collect();
    let body = if !(-4..3).contains(&exponent) {
        let fraction = digits[1..].trim_end_matches('0');
        let fraction = if fraction.is_empty() {
            String::new()
        } else {
            format!(".{fraction}")
        };
        format!("{}{fraction}e{exponent:+03}", &digits[..1])
    } else if exponent >= 0 {
        let integer_len = usize::try_from(exponent + 1).unwrap_or(0);
        if integer_len >= digits.len() {
            let mut integer = digits.clone();
            integer.push_str(&"0".repeat(integer_len - digits.len()));
            integer
        } else {
            let (integer, fraction) = digits.split_at(integer_len);
            let fraction = fraction.trim_end_matches('0');
            if fraction.is_empty() {
                integer.to_string()
            } else {
                format!("{integer}.{fraction}")
            }
        }
    } else {
        let zeros = usize::try_from(-exponent - 1).unwrap_or(0);
        let fraction = format!("{}{digits}", "0".repeat(zeros));
        let fraction = fraction.trim_end_matches('0');
        format!("0.{fraction}")
    };
    format!("{sign}{body}")
}

fn parse_small_exponent(digits: &str) -> i32 {
    digits
        .bytes()
        .fold(0i32, |acc, byte| acc * 10 + i32::from(byte - b'0'))
}

/// 日期时间的 exiftool 打印串。
///
/// 去掉首尾空白；存在次秒时追加 `.次秒`，存在时区偏移时追加偏移字符串。
///
/// ```
/// use framing_core::exif::normalize::print_date_time;
/// assert_eq!(print_date_time("2024:01:02 03:04:05", None, None), "2024:01:02 03:04:05");
/// assert_eq!(print_date_time("2024:01:02 03:04:05", Some("16"), None), "2024:01:02 03:04:05.16");
/// assert_eq!(print_date_time("2024:01:02 03:04:05", None, Some("+08:00")), "2024:01:02 03:04:05+08:00");
/// assert_eq!(print_date_time("    :  :     :  :  ", None, None), ":  :     :  :");
/// ```
pub fn print_date_time(original: &str, subsec: Option<&str>, offset: Option<&str>) -> String {
    let mut text = original.trim().to_string();
    if text.is_empty() {
        return text;
    }
    if let Some(subsec) = subsec.map(str::trim).filter(|value| !value.is_empty()) {
        text.push('.');
        text.push_str(subsec);
    }
    if let Some(offset) = offset.map(str::trim).filter(|value| !value.is_empty()) {
        text.push_str(offset);
    }
    text
}
