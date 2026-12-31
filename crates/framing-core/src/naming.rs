//! 输出格式扩展名与输出文件名生成（`electron/src/utils/common.ts`）。

use std::cmp::Ordering;

use crate::jsnum::{number_to_string, unary_plus};

/// 根据输出格式名取得文件扩展名（不带点）。
///
/// `jpeg` 映射为 `jpg`，`webp`、`png` 原样；空值或未知格式回退 `jpg`。
///
/// ```
/// assert_eq!(framing_core::naming::format_ext(Some("jpeg")), "jpg");
/// assert_eq!(framing_core::naming::format_ext(Some("webp")), "webp");
/// assert_eq!(framing_core::naming::format_ext(None), "jpg");
/// ```
pub fn format_ext(fmt: Option<&str>) -> &'static str {
    match fmt {
        Some("jpeg") => "jpg",
        Some("webp") => "webp",
        Some("heic") => "heic",
        Some("png") => "png",
        _ => "jpg",
    }
}

/// 复刻 Node `path.parse(input).name`（POSIX 路径语义）。
fn path_parse_name(input: &str) -> &str {
    let base = match input.rfind('/') {
        Some(index) => &input[index + 1..],
        None => input,
    };
    if base == "." || base == ".." {
        return base;
    }
    match base.rfind('.') {
        Some(index) if index > 0 => &base[..index],
        _ => base,
    }
}

/// 生成不与目录中已有文件冲突的输出文件名。
///
/// 去掉 `file_name` 最后一个扩展名（按 Node `path.parse` 语义）并接上 `.ext`；若目录
/// 已有同名文件，则筛出以主文件名开头的已有文件，按 JavaScript 默认排序比较，再将
/// 每个名字按 `-` 切开；段数恰比原名多一段且末段能被一元加号解析成数值时记下序号，
/// 取最大序号加一。文件名中的序号用 JavaScript 数值转字符串规则输出。
///
/// `existing` 是目录中已有文件名列表，本函数不读盘。
///
/// ```
/// use framing_core::naming::output_file_name;
/// let existing = vec!["photo.jpg".to_string(), "photo-1.jpg".to_string(), "photo-2.jpg".to_string()];
/// assert_eq!(output_file_name(&existing, "photo.jpg", "jpg"), "photo-3.jpg");
/// assert_eq!(output_file_name(&existing, "new.jpg", "jpg"), "new.jpg");
/// ```
pub fn output_file_name(existing: &[String], file_name: &str, ext: &str) -> String {
    let name = path_parse_name(file_name);
    let target = output_target_name(file_name, ext);
    if !existing.iter().any(|item| item == &target) {
        return target;
    }
    let base_segments = name.split('-').count();
    let mut filtered: Vec<&String> = existing
        .iter()
        .filter(|item| item.starts_with(name))
        .collect();
    filtered.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut indices: Vec<f64> = filtered
        .into_iter()
        .map(|item| {
            let parsed = path_parse_name(item);
            let segments: Vec<&str> = parsed.split('-').collect();
            if segments.len() == base_segments + 1 {
                let last = segments.last().copied().unwrap_or("");
                if let Some(index) = unary_plus(last) {
                    return index;
                }
            }
            0.0
        })
        .collect();
    indices.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
    let max = indices.first().copied().unwrap_or(0.0);
    format!("{name}-{}.{}", number_to_string(max + 1.0), ext)
}

/// 生成不带重命名序号的目标输出文件名。
///
/// 与 [`output_file_name`] 一样按 Node `path.parse` 语义去掉最后一个扩展名，再拼接 `ext`。
///
/// ```
/// use framing_core::naming::output_target_name;
/// assert_eq!(output_target_name("photo.jpg", "webp"), "photo.webp");
/// assert_eq!(output_target_name("a.b.png", "jpg"), "a.b.jpg");
/// ```
pub fn output_target_name(file_name: &str, ext: &str) -> String {
    let name = path_parse_name(file_name);
    format!("{name}.{ext}")
}
