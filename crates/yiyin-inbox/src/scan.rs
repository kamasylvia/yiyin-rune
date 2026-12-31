//! 目录缓存轮询扫描与稳定判定。
//!
//! 每个目录缓存目录项与文件的大小/修改时间；只有目录修改时间变了（或调用方要求
//! 全量刷新）才重读目录项。文件连续两轮大小与修改时间相同才算稳定，稳定文件
//! 命中规则后成为候选。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use thiserror::Error;

use crate::rules::Rules;

/// 稳定且命中规则的文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// 绝对路径。
    pub path: PathBuf,
    /// 文件大小（字节）。
    pub size: u64,
    /// 修改时间（Unix epoch 毫秒）。
    pub mtime_ms: i64,
}

/// 一轮扫描的计数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScanStats {
    /// 本轮 stat 过的目录数。
    pub dirs_stat: usize,
    /// 本轮真正重读目录项的目录数。
    pub dirs_read: usize,
    /// 本轮看到的普通文件数（含未命中规则与早于 `since` 的文件）。
    pub files_seen: usize,
    /// 稳定且命中规则的候选数（未经台账过滤）。
    pub candidates: usize,
}

/// 扫描进度；`done` 为真表示本轮结束。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanProgress {
    /// 已访问的目录数。
    pub dirs_seen: usize,
    /// 已看到的普通文件数。
    pub files_seen: usize,
    /// 是否已结束。
    pub done: bool,
}

/// 首轮扫描进度的目录数回调间隔。
const PROGRESS_DIRS_EVERY: usize = 256;
/// 扫描进度的文件数回调间隔（读目录时按文件计）。
const PROGRESS_FILES_EVERY: usize = 1024;

/// 一轮扫描的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanReport {
    /// 调用方传入的当前时刻（Unix epoch 毫秒）。
    pub scanned_at_ms: i64,
    /// 按路径排序的候选。
    pub candidates: Vec<Candidate>,
    /// 本轮计数。
    pub stats: ScanStats,
}

/// 扫描失败。
#[derive(Debug, Error)]
pub enum ScanError {
    /// 根目录不存在、不是目录或无法读取。
    #[error("自动导入根目录不可用：{root}（{reason}）")]
    RootUnavailable {
        /// 根目录。
        root: PathBuf,
        /// 说明。
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    mtime_ms: i64,
}

#[derive(Debug, Clone)]
struct CachedEntry {
    path: PathBuf,
    is_dir: bool,
    stamp: Option<FileStamp>,
}

#[derive(Debug, Clone)]
struct DirCache {
    modified: SystemTime,
    entries: Vec<CachedEntry>,
}

/// 带目录缓存的扫描器。
///
/// 首次扫描全量读取；之后每个目录只 stat 修改时间，变了才重读目录项。
/// `since` 由 [`Scanner::set_since`] 设置，只保留修改时间不早于它的文件。
#[derive(Debug, Default)]
pub struct Scanner {
    dirs: HashMap<PathBuf, DirCache>,
    stable: HashMap<PathBuf, FileStamp>,
    since: Option<f64>,
    scanned_once: bool,
}

impl Scanner {
    /// 新建扫描器；首次扫描会全量读取。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置 `since`（Unix epoch 毫秒）；`None` 表示不按时间过滤。
    pub fn set_since(&mut self, since: Option<f64>) {
        self.since = since;
    }

    /// 链式设置 `since`。
    pub fn with_since(mut self, since: Option<f64>) -> Self {
        self.set_since(since);
        self
    }

