//! 自动导入核心：规则匹配、缓存轮询扫描、稳定判定与 SQLite 台账。
//!
//! 本 crate 只回答「哪些文件该入队」，不渲染图片。宿主（`yiyin-cli`、GUI 与
//! Lap 分叉）认领台账里的 `pending` 记录后调用 `framing-core::pipeline`。
//!
//! 存储藏在 [`Ledger`] 接口后面；缺省实现是 [`SqliteLedger`]，自带数据库的
//! 宿主可以提供自己的实现。扫描只在调用方运行时发生，不开线程，不访问网络。
//!
//! ```
//! use std::path::Path;
//! use yiyin_inbox::Rules;
//! let rules = Rules::new(Path::new("/tmp"), &["TIFF-PC/*.tif".to_string()], &[])?;
//! assert!(rules.matches(Path::new("TIFF-PC/a.tif")));
//! # Ok::<(), yiyin_inbox::RulesError>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod inbox;
mod ledger;
mod output;
mod rules;
mod scan;
mod sqlite;

pub use inbox::{Inbox, InboxError, ScanOutcome};
pub use ledger::{Ledger, LedgerError, Record, Status, default_ledger_path};
pub use output::{OutputPathError, suggest_output_dir, suggest_output_path};
pub use rules::{Rules, RulesError};
pub use scan::{Candidate, ScanError, ScanProgress, ScanReport, ScanStats, Scanner};
pub use sqlite::SqliteLedger;
