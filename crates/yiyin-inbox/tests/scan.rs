#![allow(clippy::expect_used, reason = "测试辅助函数允许 expect")]
mod common;

use std::path::Path;

use common::{TempDir, set_mtime, write_file};
use yiyin_inbox::{Rules, ScanError, ScanProgress, Scanner};

fn rules(root: &Path, includes: &[&str]) -> Rules {
    let includes: Vec<String> = includes.iter().map(|item| (*item).to_string()).collect();
    Rules::new(root, &includes, &[]).expect("规则应能编译")
}

fn candidate_names(report: &yiyin_inbox::ScanReport, root: &Path) -> Vec<String> {
    report
        .candidates
        .iter()
        .map(|candidate| {
            candidate
                .path
                .strip_prefix(root)
                .expect("候选应在 root 内")
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn first_scan_registers_and_second_scan_is_stable() {
    let dir = TempDir::new("scan-stable");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"frame");
    let rules = rules(root, &["TIFF-PC/*.tif"]);
    let mut scanner = Scanner::new();

    let first = scanner.scan(root, &rules, 1_000, false).expect("首轮扫描");
    assert!(first.candidates.is_empty());
    assert_eq!(first.scanned_at_ms, 1_000);
    assert_eq!(first.stats.files_seen, 1);
    assert_eq!(first.stats.dirs_read, 2);
    assert_eq!(first.stats.dirs_stat, 2);
    assert_eq!(first.stats.candidates, 0);

    let second = scanner
        .scan(root, &rules, 2_000, false)
        .expect("第二轮扫描");
    assert_eq!(candidate_names(&second, root), ["TIFF-PC/a.tif"]);
    assert_eq!(second.stats.files_seen, 1);
    assert_eq!(second.stats.dirs_stat, 2);
    assert_eq!(second.stats.dirs_read, 0);
    assert_eq!(second.stats.candidates, 1);
    let candidate = &second.candidates[0];
    assert_eq!(candidate.path, file);
    assert_eq!(candidate.size, 5);
    let meta = std::fs::metadata(&file).expect("文件元数据");
    assert!(candidate.mtime_ms > 0);
    assert_eq!(
        u64::try_from(
            meta.modified()
                .expect("mtime")
                .duration_since(std::time::UNIX_EPOCH)
                .expect("epoch")
                .as_millis()
        )
        .expect("毫秒"),
        u64::try_from(candidate.mtime_ms).expect("非负")
    );
}

#[test]
fn size_or_mtime_change_resets_stability() {
    let dir = TempDir::new("scan-reset");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"one");
    let rules = rules(root, &["TIFF-PC/*.tif"]);
    let mut scanner = Scanner::new();
    scanner.scan(root, &rules, 1, false).expect("首轮");
    let stable = scanner.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(stable.candidates.len(), 1);

    // 大小变化：重读目录后登记新戳，不成为候选。
    write_file(&file, b"one-two");
    let changed = scanner.scan(root, &rules, 3, true).expect("全量刷新");
    assert!(changed.candidates.is_empty());
    let stable_again = scanner.scan(root, &rules, 4, false).expect("稳定");
    assert_eq!(stable_again.candidates.len(), 1);
    assert_eq!(stable_again.candidates[0].size, 7);

    // 只有 mtime 变化也重置稳定。
    set_mtime(&file, 1_700_000_000_123);
    let touched = scanner.scan(root, &rules, 5, true).expect("全量刷新");
    assert!(touched.candidates.is_empty());
    let stable_touched = scanner.scan(root, &rules, 6, false).expect("稳定");
    assert_eq!(stable_touched.candidates.len(), 1);
    assert_eq!(stable_touched.candidates[0].mtime_ms, 1_700_000_000_123);
}

#[test]
fn directory_cache_rereads_only_when_dir_mtime_changes_or_full_refresh() {
    let dir = TempDir::new("scan-cache");
    let root = dir.path();
    write_file(&root.join("TIFF-PC").join("a.tif"), b"a");
    let rules = rules(root, &["TIFF-PC/*.tif"]);
    let mut scanner = Scanner::new();

    let first = scanner.scan(root, &rules, 1, false).expect("首轮");
    assert_eq!(first.stats.dirs_read, 2);
    let second = scanner.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(second.stats.dirs_read, 0);
    assert_eq!(second.candidates.len(), 1);

    // 目录里新增文件会改目录 mtime：只重读 TIFF-PC 这一层。
    write_file(&root.join("TIFF-PC").join("b.tif"), b"b");
    let third = scanner.scan(root, &rules, 3, false).expect("第三轮");
    assert_eq!(third.stats.dirs_read, 1);
    assert_eq!(third.stats.dirs_stat, 2);
    assert_eq!(third.stats.files_seen, 2);
    assert_eq!(candidate_names(&third, root), ["TIFF-PC/a.tif"]);

    let fourth = scanner.scan(root, &rules, 4, false).expect("第四轮");
    assert_eq!(fourth.stats.dirs_read, 0);
    assert_eq!(
        candidate_names(&fourth, root),
        ["TIFF-PC/a.tif", "TIFF-PC/b.tif"]
    );

    // 全量刷新不看目录 mtime，强制重读所有目录。
    let full = scanner.scan(root, &rules, 5, true).expect("全量刷新");
    assert_eq!(full.stats.dirs_read, 2);
    assert_eq!(full.candidates.len(), 2);
}

#[test]
fn in_place_overwrite_is_caught_by_full_refresh() {
    let dir = TempDir::new("scan-in-place");
    let root = dir.path();
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"aaaa");
    let rules = rules(root, &["TIFF-PC/*.tif"]);
    let mut scanner = Scanner::new();
    scanner.scan(root, &rules, 1, false).expect("首轮");
    let second = scanner.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(second.candidates.len(), 1);

    // 原地覆盖：目录 mtime 不变，缓存轮询仍按旧戳看到文件；全量刷新看到新大小。
    write_file(&file, b"aaaaaaaa");
    let cached = scanner.scan(root, &rules, 3, false).expect("缓存轮询");
    assert_eq!(cached.stats.dirs_read, 0);
    assert_eq!(cached.candidates[0].size, 4);

    let full = scanner.scan(root, &rules, 4, true).expect("全量刷新");
    assert!(full.candidates.is_empty());
    assert_eq!(full.stats.files_seen, 1);
    let next = scanner.scan(root, &rules, 5, false).expect("下一轮");
    assert_eq!(next.candidates.len(), 1);
    assert_eq!(next.candidates[0].size, 8);
}