    /// 扫描一轮，不报告进度。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "扫描签名按任务书保留 bool 形式的 full_refresh"
    )]
    pub fn scan(
        &mut self,
        root: &Path,
        rules: &Rules,
        now_ms: i64,
        full_refresh: bool,
    ) -> Result<ScanReport, ScanError> {
        self.scan_with_progress(root, rules, now_ms, full_refresh, &mut |_| {})
    }

    /// 扫描一轮。每 256 个目录或每 1024 个文件（读目录时按文件计）回调一次进度，结束时再回调一次。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "扫描签名按任务书保留 bool 形式的 full_refresh"
    )]
    pub fn scan_with_progress(
        &mut self,
        root: &Path,
        rules: &Rules,
        now_ms: i64,
        full_refresh: bool,
        progress: &mut dyn FnMut(ScanProgress),
    ) -> Result<ScanReport, ScanError> {
        let root_meta = std::fs::metadata(root).map_err(|error| ScanError::RootUnavailable {
            root: root.to_path_buf(),
            reason: error.to_string(),
        })?;
        if !root_meta.is_dir() {
            return Err(ScanError::RootUnavailable {
                root: root.to_path_buf(),
                reason: "不是目录".to_string(),
            });
        }

        let mut stats = ScanStats::default();
        let mut current: HashMap<PathBuf, FileStamp> = HashMap::new();
        let mut visited: HashSet<PathBuf> = HashSet::new();
        let mut stack = vec![root.to_path_buf()];
        let mut dirs_seen = 0usize;
        let mut next_files_report = PROGRESS_FILES_EVERY;

        while let Some(dir) = stack.pop() {
            if !visited.insert(dir.clone()) {
                continue;
            }
            dirs_seen += 1;
            stats.dirs_stat += 1;
            let Ok(meta) = std::fs::metadata(&dir) else {
                self.dirs.remove(&dir);
                continue;
            };
            if !meta.is_dir() {
                self.dirs.remove(&dir);
                continue;
            }
            // 目录修改时间按完整精度比较；截到毫秒会把同一毫秒内的两次操作看成没变。
            let dir_modified = meta.modified().unwrap_or(UNIX_EPOCH);
            let cached = self.dirs.get(&dir).cloned();
            let reuse = !full_refresh
                && cached
                    .as_ref()
                    .is_some_and(|cache| cache.modified == dir_modified);
            let entries = if reuse {
                cached.map(|cache| cache.entries).unwrap_or_default()
            } else {
                stats.dirs_read += 1;
                // 大目录的 stat 本身就慢（云盘每文件 ~1ms），读目录过程中按文件数上报进度。
                let mut on_file = |files_in_dir: usize| {
                    let total = stats.files_seen + files_in_dir;
                    if total >= next_files_report {
                        while next_files_report <= total {
                            next_files_report += PROGRESS_FILES_EVERY;
                        }
                        progress(ScanProgress {
                            dirs_seen,
                            files_seen: total,
                            done: false,
                        });
                    }
                };
                match read_dir_entries_with(&dir, &mut on_file) {
                    Ok(entries) => {
                        self.dirs.insert(
                            dir.clone(),
                            DirCache {
                                modified: dir_modified,
                                entries: entries.clone(),
                            },
                        );
                        entries
                    }
                    Err(error) => {
                        if dir == root {
                            return Err(ScanError::RootUnavailable {
                                root: root.to_path_buf(),
                                reason: error.to_string(),
                            });
                        }
                        self.dirs.remove(&dir);
                        continue;
                    }
                }
            };

            for entry in &entries {
                if entry.is_dir {
                    stack.push(entry.path.clone());
                    continue;
                }
                let Some(stamp) = entry.stamp else {
                    continue;
                };
                stats.files_seen += 1;
                if self.within_since(&stamp) {
                    current.insert(entry.path.clone(), stamp);
                }
            }

            // 目录数跨过阈值也回调一次（少量文件 + 海量目录的结构）。
            if dirs_seen.is_multiple_of(PROGRESS_DIRS_EVERY) {
                while next_files_report <= stats.files_seen {
                    next_files_report += PROGRESS_FILES_EVERY;
                }
                progress(ScanProgress {
                    dirs_seen,
                    files_seen: stats.files_seen,
                    done: false,
                });
            }
        }

        self.dirs.retain(|path, _| visited.contains(path));

        let previous = std::mem::take(&mut self.stable);
        let mut candidates = Vec::new();
        for (path, stamp) in &current {
            if previous.get(path) != Some(stamp) {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            if rules.matches(relative) {
                candidates.push(Candidate {
                    path: path.clone(),
                    size: stamp.size,
                    mtime_ms: stamp.mtime_ms,
                });
            }
        }
        candidates.sort_by(|left, right| left.path.cmp(&right.path));
        stats.candidates = candidates.len();
        self.stable = current;
        self.scanned_once = true;

        progress(ScanProgress {
            dirs_seen,
            files_seen: stats.files_seen,
            done: true,
        });

        Ok(ScanReport {
            scanned_at_ms: now_ms,
            candidates,
            stats,
        })
    }

    fn within_since(&self, stamp: &FileStamp) -> bool {
        match self.since {
            Some(since) => stamp.mtime_ms as f64 >= since,
            None => true,
        }
    }
}

/// 读一个目录的全部条目（文件逐个 stat 取 mtime/大小）；每 stat 一个文件就以「本目录累计数」
/// 回调一次，让上层在大目录里也能上报进度。
fn read_dir_entries_with(
    dir: &Path,
    on_file: &mut dyn FnMut(usize),
) -> std::io::Result<Vec<CachedEntry>> {
    let reader = std::fs::read_dir(dir)?;
    let mut entries = Vec::new();
    let mut files = 0usize;
    for entry in reader {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            entries.push(CachedEntry {
                path,
                is_dir: true,
                stamp: None,
            });
        } else if file_type.is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            files += 1;
            on_file(files);
            entries.push(CachedEntry {
                path,
                is_dir: false,
                stamp: Some(FileStamp {
                    size: meta.len(),
                    mtime_ms: file_mtime_ms(&meta),
                }),
            });
        }
    }
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(entries)
}

pub(crate) fn file_mtime_ms(meta: &std::fs::Metadata) -> i64 {
    match meta.modified() {
        Ok(time) => match time.duration_since(UNIX_EPOCH) {
            Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
            Err(error) => -i64::try_from(error.duration().as_millis()).unwrap_or(i64::MAX),
        },
        Err(_) => 0,
    }
}
