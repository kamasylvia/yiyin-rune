//! 资源/配置/台账路径解析与配置读写（全量配置 + `autoImport` 节点保留未知键）。

use std::fs;
use std::path::{Path, PathBuf};

use framing_core::config::{AutoImportConfig, Config, ConfigPaths, ConfigWarning, parse_config};
use serde_json::{Map, Value};

pub use crate::config_files::{
    copy_static_material, copy_user_font, remove_font_file, save_auto_import, save_config,
};

/// 启动时解析好的路径与配置。
#[derive(Debug)]
pub struct Startup {
    /// 内置字体资源目录（`web/assets/font`，加载 4 个内置字体族）。
    pub fonts_dir: PathBuf,
    /// 用户字体目录（`<config_dir>/font`）。
    pub font_dir: PathBuf,
    /// 自定义字段素材目录（`<config_dir>/static`）。
    pub static_dir: PathBuf,
    /// 品牌图标目录。
    pub logos_dir: PathBuf,
    /// 配置文件路径；无法确定时为 `None`（保存会报错，其它功能可用）。
    pub config_path: Option<PathBuf>,
    /// 与 `yiyin-cli` 共用的台账文件路径。
    pub ledger_path: PathBuf,
    /// 解析后的配置（文件不存在时为默认配置）。
    pub config: Config,
    /// `config.font.map` 中可加载的用户字体（族名 → 绝对路径；缺失文件跳过）。
    pub font_map: Vec<(String, String)>,
    /// 启动时解析配置产生的告警（由界面/日志展示）。
    pub warnings: Vec<ConfigWarning>,
}

fn valid_resources(root: &Path) -> bool {
    root.join("web/assets/font").is_dir() && root.join("web/public/logo").is_dir()
}

/// 按约定顺序解析资源根：`YIYIN_RESOURCES` → 当前目录 → 当前目录上两级 → 可执行文件逐级向上。
pub fn resolve_resources() -> Result<PathBuf, String> {
    if let Some(value) = std::env::var_os("YIYIN_RESOURCES")
        && !value.is_empty()
    {
        let root = PathBuf::from(value);
        if valid_resources(&root) {
            return Ok(root);
        }
        return Err(format!(
            "YIYIN_RESOURCES 指向的目录缺少 web/assets/font 或 web/public/logo：{}",
            root.display()
        ));
    }
    let mut tried: Vec<String> = Vec::new();
    let cwd = std::env::current_dir().map_err(|error| format!("无法读取当前目录：{error}"))?;
    tried.push(cwd.display().to_string());
    if valid_resources(&cwd) {
        return Ok(cwd);
    }
    if let Some(up_two) = cwd.parent().and_then(Path::parent) {
        tried.push(up_two.display().to_string());
        if valid_resources(up_two) {
            return Ok(up_two.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1) {
            if valid_resources(ancestor) {
                return Ok(ancestor.to_path_buf());
            }
        }
        tried.push(format!("{} 的各级父目录", exe.display()));
    }
    Err(format!(
        "找不到壹印资源根（需要 web/assets/font 与 web/public/logo）。已尝试：{}；可用 YIYIN_RESOURCES 指定。",
        tried.join("；")
    ))
}

fn resolve_ledger() -> Result<PathBuf, String> {
    yiyin_inbox::default_ledger_path()
        .ok_or_else(|| "无法确定台账文件位置（请设置 YIYIN_INBOX_DB）".to_string())
}

fn resolve_config_path(ledger_path: &Path) -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("YIYIN_CONFIG")
        && !value.is_empty()
    {
        return Some(PathBuf::from(value));
    }
    ledger_path.parent().map(|dir| dir.join("config.json"))
}

fn config_dir_for(config_path: Option<&Path>, ledger_path: &Path) -> PathBuf {
    if let Some(dir) = config_path.and_then(Path::parent)
        && !dir.as_os_str().is_empty()
    {
        return dir.to_path_buf();
    }
    if let Some(dir) = ledger_path.parent()
        && !dir.as_os_str().is_empty()
    {
        return dir.to_path_buf();
    }
    PathBuf::from(".")
}

fn json_is_object(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|value| value.is_object())
}

