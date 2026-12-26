//! `inbox` 子命令：按 `autoImport` 规则试运行 / 写入待入队台账 / 列出台账。

use std::path::{Path, PathBuf};

use clap::Args;
use framing_core::config::{AutoImportConfig, Config, ConfigPaths, ConfigWarning, parse_config};
use serde_json::{Value, json};
use yiyin_inbox::{Inbox, Ledger, Record, Rules, SqliteLedger, default_ledger_path};

/// `inbox` 子命令参数。
#[derive(Debug, Args)]
pub struct InboxArgs {
    /// 配置文件路径。
    #[arg(long)]
    pub config: PathBuf,
    /// 台账文件路径；缺省用 `YIYIN_INBOX_DB` 或应用数据目录。
    #[arg(long)]
    pub db: Option<PathBuf>,
    /// 真的写入台账（缺省只试运行，不写台账）。
    #[arg(long)]
    pub apply: bool,
    /// 只读台账列出记录，不扫描。
    #[arg(long)]
    pub list: bool,
    /// 输出 JSON。
    #[arg(long)]
    pub json: bool,
}

pub(crate) fn cli_error(message: impl std::fmt::Display) -> framing_core::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.to_string()).into()
}

pub(crate) fn now_ms() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
        Err(_) => 0,
    }
}

pub(crate) fn load_config(
    path: &Path,
) -> Result<(Config, Vec<ConfigWarning>), framing_core::Error> {
    let text = std::fs::read_to_string(path)?;
    let defaults = Config::default_for("1.7.1", ConfigPaths::default());
    Ok(parse_config(Some(&text), &defaults))
}

pub(crate) fn resolve_db(explicit: Option<&Path>) -> Result<PathBuf, framing_core::Error> {
    if let Some(path) = explicit {
        return Ok(path.to_path_buf());
    }
    default_ledger_path().ok_or_else(|| cli_error("无法确定台账文件位置，请用 --db 指定"))
}

pub(crate) fn relative_text(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(crate) fn print_warnings(warnings: &[ConfigWarning]) -> Vec<String> {
    warnings
        .iter()
        .map(|warning| {
            let text = format!("{}：{}", warning.field, warning.message);
            eprintln!("警告：{text}");
            text
        })
        .collect()
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "CLI 输出格式开关沿用 clap 的 bool 参数"
)]
pub(crate) fn write_disabled(
    json_mode: bool,
    auto: Option<&AutoImportConfig>,
    warnings: &[ConfigWarning],
) {
    if !json_mode {
        for warning in warnings {
            eprintln!("警告：{}：{}", warning.field, warning.message);
        }
    }
    match auto {
        Some(_) => {
            if json_mode {
                println!("{}", json!({ "enabled": false }));
            } else {
                println!("自动导入未启用（autoImport.enabled=false）。");
            }
        }
        None => {
            if json_mode {
                println!(
                    "{}",
                    json!({ "enabled": false, "reason": "配置里没有 autoImport 节" })
                );
            } else {
                println!("配置里没有 autoImport 节，自动导入未启用。");
            }
        }
    }
}

fn open_read_ledger(db: &Path) -> Result<SqliteLedger, framing_core::Error> {
    if db.exists() {
        SqliteLedger::open_read_only(db).map_err(cli_error)
    } else {
        SqliteLedger::open(Path::new(":memory:")).map_err(cli_error)
    }
}

fn list_records(db: &Path) -> Result<Vec<Record>, framing_core::Error> {
    if !db.exists() {
        return Ok(Vec::new());
    }
    let ledger = SqliteLedger::open_read_only(db).map_err(cli_error)?;
    ledger.list(None).map_err(cli_error)
}

fn record_json(record: &Record) -> Value {
    json!({
        "path": record.path.to_string_lossy(),
        "size": record.size,
        "mtimeMs": record.mtime_ms,
        "status": record.status.as_str(),
        "output": record.output.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "error": record.error.as_deref(),
        "owner": record.owner.as_deref(),
        "claimedAtMs": record.claimed_at_ms,
        "updatedAtMs": record.updated_at_ms,
    })
}

/// 执行 `inbox` 子命令。
pub fn run(args: &InboxArgs) -> Result<(), framing_core::Error> {
    let (config, warnings) = load_config(&args.config)?;
    let Some(auto) = config.auto_import.as_ref() else {
        write_disabled(args.json, None, &warnings);
        return Ok(());
    };
    if !auto.enabled {
        write_disabled(args.json, Some(auto), &warnings);
        return Ok(());
    }

    if args.list {
        let db = resolve_db(args.db.as_deref())?;
        let records = list_records(&db)?;
        if args.json {
            let items: Vec<Value> = records.iter().map(record_json).collect();
            let value = json!({
                "enabled": true,
                "root": auto.root,
                "records": items,
            });
            println!("{}", serde_json::to_string(&value).map_err(cli_error)?);
        } else {
            if records.is_empty() {
                println!("台账为空。");
            }
            for record in &records {
                println!(
                    "{:<11} {}  {} 字节  mtime={}",
                    record.status.as_str(),
                    record.path.display(),
                    record.size,
                    record.mtime_ms
                );
            }
        }
        return Ok(());
    }

    let root = PathBuf::from(&auto.root);
    let rules = Rules::new(&root, &auto.includes, &auto.excludes).map_err(cli_error)?;
    let db = resolve_db(args.db.as_deref())?;
    let started = now_ms();
    let since = Some(auto.since.unwrap_or(started as f64));
    let mut inbox = Inbox::new(rules).with_since(since);

    let outcome = if args.apply {
        let mut ledger = SqliteLedger::open(&db).map_err(cli_error)?;
        inbox
            .apply(&mut ledger, started, false)
            .map_err(cli_error)?;
        inbox
            .apply(&mut ledger, started, false)
            .map_err(cli_error)?
    } else {
        let ledger = open_read_ledger(&db)?;
        inbox.preview(&ledger, started, false).map_err(cli_error)?;
        inbox.preview(&ledger, started, false).map_err(cli_error)?
    };

    let warning_texts = print_warnings(&warnings);
    let pending = if args.apply {
        outcome.inserted
    } else {
        outcome.candidates.len()
    };

    if args.json {
        let candidates: Vec<Value> = outcome
            .candidates
            .iter()
            .map(|candidate| {
                json!({
                    "path": relative_text(&candidate.path, &root),
                    "size": candidate.size,
                    "mtimeMs": candidate.mtime_ms,
                })
            })
            .collect();
        let value = json!({
            "enabled": true,
            "root": auto.root,
            "dryRun": !args.apply,
            "candidates": candidates,
            "pending": pending,
            "skipped": outcome.skipped,
            "errors": warning_texts,
        });
        println!("{}", serde_json::to_string(&value).map_err(cli_error)?);
    } else {
        if args.apply {
            println!(
                "已登记待入队 {} 个文件（跳过 {} 个）。",
                outcome.inserted, outcome.skipped
            );
        } else {
            println!(
                "试运行：会入队 {} 个文件（跳过 {} 个）。",
                pending, outcome.skipped
            );
        }
        for candidate in &outcome.candidates {
            println!(
                "  {}  {} 字节  mtime={}",
                relative_text(&candidate.path, &root),
                candidate.size,
                candidate.mtime_ms
            );
        }
    }
    Ok(())
}
