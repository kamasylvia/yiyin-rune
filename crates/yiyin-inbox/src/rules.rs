//! include / exclude 规则：编译、匹配与保存前校验。

use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use thiserror::Error;

/// 规则编译或保存前校验失败。
#[derive(Debug, Error)]
pub enum RulesError {
    /// 根目录为空。
    #[error("自动导入根目录为空")]
    EmptyRoot,
    /// 根目录不是绝对路径。
    #[error("自动导入根目录必须是绝对路径：{0}")]
    RootNotAbsolute(PathBuf),
    /// include 规则是空串。
    #[error("include 规则为空")]
    EmptyInclude,
    /// exclude 路径是空串。
    #[error("exclude 路径为空")]
    EmptyExclude,
    /// 规则或 exclude 是绝对路径。
    #[error("规则必须是相对路径，不能是绝对路径：{0}")]
    AbsolutePath(String),
    /// 规则或 exclude 含 `..`。
    #[error("规则不能包含 `..`：{0}")]
    ParentComponent(String),
    /// exclude 含空路径段或 `.`。
    #[error("exclude 路径含空路径段或 `.`：{0}")]
    InvalidExclude(String),
    /// glob 语法错误。
    #[error("glob 规则无效：{pattern}（{message}）")]
    InvalidGlob {
        /// 用户写的规则原文。
        pattern: String,
        /// globset 给出的说明。
        message: String,
    },
    /// 成片目录落在匹配范围内。
    #[error("成片目录落在自动导入范围内，会被当成新导出反复导入：{0}")]
    OutputDirInsideRoot(PathBuf),
}

/// 一组已编译的 include 规则与原始 exclude 路径。
///
/// include 是相对根目录的 glob，锚在路径末尾（自动补 `**/` 前缀），
/// `literal_separator(true)`、`case_insensitive(true)`；exclude 是相对路径，
/// 不是 glob，大小写敏感。
#[derive(Debug)]
pub struct Rules {
    root: PathBuf,
    includes: GlobSet,
    excludes: Vec<String>,
    patterns: Vec<String>,
}

impl Rules {
    /// 编译规则。`root` 必须是绝对路径；`includes` 与 `excludes` 里出现绝对路径、
    /// `..` 或空串时报错。
    pub fn new(root: &Path, includes: &[String], excludes: &[String]) -> Result<Self, RulesError> {
        if root.as_os_str().is_empty() {
            return Err(RulesError::EmptyRoot);
        }
        if !root.is_absolute() {
            return Err(RulesError::RootNotAbsolute(root.to_path_buf()));
        }
        let mut builder = GlobSetBuilder::new();
        let mut patterns = Vec::with_capacity(includes.len());
        for raw in includes {
            let pattern = normalize_include(raw)?;
            let anchored = if pattern.starts_with("**/") {
                pattern.clone()
            } else {
                format!("**/{pattern}")
            };
            let glob = GlobBuilder::new(&anchored)
                .literal_separator(true)
                .case_insensitive(true)
                .build()
                .map_err(|error| RulesError::InvalidGlob {
                    pattern: raw.clone(),
                    message: error.to_string(),
                })?;
            builder.add(glob);
            patterns.push(pattern);
        }
        let includes = builder.build().map_err(|error| RulesError::InvalidGlob {
            pattern: includes.join(", "),
            message: error.to_string(),
        })?;
        let mut normalized_excludes = Vec::with_capacity(excludes.len());
        for raw in excludes {
            normalized_excludes.push(normalize_exclude(raw)?);
        }
        Ok(Self {
            root: root.to_path_buf(),
            includes,
            excludes: normalized_excludes,
            patterns,
        })
    }

    /// 规则监视的根目录。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 判断相对路径是否命中 include 且不在 exclude 里。
    ///
    /// 只接受相对路径；绝对路径、含 `..` 或任一点文件/点目录组件的路径一律不匹配。
    pub fn matches(&self, relative: &Path) -> bool {
        let Some(text) = path_text(relative) else {
            return false;
        };
        if text.is_empty() || is_absolute_text(&text) {
            return false;
        }
        if text.split('/').any(|component| component.starts_with('.')) {
            return false;
        }
        if self.is_excluded(&text) {
            return false;
        }
        self.includes.is_match(&text)
    }

