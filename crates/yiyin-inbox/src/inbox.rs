//! `Scanner` 与 `Ledger` 的编排：预览（dry-run）、应用（入队）与登记自产文件。

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::ledger::{Ledger, LedgerError, Status};
use crate::rules::Rules;
use crate::scan::{Candidate, ScanError, ScanProgress, ScanStats, Scanner, file_mtime_ms};

/// 自动导入编排器。
///
/// 只决定哪些文件该入队并写台账；不认领、不渲染。宿主用 [`Inbox::apply`]
/// 把稳定文件登记为 `pending`，之后自己调用 [`Ledger::claim_next`] 认领并处理。
#[derive(Debug)]
pub struct Inbox {
    scanner: Scanner,
    rules: Rules,
}

/// 一轮编排的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanOutcome {
    /// 扫描计数。
    pub stats: ScanStats,
    /// 通过规则与台账过滤的候选（`apply` 时只保留实际写入的）。
    pub candidates: Vec<Candidate>,
    /// 稳定且命中规则、但被台账过滤或写入时被跳过的数量。
    pub skipped: usize,
    /// 本轮新登记为 `pending` 的数量（`preview` 恒为 0）。
    pub inserted: usize,
}

/// 编排失败。
#[derive(Debug, Error)]
pub enum InboxError {
    /// 扫描失败（例如根目录不可用）。
    #[error(transparent)]
    Scan(#[from] ScanError),
    /// 台账失败。
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    /// 读取文件元数据失败。
    #[error("读取文件元数据失败：{path}（{source}）")]
    Io {
        /// 文件路径。
        path: PathBuf,
        /// 系统错误。
        source: std::io::Error,
    },
}

impl Inbox {
    /// 用编译好的规则新建编排器。
    pub fn new(rules: Rules) -> Self {
        Self {
            scanner: Scanner::new(),
            rules,
        }
    }

    /// 设置 `since`（Unix epoch 毫秒）；`None` 表示不按时间过滤。
    pub fn with_since(mut self, since: Option<f64>) -> Self {
        self.scanner.set_since(since);
        self
    }

    /// 规则监视的根目录。
    pub fn root(&self) -> &Path {
        self.rules.root()
    }

    /// 扫描一轮并返回「会导入」的候选；不写台账。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "编排接口按任务书保留 bool 形式的 full_refresh"
    )]
    pub fn preview(
        &mut self,
        ledger: &dyn Ledger,
        now_ms: i64,
        full_refresh: bool,
    ) -> Result<ScanOutcome, InboxError> {
        self.preview_with_progress(ledger, now_ms, full_refresh, &mut |_| {})
    }

    /// 同 [`Inbox::preview`]，并把扫描进度回调给调用方（每 256 个目录或 1024 个文件一次，结束一次）；
    /// 给界面的进度条用。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "编排接口按任务书保留 bool 形式的 full_refresh"
    )]
    pub fn preview_with_progress(
        &mut self,
        ledger: &dyn Ledger,
        now_ms: i64,
        full_refresh: bool,
        progress: &mut dyn FnMut(ScanProgress),
    ) -> Result<ScanOutcome, InboxError> {
        let (stats, candidates, skipped) =
            self.scan_filtered(ledger, now_ms, full_refresh, progress)?;
        Ok(ScanOutcome {
            stats,
            candidates,
            skipped,
            inserted: 0,
        })
    }

    /// 扫描一轮，把通过过滤的候选登记为 `pending`。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "编排接口按任务书保留 bool 形式的 full_refresh"
    )]
    pub fn apply(
        &mut self,
        ledger: &mut dyn Ledger,
        now_ms: i64,
        full_refresh: bool,
    ) -> Result<ScanOutcome, InboxError> {
        let (stats, candidates, skipped) =
            self.scan_filtered(ledger, now_ms, full_refresh, &mut |_| {})?;
        let total = candidates.len();
        let mut inserted = 0usize;
        let mut written = Vec::with_capacity(total);
        for candidate in candidates {
            if ledger.upsert_pending(&candidate)? {
                inserted += 1;
                written.push(candidate);
            }
        }
        Ok(ScanOutcome {
            stats,
            skipped: skipped + (total - written.len()),
            candidates: written,
            inserted,
        })
    }

    /// 把壹印自己写出的文件登记为 `self_output`，之后扫描永不导入它。
    ///
    /// 大小与修改时间取自磁盘上的文件；文件必须已存在。
    pub fn record_self_output(
        &mut self,
        ledger: &mut dyn Ledger,
        path: &Path,
        now_ms: i64,
    ) -> Result<(), InboxError> {
        let meta = std::fs::metadata(path).map_err(|source| InboxError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        ledger.record_self_output(path, meta.len(), file_mtime_ms(&meta), now_ms)?;
        Ok(())
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "内部编排延续公开接口的 bool 形式 full_refresh"
    )]
    fn scan_filtered(
        &mut self,
        ledger: &dyn Ledger,
        now_ms: i64,
        full_refresh: bool,
        progress: &mut dyn FnMut(ScanProgress),
    ) -> Result<(ScanStats, Vec<Candidate>, usize), InboxError> {
        let report = self.scanner.scan_with_progress(
            self.rules.root(),
            &self.rules,
            now_ms,
            full_refresh,
            progress,
        )?;
        let mut candidates = Vec::new();
        let mut skipped = 0usize;
        for candidate in report.candidates {
            if should_import(ledger, &candidate)? {
                candidates.push(candidate);
            } else {
                skipped += 1;
            }
        }
        Ok((report.stats, candidates, skipped))
    }
}

fn should_import(ledger: &dyn Ledger, candidate: &Candidate) -> Result<bool, InboxError> {
    let Some(record) = ledger.get(&candidate.path)? else {
        return Ok(true);
    };
    Ok(match record.status {
        Status::SelfOutput | Status::Pending | Status::Queued => false,
        Status::Done | Status::Failed => {
            record.size != candidate.size || record.mtime_ms != candidate.mtime_ms
        }
    })
}
