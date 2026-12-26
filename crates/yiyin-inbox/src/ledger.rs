//! 台账接口、状态与记录。
//!
//! 存储藏在 [`Ledger`] trait 后面：缺省实现是 [`SqliteLedger`](crate::SqliteLedger)，
//! 自带数据库的宿主可以提供自己的实现。

use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use thiserror::Error;

use crate::scan::Candidate;

/// 文件在台账里的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// 待入队。
    Pending,
    /// 已被某个宿主认领、队列中。
    Queued,
    /// 已完成。
    Done,
    /// 失败；大小与修改时间不变时不自动重试。
    Failed,
    /// 壹印自己写出的成片，永不导入。
    SelfOutput,
}

impl Status {
    /// 存进台账的字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Queued => "queued",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::SelfOutput => "self_output",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Status {
    type Err = LedgerError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "pending" => Ok(Self::Pending),
            "queued" => Ok(Self::Queued),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            "self_output" => Ok(Self::SelfOutput),
            other => Err(LedgerError::Database(format!("未知的台账状态：{other}"))),
        }
    }
}

/// 台账里的一条记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// 文件绝对路径。
    pub path: PathBuf,
    /// 文件大小（字节）。
    pub size: u64,
    /// 文件修改时间（Unix epoch 毫秒）。
    pub mtime_ms: i64,
    /// 状态。
    pub status: Status,
    /// 成片路径；只在 `done` 时有值。
    pub output: Option<PathBuf>,
    /// 失败原因；只在 `failed` 时有值。
    pub error: Option<String>,
    /// 认领者。
    pub owner: Option<String>,
    /// 认领时刻（Unix epoch 毫秒）。
    pub claimed_at_ms: Option<i64>,
    /// 最近一次更新时刻（Unix epoch 毫秒）。
    pub updated_at_ms: i64,
}

/// 台账操作失败。
#[derive(Debug, Error)]
pub enum LedgerError {
    /// 数据库或存储层错误。
    #[error("台账数据库错误：{0}")]
    Database(String),
    /// 记录不存在。
    #[error("台账里没有记录：{0}")]
    NotFound(String),
    /// 状态迁移不合法（例如从未认领的记录标记完成）。
    #[error("非法状态迁移：{path} 当前为 {current}，不能迁移到 {target}")]
    InvalidTransition {
        /// 记录路径。
        path: String,
        /// 当前状态。
        current: Status,
        /// 目标状态。
        target: Status,
    },
}

/// 可替换的台账存储接口（对象安全）。
pub trait Ledger {
    /// 按路径读取一条记录。
    fn get(&self, path: &Path) -> Result<Option<Record>, LedgerError>;

    /// 把候选登记为 `pending`。
    ///
    /// 新路径、或同路径的大小/修改时间变了时写入并返回 `true`；同路径未变且
    /// 已经在台账里时返回 `false`；`self_output` 永远返回 `false`，即使文件变了。
    fn upsert_pending(&mut self, candidate: &Candidate) -> Result<bool, LedgerError>;

    /// 认领下一条 `pending`（按路径排序取第一条），写成 `queued`。
    ///
    /// 认领在 `BEGIN IMMEDIATE` 事务里完成，两个连接同时认领只有一条能成功。
    fn claim_next(&mut self, owner: &str, now_ms: i64) -> Result<Option<Record>, LedgerError>;

    /// 把 `queued` 记录标记为完成；其它状态返回错误。
    fn mark_done(&mut self, path: &Path, output: &Path, now_ms: i64) -> Result<(), LedgerError>;

    /// 把 `queued` 记录标记为失败；其它状态返回错误。
    fn mark_failed(&mut self, path: &Path, error: &str, now_ms: i64) -> Result<(), LedgerError>;

    /// 记录壹印自己写出的文件；之后扫描永不导入该路径。
    fn record_self_output(
        &mut self,
        path: &Path,
        size: u64,
        mtime_ms: i64,
        now_ms: i64,
    ) -> Result<(), LedgerError>;

    /// 列出记录，按路径排序；`status` 为 `None` 时列全部。
    fn list(&self, status: Option<Status>) -> Result<Vec<Record>, LedgerError>;
}

/// 缺省台账文件路径；只计算路径，不创建文件。
///
/// 优先环境变量 `YIYIN_INBOX_DB`；否则 macOS 为
/// `$HOME/Library/Application Support/yiyin/inbox.sqlite`，Windows 为
/// `%APPDATA%\yiyin\inbox.sqlite`，其它系统为 `$XDG_DATA_HOME/yiyin/inbox.sqlite`
/// 或 `$HOME/.local/share/yiyin/inbox.sqlite`。
pub fn default_ledger_path() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("YIYIN_INBOX_DB")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME")?;
        return Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("yiyin")
                .join("inbox.sqlite"),
        );
    }
    if cfg!(target_os = "windows") {
        let app_data = std::env::var_os("APPDATA")?;
        return Some(PathBuf::from(app_data).join("yiyin").join("inbox.sqlite"));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME")
        && !data.is_empty()
    {
        return Some(PathBuf::from(data).join("yiyin").join("inbox.sqlite"));
    }
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("yiyin")
            .join("inbox.sqlite"),
    )
}
