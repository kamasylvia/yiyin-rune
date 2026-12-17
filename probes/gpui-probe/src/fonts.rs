//! 运行时按文件路径加载探针用的两款自定义字体，并解析实际注册的字体族名。

use std::borrow::Cow;
use std::path::PathBuf;

use gpui_kit::{SharedString, TextSystem};

/// 运行时加载的两款自定义字体及实测族名。
#[derive(Clone, Debug)]
pub struct FontSetup {
    /// `web/assets/font/春风楷.ttf` 实际注册到的字体族名。
    pub chunfeng: SharedString,
    /// `web/assets/font/FrederickatheGreat.ttf` 实际注册到的字体族名。
    pub fredericka: SharedString,
    /// 供界面显示与报告使用的说明文字。
    pub note: String,
}

/// 在仓库根、`probes/gpui-probe/` 及其父目录三种当前目录下查找字体文件。
fn locate(file_name: &str) -> Option<PathBuf> {
    [
        format!("web/assets/font/{file_name}"),
        format!("../../web/assets/font/{file_name}"),
        format!("../../../web/assets/font/{file_name}"),
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|path| path.is_file())
}

/// 从候选族名里挑出字体系统实际认识的那一个；都不可用时退回首选名。
fn pick_family(names: &[String], candidates: &[&str]) -> String {
    for candidate in candidates {
        if names.iter().any(|name| name == candidate) {
            return (*candidate).to_owned();
        }
    }
    candidates
        .first()
        .map(|name| (*name).to_owned())
        .unwrap_or_default()
}

/// 加载一款字体并把字节交给 `TextSystem::add_fonts`。
fn load_one(text_system: &TextSystem, file_name: &str) -> (Option<String>, Option<String>) {
    let Some(path) = locate(file_name) else {
        return (None, None);
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("读取字体 {} 失败：{error}", path.display());
            return (None, Some(path.display().to_string()));
        }
    };
    if let Err(error) = text_system.add_fonts(vec![Cow::Owned(bytes)]) {
        eprintln!("注册字体 {} 失败：{error}", path.display());
    }
    (Some(path.display().to_string()), None)
}

/// 加载春风楷与 Fredericka the Great，返回界面可直接使用的实际族名。
pub fn load_fonts(text_system: &TextSystem) -> FontSetup {
    let (chunfeng_path_opt, _) = load_one(text_system, "春风楷.ttf");
    let (fredericka_path_opt, _) = load_one(text_system, "FrederickatheGreat.ttf");
    let names = text_system.all_font_names();

    // 把相关字体族打印到 stderr，方便报告核对字体系统实际认到的名字。
    for name in &names {
        let lower = name.to_lowercase();
        if lower.contains("slide")
            || lower.contains("fred")
            || name.contains("春风")
            || name.contains("演示")
        {
            eprintln!("[fonts] 已注册字体族：{name}");
        }
    }

    let chunfeng = pick_family(&names, &["Slidechunfeng", "演示春风楷", "春风楷"]);
    let fredericka = pick_family(&names, &["Fredericka the Great", "FrederickatheGreat"]);
    let chunfeng_path = chunfeng_path_opt
        .clone()
        .unwrap_or_else(|| "web/assets/font/春风楷.ttf（未找到）".to_owned());
    let fredericka_path = fredericka_path_opt
        .clone()
        .unwrap_or_else(|| "web/assets/font/FrederickatheGreat.ttf（未找到）".to_owned());

    let note = format!(
        "字体：{chunfeng_path} → 字体族 \"{chunfeng}\"；{fredericka_path} → 字体族 \"{fredericka}\""
    );

    FontSetup {
        chunfeng: SharedString::from(chunfeng),
        fredericka: SharedString::from(fredericka),
        note,
    }
}
