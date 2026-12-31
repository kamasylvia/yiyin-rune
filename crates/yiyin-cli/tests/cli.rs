//! `yiyin-cli run` / `bench` 与 panic 隔离的集成测试。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use yiyin_cli::task::{TaskFailure, run_guarded};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fonts_dir() -> PathBuf {
    repo_root().join("web/assets/font")
}

fn logos_dir() -> PathBuf {
    repo_root().join("web/public/logo")
}

fn synth(name: &str) -> PathBuf {
    repo_root()
        .join(".work/rust-migration/fixtures-synth")
        .join(name)
}

struct TempDir(PathBuf);

impl TempDir {
    #[expect(clippy::unwrap_used, reason = "测试临时目录创建失败应直接失败")]
    fn new(label: &str) -> Self {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "yiyin-cli-test-{label}-{}-{counter}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_yiyin-cli"))
}

#[expect(clippy::unwrap_used, reason = "测试复制夹具失败应直接失败")]
fn copy_input(source: &Path, target: &Path) {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::copy(source, target).unwrap();
}

fn write_job(root: &Path, name: &str, inputs: &[PathBuf], out_dir: &Path) -> PathBuf {
    write_job_with_config(root, name, inputs, out_dir, &serde_json::json!({}))
}

#[expect(clippy::unwrap_used, reason = "测试写任务文件失败应直接失败")]
fn write_job_with_config(
    root: &Path,
    name: &str,
    inputs: &[PathBuf],
    out_dir: &Path,
    config: &Value,
) -> PathBuf {
    let job = serde_json::json!({
        "config": config,
        "inputs": inputs.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>(),
        "outDir": out_dir.to_string_lossy().into_owned(),
    });
    let path = root.join(name);
    std::fs::write(&path, serde_json::to_string_pretty(&job).unwrap()).unwrap();
    path
}

#[expect(clippy::unwrap_used, reason = "测试启动 CLI 失败应直接失败")]
fn run_cli(args: &[&str]) -> std::process::Output {
    Command::new(binary()).args(args).output().unwrap()
}