fn json_has_truthy_version(text: &str) -> bool {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    match map.get("version") {
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|v| v != 0.0 && !v.is_nan()),
        Some(Value::Bool(flag)) => *flag,
        _ => false,
    }
}

fn map_entries(value: Option<&Value>) -> Option<Vec<(String, String)>> {
    let Value::Object(map) = value? else {
        return None;
    };
    Some(
        map.iter()
            .filter_map(|(key, val)| val.as_str().map(|s| (key.clone(), s.to_string())))
            .filter(|(_, file)| !file.is_empty())
            .collect(),
    )
}

/// 读取启动时的字体映射：配置 JSON 的 `font.map` 优先，缺失时回落 `<config_dir>/font.json`。
fn read_font_map(font_json: &Path, config_text: Option<&str>) -> Vec<(String, String)> {
    if let Some(text) = config_text
        && let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text)
        && let Some(font) = root.get("font")
        && let Some(entries) = map_entries(font.get("map"))
    {
        return entries;
    }
    if let Ok(text) = fs::read_to_string(font_json)
        && let Ok(value) = serde_json::from_str::<Value>(&text)
        && let Some(entries) = map_entries(Some(&value))
    {
        return entries;
    }
    Vec::new()
}

/// 把 `config.font.map` 解析成存在的字体文件绝对路径（缺失文件跳过）。
pub fn resolved_font_map(config: &Config, font_dir: &Path) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    for (family, file) in &config.font.map {
        let raw = PathBuf::from(file);
        let abs = if raw.is_absolute() {
            raw
        } else {
            font_dir.join(raw)
        };
        if abs.is_file() {
            entries.push((family.clone(), abs.to_string_lossy().into_owned()));
        }
    }
    entries
}

/// 解析完整启动上下文：资源目录、配置与台账路径、配置与字体映射。
pub fn startup() -> Result<Startup, String> {
    let resources = resolve_resources()?;
    let fonts_dir = resources.join("web/assets/font");
    let logos_dir = resources.join("web/public/logo");
    let ledger_path = resolve_ledger()?;
    let config_path = resolve_config_path(&ledger_path);
    let config_dir = config_dir_for(config_path.as_deref(), &ledger_path);
    let static_dir = config_dir.join("static");
    let font_dir = config_dir.join("font");
    let font_json = config_dir.join("font.json");
    let default_output = config_dir.join("output");
    let path_string = |path: &Path| path.to_string_lossy().into_owned();
    let raw_text = match config_path.as_deref() {
        Some(path) if path.is_file() => Some(
            fs::read_to_string(path)
                .map_err(|error| format!("读取配置文件失败：{}（{error}）", path.display()))?,
        ),
        _ => None,
    };
    let mut warnings: Vec<ConfigWarning> = Vec::new();
    if let Some(text) = raw_text.as_deref() {
        if !json_is_object(text) {
            warnings.push(ConfigWarning {
                field: "config".to_string(),
                message: "配置文件不是合法 JSON，已回退默认配置".to_string(),
            });
        } else if !json_has_truthy_version(text) {
            warnings.push(ConfigWarning {
                field: "config".to_string(),
                message: "配置文件缺少 version，已回退默认配置".to_string(),
            });
        }
    }
    let initial_map = read_font_map(&font_json, raw_text.as_deref());
    let defaults = Config::default_for(
        "1.7.1",
        ConfigPaths::new(
            &path_string(&config_dir),
            &path_string(&default_output),
            &path_string(&config_dir.join(".cache")),
            &path_string(&static_dir),
            &path_string(&font_json),
            &path_string(&font_dir),
        ),
    );
    let mut defaults = defaults;
    for (family, file) in initial_map {
        defaults.font.map.insert(family, file);
    }
    let (mut config, parsed_warnings) = parse_config(raw_text.as_deref(), &defaults);
    warnings.extend(parsed_warnings);
    if config.output.trim().is_empty() {
        config.output = default_output.to_string_lossy().into_owned();
    }
    for (family, file) in &config.font.map {
        let raw = PathBuf::from(file);
        let abs = if raw.is_absolute() {
            raw
        } else {
            font_dir.join(raw)
        };
        if !abs.is_file() {
            warnings.push(ConfigWarning {
                field: format!("font.map.{family}"),
                message: format!("用户字体文件不存在，已跳过：{}", abs.display()),
            });
        }
    }
    let font_map = resolved_font_map(&config, &font_dir);
    Ok(Startup {
        fonts_dir,
        font_dir,
        static_dir,
        logos_dir,
        config_path,
        ledger_path,
        config,
        font_map,
        warnings: Vec::new(),
    }
    .with_warnings(warnings))
}

