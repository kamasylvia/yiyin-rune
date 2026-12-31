//! 配置文件与素材的原子写入：全量配置（保留未知键/autoImport）、`font.json`、static 素材、用户字体。

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use framing_core::config::{AutoImportConfig, Config};
use serde_json::{Map, Value};

use crate::config_store::{auto_import_json, truthy};
use crate::settings_model::{
    detect_image_ext, font_ext_allowed, image_ext_of, material_file_name, safe_material_key,
};

static COPY_COUNTER: AtomicU64 = AtomicU64::new(0);

fn read_base_object(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read_to_string(path) {
        Ok(text) => {
            let value: Value = serde_json::from_str(&text)
                .map_err(|error| format!("配置文件不是合法 JSON：{}（{error}）", path.display()))?;
            match value {
                Value::Object(map) => Ok(map),
                _ => Err(format!("配置文件顶层不是 JSON 对象：{}", path.display())),
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(format!("读取配置文件失败：{}（{error}）", path.display())),
    }
}

fn write_json_atomic(path: &Path, value: &Value, what: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("创建{what}目录失败：{}（{error}）", parent.display()))?;
    }
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("序列化{what}失败：{error}"))?;
    text.push('\n');
    yiyin_cli::task::write_file_atomic(path, text.as_bytes())
        .map_err(|error| format!("写入{what}失败：{}（{error}）", path.display()))
}

/// 把 `autoImport` 写进配置文件：只替换这个顶层键，其它键与 `version` 原样保留。
///
/// 文件不存在时创建最小对象（`version` + `autoImport`），父目录按需创建；写入走原子改名。
pub fn save_auto_import(
    path: &Path,
    auto: &AutoImportConfig,
    fallback_version: &str,
) -> Result<(), String> {
    let mut map = read_base_object(path)?;
    if !map.get("version").is_some_and(truthy) {
        let version = if fallback_version.trim().is_empty() {
            "1.7.1"
        } else {
            fallback_version
        };
        map.insert("version".to_string(), Value::String(version.to_string()));
    }
    map.insert("autoImport".to_string(), auto_import_json(auto));
    write_json_atomic(path, &Value::Object(map), "配置")
}

/// 全量保存配置：以原文件对象为底替换已知节点，保留未知顶层键与未设置的 `autoImport`。
///
/// `font.map` 同时写入 `<config_dir>/font.json`（`config.font.path`）；写入均为原子改名。
pub fn save_config(path: &Path, config: &Config) -> Result<(), String> {
    let mut base = read_base_object(path)?;
    let Value::Object(serialized) = config.to_json_value() else {
        return Err("配置序列化结果不是 JSON 对象".to_string());
    };
    for (key, value) in serialized {
        base.insert(key, value);
    }
    if !base.get("version").is_some_and(truthy) {
        let version = if config.version.trim().is_empty() {
            "1.7.1"
        } else {
            config.version.as_str()
        };
        base.insert("version".to_string(), Value::String(version.to_string()));
    }
    write_json_atomic(path, &Value::Object(base), "配置")?;
    let font_json = if config.font.path.trim().is_empty() {
        path.parent()
            .map_or_else(|| PathBuf::from("font.json"), |dir| dir.join("font.json"))
    } else {
        PathBuf::from(config.font.path.trim())
    };
    let mut map = Map::new();
    for (family, file) in &config.font.map {
        map.insert(family.clone(), Value::String(file.clone()));
    }
    write_json_atomic(&font_json, &Value::Object(map), "字体映射")
}

fn copy_atomic(source: &Path, target: &Path, what: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = target
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let counter = COPY_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(".{name}.{}.{counter}.tmp", std::process::id()));
    if let Err(error) = fs::copy(source, &temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("复制{what}失败：{}（{error}）", source.display()));
    }
    if let Err(error) = fs::rename(&temporary, target) {
        if target.exists() && fs::remove_file(target).is_ok() {
            if let Err(retry) = fs::rename(&temporary, target) {
                let _ = fs::remove_file(&temporary);
                return Err(format!("保存{what}失败：{}（{retry}）", target.display()));
            }
        } else {
            let _ = fs::remove_file(&temporary);
            return Err(format!("保存{what}失败：{}（{error}）", target.display()));
        }
    }
    Ok(())
}

/// 把字段图片素材复制到 `<static_dir>/<key>_<kind>.<ext>`（同名覆盖），返回最终绝对路径。
pub fn copy_static_material(
    static_dir: &Path,
    key: &str,
    kind: &str,
    source: &Path,
) -> Result<String, String> {
    if !source.is_file() {
        return Err(format!("图片文件不存在：{}", source.display()));
    }
    let source_text = source.to_string_lossy();
    let ext = match image_ext_of(&source_text) {
        Some(ext) => ext,
        None => {
            let mut head = [0u8; 1024];
            let mut file = fs::File::open(source)
                .map_err(|error| format!("读取图片失败：{}（{error}）", source.display()))?;
            let read = file
                .read(&mut head)
                .map_err(|error| format!("读取图片失败：{}（{error}）", source.display()))?;
            detect_image_ext(&head[..read])
                .ok_or_else(|| format!("不支持的图片格式：{}", source.display()))?
                .to_string()
        }
    };
    fs::create_dir_all(static_dir)
        .map_err(|error| format!("创建素材目录失败：{}（{error}）", static_dir.display()))?;
    let name = material_file_name(key, kind, &ext);
    let target = static_dir.join(name);
    copy_atomic(source, &target, "图片素材")?;
    Ok(target.to_string_lossy().into_owned())
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 把用户字体文件复制到 `<font_dir>/<name>-<hash>.<ext>`，返回记录到 `font.map` 的文件名。
pub fn copy_user_font(font_dir: &Path, name: &str, source: &Path) -> Result<String, String> {
    if !source.is_file() {
        return Err("字体文件不存在".to_string());
    }
    let source_text = source.to_string_lossy();
    let ext = source_text
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|ext| font_ext_allowed(ext))
        .ok_or_else(|| "仅支持 .ttf/.otf/.ttc 字体文件".to_string())?;
    fs::create_dir_all(font_dir)
        .map_err(|error| format!("创建字体目录失败：{}（{error}）", font_dir.display()))?;
    let hash = fnv1a64(source_text.as_bytes());
    let safe_name = safe_material_key(name);
    let file_name = format!("{safe_name}-{hash:016x}.{ext}");
    copy_atomic(source, &font_dir.join(&file_name), "字体文件")?;
    Ok(file_name)
}

/// 删除 `<font_dir>/<file>`；文件已不存在视为成功。
/// 只接受字体目录内的单个文件名，拒绝绝对路径与 `..`，避免配置里的路径删到目录外。
pub fn remove_font_file(font_dir: &Path, file: &str) -> Result<(), String> {
    let mut components = Path::new(file).components();
    let Some(std::path::Component::Normal(name)) = components.next() else {
        return Err(format!("拒绝删除字体目录之外的文件：{file}"));
    };
    if components.next().is_some() {
        return Err(format!("拒绝删除字体目录之外的文件：{file}"));
    }
    let path = font_dir.join(name);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("删除字体文件失败：{}（{error}）", path.display())),
    }
}
