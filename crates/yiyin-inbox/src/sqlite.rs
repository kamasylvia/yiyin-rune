//! `rusqlite` 缺省台账实现：WAL、`user_version=1`、事务认领。

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, TransactionBehavior, params};

use crate::ledger::{Ledger, LedgerError, Record, Status};
use crate::scan::Candidate;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS files (
    path TEXT PRIMARY KEY,
    size INTEGER NOT NULL,
    mtime_ms INTEGER NOT NULL,
    status TEXT NOT NULL,
    output TEXT,
    error TEXT,
    owner TEXT,
    claimed_at_ms INTEGER,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_files_status ON files(status);
";

const SELECT_COLUMNS: &str =
    "path, size, mtime_ms, status, output, error, owner, claimed_at_ms, updated_at_ms";

/// SQLite 台账。
///
/// `path` 为 `":memory:"` 时使用内存库；其它路径会创建父目录并打开文件，
/// `PRAGMA journal_mode=WAL`、`busy_timeout=5000`、`user_version=1`。
#[derive(Debug)]
pub struct SqliteLedger {
    conn: Connection,
}

impl SqliteLedger {
    /// 打开（必要时创建）台账数据库。
    pub fn open(path: &Path) -> Result<Self, LedgerError> {
        let conn = if path == Path::new(":memory:") {
            Connection::open_in_memory().map_err(db_error)?
        } else {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|error| {
                    LedgerError::Database(format!(
                        "创建台账目录失败：{}（{error}）",
                        parent.display()
                    ))
                })?;
            }
            Connection::open(path).map_err(db_error)?
        };
        conn.busy_timeout(Duration::from_millis(5000))
            .map_err(db_error)?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")
            .map_err(db_error)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(db_error)?;
        match version {
            0 => conn
                .execute_batch("PRAGMA user_version=1;")
                .map_err(db_error)?,
            1 => {}
            other => {
                return Err(LedgerError::Database(format!("不支持的台账版本：{other}")));
            }
        }
        conn.execute_batch(SCHEMA).map_err(db_error)?;
        Ok(Self { conn })
    }

    /// 只读打开已存在的台账，不建表、不写任何字节。
    pub fn open_read_only(path: &Path) -> Result<Self, LedgerError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(db_error)?;
        conn.busy_timeout(Duration::from_millis(5000))
            .map_err(db_error)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(db_error)?;
        if version > 1 {
            return Err(LedgerError::Database(format!(
                "不支持的台账版本：{version}"
            )));
        }
        Ok(Self { conn })
    }

    fn transition_error(&self, path: &Path, target: Status) -> LedgerError {
        match self.get(path) {
            Ok(None) => LedgerError::NotFound(path.display().to_string()),
            Ok(Some(record)) => LedgerError::InvalidTransition {
                path: path.display().to_string(),
                current: record.status,
                target,
            },
            Err(error) => error,
        }
    }
}

impl Ledger for SqliteLedger {
    fn get(&self, path: &Path) -> Result<Option<Record>, LedgerError> {
        let sql = format!("SELECT {SELECT_COLUMNS} FROM files WHERE path = ?1");
        let raw = self
            .conn
            .query_row(&sql, params![path_string(path)], raw_from_row)
            .optional()
            .map_err(db_error)?;
        raw.map(raw_to_record).transpose()
    }

    fn upsert_pending(&mut self, candidate: &Candidate) -> Result<bool, LedgerError> {
        // 该接口没有单独的 now 参数，`updated_at_ms` 记候选自己的修改时间。
        let changed = self
            .conn
            .execute(
                "INSERT INTO files(path, size, mtime_ms, status, updated_at_ms)
                 VALUES (?1, ?2, ?3, 'pending', ?4)
                 ON CONFLICT(path) DO UPDATE SET
                   size = excluded.size,
                   mtime_ms = excluded.mtime_ms,
                   status = 'pending',
                   output = NULL,
                   error = NULL,
                   owner = NULL,
                   claimed_at_ms = NULL,
                   updated_at_ms = excluded.updated_at_ms
                 WHERE files.status <> 'self_output'
                   AND (files.size <> excluded.size OR files.mtime_ms <> excluded.mtime_ms)",
                params![
                    path_string(&candidate.path),
                    size_to_i64(candidate.size),
                    candidate.mtime_ms,
                    candidate.mtime_ms,
                ],
            )
            .map_err(db_error)?;
        Ok(changed == 1)
    }