#[expect(clippy::unwrap_used, reason = "测试读取输出目录失败应直接失败")]
fn list_entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn collect_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    #[expect(clippy::unwrap_used, reason = "测试遍历输出树失败应直接失败")]
    fn visit(base: &Path, current: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        let mut entries: Vec<_> = std::fs::read_dir(current)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                visit(base, &path, files);
            } else {
                let relative = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                files.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

#[test]
fn run_mixed_success_and_failures() {
    let temp = TempDir::new("mixed");
    let input = temp.0.join("in");
    let good_source = synth("jpg_base.jpg");
    for name in ["good1.jpg", "good2.jpg", "good3.jpg"] {
        copy_input(&good_source, &input.join(name));
    }
    let bytes = std::fs::read(&good_source).unwrap();
    std::fs::write(input.join("broken.jpg"), &bytes[..bytes.len() / 2]).unwrap();
    copy_input(&synth("not_image.gif"), &input.join("bad.gif"));
    let out = temp.0.join("out");
    let wrong_out = temp.0.join("wrong-out");
    let job = write_job(
        &temp.0,
        "job.json",
        &[
            input.join("good1.jpg"),
            input.join("broken.jpg"),
            input.join("good2.jpg"),
            input.join("bad.gif"),
            input.join("good3.jpg"),
        ],
        &wrong_out,
    );
    let fonts = fonts_dir();
    let logos = logos_dir();
    let output = run_cli(&[
        "run",
        "--job",
        job.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(!wrong_out.exists(), "命令行 --out 应覆盖任务 outDir");
    let output_dir = out.join("output");
    assert_eq!(
        list_entries(&output_dir),
        vec!["good1.jpg", "good2.jpg", "good3.jpg"]
    );
    for name in ["good1.jpg", "good2.jpg", "good3.jpg"] {
        let bytes = std::fs::read(output_dir.join(name)).unwrap();
        framing_core::codec::probe(&bytes).unwrap();
    }
    assert_eq!(list_entries(&out.join("dump")).len(), 3);
    let timing: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("timing.json")).unwrap()).unwrap();
    let tasks = timing["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 5);
    let ok_count = tasks
        .iter()
        .filter(|task| task["status"] == "ok" && task["error"].is_null())
        .count();
    let error_count = tasks
        .iter()
        .filter(|task| {
            task["status"] == "error" && task["error"].as_str().is_some_and(|text| !text.is_empty())
        })
        .count();
    assert_eq!((ok_count, error_count), (3, 2));
    assert!(tasks.iter().all(|task| task["ms"].is_number()));
    assert!(timing["total"].is_number());
}

#[test]
fn run_renames_existing_output_without_overwriting() {
    let temp = TempDir::new("rename");
    let source = temp.0.join("in/photo.jpg");
    copy_input(&synth("jpg_base.jpg"), &source);
    let out = temp.0.join("out");
    let output_dir = out.join("output");
    std::fs::create_dir_all(&output_dir).unwrap();
    std::fs::write(output_dir.join("photo.jpg"), b"OLD-CONTENT").unwrap();
    let job = write_job(&temp.0, "job.json", &[source], &out);
    let fonts = fonts_dir();
    let logos = logos_dir();
    let result = run_cli(&[
        "run",
        "--job",
        job.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(list_entries(&output_dir), vec!["photo-1.jpg", "photo.jpg"]);
    assert_eq!(
        std::fs::read(output_dir.join("photo.jpg")).unwrap(),
        b"OLD-CONTENT"
    );
    let new_bytes = std::fs::read(output_dir.join("photo-1.jpg")).unwrap();
    assert_ne!(new_bytes, b"OLD-CONTENT");
    framing_core::codec::probe(&new_bytes).unwrap();
}

#[test]
fn run_skips_existing_output_when_configured() {
    let temp = TempDir::new("skip");
    let source = temp.0.join("in/photo.jpg");
    copy_input(&synth("jpg_base.jpg"), &source);
    let out = temp.0.join("out");
    let output_dir = out.join("output");
    std::fs::create_dir_all(&output_dir).unwrap();
    std::fs::write(output_dir.join("photo.jpg"), b"OLD-CONTENT").unwrap();
    let job = write_job_with_config(
        &temp.0,
        "job.json",
        &[source],
        &out,
        &serde_json::json!({"options": {"output_conflict": "skip"}}),
    );
    let fonts = fonts_dir();
    let logos = logos_dir();
    let result = run_cli(&[
        "run",
        "--job",
        job.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(list_entries(&output_dir), vec!["photo.jpg"]);
    assert_eq!(
        std::fs::read(output_dir.join("photo.jpg")).unwrap(),
        b"OLD-CONTENT"
    );
    let timing: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("timing.json")).unwrap()).unwrap();
    assert_eq!(timing["tasks"][0]["status"], "skipped");
    assert!(timing["tasks"][0]["error"].is_null());
}

#[test]
fn run_overwrites_existing_output_when_configured() {
    let temp = TempDir::new("overwrite");
    let source = temp.0.join("in/photo.jpg");
    copy_input(&synth("jpg_base.jpg"), &source);
    let out = temp.0.join("out");
    let output_dir = out.join("output");
    std::fs::create_dir_all(&output_dir).unwrap();
    std::fs::write(output_dir.join("photo.jpg"), b"OLD-CONTENT").unwrap();
    let job = write_job_with_config(
        &temp.0,
        "job.json",
        &[source],
        &out,
        &serde_json::json!({"options": {"output_conflict": "overwrite"}}),
    );
    let fonts = fonts_dir();
    let logos = logos_dir();
    let result = run_cli(&[
        "run",
        "--job",
        job.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(list_entries(&output_dir), vec!["photo.jpg"]);
    let new_bytes = std::fs::read(output_dir.join("photo.jpg")).unwrap();
    assert_ne!(new_bytes, b"OLD-CONTENT");
    framing_core::codec::probe(&new_bytes).unwrap();
}

#[test]
fn run_jobs_one_and_three_are_byte_identical() {
    let temp = TempDir::new("jobs");
    let input = temp.0.join("in");
    let source = synth("jpg_base.jpg");
    let mut inputs = Vec::new();
    for name in ["a.jpg", "b.jpg", "c.jpg", "d.jpg"] {
        let path = input.join(name);
        copy_input(&source, &path);
        inputs.push(path);
    }
    let out_one = temp.0.join("out1");
    let out_three = temp.0.join("out3");
    let job_one = write_job(&temp.0, "job1.json", &inputs, &out_one);
    let job_three = write_job(&temp.0, "job3.json", &inputs, &out_three);
    let fonts = fonts_dir();
    let logos = logos_dir();
    for (job, out, jobs) in [(&job_one, &out_one, "1"), (&job_three, &out_three, "3")] {
        let result = run_cli(&[
            "run",
            "--job",
            job.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--fonts",
            fonts.to_str().unwrap(),
            "--logos",
            logos.to_str().unwrap(),
            "--jobs",
            jobs,
        ]);
        assert_eq!(result.status.code(), Some(0));
    }
    let tree_one = collect_tree(&out_one.join("output"));
    let tree_three = collect_tree(&out_three.join("output"));
    assert_eq!(tree_one, tree_three, "output/ 应逐字节相同");
    assert_eq!(tree_one.len(), 4);
    let dump_one = collect_tree(&out_one.join("dump"));
    let dump_three = collect_tree(&out_three.join("dump"));
    assert_eq!(dump_one, dump_three, "dump/ 应逐字节相同");
}

#[test]
fn run_rejects_duplicate_input_stems_before_processing() {
    let temp = TempDir::new("duplicate");
    let first = temp.0.join("a/dup.jpg");
    let second = temp.0.join("b/dup.jpg");
    copy_input(&synth("jpg_base.jpg"), &first);
    copy_input(&synth("jpg_base.jpg"), &second);
    let out = temp.0.join("out");
    let job = write_job(&temp.0, "job.json", &[first, second], &out);
    let fonts = fonts_dir();
    let logos = logos_dir();
    let result = run_cli(&[
        "run",
        "--job",
        job.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
    ]);
    assert_ne!(result.status.code(), Some(0));
    assert!(!out.exists(), "同名输入应在创建输出目录前报错退出");
}

#[test]
#[expect(clippy::panic, reason = "测试注入 panic 以验证隔离层")]
fn panic_is_isolated_with_internal_error_message() {
    let outcome =
        run_guarded(|| -> Result<(), framing_core::Error> { panic!("注入的假步骤崩溃") });
    match outcome {
        Err(TaskFailure::Panic(message)) => {
            assert!(message.contains("内部错误"), "panic 文案：{message}");
        }
        other => panic!("预期隔离 panic，得到 {other:?}"),
    }
    let error_outcome = run_guarded(|| Err(framing_core::Error::Decode("坏输入".to_string())));
    assert!(matches!(error_outcome, Err(TaskFailure::Error(_))));
}

#[test]
fn bench_outputs_json_preview_size_and_saves_png() {
    let temp = TempDir::new("bench");
    let preview = temp.0.join("preview.png");
    let fonts = fonts_dir();
    let logos = logos_dir();
    let image = synth("jpg_base.jpg");
    let output = run_cli(&[
        "bench",
        "--image",
        image.to_str().unwrap(),
        "--fonts",
        fonts.to_str().unwrap(),
        "--logos",
        logos.to_str().unwrap(),
        "--scale",
        "0.5",
        "--repeat",
        "2",
        "--save-preview",
        preview.to_str().unwrap(),
    ]);
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr：{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["repeat"], 2);
    assert_eq!(value["scale"], 0.5);
    for key in ["decodeMs", "renderMs"] {
        assert!(value["preview"][key].is_number(), "preview.{key}");
    }
    for key in ["decodeMs", "renderMs", "encodeMs"] {
        assert!(value["full"][key].is_number(), "full.{key}");
    }
    assert!(value["preview"]["width"].as_u64().unwrap() > 0);
    assert!(value["full"]["bytes"].as_u64().unwrap() > 0);
    assert_eq!(
        value["preview"]["width"].as_u64().unwrap() * 2,
        value["full"]["width"].as_u64().unwrap()
    );
    assert!(preview.is_file(), "应写出预览 PNG");
}