    /// 保存规则前检查成片目录：落在根目录内且可能命中 include 时报错。
    ///
    /// 判断用 include 的字面前缀做保守估计：`TIFF-PC/*.tif` 会拒绝
    /// `<root>/TIFF-PC`，但放行旁级的 `<root>/TIFF-PC-印框`。
    pub fn validate_output_dir(&self, output_dir: &Path, root: &Path) -> Result<(), RulesError> {
        let Ok(relative) = output_dir.strip_prefix(root) else {
            return Ok(());
        };
        let text = path_text(relative).unwrap_or_default();
        if text.is_empty() || self.output_dir_could_match(&text) {
            return Err(RulesError::OutputDirInsideRoot(output_dir.to_path_buf()));
        }
        Ok(())
    }

    fn is_excluded(&self, text: &str) -> bool {
        self.excludes.iter().any(|exclude| {
            text == exclude
                || (text.len() > exclude.len()
                    && text.starts_with(exclude)
                    && text.as_bytes().get(exclude.len()) == Some(&b'/'))
        })
    }

    fn output_dir_could_match(&self, relative_dir: &str) -> bool {
        self.patterns.iter().any(|pattern| {
            let Some(prefix) = literal_dir_prefix(pattern) else {
                return true;
            };
            relative_dir == prefix
                || relative_dir
                    .strip_prefix(&prefix)
                    .is_some_and(|rest| rest.starts_with('/'))
                || prefix
                    .strip_prefix(relative_dir)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }
}

fn path_text(path: &Path) -> Option<String> {
    path.to_str().map(|text| text.replace('\\', "/"))
}

fn is_absolute_text(text: &str) -> bool {
    text.starts_with('/')
        || text.starts_with("//")
        || text.as_bytes().get(1).is_some_and(|second| *second == b':')
}

fn has_glob_meta(component: &str) -> bool {
    component.contains(['*', '?', '[', '{'])
}

/// include 的字面目录前缀；`None` 表示任何目录都可能命中。
fn literal_dir_prefix(pattern: &str) -> Option<String> {
    let trimmed = pattern.strip_prefix("**/").unwrap_or(pattern);
    let mut parts = trimmed.split('/').peekable();
    let mut literal: Vec<&str> = Vec::new();
    while let Some(part) = parts.next() {
        if has_glob_meta(part) {
            if literal.is_empty() {
                return None;
            }
            return Some(literal.join("/"));
        }
        literal.push(part);
        if parts.peek().is_none() {
            // 整条规则都是字面量：最后一段是文件名，目录前缀取它前面的一段。
            literal.pop();
            if literal.is_empty() {
                return None;
            }
            return Some(literal.join("/"));
        }
    }
    None
}

fn normalize_include(raw: &str) -> Result<String, RulesError> {
    let pattern = raw.replace('\\', "/");
    if pattern.is_empty() {
        return Err(RulesError::EmptyInclude);
    }
    if is_absolute_text(&pattern) {
        return Err(RulesError::AbsolutePath(raw.to_string()));
    }
    let components: Vec<&str> = pattern.split('/').collect();
    if components.contains(&"..") {
        return Err(RulesError::ParentComponent(raw.to_string()));
    }
    if components.iter().any(|component| component.is_empty()) {
        return Err(RulesError::InvalidGlob {
            pattern: raw.to_string(),
            message: "含空路径段".to_string(),
        });
    }
    Ok(pattern)
}

fn normalize_exclude(raw: &str) -> Result<String, RulesError> {
    let path = raw.replace('\\', "/");
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return Err(RulesError::EmptyExclude);
    }
    if is_absolute_text(path) {
        return Err(RulesError::AbsolutePath(raw.to_string()));
    }
    let components: Vec<&str> = path.split('/').collect();
    if components.contains(&"..") {
        return Err(RulesError::ParentComponent(raw.to_string()));
    }
    if components
        .iter()
        .any(|component| component.is_empty() || *component == ".")
    {
        return Err(RulesError::InvalidExclude(raw.to_string()));
    }
    Ok(path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(includes: &[&str], excludes: &[&str]) -> Rules {
        let includes: Vec<String> = includes.iter().map(|item| (*item).to_string()).collect();
        let excludes: Vec<String> = excludes.iter().map(|item| (*item).to_string()).collect();
        Rules::new(Path::new("/r"), &includes, &excludes).expect("规则应能编译")
    }

    #[test]
    fn include_is_anchored_and_star_does_not_cross_separator() {
        let tif = rules(&["TIFF-PC/*.tif"], &[]);
        assert!(tif.matches(Path::new("TIFF-PC/a.tif")));
        assert!(tif.matches(Path::new("x/TIFF-PC/a.tif")));
        assert!(!tif.matches(Path::new("TIFF-PC/sub/a.tif")));
        assert!(!tif.matches(Path::new("TIFF-PC/a.jpg")));

        let all = rules(&["TIFF-PC/*"], &[]);
        assert!(all.matches(Path::new("TIFF-PC/a.tif")));
        assert!(all.matches(Path::new("TIFF-PC/b.jpg")));
        assert!(!all.matches(Path::new("TIFF-PC/sub/a.tif")));
    }

    #[test]
    fn plain_and_double_star_patterns() {
        let plain = rules(&["*.tif"], &[]);
        assert!(plain.matches(Path::new("a.tif")));
        assert!(plain.matches(Path::new("x/y/a.tif")));
        assert!(!plain.matches(Path::new("x/a.jpg")));

        let deep = rules(&["TIFF-PC/**/*.tif"], &[]);
        assert!(deep.matches(Path::new("TIFF-PC/sub/a.tif")));
        assert!(deep.matches(Path::new("TIFF-PC/a.tif")));
    }

    #[test]
    fn matching_is_case_insensitive() {
        let rules = rules(&["tiff-pc/*.TIF"], &[]);
        assert!(rules.matches(Path::new("TIFF-PC/a.tif")));
        assert!(rules.matches(Path::new("tiff-pc/A.TIF")));
    }

    #[test]
    fn dot_components_never_match() {
        let rules = rules(&["**/*"], &[]);
        assert!(rules.matches(Path::new("dir/a.tif")));
        assert!(!rules.matches(Path::new(".hidden")));
        assert!(!rules.matches(Path::new("dir/.hidden")));
        assert!(!rules.matches(Path::new(".dir/a.tif")));
    }

    #[test]
    fn absolute_and_parent_paths_never_match() {
        let rules = rules(&["**/*"], &[]);
        assert!(!rules.matches(Path::new("/r/a.tif")));
        assert!(!rules.matches(Path::new("../a.tif")));
        assert!(!rules.matches(Path::new("dir/../a.tif")));
    }

    #[test]
    fn excludes_are_literal_and_recursive() {
        let rules = rules(&["**/*.tif"], &["TIFF-PC/a.tif", "TIFF-PC/skip"]);
        assert!(!rules.matches(Path::new("TIFF-PC/a.tif")));
        assert!(rules.matches(Path::new("TIFF-PC/b.tif")));
        assert!(!rules.matches(Path::new("TIFF-PC/skip/a.tif")));
        assert!(rules.matches(Path::new("TIFF-PC/skipx/a.tif")));
    }

    #[test]
    fn exclude_is_not_a_glob() {
        let rules = rules(&["**/*.tif"], &["TIFF-PC/*.tif"]);
        assert!(rules.matches(Path::new("TIFF-PC/a.tif")));
    }

    #[test]
    fn invalid_rules_are_rejected() {
        let empty_root = Rules::new(Path::new(""), &[], &[]);
        assert!(matches!(empty_root, Err(RulesError::EmptyRoot)));

        let relative_root = Rules::new(Path::new("rel"), &[], &[]);
        assert!(matches!(relative_root, Err(RulesError::RootNotAbsolute(_))));

        for pattern in ["", "/abs/*.tif", "../a.tif", "a/../b.tif", "a//b"] {
            let includes = vec![pattern.to_string()];
            assert!(
                Rules::new(Path::new("/r"), &includes, &[]).is_err(),
                "{pattern:?} 应被拒绝"
            );
        }
        for exclude in ["", "/abs", "..", "a/../b", "a/./b"] {
            let excludes = vec![exclude.to_string()];
            assert!(
                Rules::new(Path::new("/r"), &[], &excludes).is_err(),
                "{exclude:?} 应被拒绝"
            );
        }
    }

    #[test]
    fn output_dir_inside_include_range_is_rejected() {
        let tiff = rules(&["TIFF-PC/*.tif"], &[]);
        assert!(
            tiff.validate_output_dir(Path::new("/r/TIFF-PC"), Path::new("/r"))
                .is_err()
        );
        assert!(
            tiff.validate_output_dir(Path::new("/r"), Path::new("/r"))
                .is_err()
        );
        assert!(
            tiff.validate_output_dir(Path::new("/r/TIFF-PC-印框"), Path::new("/r"))
                .is_ok()
        );
        assert!(
            tiff.validate_output_dir(Path::new("/other/TIFF-PC"), Path::new("/r"))
                .is_ok()
        );

        let any = rules(&["*.tif"], &[]);
        assert!(
            any.validate_output_dir(Path::new("/r/out"), Path::new("/r"))
                .is_err()
        );
    }
}
