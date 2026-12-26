#![allow(clippy::expect_used, reason = "测试辅助函数允许 expect")]
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = format!(
            "yiyin-cli-inbox-{tag}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&path).expect("创建临时目录");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录");
    }
    std::fs::write(path, content).expect("写临时文件");
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "测试辅助函数沿用 enabled 开关"
)]
fn write_config(
    dir: &Path,
    root: &Path,
    includes: &[&str],
    since: Option<i64>,
    enabled: bool,
) -> PathBuf {
    let path = dir.join("config.json");
    let config = json!({
        "version": "1.7.1",
        "autoImport": {
            "enabled": enabled,
            "root": root.to_string_lossy(),
            "includes": includes,
            "since": since,
            "excludes": []
        }
    });
    std::fs::write(&path, config.to_string()).expect("写配置");
    path
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_yiyin-cli"))
        .args(args)
        .output()
        .expect("运行 yiyin-cli")
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn parse_json_line(text: &str) -> Value {
    serde_json::from_str(text.trim()).expect("输出应是合法 JSON")
}

fn list_records(config: &Path, db: &Path) -> Vec<Value> {
    let output = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--list",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "list 失败：{}",
        stderr_text(&output)
    );
    let value = parse_json_line(&stdout_text(&output));
    value["records"].as_array().cloned().unwrap_or_default()
}

#[test]
fn inbox_dry_run_lists_candidates_without_writing_ledger() {
    let dir = TempDir::new("dry-run");
    let root = dir.path().join("root");
    let file = root.join("TIFF-PC").join("a.tif");
    write_file(&file, b"frame");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], Some(0), true);
    let db = dir.path().join("ledger.sqlite");

    let output = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stderr_text(&output));
    let value = parse_json_line(&stdout_text(&output));
    assert_eq!(value["enabled"], json!(true));
    assert_eq!(value["root"], json!(root.to_string_lossy()));
    assert_eq!(value["dryRun"], json!(true));
    assert_eq!(value["pending"], json!(1));
    assert_eq!(value["skipped"], json!(0));
    assert_eq!(value["errors"], json!([]));
    let candidates = value["candidates"].as_array().expect("candidates 数组");
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["path"], json!("TIFF-PC/a.tif"));
    assert_eq!(candidates[0]["size"], json!(5));
    assert!(candidates[0]["mtimeMs"].as_i64().is_some());
    assert!(!db.exists(), "dry-run 不应创建台账文件");

    let human = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
    ]);
    assert!(human.status.success(), "{}", stderr_text(&human));
    let text = stdout_text(&human);
    assert!(text.contains("试运行"), "{text}");
    assert!(text.contains("TIFF-PC/a.tif"), "{text}");
    assert!(!db.exists(), "dry-run 不应创建台账文件");
}

#[test]
fn inbox_apply_then_list_shows_pending_and_skips_duplicates() {
    let dir = TempDir::new("apply");
    let root = dir.path().join("root");
    write_file(&root.join("TIFF-PC").join("a.tif"), b"frame");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], Some(0), true);
    let db = dir.path().join("ledger.sqlite");
    let config_arg = config.to_str().expect("配置路径").to_string();
    let db_arg = db.to_str().expect("台账路径").to_string();

    let applied = run_cli(&[
        "inbox",
        "--config",
        &config_arg,
        "--db",
        &db_arg,
        "--apply",
        "--json",
    ]);
    assert!(applied.status.success(), "{}", stderr_text(&applied));
    let value = parse_json_line(&stdout_text(&applied));
    assert_eq!(value["dryRun"], json!(false));
    assert_eq!(value["pending"], json!(1));
    assert_eq!(value["candidates"][0]["path"], json!("TIFF-PC/a.tif"));
    assert!(db.exists(), "--apply 应创建台账文件");

    let records = list_records(&config, &db);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["status"], json!("pending"));
    assert_eq!(records[0]["size"], json!(5));
    assert_eq!(
        records[0]["path"],
        json!(root.join("TIFF-PC").join("a.tif").to_string_lossy())
    );

    let again = run_cli(&[
        "inbox",
        "--config",
        &config_arg,
        "--db",
        &db_arg,
        "--apply",
        "--json",
    ]);
    assert!(again.status.success(), "{}", stderr_text(&again));
    let value = parse_json_line(&stdout_text(&again));
    assert_eq!(value["pending"], json!(0));
    assert_eq!(value["skipped"], json!(1));
    assert_eq!(value["candidates"], json!([]));

    let human = run_cli(&["inbox", "--config", &config_arg, "--db", &db_arg, "--list"]);
    assert!(human.status.success(), "{}", stderr_text(&human));
    let text = stdout_text(&human);
    assert!(text.contains("pending"), "{text}");
    assert!(text.contains("a.tif"), "{text}");
}

