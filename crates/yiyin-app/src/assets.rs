//! 宿主素材读取：内置 Logo（`web/public/logo`）与自定义字段 static 素材。
//!
//! 对应渲染管线的 `read_logo` 回调：SVG 为文本；缺失或不可读返回 `None`。

use std::path::PathBuf;

/// 图标/静态素材目录。
#[derive(Debug, Clone)]
pub struct AssetPaths {
    /// 内置 Logo 目录（资源根 `web/public/logo`）。
    pub logos_dir: PathBuf,
    /// 自定义字段素材目录（`<config_dir>/static`）。
    pub static_dir: PathBuf,
}

impl AssetPaths {
    /// 新建素材路径。
    pub fn new(logos_dir: PathBuf, static_dir: PathBuf) -> Self {
        Self {
            logos_dir,
            static_dir,
        }
    }

    fn resolve(&self, reference: &str) -> Option<PathBuf> {
        let trimmed = reference.trim();
        if trimmed.is_empty() {
            return None;
        }
        let raw = trimmed.strip_prefix("file://").unwrap_or(trimmed);
        let path = PathBuf::from(raw);
        if path.is_absolute() && path.is_file() {
            return Some(path);
        }
        if path.is_absolute() {
            let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
            let fallback = self.logos_dir.join(name);
            return fallback.is_file().then_some(fallback);
        }
        let in_static = self.static_dir.join(&path);
        if in_static.is_file() {
            return Some(in_static);
        }
        let in_logos = self.logos_dir.join(&path);
        if in_logos.is_file() {
            return Some(in_logos);
        }
        // 与 `yiyin_cli::task::read_logo_file` 一致：按路径最后一段在 Logo 目录查找。
        let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
        let fallback = self.logos_dir.join(name);
        fallback.is_file().then_some(fallback)
    }

    /// 读取图标文本（SVG）；`file://`、绝对路径、相对 static/logo 路径与纯文件名均可解析。
    pub fn read_logo(&self, reference: &str) -> Option<String> {
        let path = self.resolve(reference)?;
        std::fs::read_to_string(path).ok()
    }

    /// 图标是否存在且可读。
    #[allow(dead_code, reason = "宿主 logo 存在性接口，供诊断与单元测试使用")]
    pub fn logo_exists(&self, reference: &str) -> bool {
        self.read_logo(reference).is_some()
    }

    /// 内置 Logo 文件名列表（按文件名排序，忽略隐藏项）。
    pub fn logo_files(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.logos_dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !name.starts_with('.') && name.to_ascii_lowercase().ends_with(".svg"))
            .collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("yiyin-app-assets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolves_logo_absolute_file_url_relative_and_basename() {
        let root = temp_dir("resolve");
        let logos = root.join("logos");
        let static_dir = root.join("static");
        std::fs::create_dir_all(&logos).unwrap();
        std::fs::create_dir_all(&static_dir).unwrap();
        std::fs::write(logos.join("sony-w.svg"), "<svg width=\"1\" height=\"1\"/>").unwrap();
        let custom = static_dir.join("Model_bImg.svg");
        std::fs::write(&custom, "<svg width=\"2\" height=\"2\"/>").unwrap();
        let assets = AssetPaths::new(logos.clone(), static_dir.clone());
        assert!(assets.read_logo("sony-w.svg").is_some());
        assert!(assets.read_logo("file:///sony-w.svg").is_some());
        assert!(assets.read_logo("file:///missing/absent.svg").is_none());
        assert!(
            assets
                .read_logo(&format!("file://{}", logos.join("sony-w.svg").display()))
                .is_some()
        );
        assert_eq!(
            assets
                .read_logo(&format!("file://{}", custom.display()))
                .unwrap(),
            "<svg width=\"2\" height=\"2\"/>"
        );
        assert_eq!(
            assets.read_logo(&custom.to_string_lossy()).unwrap(),
            "<svg width=\"2\" height=\"2\"/>"
        );
        assert!(assets.read_logo("Model_bImg.svg").is_some());
        assert!(assets.logo_exists("sony-w.svg"));
        assert!(!assets.logo_exists("missing.svg"));
        assert!(assets.read_logo("").is_none());
        assert_eq!(assets.logo_files(), vec!["sony-w.svg".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
