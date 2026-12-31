//! `run` 子命令：按任务文件批量处理输入文件，线程开在 CLI 里。

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use clap::Args;
use framing_core::codec::Limits;
use framing_core::error::Error;
use serde_json::{Value, json};
use yiyin_cli::task::{
    TaskContext, TaskDisposition, TaskFailure, TaskOutcome, TaskSpec, TaskStatus, process_task,
    run_guarded, write_file_atomic,
};

use crate::data_error;
use crate::job::{load_job, prepare_output_names};

/// `run` 子命令参数。
#[derive(Debug, Args)]
pub(crate) struct RunArgs {
    /// 任务文件（JSON：`config`、`inputs`、`outDir`）。
    #[arg(long)]
    pub(crate) job: PathBuf,
    /// 输出根目录；覆盖任务文件里的 `outDir`。
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
    /// 内置字体目录。
    #[arg(long)]
    pub(crate) fonts: PathBuf,
    /// 品牌图标目录。
    #[arg(long)]
    pub(crate) logos: PathBuf,
    /// 同时处理的文件数（1 到 4，缺省 2）。
    #[arg(long, default_value_t = 2)]
    pub(crate) jobs: usize,
    /// 解码像素上限（百万像素，缺省 512）。
    #[arg(long = "max-megapixels", default_value_t = 512)]
    pub(crate) max_megapixels: u64,
    /// 同一个任务在同一进程里连续做的遍数（缺省 1；大于 1 时第 k 遍写到 `<out>/pass-<k>/`）。
    #[arg(long, default_value_t = 1)]
    pub(crate) repeat: usize,
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// 按顺序返回每个文件的结果；不同工人线程通过共享下标取任务。
fn execute(specs: &[TaskSpec], context: &TaskContext<'_>, workers: usize) -> Vec<TaskOutcome> {
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<TaskOutcome>>> = specs.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    if index >= specs.len() {
                        break;
                    }
                    let spec = &specs[index];
                    let started = Instant::now();
                    let mut disposition = TaskDisposition::Done;
                    let outcome = run_guarded(std::panic::AssertUnwindSafe(|| {
                        let result = process_task(spec, context);
                        if let Ok(done) = &result {
                            disposition = *done;
                        }
                        result.map(|_| ())
                    }));
                    let ms = elapsed_ms(started);
                    let (status, error) = match outcome {
                        Ok(()) => match disposition {
                            TaskDisposition::Done => (TaskStatus::Ok, None),
                            TaskDisposition::Skipped => (TaskStatus::Skipped, None),
                        },
                        Err(TaskFailure::Error(message)) => (TaskStatus::Error, Some(message)),
                        Err(TaskFailure::Panic(message)) => (TaskStatus::Panic, Some(message)),
                    };
                    let record = TaskOutcome {
                        name: spec.name.clone(),
                        ms,
                        status,
                        error,
                    };
                    let mut slot = slots[index]
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner());
                    *slot = Some(record);
                }
            });
        }
    });
    slots
        .into_iter()
        .enumerate()
        .map(|(index, slot)| {
            slot.into_inner()
                .unwrap_or_else(|poison| poison.into_inner())
                .unwrap_or_else(|| TaskOutcome {
                    name: specs[index].name.clone(),
                    ms: 0,
                    status: TaskStatus::Error,
                    error: Some("任务没有产生结果".to_string()),
                })
        })
        .collect()
}

/// 执行 `run` 子命令；全部文件成功返回 `true`，有失败返回 `false`。
///
/// `--repeat N`（N>1）时按顺序做 N 遍，第 k 遍的输出写到 `<out>/pass-<k>/`，
/// 各遍互不覆盖；N=1 时输出直接落在 `<out>/`，布局不变。
pub(crate) fn run(args: &RunArgs) -> Result<bool, Error> {
    if args.repeat == 0 {
        return Err(data_error("--repeat 必须至少为 1"));
    }
    if args.repeat == 1 {
        return run_pass(args, args.out.as_deref());
    }
    let base = match &args.out {
        Some(path) => path.clone(),
        None => load_job(&args.job, None, &args.fonts)?.out_dir,
    };
    let mut all_ok = true;
    for pass in 1..=args.repeat {
        let pass_out = base.join(format!("pass-{pass}"));
        if !run_pass(args, Some(&pass_out))? {
            all_ok = false;
        }
    }
    Ok(all_ok)
}

fn run_pass(args: &RunArgs, out_override: Option<&Path>) -> Result<bool, Error> {
    let job = load_job(&args.job, out_override, &args.fonts)?;
    let output_dir = job.out_dir.join("output");
    let names = prepare_output_names(&job.inputs, &job.config, &output_dir)?;

    std::fs::create_dir_all(&job.out_dir)?;
    std::fs::create_dir_all(&output_dir)?;
    std::fs::create_dir_all(job.out_dir.join("dump"))?;
    let config_text = format!("{}\n", job.config.to_json_string());
    write_file_atomic(
        &job.out_dir.join("effective-config.json"),
        config_text.as_bytes(),
    )?;

    let specs: Vec<TaskSpec> = job
        .inputs
        .iter()
        .zip(names)
        .map(|(input, output_name)| TaskSpec {
            input: input.clone(),
            output_name,
            name: input
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        })
        .collect();
    let limits = Limits {
        max_pixels: args.max_megapixels.saturating_mul(1_000_000),
    };
    let context = TaskContext {
        config: &job.config,
        book: &job.book,
        logos: &args.logos,
        out_dir: &job.out_dir,
        limits,
    };
    let workers = args.jobs.clamp(1, 4);
    let started = Instant::now();
    let outcomes = execute(&specs, &context, workers);
    let total_ms = elapsed_ms(started);

    let tasks: Vec<Value> = outcomes
        .iter()
        .map(|outcome| {
            json!({
                "name": outcome.name,
                "ms": outcome.ms,
                "status": outcome.status.as_str(),
                "error": outcome.error,
            })
        })
        .collect();
    let timing = json!({ "tasks": tasks, "total": total_ms });
    let timing_text = format!(
        "{}\n",
        serde_json::to_string_pretty(&timing)
            .map_err(|error| data_error(format!("序列化 timing.json 失败：{error}")))?
    );
    write_file_atomic(&job.out_dir.join("timing.json"), timing_text.as_bytes())?;
    let all_ok = outcomes
        .iter()
        .all(|outcome| matches!(outcome.status, TaskStatus::Ok | TaskStatus::Skipped));
    if !all_ok {
        eprintln!(
            "部分输入处理失败，详见 {}",
            job.out_dir.join("timing.json").display()
        );
    }
    Ok(all_ok)
}