#[test]
fn watch_two_scans_queues_and_once_does_not() {
    let dir = TempDir::new("watch");
    let root = dir.path().join("root");
    write_file(&root.join("TIFF-PC").join("a.tif"), b"frame");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], Some(0), true);
    let config_arg = config.to_str().expect("配置路径").to_string();

    let db = dir.path().join("watch.sqlite");
    let db_arg = db.to_str().expect("台账路径").to_string();
    let output = run_cli(&[
        "watch",
        "--config",
        &config_arg,
        "--db",
        &db_arg,
        "--interval",
        "0",
        "--scans",
        "2",
        "--json",
    ]);
    assert!(output.status.success(), "{}", stderr_text(&output));
    let lines: Vec<Value> = stdout_text(&output).lines().map(parse_json_line).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["scan"], json!(1));
    assert_eq!(lines[0]["pending"], json!(0));
    assert_eq!(lines[1]["scan"], json!(2));
    assert_eq!(lines[1]["pending"], json!(1));
    assert_eq!(lines[1]["candidates"], json!(1));
    assert_eq!(lines[1]["error"], Value::Null);
    let records = list_records(&config, &db);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["status"], json!("pending"));

    let once_db = dir.path().join("once.sqlite");
    let once_arg = once_db.to_str().expect("台账路径").to_string();
    let once = run_cli(&[
        "watch",
        "--config",
        &config_arg,
        "--db",
        &once_arg,
        "--interval",
        "0",
        "--once",
        "--json",
    ]);
    assert!(once.status.success(), "{}", stderr_text(&once));
    let lines: Vec<Value> = stdout_text(&once).lines().map(parse_json_line).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["pending"], json!(0));
    assert!(list_records(&config, &once_db).is_empty());
}

#[test]
fn missing_root_exits_one_for_inbox_and_keeps_watching() {
    let dir = TempDir::new("missing");
    let root = dir.path().join("not-mounted");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], Some(0), true);
    let db = dir.path().join("missing.sqlite");

    let output = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr_text(&output) + &stdout_text(&output);
    assert!(err.contains("根目录不可用"), "{err}");
    assert!(!db.exists());

    let watch = run_cli(&[
        "watch",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--interval",
        "0",
        "--scans",
        "2",
        "--json",
    ]);
    assert!(watch.status.success(), "{}", stderr_text(&watch));
    let lines: Vec<Value> = stdout_text(&watch).lines().map(parse_json_line).collect();
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert!(
            line["error"]
                .as_str()
                .is_some_and(|text| text.contains("根目录不可用"))
        );
        assert_eq!(line["pending"], json!(0));
    }
    assert!(list_records(&config, &db).is_empty());
}

