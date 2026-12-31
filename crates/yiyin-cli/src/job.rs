//! 任务文件解析、配置合并、字体加载与输出命名。

use std::path::{Path, PathBuf};

use framing_core::config::{Config, ConfigPaths, OutputConflict};
use framing_core::error::Error;
use framing_core::font::{FontBook, SystemFonts};
use framing_core::naming::{format_ext, output_file_name, output_target_name};
use serde_json::Value;
use yiyin_cli::task::input_stem;

use super::data_error;

/// 从任务文件解析出的运行参数。
pub(crate) struct Job {
    /// 合并任务配置并写入运行路径后的生效配置。
    pub(crate) config: Config,
    /// 输入图片路径（保持任务文件中的顺序）。
    pub(crate) inputs: Vec<PathBuf>,
    /// 输出根目录。
    pub(crate) out_dir: PathBuf,
    /// 加载好的字体簿（内置字体目录 + `fontMap`）。
    pub(crate) book: FontBook,
}

/// 读取并解析任务文件；`out_override`（`--out`）覆盖任务文件里的 `outDir`。
///
/// 任务文件的 `config` 按遗留 harness 口径应用：`options` 浅合并到默认值上，
/// `tempFields`、`customTempFields`、`temps` 给了数组就整体替换，`fontMap`（或
/// `config.font.map`）是字体名到字体文件路径的映射，`staticDir` 覆盖静态资源目录。
pub(crate) fn load_job(
    job_path: &Path,
    out_override: Option<&Path>,
    fonts_dir: &Path,
) -> Result<Job, Error> {
    let text = std::fs::read_to_string(job_path)?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| data_error(format!("任务文件不是合法 JSON：{error}")))?;
    let object = value
        .as_object()
        .ok_or_else(|| data_error("任务文件不是 JSON 对象"))?;
    let raw_inputs = object
        .get("inputs")
        .and_then(Value::as_array)
        .ok_or_else(|| data_error("任务文件缺少 inputs 数组"))?;
    let mut inputs = Vec::with_capacity(raw_inputs.len());
    for item in raw_inputs {
        let path = item
            .as_str()
            .ok_or_else(|| data_error("任务文件 inputs 含非字符串项"))?;
        inputs.push(PathBuf::from(path));
    }
    let out_dir = match out_override {
        Some(path) => path.to_path_buf(),
        None => object
            .get("outDir")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .ok_or_else(|| data_error("任务文件缺少 outDir，且命令行未给 --out"))?,
    };

    let job_config = object
        .get("config")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut base = Config::default_for("1.7.1", ConfigPaths::default()).to_json_value();
    merge_job_config(&mut base, &job_config)?;
    let (mut config, _warnings) = Config::from_value(&base);

    config.output = out_dir.join("output").to_string_lossy().into_owned();
    config.cache_dir = out_dir.join(".cache").to_string_lossy().into_owned();
    config.font.dir = fonts_dir.to_string_lossy().into_owned();

    let mut book = FontBook::load(fonts_dir, &SystemFonts::scan());
    for (family, path) in &config.font.map {
        book.add_font(family, Path::new(path))?;
    }
    Ok(Job {
        config,
        inputs,
        out_dir,
        book,
    })
}

/// 按遗留 harness 的 `applyJobConfig` 把任务配置合并进默认配置的 JSON 形状。
fn merge_job_config(
    base: &mut Value,
    job_config: &serde_json::Map<String, Value>,
) -> Result<(), Error> {
    if let Some(options) = job_config.get("options").and_then(Value::as_object)
        && let Some(base_options) = base.get_mut("options").and_then(Value::as_object_mut)
    {
        for (key, value) in options {
            base_options.insert(key.clone(), value.clone());
        }
    }
    for key in ["tempFields", "customTempFields", "temps"] {
        if let Some(value) = job_config.get(key)
            && value.is_array()
        {
            set_field(base, key, value.clone());
        }
    }
    let font_map = job_config
        .get("fontMap")
        .or_else(|| job_config.get("font").and_then(|font| font.get("map")));
    if let Some(Value::Object(entries)) = font_map
        && let Some(font) = base.get_mut("font").and_then(Value::as_object_mut)
    {
        font.insert("map".to_string(), Value::Object(entries.clone()));
    }
    if let Some(static_dir) = job_config.get("staticDir").and_then(Value::as_str) {
        set_field(base, "staticDir", Value::String(static_dir.to_string()));
    }
    Ok(())
}

fn set_field(base: &mut Value, key: &str, value: Value) {
    if let Some(object) = base.as_object_mut() {
        object.insert(key.to_string(), value);
    }
}

/// 检查同名输入（去扩展名后相同）并在输出目录里顺序预分配不重名的成品文件名。
///
/// 返回的每个文件名与 `inputs` 一一对应；预分配在启动工作线程前完成，因此不同
/// `--jobs` 得到相同的命名与逐字节相同的产物。
pub(crate) fn prepare_output_names(
    inputs: &[PathBuf],
    config: &Config,
    output_dir: &Path,
) -> Result<Vec<String>, Error> {
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for input in inputs {
        let stem = input_stem(input);
        if !seen.insert(stem.clone()) {
            return Err(data_error(format!(
                "输入文件名冲突（去扩展名后同名）：{stem}"
            )));
        }
    }
    let ext = format_ext(Some(config.options.output_format.as_str()));
    let mut existing: Vec<String> = Vec::new();
    if output_dir.is_dir() {
        for entry in std::fs::read_dir(output_dir)? {
            let entry = entry?;
            existing.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    existing.sort();
    let conflict = config.options.output_conflict;
    let mut names = Vec::with_capacity(inputs.len());
    for input in inputs {
        let file_name = input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = match conflict {
            OutputConflict::Rename => output_file_name(&existing, &file_name, ext),
            OutputConflict::Skip | OutputConflict::Overwrite => output_target_name(&file_name, ext),
        };
        existing.push(name.clone());
        names.push(name);
    }
    Ok(names)
}