impl Startup {
    fn with_warnings(mut self, warnings: Vec<ConfigWarning>) -> Self {
        self.warnings = warnings;
        self
    }
}

pub(crate) fn auto_import_json(auto: &AutoImportConfig) -> Value {
    let mut map = Map::new();
    map.insert("enabled".to_string(), Value::Bool(auto.enabled));
    map.insert("root".to_string(), Value::String(auto.root.clone()));
    map.insert(
        "includes".to_string(),
        Value::Array(auto.includes.iter().cloned().map(Value::String).collect()),
    );
    let since = auto
        .since
        .and_then(serde_json::Number::from_f64)
        .map_or(Value::Null, Value::Number);
    map.insert("since".to_string(), since);
    map.insert(
        "excludes".to_string(),
        Value::Array(auto.excludes.iter().cloned().map(Value::String).collect()),
    );
    Value::Object(map)
}

pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|v| v != 0.0 && !v.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use framing_core::config::parse_config;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("yiyin-app-cfg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn temp_file(name: &str) -> PathBuf {
        temp_dir(name).join("config.json")
    }

    #[test]
    fn save_replaces_only_auto_import_and_preserves_other_keys() {
        let path = temp_file("preserve-auto");
        std::fs::write(
            &path,
            r#"{"version":"1.7.1","output":"/x/out","options":{"radius":4.2,"quality":88},"custom":{"a":1},"autoImport":{"enabled":false,"root":""}}"#,
        )
        .unwrap();
        let auto = AutoImportConfig {
            enabled: true,
            root: "/r".to_string(),
            includes: vec!["TIFF-PC/*.tif".to_string()],
            since: Some(1_700_000_000_000.0),
            excludes: vec!["skip".to_string()],
        };
        save_auto_import(&path, &auto, "1.7.1").unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["version"], "1.7.1");
        assert_eq!(value["output"], "/x/out");
        assert_eq!(value["options"]["radius"], 4.2);
        assert_eq!(value["custom"]["a"], 1);
        assert_eq!(value["autoImport"]["enabled"], true);
        assert_eq!(value["autoImport"]["root"], "/r");
        assert_eq!(value["autoImport"]["includes"][0], "TIFF-PC/*.tif");
        assert_eq!(value["autoImport"]["since"], 1_700_000_000_000.0);
        assert_eq!(value["autoImport"]["excludes"][0], "skip");
        let (config, warnings) = parse_config(
            Some(&std::fs::read_to_string(&path).unwrap()),
            &Config::default(),
        );
        assert!(warnings.is_empty());
        let parsed = config.auto_import.expect("autoImport 应可读回");
        assert_eq!(parsed, auto);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn save_creates_minimal_file_with_version_when_missing() {
        let base = temp_file("create");
        let path = base
            .parent()
            .map(|dir| dir.join("nested/config.json"))
            .unwrap_or(base);
        let auto = AutoImportConfig {
            enabled: false,
            root: "/r".to_string(),
            includes: vec!["*.jpg".to_string()],
            since: None,
            excludes: Vec::new(),
        };
        save_auto_import(&path, &auto, "1.7.1").unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["version"], "1.7.1");
        assert_eq!(value["autoImport"]["enabled"], false);
        assert!(value["autoImport"]["since"].is_null());
        let (config, _) = parse_config(
            Some(&std::fs::read_to_string(&path).unwrap()),
            &Config::default(),
        );
        assert_eq!(
            config.auto_import.unwrap().includes,
            vec!["*.jpg".to_string()]
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn save_refuses_invalid_existing_json() {
        let path = temp_file("invalid");
        std::fs::write(&path, "not json").unwrap();
        assert!(save_auto_import(&path, &AutoImportConfig::default(), "1.7.1").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        assert!(save_config(&path, &Config::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn save_config_replaces_known_nodes_and_preserves_unknown_keys() {
        let dir = temp_dir("save-full");
        let path = dir.join("config.json");
        std::fs::write(
            &path,
            r#"{"version":"1.7.1","customMarker":{"keep":true},"options":{"radius":99,"iot":true},"autoImport":{"enabled":true,"root":"/r","includes":["a"],"since":1,"excludes":[]},"font":{"map":{"Old":"old.ttf"},"extra":1}}"#,
        )
        .unwrap();
        let defaults = Config::default_for(
            "1.7.1",
            ConfigPaths::new(
                &dir.to_string_lossy(),
                "/out",
                "/cache",
                &dir.join("static").to_string_lossy(),
                &dir.join("font.json").to_string_lossy(),
                &dir.join("font").to_string_lossy(),
            ),
        );
        let (mut config, _) =
            parse_config(Some(&std::fs::read_to_string(&path).unwrap()), &defaults);
        config.options.radius = 12.5;
        config.options.iot = false;
        config.output = "/new-out".to_string();
        config.temps[0].name = "改名模板".to_string();
        config.font.map.clear();
        config
            .font
            .map
            .insert("自定义".to_string(), "自定义-abc.ttf".to_string());
        save_config(&path, &config).unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["customMarker"]["keep"], true);
        assert_eq!(value["options"]["radius"], 12.5);
        assert_eq!(value["options"]["iot"], false);
        assert_eq!(value["output"], "/new-out");
        assert_eq!(value["temps"][0]["name"], "改名模板");
        assert_eq!(value["autoImport"]["enabled"], true);
        assert_eq!(value["autoImport"]["root"], "/r");
        assert_eq!(value["font"]["map"]["自定义"], "自定义-abc.ttf");
        assert_eq!(
            value["font"]["dir"],
            dir.join("font").to_string_lossy().as_ref()
        );
        assert_eq!(
            value["staticDir"],
            dir.join("static").to_string_lossy().as_ref()
        );
        let font_json: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("font.json")).unwrap()).unwrap();
        assert_eq!(font_json["自定义"], "自定义-abc.ttf");
        let (reloaded, warnings) =
            parse_config(Some(&std::fs::read_to_string(&path).unwrap()), &defaults);
        assert!(warnings.is_empty());
        assert_eq!(reloaded.options.radius, 12.5);
        assert_eq!(reloaded.temps[0].name, "改名模板");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_config_preserves_existing_auto_import_when_config_has_none() {
        let dir = temp_dir("save-keep-auto");
        let path = dir.join("config.json");
        let original = r#"{"version":"1.7.1","autoImport":{"enabled":false,"root":"/keep","includes":[],"since":null,"excludes":[]},"unknownTop":42}"#;
        std::fs::write(&path, original).unwrap();
        let mut config = Config::default_for(
            "1.7.1",
            ConfigPaths::new(
                &dir.to_string_lossy(),
                "/out",
                "/cache",
                &dir.join("static").to_string_lossy(),
                &dir.join("font.json").to_string_lossy(),
                &dir.join("font").to_string_lossy(),
            ),
        );
        config.auto_import = None;
        save_config(&path, &config).unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["unknownTop"], 42);
        assert_eq!(value["autoImport"]["root"], "/keep");
        assert_eq!(value["autoImport"]["enabled"], false);
        assert!(dir.join("font.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_config_creates_parent_directories() {
        let dir = temp_dir("nested-save");
        let path = dir.join("a/b/config.json");
        let config = Config::default_for(
            "1.7.1",
            ConfigPaths::new(
                &dir.join("a/b").to_string_lossy(),
                "/out",
                "/cache",
                &dir.join("a/b/static").to_string_lossy(),
                &dir.join("a/b/font.json").to_string_lossy(),
                &dir.join("a/b/font").to_string_lossy(),
            ),
        );
        save_config(&path, &config).unwrap();
        let value: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["version"], "1.7.1");
        assert!(dir.join("a/b/font.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_static_material_copies_overwrites_and_sniffs_extensions() {
        let dir = temp_dir("static-copy");
        let static_dir = dir.join("static");
        let svg = dir.join("logo.svg");
        std::fs::write(&svg, "<svg width=\"10\" height=\"10\"></svg>").unwrap();
        let target = copy_static_material(&static_dir, "customField1", "bImg", &svg).unwrap();
        let expected = static_dir.join("customField1_bImg.svg");
        assert_eq!(PathBuf::from(&target), expected);
        assert_eq!(
            std::fs::read_to_string(&expected).unwrap(),
            "<svg width=\"10\" height=\"10\"></svg>"
        );
        let updated = dir.join("更新.图片");
        std::fs::write(&updated, b"<svg viewBox=\"0 0 2 2\"></svg>").unwrap();
        let target2 = copy_static_material(&static_dir, "customField1", "bImg", &updated).unwrap();
        assert_eq!(target2, expected.to_string_lossy());
        assert!(
            std::fs::read_to_string(&expected)
                .unwrap()
                .contains("viewBox")
        );
        let missing = copy_static_material(&static_dir, "k", "wImg", &dir.join("missing.svg"));
        assert!(missing.unwrap_err().contains("图片文件不存在"));
        let bad = dir.join("bad.bin");
        std::fs::write(&bad, b"not an image").unwrap();
        assert!(
            copy_static_material(&static_dir, "k", "wImg", &bad)
                .unwrap_err()
                .contains("不支持的图片格式")
        );
        let leftover: Vec<_> = std::fs::read_dir(&static_dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftover.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_user_font_and_remove_file() {
        let dir = temp_dir("font-copy");
        let font_dir = dir.join("font");
        let source = dir.join("MyFont.ttf");
        std::fs::write(&source, b"fake font bytes").unwrap();
        let name = copy_user_font(&font_dir, "自定义字体", &source).unwrap();
        assert!(name.starts_with("自定义字体-"));
        assert!(name.ends_with(".ttf"));
        let copied = font_dir.join(&name);
        assert!(copied.is_file());
        let again = copy_user_font(&font_dir, "自定义字体", &source).unwrap();
        assert_eq!(name, again);
        remove_font_file(&font_dir, &name).unwrap();
        assert!(!copied.exists());
        remove_font_file(&font_dir, &name).unwrap();
        let missing = dir.join("missing.ttf");
        assert!(copy_user_font(&font_dir, "x", &missing).is_err());
        let bad = dir.join("bad.woff");
        std::fs::write(&bad, b"x").unwrap();
        assert!(copy_user_font(&font_dir, "x", &bad).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_font_file_refuses_paths_outside_font_dir() {
        let dir = temp_dir("font-escape");
        let font_dir = dir.join("font");
        std::fs::create_dir_all(&font_dir).unwrap();
        let outside = dir.join("outside.ttf");
        std::fs::write(&outside, b"keep").unwrap();
        let absolute = outside.to_string_lossy().into_owned();
        assert!(remove_font_file(&font_dir, &absolute).is_err());
        assert!(remove_font_file(&font_dir, "../outside.ttf").is_err());
        assert!(remove_font_file(&font_dir, "sub/outside.ttf").is_err());
        assert!(outside.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_font_map_prefers_config_then_font_json() {
        let dir = temp_dir("font-map-read");
        let font_json = dir.join("font.json");
        std::fs::write(&font_json, r#"{"JSON字体":"j.ttf"}"#).unwrap();
        let from_json = read_font_map(&font_json, None);
        assert_eq!(
            from_json,
            vec![("JSON字体".to_string(), "j.ttf".to_string())]
        );
        let cfg = r#"{"version":"1.7.1","font":{"map":{"配置字体":"c.ttf"}}}"#;
        let from_cfg = read_font_map(&font_json, Some(cfg));
        assert_eq!(
            from_cfg,
            vec![("配置字体".to_string(), "c.ttf".to_string())]
        );
        let empty_cfg = r#"{"version":"1.7.1","font":{"map":{}}}"#;
        assert!(read_font_map(&font_json, Some(empty_cfg)).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
