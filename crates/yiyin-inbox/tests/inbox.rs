#![allow(clippy::expect_used, reason = "测试辅助函数允许 expect")]
mod common;

use std::path::{Path, PathBuf};

use common::{TempDir, write_file};
use yiyin_inbox::{Candidate, Inbox, InboxError, Ledger, Rules, ScanError, SqliteLedger, Status};

fn rules(root: &Path, includes: &[&str]) -> Rules {
    let includes: Vec<String> = includes.iter().map(|item| (*item).to_string()).collect();
    Rules::new(root, &includes, &[]).expect("规则应能编译")
}

fn candidate(path: &Path, size: u64, mtime_ms: i64) -> Candidate {
    Candidate {
        path: path.to_path_buf(),
        size,
        mtime_ms,
    }
}

#[test]
fn preview_scans_twice_and_never_writes_the_ledger() {
    let dir = TempDir::new("inbox-preview");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"preview");
    let mut inbox = Inbox::new(rules(root, &["TIFF-PC/*.tif"]));
    let ledger = SqliteLedger::open(Path::new(":memory:")).expect("内存库");

    let first = inbox.preview(&ledger, 1_000, false).expect("首轮");
    assert!(first.candidates.is_empty());
    assert_eq!(first.inserted, 0);
    let second = inbox.preview(&ledger, 2_000, false).expect("第二轮");
    assert_eq!(second.candidates.len(), 1);
    assert_eq!(second.candidates[0].path, file);
    assert_eq!(second.inserted, 0);
    assert_eq!(second.skipped, 0);
    assert!(ledger.list(None).expect("列表").is_empty());
}

#[test]
fn apply_queues_stable_file_and_skips_known_pending() {
    let dir = TempDir::new("inbox-apply");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"apply");
    let mut inbox = Inbox::new(rules(root, &["TIFF-PC/*.tif"]));
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("内存库");

    let first = inbox.apply(&mut ledger, 1_000, false).expect("首轮");
    assert_eq!(first.inserted, 0);
    let second = inbox.apply(&mut ledger, 2_000, false).expect("第二轮");
    assert_eq!(second.inserted, 1);
    assert_eq!(second.candidates.len(), 1);
    let records = ledger.list(Some(Status::Pending)).expect("pending");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].path, file);

    // 已在台账且大小/时间未变：稳定但被过滤。
    let third = inbox.apply(&mut ledger, 3_000, false).expect("第三轮");
    assert_eq!(third.inserted, 0);
    assert_eq!(third.skipped, 1);
    assert_eq!(ledger.list(None).expect("列表").len(), 1);
}

