//! 纯逻辑：文件收集、任务记录、颜色校验与时间格式化。
//!
//! 这里不触碰 rune 控件，方便单元测试；界面与后台 worker 共用同一套判断。

use std::path::{Path, PathBuf};

/// 支持拖入的图片扩展名（小写，不带点）。
pub const SUPPORTED_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "tif", "tiff"];

/// Unix epoch 毫秒（与台账、`autoImport.since` 同口径）。
pub fn now_ms() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

/// 任务来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSource {
    /// 用户在界面里点击「生成」。
    Manual,
    /// 自动导入 worker 认领台账。
    Auto,
}

impl TaskSource {
    /// 界面上的来源标记。
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "手动",
            Self::Auto => "自动导入",
        }
    }
}

/// 任务状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// 已入队，等待 worker 开始。
    Waiting,
    /// 后台线程正在处理。
    Processing,
    /// 已完成并写出成品。
    Done,
    /// 输出目录已有同名文件，按「跳过」策略未写出新文件。
    Skipped,
    /// 处理失败；保留错误文案。
    Failed,
}

impl TaskStatus {
    /// 界面上的状态文案。
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "等待",
            Self::Processing => "处理中…",
            Self::Done => "完成",
            Self::Skipped => "跳过",
            Self::Failed => "失败",
        }
    }

    /// 是否仍在进行中（等待或处理中）。
    pub fn is_active(self) -> bool {
        matches!(self, Self::Waiting | Self::Processing)
    }
}

/// 任务列表里的一行。
#[derive(Debug, Clone)]
pub struct TaskItem {
    /// 单调递增 id，用来把后台更新对回界面行。
    pub id: u64,
    /// 显示用的输入文件名。
    pub name: String,
    /// 任务来源。
    pub source: TaskSource,
    /// 当前状态。
    pub status: TaskStatus,
    /// 输出路径、错误文案或进度提示。
    pub detail: String,
    /// 自动导入任务的输入路径文本（手动任务为空）。
    pub key: String,
}

/// 文件名（没有文件名时回退到完整路径文本）。
pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// 扩展名是否属于支持的图片类型（大小写不敏感）。
pub fn is_supported_image(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SUPPORTED_EXTENSIONS.contains(&lower.as_str())
}

/// 一次拖入/选择后的汇总。
#[derive(Debug, Default, Clone)]
pub struct AddOutcome {
    /// 新加入队列的绝对路径（已去重）。
    pub added: Vec<PathBuf>,
    /// 被跳过的非图片或无法读取的条目。
    pub skipped_files: Vec<PathBuf>,
    /// 文件夹里被忽略的隐藏条目数量。
    pub skipped_hidden: usize,
    /// 被跳过的符号链接数量。
    pub skipped_symlinks: usize,
    /// 与已有队列重复而跳过的文件数量。
    pub duplicates: usize,
}

fn normalized(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn walk_dir(dir: &Path, seen: &mut Vec<PathBuf>, out: &mut AddOutcome, depth: usize) {
    if depth > 32 {
        out.skipped_files.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        out.skipped_files.push(dir.to_path_buf());
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            out.skipped_hidden += 1;
            continue;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            out.skipped_files.push(path);
            continue;
        };
        if file_type.is_symlink() {
            out.skipped_symlinks += 1;
            continue;
        }
        if file_type.is_dir() {
            walk_dir(&path, seen, out, depth + 1);
        } else if file_type.is_file() {
            if is_supported_image(&path) {
                let abs = normalized(&path);
                if seen.contains(&abs) {
                    out.duplicates += 1;
                } else {
                    seen.push(abs.clone());
                    out.added.push(abs);
                }
            } else {
                out.skipped_files.push(path);
            }
        }
    }
}

/// 把拖入/选中的文件与文件夹展开成待处理文件列表。
///
/// 规则：只收 [`SUPPORTED_EXTENSIONS`]；文件夹递归展开并忽略隐藏条目；
/// 符号链接不跟随（避免环）；同一路径只加入一次。
pub fn collect_paths(existing: &[PathBuf], inputs: &[PathBuf]) -> AddOutcome {
    let mut out = AddOutcome::default();
    let mut seen: Vec<PathBuf> = existing.iter().map(|path| normalized(path)).collect();
    for raw in inputs {
        let Ok(meta) = std::fs::symlink_metadata(raw) else {
            out.skipped_files.push(raw.clone());
            continue;
        };
        if meta.file_type().is_symlink() {
            out.skipped_symlinks += 1;
            continue;
        }
        if meta.is_dir() {
            walk_dir(raw, &mut seen, &mut out, 0);
        } else if meta.is_file() {
            if is_supported_image(raw) {
                let abs = normalized(raw);
                if seen.contains(&abs) {
                    out.duplicates += 1;
                } else {
                    seen.push(abs.clone());
                    out.added.push(abs);
                }
            } else {
                out.skipped_files.push(raw.clone());
            }
        } else {
            out.skipped_files.push(raw.clone());
        }
    }
    out
}

