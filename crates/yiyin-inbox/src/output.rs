//! 成片目录与文件名建议；只计算路径，不写盘。

use std::path::{Path, PathBuf};

use thiserror::Error;

/// 无法给出成片路径。
#[derive(Debug, Error, PartialEq, Eq)]
pub enum OutputPathError {
    /// 输入不在根目录内（或就是根目录本身）。
    #[error("输入文件不在自动导入根目录内：{input}（root {root}）")]
    OutsideRoot {
        /// 输入路径。
        input: PathBuf,
        /// 根目录。
        root: PathBuf,
    },
    /// 路径没有父目录。
    #[error("路径没有父目录：{0}")]
    NoParent(PathBuf),
    /// 路径没有可用的文件名。
    #[error("路径没有可用的文件名：{0}")]
    NoFileName(PathBuf),
}

/// 输入所在目录的旁级 `<目录名>-印框`。
///
/// 例：`/r/TIFF-PC/a.tif` → `/r/TIFF-PC-印框`；输入直接在根目录下时，输出是
/// 根目录的旁级 `<根目录名>-印框`（落在根目录之外）。
///
/// ```
/// use std::path::Path;
/// use yiyin_inbox::suggest_output_dir;
/// # #[cfg(unix)] {
/// let output = suggest_output_dir(Path::new("/r/TIFF-PC/a.tif"), Path::new("/r"))?;
/// assert_eq!(output, Path::new("/r/TIFF-PC-印框"));
/// # }
/// # Ok::<(), yiyin_inbox::OutputPathError>(())
/// ```
pub fn suggest_output_dir(input: &Path, root: &Path) -> Result<PathBuf, OutputPathError> {
    if input == root || !input.starts_with(root) {
        return Err(OutputPathError::OutsideRoot {
            input: input.to_path_buf(),
            root: root.to_path_buf(),
        });
    }
    let parent = input
        .parent()
        .ok_or_else(|| OutputPathError::NoParent(input.to_path_buf()))?;
    let named = if parent == root { root } else { parent };
    let name = named
        .file_name()
        .ok_or_else(|| OutputPathError::NoFileName(named.to_path_buf()))?;
    let grand = named
        .parent()
        .ok_or_else(|| OutputPathError::NoParent(named.to_path_buf()))?;
    Ok(grand.join(format!("{}-印框", name.to_string_lossy())))
}

/// 目录 + [`framing_core::naming::output_file_name`] 生成不重名的成片路径。
///
/// `existing` 是成片目录里已有的文件名列表；`ext` 由调用方用
/// `framing_core::naming::format_ext` 从配置得到。不创建目录、不写文件。
///
/// ```
/// use std::path::Path;
/// use yiyin_inbox::suggest_output_path;
/// # #[cfg(unix)] {
/// let existing = vec!["a.jpg".to_string()];
/// let output = suggest_output_path(Path::new("/r/TIFF-PC/a.tif"), Path::new("/r"), &existing, "jpg")?;
/// assert_eq!(output, Path::new("/r/TIFF-PC-印框/a-1.jpg"));
/// # }
/// # Ok::<(), yiyin_inbox::OutputPathError>(())
/// ```
pub fn suggest_output_path(
    input: &Path,
    root: &Path,
    existing: &[String],
    ext: &str,
) -> Result<PathBuf, OutputPathError> {
    let dir = suggest_output_dir(input, root)?;
    let file_name = input
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| OutputPathError::NoFileName(input.to_path_buf()))?;
    let name = framing_core::naming::output_file_name(existing, file_name, ext);
    Ok(dir.join(name))
}