#[test]
fn since_filters_files_by_mtime() {
    let dir = TempDir::new("scan-since");
    let root = dir.path();
    let old = root.join("in").join("old.tif");
    let new = root.join("in").join("new.tif");
    write_file(&old, b"old");
    write_file(&new, b"new");
    set_mtime(&old, 10_000);
    set_mtime(&new, 20_000);
    let rules = rules(root, &["*.tif"]);

    let mut filtered = Scanner::new().with_since(Some(15_000.0));
    filtered.scan(root, &rules, 1, false).expect("首轮");
    let report = filtered.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(candidate_names(&report, root), ["in/new.tif"]);
    assert_eq!(report.stats.files_seen, 2);

    let mut unfiltered = Scanner::new();
    unfiltered.scan(root, &rules, 1, false).expect("首轮");
    let report = unfiltered.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(candidate_names(&report, root), ["in/new.tif", "in/old.tif"]);
}

#[test]
fn missing_root_or_file_root_is_root_unavailable() {
    let dir = TempDir::new("scan-missing");
    let missing = dir.path().join("nope");
    let missing_rules = rules(&missing, &["*.tif"]);
    let mut scanner = Scanner::new();
    let error = scanner
        .scan(&missing, &missing_rules, 1, false)
        .expect_err("不存在的根应报错");
    assert!(matches!(error, ScanError::RootUnavailable { .. }));

    let file_root = dir.path().join("plain.tif");
    write_file(&file_root, b"x");
    let file_root_rules = rules(&file_root, &["*.tif"]);
    let error = scanner
        .scan(&file_root, &file_root_rules, 1, false)
        .expect_err("文件不是目录");
    assert!(matches!(error, ScanError::RootUnavailable { .. }));
}

#[test]
fn dot_entries_and_symlinks_are_skipped() {
    let dir = TempDir::new("scan-dot");
    let root = dir.path();
    write_file(&root.join(".hidden.tif"), b"dot");
    write_file(&root.join(".dotdir").join("a.tif"), b"dot-dir");
    write_file(&root.join("ok").join(".hidden.tif"), b"dot-file");
    write_file(&root.join("ok").join("a.tif"), b"real");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(root.join("ok").join("a.tif"), root.join("link.tif")).expect("文件符号链接");
        symlink(root.join("ok"), root.join("linkdir")).expect("目录符号链接");
    }
    let rules = rules(root, &["**/*.tif"]);
    let mut scanner = Scanner::new();
    let first = scanner.scan(root, &rules, 1, false).expect("首轮");
    assert_eq!(first.stats.files_seen, 1);
    let second = scanner.scan(root, &rules, 2, false).expect("第二轮");
    assert_eq!(candidate_names(&second, root), ["ok/a.tif"]);
    assert_eq!(second.stats.files_seen, 1);
}

#[test]
fn progress_reports_first_scan_and_done() {
    let dir = TempDir::new("scan-progress");
    let root = dir.path();
    write_file(&root.join("in").join("a.tif"), b"a");
    let rules = rules(root, &["*.tif"]);
    let mut scanner = Scanner::new();
    let mut events: Vec<ScanProgress> = Vec::new();
    scanner
        .scan_with_progress(root, &rules, 1, false, &mut |progress| {
            events.push(progress)
        })
        .expect("首轮");
    assert_eq!(events.len(), 1);
    assert!(events[0].done);
    assert_eq!(events[0].dirs_seen, 2);
    assert_eq!(events[0].files_seen, 1);

    events.clear();
    scanner
        .scan_with_progress(root, &rules, 2, false, &mut |progress| {
            events.push(progress)
        })
        .expect("第二轮");
    assert_eq!(events.len(), 1);
    assert!(events[0].done);
    assert_eq!(events[0].dirs_seen, 2);
}
