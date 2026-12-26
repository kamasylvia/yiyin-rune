//! `watch` 子命令：按 `autoImport` 规则循环扫描并登记待入队文件。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::Args;
use serde_json::json;
use yiyin_inbox::{Inbox, InboxError, Rules, ScanError, SqliteLedger};

use crate::inbox::{cli_error, load_config, now_ms, print_warnings, resolve_db, write_disabled};

/// `watch` 子命令参数。
#[derive(Debug, Args)]
pub struct WatchArgs {
    /// 配置文件路径。
    #[arg(long)]
    pub config: PathBuf,
    /// 台账文件路径；缺省用 `YIYIN_INBOX_DB` 或应用数据目录。
    #[arg(long)]
    pub db: Option<PathBuf>,
    /// 每轮之间的间隔（秒）。
    #[arg(long, default_value_t = 5)]
    pub interval: u64,
    /// 每隔多少秒强制全量刷新一次目录缓存。
    #[arg(long = "full-refresh", default_value_t = 600)]
    pub full_refresh: u64,
    /// 跑多少轮后退出；缺省无限循环。
    #[arg(long)]
    pub scans: Option<u64>,
    /// 只跑一轮（等价 `--scans 1`）。
    #[arg(long)]
    pub once: bool,
    /// 每轮输出一行 JSON。
    #[arg(long)]
    pub json: bool,
}

/// 执行 `watch` 子命令。
pub fn run(args: &WatchArgs) -> Result<(), framing_core::Error> {
    let (config, warnings) = load_config(&args.config)?;
    let Some(auto) = config.auto_import.as_ref() else {
        write_disabled(args.json, None, &warnings);
        return Ok(());
    };
    if !auto.enabled {
        write_disabled(args.json, Some(auto), &warnings);
        return Ok(());
    }

    let root = PathBuf::from(&auto.root);
    let rules = Rules::new(&root, &auto.includes, &auto.excludes).map_err(cli_error)?;
    let db = resolve_db(args.db.as_deref())?;
    let mut ledger = SqliteLedger::open(&db).map_err(cli_error)?;
    let warning_texts = print_warnings(&warnings);

    let started = now_ms();
    let since = Some(auto.since.unwrap_or(started as f64));
    let mut inbox = Inbox::new(rules).with_since(since);
    let limit = if args.once {
        1
    } else {
        args.scans.unwrap_or(u64::MAX)
    };
    let mut last_full: Option<Instant> = None;
    let mut round = 0u64;

    while round < limit {
        round += 1;
        let full = match last_full {
            None => true,
            Some(at) => args.full_refresh == 0 || at.elapsed().as_secs() >= args.full_refresh,
        };
        if full {
            last_full = Some(Instant::now());
        }
        match inbox.apply(&mut ledger, now_ms(), full) {
            Ok(outcome) => {
                if args.json {
                    let value = json!({
                        "scan": round,
                        "enabled": true,
                        "root": auto.root,
                        "candidates": outcome.candidates.len(),
                        "pending": outcome.inserted,
                        "skipped": outcome.skipped,
                        "errors": warning_texts,
                        "error": null,
                    });
                    println!("{}", serde_json::to_string(&value).map_err(cli_error)?);
                } else {
                    println!(
                        "第 {round} 轮：稳定候选 {} 个，新入队 {} 个，跳过 {} 个。",
                        outcome.candidates.len(),
                        outcome.inserted,
                        outcome.skipped
                    );
                }
            }
            Err(InboxError::Scan(ScanError::RootUnavailable { root, reason })) => {
                if args.json {
                    let value = json!({
                        "scan": round,
                        "enabled": true,
                        "root": auto.root,
                        "candidates": 0,
                        "pending": 0,
                        "skipped": 0,
                        "errors": warning_texts,
                        "error": format!("根目录不可用：{}（{reason}）", root.display()),
                    });
                    println!("{}", serde_json::to_string(&value).map_err(cli_error)?);
                } else {
                    eprintln!(
                        "警告：自动导入根目录不可用：{}（{reason}），下一轮重试。",
                        root.display()
                    );
                }
            }
            Err(other) => return Err(cli_error(other)),
        }
        if round < limit && args.interval > 0 {
            std::thread::sleep(Duration::from_secs(args.interval));
        }
    }
    Ok(())
}
