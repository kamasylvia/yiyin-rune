//! 共享字体簿缓存：首次渲染时加载内置字体、系统 PingFang SC 与用户字体；
//! 字体映射变化时失效重建（共享锁 + 不入线程，避免重建进程）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use framing_core::font::{FontBook, SystemFonts};

struct FontState {
    extra: Vec<(String, String)>,
    loaded: Option<Result<Arc<FontBook>, String>>,
}

/// 线程安全的字体簿缓存。
pub struct Fonts {
    dir: PathBuf,
    inner: Mutex<FontState>,
}

impl Fonts {
    /// 新建懒加载字体缓存（`dir` 为资源内置字体目录，`extra` 为用户字体族→绝对路径）。
    pub fn new(dir: PathBuf, extra: Vec<(String, String)>) -> Self {
        Self {
            dir,
            inner: Mutex::new(FontState {
                extra,
                loaded: None,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FontState> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn build(&self, extra: &[(String, String)]) -> Result<Arc<FontBook>, String> {
        let mut book = FontBook::load(&self.dir, &SystemFonts::scan());
        for (family, path) in extra {
            let file = Path::new(path);
            if !file.is_file() {
                continue;
            }
            // 损坏/不支持的字体文件跳过，避免单个用户字体阻断全部导出。
            let _ = book.add_font(family, file);
        }
        Ok(Arc::new(book))
    }

    /// 取得当前字体簿（首次调用时加载并缓存）。
    pub fn get(&self) -> Result<Arc<FontBook>, String> {
        let mut state = self.lock();
        if let Some(loaded) = &state.loaded {
            return loaded.clone();
        }
        let loaded = self.build(&state.extra);
        state.loaded = Some(loaded.clone());
        loaded
    }

    /// 更新用户字体映射；映射变化时使缓存失效，下次渲染重建字体簿。
    pub fn set_user_fonts(&self, extra: Vec<(String, String)>) {
        let mut state = self.lock();
        if state.extra != extra {
            state.extra = extra;
            state.loaded = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_loads_and_invalidates_on_font_change() {
        let dir =
            std::env::temp_dir().join(format!("yiyin-app-fonts-empty-{}", std::process::id()));
        let fonts = Fonts::new(
            dir,
            vec![("Missing".to_string(), "/nonexistent/font.ttf".to_string())],
        );
        let first = fonts.get().expect("空字体簿应可构建");
        let second = fonts.get().expect("缓存应可复用");
        assert!(Arc::ptr_eq(&first, &second));
        fonts.set_user_fonts(vec![(
            "Missing".to_string(),
            "/nonexistent/font.ttf".to_string(),
        )]);
        let same = fonts.get().expect("相同映射不应失效");
        assert!(Arc::ptr_eq(&first, &same));
        fonts.set_user_fonts(vec![]);
        let rebuilt = fonts.get().expect("变化后应重建");
        assert!(!Arc::ptr_eq(&first, &rebuilt));
    }
}