    fn claim_next(&mut self, owner: &str, now_ms: i64) -> Result<Option<Record>, LedgerError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let sql = format!(
            "SELECT {SELECT_COLUMNS} FROM files WHERE status = 'pending' ORDER BY path LIMIT 1"
        );
        let raw = tx
            .query_row(&sql, [], raw_from_row)
            .optional()
            .map_err(db_error)?;
        let Some(raw) = raw else {
            tx.commit().map_err(db_error)?;
            return Ok(None);
        };
        let changed = tx
            .execute(
                "UPDATE files
                 SET status = 'queued', owner = ?1, claimed_at_ms = ?2, updated_at_ms = ?2
                 WHERE path = ?3 AND status = 'pending'",
                params![owner, now_ms, raw.path],
            )
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        if changed != 1 {
            return Ok(None);
        }
        let mut record = raw_to_record(raw)?;
        record.status = Status::Queued;
        record.owner = Some(owner.to_string());
        record.claimed_at_ms = Some(now_ms);
        record.updated_at_ms = now_ms;
        Ok(Some(record))
    }

    fn mark_done(&mut self, path: &Path, output: &Path, now_ms: i64) -> Result<(), LedgerError> {
        let changed = self
            .conn
            .execute(
                "UPDATE files
                 SET status = 'done', output = ?1, error = NULL, updated_at_ms = ?2
                 WHERE path = ?3 AND status = 'queued'",
                params![path_string(output), now_ms, path_string(path)],
            )
            .map_err(db_error)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(self.transition_error(path, Status::Done))
        }
    }

    fn mark_failed(&mut self, path: &Path, error: &str, now_ms: i64) -> Result<(), LedgerError> {
        let changed = self
            .conn
            .execute(
                "UPDATE files
                 SET status = 'failed', error = ?1, updated_at_ms = ?2
                 WHERE path = ?3 AND status = 'queued'",
                params![error, now_ms, path_string(path)],
            )
            .map_err(db_error)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(self.transition_error(path, Status::Failed))
        }
    }

    fn record_self_output(
        &mut self,
        path: &Path,
        size: u64,
        mtime_ms: i64,
        now_ms: i64,
    ) -> Result<(), LedgerError> {
        self.conn
            .execute(
                "INSERT INTO files(path, size, mtime_ms, status, updated_at_ms)
                 VALUES (?1, ?2, ?3, 'self_output', ?4)
                 ON CONFLICT(path) DO UPDATE SET
                   size = excluded.size,
                   mtime_ms = excluded.mtime_ms,
                   status = 'self_output',
                   output = NULL,
                   error = NULL,
                   owner = NULL,
                   claimed_at_ms = NULL,
                   updated_at_ms = excluded.updated_at_ms",
                params![path_string(path), size_to_i64(size), mtime_ms, now_ms],
            )
            .map_err(db_error)?;
        Ok(())
    }

    fn list(&self, status: Option<Status>) -> Result<Vec<Record>, LedgerError> {
        let mut raws = Vec::new();
        if let Some(status) = status {
            let sql = format!("SELECT {SELECT_COLUMNS} FROM files WHERE status = ?1 ORDER BY path");
            let mut statement = self.conn.prepare(&sql).map_err(db_error)?;
            let rows = statement
                .query_map(params![status.as_str()], raw_from_row)
                .map_err(db_error)?;
            for row in rows {
                raws.push(row.map_err(db_error)?);
            }
        } else {
            let sql = format!("SELECT {SELECT_COLUMNS} FROM files ORDER BY path");
            let mut statement = self.conn.prepare(&sql).map_err(db_error)?;
            let rows = statement.query_map([], raw_from_row).map_err(db_error)?;
            for row in rows {
                raws.push(row.map_err(db_error)?);
            }
        }
        raws.into_iter().map(raw_to_record).collect()
    }
}

struct RawRecord {
    path: String,
    size: i64,
    mtime_ms: i64,
    status: String,
    output: Option<String>,
    error: Option<String>,
    owner: Option<String>,
    claimed_at_ms: Option<i64>,
    updated_at_ms: i64,
}

fn raw_from_row(row: &Row<'_>) -> rusqlite::Result<RawRecord> {
    Ok(RawRecord {
        path: row.get(0)?,
        size: row.get(1)?,
        mtime_ms: row.get(2)?,
        status: row.get(3)?,
        output: row.get(4)?,
        error: row.get(5)?,
        owner: row.get(6)?,
        claimed_at_ms: row.get(7)?,
        updated_at_ms: row.get(8)?,
    })
}

fn raw_to_record(raw: RawRecord) -> Result<Record, LedgerError> {
    let status: Status = raw.status.parse()?;
    let size = u64::try_from(raw.size)
        .map_err(|_| LedgerError::Database(format!("台账里的文件大小非法：{}", raw.size)))?;
    Ok(Record {
        path: PathBuf::from(raw.path),
        size,
        mtime_ms: raw.mtime_ms,
        status,
        output: raw.output.map(PathBuf::from),
        error: raw.error,
        owner: raw.owner,
        claimed_at_ms: raw.claimed_at_ms,
        updated_at_ms: raw.updated_at_ms,
    })
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn size_to_i64(size: u64) -> i64 {
    i64::try_from(size).unwrap_or(i64::MAX)
}

fn db_error(error: rusqlite::Error) -> LedgerError {
    LedgerError::Database(error.to_string())
}