#[test]
fn disabled_or_absent_section_exits_zero_without_creating_database() {
    let dir = TempDir::new("disabled");
    let root = dir.path().join("root");
    let config = write_config(dir.path(), &root, &["*.tif"], Some(0), false);
    let db = dir.path().join("disabled.sqlite");

    let output = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert_eq!(stdout_text(&output).trim(), r#"{"enabled":false}"#);
    assert!(!db.exists());

    let watch = run_cli(&[
        "watch",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--once",
        "--json",
    ]);
    assert!(watch.status.success(), "{}", stderr_text(&watch));
    assert_eq!(stdout_text(&watch).trim(), r#"{"enabled":false}"#);
    assert!(!db.exists());

    let bare = dir.path().join("bare.json");
    std::fs::write(&bare, r#"{"version":"1.7.1"}"#).expect("写无 autoImport 配置");
    let output = run_cli(&[
        "inbox",
        "--config",
        bare.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
    ]);
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert!(stdout_text(&output).contains("autoImport"));
    assert!(!db.exists());

    let json_output = run_cli(&[
        "inbox",
        "--config",
        bare.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--json",
    ]);
    assert!(
        json_output.status.success(),
        "{}",
        stderr_text(&json_output)
    );
    let value = parse_json_line(&stdout_text(&json_output));
    assert_eq!(value["enabled"], json!(false));
    assert!(
        value["reason"]
            .as_str()
            .is_some_and(|text| text.contains("autoImport"))
    );
    assert!(!db.exists());
}

#[test]
fn database_path_can_be_overridden_and_defaults_to_env() {
    let dir = TempDir::new("db-path");
    let root = dir.path().join("root");
    write_file(&root.join("TIFF-PC").join("a.tif"), b"frame");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], Some(0), true);

    // 环境变量 YIYIN_INBOX_DB 作为缺省路径。
    let env_db = dir.path().join("env.sqlite");
    let output = Command::new(env!("CARGO_BIN_EXE_yiyin-cli"))
        .args([
            "inbox",
            "--config",
            config.to_str().expect("配置路径"),
            "--apply",
            "--json",
        ])
        .env("YIYIN_INBOX_DB", &env_db)
        .output()
        .expect("运行 CLI");
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert!(env_db.exists(), "应使用 YIYIN_INBOX_DB 指向的台账");

    // --db 覆盖环境变量。
    let explicit = dir.path().join("explicit.sqlite");
    let output = Command::new(env!("CARGO_BIN_EXE_yiyin-cli"))
        .args([
            "inbox",
            "--config",
            config.to_str().expect("配置路径"),
            "--db",
            explicit.to_str().expect("台账路径"),
            "--apply",
            "--json",
        ])
        .env("YIYIN_INBOX_DB", &env_db)
        .output()
        .expect("运行 CLI");
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert!(explicit.exists(), "--db 应覆盖 YIYIN_INBOX_DB");
    assert_eq!(list_records(&config, &explicit).len(), 1);
}

#[test]
fn enabled_without_since_uses_startup_time_and_does_not_write_config() {
    let dir = TempDir::new("since-startup");
    let root = dir.path().join("root");
    let old_file = root.join("TIFF-PC").join("old.tif");
    write_file(&old_file, b"old");
    let file = std::fs::File::options()
        .write(true)
        .open(&old_file)
        .expect("打开旧文件");
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_millis(1_000))
        .expect("设为旧时间");
    let config = write_config(dir.path(), &root, &["TIFF-PC/*.tif"], None, true);
    let before = std::fs::read_to_string(&config).expect("读配置");
    let db = dir.path().join("ledger.sqlite");

    let output = run_cli(&[
        "inbox",
        "--config",
        config.to_str().expect("配置路径"),
        "--db",
        db.to_str().expect("台账路径"),
        "--json",
    ]);
    assert!(output.status.success(), "{}", stderr_text(&output));
    let value = parse_json_line(&stdout_text(&output));
    assert_eq!(value["candidates"], json!([]));
    assert_eq!(value["pending"], json!(0));
    let after = std::fs::read_to_string(&config).expect("读配置");
    assert_eq!(before, after, "不应把本次启动时刻写回配置");
}