/// 把 [`AddOutcome`] 合成一句可展示的中文提示。
pub fn describe_outcome(outcome: &AddOutcome) -> String {
    let mut parts: Vec<String> = Vec::new();
    if outcome.added.is_empty() {
        parts.push("未添加新文件".to_string());
    } else {
        parts.push(format!("已添加 {} 个文件", outcome.added.len()));
    }
    if !outcome.skipped_files.is_empty() {
        let names: Vec<String> = outcome
            .skipped_files
            .iter()
            .take(2)
            .map(|path| display_name(path))
            .collect();
        let mut detail = names.join("、");
        if outcome.skipped_files.len() > names.len() {
            detail.push_str(&format!(" 等 {} 个", outcome.skipped_files.len()));
        }
        parts.push(format!(
            "跳过 {} 个不支持的文件：{detail}",
            outcome.skipped_files.len()
        ));
    }
    if outcome.skipped_hidden > 0 {
        parts.push(format!("忽略 {} 个隐藏项", outcome.skipped_hidden));
    }
    if outcome.skipped_symlinks > 0 {
        parts.push(format!("跳过 {} 个符号链接", outcome.skipped_symlinks));
    }
    if outcome.duplicates > 0 {
        parts.push(format!("{} 个重复文件未重复加入", outcome.duplicates));
    }
    parts.join("；")
}

/// 解析区间内的一位小数数值（圆角 / 阴影）。
pub fn parse_decimal_in_range(text: &str, min: f64, max: f64) -> Result<f64, String> {
    let value = text
        .trim()
        .parse::<f64>()
        .map_err(|_| decimal_error(min, max))?;
    if !value.is_finite() || value < min || value > max {
        return Err(decimal_error(min, max));
    }
    Ok((value * 10.0).round() / 10.0)
}

/// 解析区间内的整数数值（质量 / 背景模糊）。
pub fn parse_integer_in_range(text: &str, min: i64, max: i64) -> Result<i64, String> {
    let value = text
        .trim()
        .parse::<i64>()
        .map_err(|_| integer_error(min, max))?;
    if value < min || value > max {
        return Err(integer_error(min, max));
    }
    Ok(value)
}

fn decimal_error(min: f64, max: f64) -> String {
    format!("请输入 {}–{} 的数值", bound_text(min), bound_text(max))
}

fn integer_error(min: i64, max: i64) -> String {
    format!("请输入 {min}–{max} 的整数")
}

fn bound_text(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// 校验纯色背景颜色（`#rrggbb` / CSS 颜色）。成功返回 `Ok(())`。
pub fn validate_color(text: &str) -> Result<(), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("颜色不能为空（示例：#ffffff）".to_string());
    }
    framing_core::render::bg::parse_color(trimmed)
        .map(|_| ())
        .map_err(|_| format!("颜色无效：{trimmed}（支持 #rrggbb 或 CSS 颜色名）"))
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 把 Unix epoch 毫秒格式化成 UTC 时间（界面显示 `since` 用）。
pub fn format_epoch_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yiyin-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn supported_extensions_match_case_insensitively() {
        assert!(is_supported_image(Path::new("a.JPG")));
        assert!(is_supported_image(Path::new("a.tiff")));
        assert!(!is_supported_image(Path::new("a.gif")));
        assert!(!is_supported_image(Path::new("noext")));
    }

    #[test]
    fn collect_paths_expands_directory_and_skips_hidden_unsupported_and_duplicates() {
        let dir = temp_root("collect");
        let sub = dir.join("nested");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("a.jpg"), b"x").unwrap();
        std::fs::write(sub.join("b.TIF"), b"x").unwrap();
        std::fs::write(sub.join("notes.txt"), b"x").unwrap();
        std::fs::write(dir.join(".hidden.jpg"), b"x").unwrap();
        let first = collect_paths(&[], &[dir.clone(), dir.join("a.jpg")]);
        let names: Vec<PathBuf> = first
            .added
            .iter()
            .map(|p| PathBuf::from(p.file_name().unwrap()))
            .collect();
        assert_eq!(names, vec![PathBuf::from("a.jpg"), PathBuf::from("b.TIF")]);
        assert_eq!(first.skipped_hidden, 1);
        assert_eq!(first.duplicates, 1);
        assert_eq!(first.skipped_files.len(), 1);
        let second = collect_paths(&first.added, &[dir.join("a.jpg")]);
        assert!(second.added.is_empty());
        assert_eq!(second.duplicates, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn collect_paths_does_not_follow_symlinks() {
        let dir = temp_root("symlink");
        let target = dir.join("real.jpg");
        std::fs::write(&target, b"x").unwrap();
        let link = dir.join("link.jpg");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let outcome = collect_paths(&[], &[link]);
        assert!(outcome.added.is_empty());
        assert_eq!(outcome.skipped_symlinks, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_color_accepts_hex_and_css_names() {
        assert!(validate_color("#fff").is_ok());
        assert!(validate_color("#2f6fed").is_ok());
        assert!(validate_color("rgb(10, 20, 30)").is_ok());
        assert!(validate_color("not-a-color").is_err());
        assert!(validate_color("   ").is_err());
    }

    #[test]
    fn numeric_inputs_validate_range_and_integrality() {
        assert_eq!(parse_decimal_in_range(" 12.5 ", 0.0, 50.0), Ok(12.5));
        assert_eq!(parse_decimal_in_range("2.34", 0.0, 50.0), Ok(2.3));
        assert!(parse_decimal_in_range("50.1", 0.0, 50.0).is_err());
        assert!(parse_decimal_in_range("-1", 0.0, 50.0).is_err());
        assert!(parse_decimal_in_range("abc", 0.0, 50.0).is_err());
        assert_eq!(parse_integer_in_range("82", 1, 100), Ok(82));
        assert!(parse_integer_in_range("50.0", 1, 100).is_err());
        assert!(parse_integer_in_range("101", 1, 100).is_err());
        assert!(parse_integer_in_range("", 0, 100).is_err());
    }

    #[test]
    fn format_epoch_ms_formats_utc() {
        assert_eq!(format_epoch_ms(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(
            format_epoch_ms(1_700_000_000_000),
            "2023-11-14 22:13:20 UTC"
        );
    }
}