#[test]
fn self_output_files_are_never_imported() {
    let dir = TempDir::new("inbox-self");
    let root = dir.path();
    let input = root.join("TIFF-PC").join("a.tif");
    let output = root.join("TIFF-PC-印框").join("a.jpg");
    write_file(&input, b"input");
    write_file(&output, b"output");
    let mut inbox = Inbox::new(rules(root, &["TIFF-PC/*.tif", "**/*.jpg"]));
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("内存库");

    // 直接写进台账的 self_output。
    let meta = std::fs::metadata(&output).expect("元数据");
    let output_mtime = i64::try_from(
        meta.modified()
            .expect("mtime")
            .duration_since(std::time::UNIX_EPOCH)
            .expect("epoch")
            .as_millis(),
    )
    .expect("毫秒");
    ledger
        .record_self_output(&output, meta.len(), output_mtime, 1_000)
        .expect("登记自产");

    // 经 Inbox 登记另一个自产文件。
    let second_output = root.join("TIFF-PC-印框").join("b.jpg");
    write_file(&second_output, b"second");
    inbox
        .record_self_output(&mut ledger, &second_output, 1_100)
        .expect("经编排登记自产");

    inbox.apply(&mut ledger, 2_000, false).expect("首轮");
    let outcome = inbox.apply(&mut ledger, 3_000, false).expect("第二轮");
    assert_eq!(outcome.inserted, 1);
    assert_eq!(outcome.skipped, 2);
    let pending = ledger.list(Some(Status::Pending)).expect("pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].path, input);
    let own = ledger
        .get(&second_output)
        .expect("读")
        .expect("自产记录存在");
    assert_eq!(own.status, Status::SelfOutput);

    // 即使自产文件变大、时间变新，也不会重新入队。
    write_file(&second_output, b"second-output-grown");
    inbox.apply(&mut ledger, 4_000, true).expect("全量刷新");
    let outcome = inbox.apply(&mut ledger, 5_000, false).expect("下一轮");
    assert_eq!(outcome.inserted, 0);
    assert_eq!(outcome.candidates.len(), 0);
}

#[test]
fn done_failed_and_queued_records_filter_candidates_until_file_changes() {
    let dir = TempDir::new("inbox-states");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"state");
    let mut inbox = Inbox::new(rules(root, &["TIFF-PC/*.tif"]));
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("内存库");

    // 进入 pending 并认领。
    inbox.apply(&mut ledger, 1, false).expect("首轮");
    let second = inbox.apply(&mut ledger, 2, false).expect("第二轮");
    assert_eq!(second.inserted, 1);
    let claimed = ledger.claim_next("host", 3).expect("认领").expect("有记录");
    assert_eq!(claimed.path, file);

    // queued：即使文件变了也先跳过。
    let queued = inbox.apply(&mut ledger, 4, false).expect("queued 轮");
    assert_eq!(queued.inserted, 0);
    assert_eq!(queued.skipped, 1);

    // done 且未变：跳过。
    ledger
        .mark_done(&file, &root.join("TIFF-PC-印框").join("a.jpg"), 5)
        .expect("完成");
    let done = inbox.apply(&mut ledger, 6, false).expect("done 轮");
    assert_eq!(done.inserted, 0);
    assert_eq!(done.skipped, 1);

    // 文件变了：全量刷新重置稳定，再下一轮重新 pending。
    write_file(&file, b"state-changed");
    inbox.apply(&mut ledger, 7, true).expect("刷新");
    let requeued = inbox.apply(&mut ledger, 8, false).expect("变化轮");
    assert_eq!(requeued.inserted, 1);
    let record = ledger.get(&file).expect("读").expect("存在");
    assert_eq!(record.status, Status::Pending);

    // 失败且未变：不自动重试。
    assert!(ledger.claim_next("host", 9).expect("认领").is_some());
    ledger.mark_failed(&file, "boom", 10).expect("失败");
    let failed = inbox.apply(&mut ledger, 11, false).expect("failed 轮");
    assert_eq!(failed.inserted, 0);
    assert_eq!(failed.skipped, 1);
    assert_eq!(
        ledger.get(&file).expect("读").expect("存在").status,
        Status::Failed
    );

    // 失败后文件又变了：重新 pending。
    write_file(&file, b"state-changed-again");
    inbox.apply(&mut ledger, 12, true).expect("刷新");
    let retried = inbox.apply(&mut ledger, 13, false).expect("变化轮");
    assert_eq!(retried.inserted, 1);
    assert_eq!(
        ledger.get(&file).expect("读").expect("存在").status,
        Status::Pending
    );

    // 台账查询过滤。
    assert!(ledger.list(Some(Status::Done)).expect("done").is_empty());
    assert!(
        ledger
            .list(Some(Status::Failed))
            .expect("failed")
            .is_empty()
    );
    assert_eq!(
        ledger.list(Some(Status::Pending)).expect("pending").len(),
        1
    );
}

#[test]
fn root_unavailable_returns_error_without_writing_ledger() {
    let dir = TempDir::new("inbox-missing-root");
    let root = dir.path().join("not-mounted");
    let mut inbox = Inbox::new(rules(&root, &["*.tif"]));
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("内存库");
    assert!(
        ledger
            .upsert_pending(&candidate(Path::new("/r/other.tif"), 1, 1))
            .expect("预置")
    );

    let error = inbox.apply(&mut ledger, 1, false).expect_err("根不可用");
    assert!(matches!(
        error,
        InboxError::Scan(ScanError::RootUnavailable { .. })
    ));
    let records = ledger.list(None).expect("列表");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].path, PathBuf::from("/r/other.tif"));
    assert_eq!(records[0].status, Status::Pending);
    assert!(inbox.preview(&ledger, 1, false).is_err());
}
