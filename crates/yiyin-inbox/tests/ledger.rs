#![allow(clippy::expect_used, reason = "测试辅助函数允许 expect")]
mod common;

use std::path::{Path, PathBuf};
use std::sync::Barrier;

use common::TempDir;
use yiyin_inbox::{Candidate, Ledger, LedgerError, SqliteLedger, Status};

fn candidate(name: &str, size: u64, mtime_ms: i64) -> Candidate {
    Candidate {
        path: PathBuf::from("/r").join(name),
        size,
        mtime_ms,
    }
}

#[test]
fn memory_ledger_is_usable_and_empty_at_first() {
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("打开内存库");
    assert!(ledger.list(None).expect("列表").is_empty());
    assert_eq!(ledger.claim_next("host", 10).expect("认领"), None);
    assert!(ledger.get(Path::new("/r/a.tif")).expect("读").is_none());

    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 3, 100))
            .expect("写")
    );
    let records = ledger.list(None).expect("列表");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].status, Status::Pending);
    assert_eq!(records[0].size, 3);
    assert_eq!(records[0].mtime_ms, 100);
    assert_eq!(records[0].updated_at_ms, 100);
}

#[test]
fn upsert_pending_semantics() {
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("打开内存库");
    let path = PathBuf::from("/r/a.tif");

    // 新增。
    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 10, 100))
            .expect("新增")
    );
    // 同路径同大小同 mtime：已 pending，不重复写。
    assert!(
        !ledger
            .upsert_pending(&candidate("a.tif", 10, 100))
            .expect("未变")
    );
    // 大小变了：重置并返回 true。
    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 11, 100))
            .expect("大小变化")
    );
    // mtime 变了：重置并返回 true。
    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 11, 200))
            .expect("时间变化")
    );
    let record = ledger.get(&path).expect("读").expect("存在");
    assert_eq!(
        (record.size, record.mtime_ms, record.status),
        (11, 200, Status::Pending)
    );

    // done 且未变：false；变化后重置为 pending。
    let claimed = ledger
        .claim_next("host", 300)
        .expect("认领")
        .expect("有记录");
    assert_eq!(claimed.path, path);
    ledger
        .mark_done(&path, Path::new("/r/out/a.jpg"), 400)
        .expect("标记完成");
    assert!(
        !ledger
            .upsert_pending(&candidate("a.tif", 11, 200))
            .expect("未变")
    );
    assert_eq!(
        ledger.get(&path).expect("读").expect("存在").status,
        Status::Done
    );
    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 12, 200))
            .expect("变化")
    );
    let record = ledger.get(&path).expect("读").expect("存在");
    assert_eq!(record.status, Status::Pending);
    assert!(record.output.is_none());
    assert!(record.owner.is_none());
    assert!(record.claimed_at_ms.is_none());

    // self_output 永远不再导入。
    ledger
        .record_self_output(&path, 12, 200, 500)
        .expect("登记自产");
    assert!(
        !ledger
            .upsert_pending(&candidate("a.tif", 12, 200))
            .expect("自产未变")
    );
    assert!(
        !ledger
            .upsert_pending(&candidate("a.tif", 99, 999))
            .expect("自产变了")
    );
    let record = ledger.get(&path).expect("读").expect("存在");
    assert_eq!(record.status, Status::SelfOutput);
    assert_eq!((record.size, record.mtime_ms), (12, 200));
}

#[test]
fn failed_unchanged_is_not_retried_but_changed_resets() {
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("打开内存库");
    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 5, 100))
            .expect("写")
    );
    assert!(ledger.claim_next("host", 1).expect("认领").is_some());
    ledger
        .mark_failed(Path::new("/r/a.tif"), "解码失败", 2)
        .expect("标记失败");
    let record = ledger
        .get(Path::new("/r/a.tif"))
        .expect("读")
        .expect("存在");
    assert_eq!(record.status, Status::Failed);
    assert_eq!(record.error.as_deref(), Some("解码失败"));

    assert!(
        !ledger
            .upsert_pending(&candidate("a.tif", 5, 100))
            .expect("未变不重试")
    );
    assert_eq!(
        ledger
            .get(Path::new("/r/a.tif"))
            .expect("读")
            .expect("存在")
            .status,
        Status::Failed
    );

    assert!(
        ledger
            .upsert_pending(&candidate("a.tif", 6, 100))
            .expect("变化后重排")
    );
    let record = ledger
        .get(Path::new("/r/a.tif"))
        .expect("读")
        .expect("存在");
    assert_eq!(record.status, Status::Pending);
    assert!(record.error.is_none());
}

