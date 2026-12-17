//! `formatDate` 的移植（只包含 EXIF 日期时间用到的规则族）。
//!
//! 对应 `electron/src/utils/date.ts` 的 `yyyy`、`MM`、`dd`、`hh`、`mm`、`ss`
//! 规则；不移植 `toLocaleString` 分支、季度与毫秒规则。

/// 日期时间分量，对应 JavaScript `Date` 的本地时间读取结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateParts {
    /// 公历年。
    pub year: u32,
    /// 月份（1 到 12）。
    pub month: u32,
    /// 日（1 到当月天数）。
    pub day: u32,
    /// 小时（0 到 23）。
    pub hour: u32,
    /// 分钟（0 到 59）。
    pub minute: u32,
    /// 秒（0 到 59）。
    pub second: u32,
}

/// 严格解析 `YYYY/MM/DD HH:MM:SS`。
///
/// 这是蓝图 L8 的修正：遗留用 `new Date(字符串)` 宽松解析；这里的实现只接受
/// 固定宽度的数字、合法公历日期与合法时间分量，格式不符或日期不存在时返回
/// `None`。调用方负责先把日期里的 `:` 换成 `/`。
///
/// ```
/// use framing_core::exif::date::parse_strict;
/// let parts = parse_strict("2024/01/02 03:04:05").unwrap();
/// assert_eq!((parts.year, parts.month, parts.day), (2024, 1, 2));
/// assert!(parse_strict("0000/00/00 00:00:00").is_none());
/// assert!(parse_strict("2023/02/29 00:00:00").is_none());
/// assert!(parse_strict("2024/01/02").is_none());
/// ```
pub fn parse_strict(text: &str) -> Option<DateParts> {
    let bytes = text.as_bytes();
    if bytes.len() != 19
        || bytes[4] != b'/'
        || bytes[7] != b'/'
        || bytes[10] != b' '
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = parse_digits(&bytes[0..4])?;
    let month = parse_digits(&bytes[5..7])?;
    let day = parse_digits(&bytes[8..10])?;
    let hour = parse_digits(&bytes[11..13])?;
    let minute = parse_digits(&bytes[14..16])?;
    let second = parse_digits(&bytes[17..19])?;
    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(DateParts {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

fn parse_digits(bytes: &[u8]) -> Option<u32> {
    let mut value = 0u32;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u32::from(byte - b'0');
    }
    Some(value)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// 按 `formatDate` 的规则格式化日期时间。
///
/// 支持 `y+`、`M+`、`d+`、`h+`、`m+`、`s+` 规则族。与遗留实现一致，每类规则只替换
/// 第一处匹配：单个字符的月、日、时、分、秒不补零，多个字符时补成两位；年份取末
/// `y` 个数对应的数字（`yyyy` 为四位年份）。`q+` 与 `S` 规则不在本任务范围内。
///
/// ```
/// use framing_core::exif::date::{DateParts, format_date};
/// let parts = DateParts {
///     year: 2024,
///     month: 1,
///     day: 2,
///     hour: 3,
///     minute: 4,
///     second: 5,
/// };
/// assert_eq!(format_date("yyyy/MM/dd hh:mm:ss", &parts), "2024/01/02 03:04:05");
/// assert_eq!(format_date("yy-M-d h:m:s", &parts), "24-1-2 3:4:5");
/// ```
pub fn format_date(rule: &str, parts: &DateParts) -> String {
    let mut out = rule.to_string();
    if let Some((start, end, count)) = find_run(&out, 'y') {
        let year = parts.year.to_string();
        let replacement: String = year.chars().skip(4usize.saturating_sub(count)).collect();
        out.replace_range(start..end, &replacement);
    }
    let fields = [
        ('M', parts.month),
        ('d', parts.day),
        ('h', parts.hour),
        ('m', parts.minute),
        ('s', parts.second),
    ];
    for (token, value) in fields {
        if let Some((start, end, count)) = find_run(&out, token) {
            let digits = value.to_string();
            let replacement: String = if count == 1 {
                digits.clone()
            } else {
                format!("00{digits}")
                    .chars()
                    .skip(digits.chars().count())
                    .collect()
            };
            out.replace_range(start..end, &replacement);
        }
    }
    out
}

fn find_run(text: &str, target: char) -> Option<(usize, usize, usize)> {
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch != target {
            continue;
        }
        let mut end = start + ch.len_utf8();
        let mut count = 1usize;
        while let Some(&(next_start, next_ch)) = chars.peek() {
            if next_ch != target {
                break;
            }
            chars.next();
            end = next_start + next_ch.len_utf8();
            count += 1;
        }
        return Some((start, end, count));
    }
    None
}
