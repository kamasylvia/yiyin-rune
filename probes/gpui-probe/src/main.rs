#![forbid(unsafe_code)]

//! gpui 可行性探针入口：`--mode probe` 产出 M1–M10 证据，`--mode compare` 产出对比屏。

mod compare_view;
mod fonts;
mod harness;
mod images;
mod probe_view;

use std::path::PathBuf;
use std::time::Instant;

fn parse_args() -> Result<(PathBuf, PathBuf, String), String> {
    let mut assets = PathBuf::from(".work/rust-migration/runs/t1c-prep/assets");
    let mut out = PathBuf::from("out");
    let mut mode = String::from("probe");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--assets" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "--assets 需要一个目录参数".to_owned())?;
                assets = PathBuf::from(value);
            }
            "--out" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "--out 需要一个目录参数".to_owned())?;
                out = PathBuf::from(value);
            }
            "--mode" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "--mode 需要 probe 或 compare".to_owned())?;
                mode = value.clone();
            }
            other => return Err(format!("未知参数：{other}")),
        }
        i += 1;
    }
    Ok((assets, out, mode))
}

fn main() {
    let start = Instant::now();
    let result = parse_args().and_then(|(assets, out, mode)| match mode.as_str() {
        "probe" => harness::run_probe(&out, start),
        "compare" => harness::run_compare(&assets, &out, start),
        "real-window" => harness::run_real_probe(),
        other => Err(format!("未知模式：{other}（可用：probe、compare）")),
    });
    if let Err(error) = result {
        eprintln!("gpui-probe 失败：{error}");
        std::process::exit(1);
    }
}