#[test]
fn claim_order_and_state_transitions() {
    let mut ledger = SqliteLedger::open(Path::new(":memory:")).expect("打开内存库");
    ledger
        .upsert_pending(&candidate("b.tif", 1, 10))
        .expect("写 b");
    ledger
        .upsert_pending(&candidate("a.tif", 1, 10))
        .expect("写 a");
    ledger
        .upsert_pending(&candidate("c.tif", 1, 10))
        .expect("写 c");

    // 非 queued 不能直接标记完成或失败。
    let err = ledger
        .mark_done(Path::new("/r/a.tif"), Path::new("/out/a.jpg"), 20)
        .expect_err("pending 不能完成");
    assert!(matches!(
        err,
        LedgerError::InvalidTransition {
            current: Status::Pending,
            target: Status::Done,
            ..
        }
    ));
    let err = ledger
        .mark_failed(Path::new("/r/a.tif"), "x", 20)
        .expect_err("pending 不能失败");
    assert!(matches!(
        err,
        LedgerError::InvalidTransition {
            current: Status::Pending,
            target: Status::Failed,
            ..
        }
    ));
    let missing = ledger
        .mark_done(Path::new("/r/none.tif"), Path::new("/out/none.jpg"), 20)
        .expect_err("不存在的记录");
    assert!(matches!(missing, LedgerError::NotFound(_)));

    // 认领按路径排序。
    let first = ledger
        .claim_next("host-a", 30)
        .expect("认领")
        .expect("有记录");
    assert_eq!(first.path, PathBuf::from("/r/a.tif"));
    assert_eq!(first.status, Status::Queued);
    assert_eq!(first.owner.as_deref(), Some("host-a"));
    assert_eq!(first.claimed_at_ms, Some(30));
    assert_eq!(first.updated_at_ms, 30);

    ledger
        .mark_done(Path::new("/r/a.tif"), Path::new("/r/out/a-印框/a.jpg"), 40)
        .expect("完成");
    let done = ledger
        .get(Path::new("/r/a.tif"))
        .expect("读")
        .expect("存在");
    assert_eq!(done.status, Status::Done);
    assert_eq!(done.output, Some(PathBuf::from("/r/out/a-印框/a.jpg")));
    assert_eq!(done.updated_at_ms, 40);

    // 已完成不能再迁移。
    assert!(
        ledger
            .mark_failed(Path::new("/r/a.tif"), "x", 41)
            .expect_err("done 不能失败")
            .to_string()
            .contains("非法状态迁移")
    );
    assert!(
        ledger
            .mark_done(Path::new("/r/a.tif"), Path::new("/out/again.jpg"), 42)
            .is_err()
    );

    let second = ledger
        .claim_next("host-b", 50)
        .expect("认领")
        .expect("有记录");
    assert_eq!(second.path, PathBuf::from("/r/b.tif"));
    ledger
        .mark_failed(Path::new("/r/b.tif"), "坏了", 60)
        .expect("失败");
    let failed = ledger
        .get(Path::new("/r/b.tif"))
        .expect("读")
        .expect("存在");
    assert_eq!(failed.status, Status::Failed);
    assert_eq!(failed.error.as_deref(), Some("坏了"));
    // 失败后不能再标记完成。
    assert!(
        ledger
            .mark_done(Path::new("/r/b.tif"), Path::new("/out/b.jpg"), 61)
            .is_err()
    );

    let third = ledger
        .claim_next("host-c", 70)
        .expect("认领")
        .expect("有记录");
    assert_eq!(third.path, PathBuf::from("/r/c.tif"));
    assert_eq!(ledger.claim_next("host-d", 80).expect("认领"), None);

    // list 按路径排序并可按状态过滤。
    let all: Vec<PathBuf> = ledger
        .list(None)
        .expect("全部")
        .into_iter()
        .map(|record| record.path)
        .collect();
    assert_eq!(
        all,
        vec![
            PathBuf::from("/r/a.tif"),
            PathBuf::from("/r/b.tif"),
            PathBuf::from("/r/c.tif")
        ]
    );
    let done_list = ledger.list(Some(Status::Done)).expect("done");
    assert_eq!(done_list.len(), 1);
    assert_eq!(done_list[0].path, PathBuf::from("/r/a.tif"));
    let queued_list = ledger.list(Some(Status::Queued)).expect("queued");
    assert_eq!(queued_list.len(), 1);
    assert_eq!(queued_list[0].path, PathBuf::from("/r/c.tif"));
    assert!(
        ledger
            .list(Some(Status::Pending))
            .expect("pending")
            .is_empty()
    );
    assert!(
        ledger
            .list(Some(Status::SelfOutput))
            .expect("self")
            .is_empty()
    );
}

#[test]
fn concurrent_claims_only_one_wins() {
    let dir = TempDir::new("ledger-claim");
    let db = dir.path().join("nested").join("inbox.sqlite");
    let mut setup = SqliteLedger::open(&db).expect("建库");
    assert!(
        setup
            .upsert_pending(&candidate("only.tif", 1, 10))
            .expect("写")
    );
    drop(setup);

    let mut left = SqliteLedger::open(&db).expect("连接一");
    let mut right = SqliteLedger::open(&db).expect("连接二");
    let barrier = Barrier::new(2);
    let (left_result, right_result) = std::thread::scope(|scope| {
        let left_handle = scope.spawn(|| {
            barrier.wait();
            left.claim_next("left", 100)
        });
        let right_handle = scope.spawn(|| {
            barrier.wait();
            right.claim_next("right", 101)
        });
        (
            left_handle.join().expect("线程一"),
            right_handle.join().expect("线程二"),
        )
    });
    let left_claim = left_result.expect("连接一不报错");
    let right_claim = right_result.expect("连接二不报错");
    let winners = usize::from(left_claim.is_some()) + usize::from(right_claim.is_some());
    assert_eq!(winners, 1, "两个连接同时认领只能一个成功");

    let reader = SqliteLedger::open(&db).expect("复核");
    let records = reader.list(Some(Status::Queued)).expect("queued");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].path, PathBuf::from("/r/only.tif"));
    assert!(records[0].owner.is_some());
}

#[test]
fn database_persists_across_reopen_and_read_only_opens() {
    let dir = TempDir::new("ledger-persist");
    let db = dir.path().join("data").join("inbox.sqlite");
    {
        let mut ledger = SqliteLedger::open(&db).expect("建库");
        assert!(
            ledger
                .upsert_pending(&candidate("a.tif", 7, 700))
                .expect("写")
        );
        let claimed = ledger
            .claim_next("host", 800)
            .expect("认领")
            .expect("有记录");
        assert_eq!(claimed.path, PathBuf::from("/r/a.tif"));
        ledger
            .mark_done(Path::new("/r/a.tif"), Path::new("/r/out/a.jpg"), 900)
            .expect("完成");
        ledger
            .record_self_output(Path::new("/r/out/a.jpg"), 8, 901, 910)
            .expect("登记自产");
    }
    assert!(db.exists());

    let reopened = SqliteLedger::open(&db).expect("重开");
    let records = reopened.list(None).expect("列表");
    assert_eq!(records.len(), 2);
    let done = reopened
        .get(Path::new("/r/a.tif"))
        .expect("读")
        .expect("存在");
    assert_eq!(done.status, Status::Done);
    assert_eq!(done.output, Some(PathBuf::from("/r/out/a.jpg")));
    assert_eq!(done.owner.as_deref(), Some("host"));
    let own = reopened
        .get(Path::new("/r/out/a.jpg"))
        .expect("读")
        .expect("存在");
    assert_eq!(own.status, Status::SelfOutput);

    let read_only = SqliteLedger::open_read_only(&db).expect("只读打开");
    assert_eq!(read_only.list(None).expect("只读列表").len(), 2);
    assert!(
        read_only
            .get(Path::new("/r/a.tif"))
            .expect("只读读")
            .is_some()
    );
}

#[test]
fn read_only_open_does_not_create_missing_database() {
    let dir = TempDir::new("ledger-readonly");
    let missing = dir.path().join("missing.sqlite");
    assert!(SqliteLedger::open_read_only(&missing).is_err());
    assert!(!missing.exists());
}
