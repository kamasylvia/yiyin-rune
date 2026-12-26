#![allow(dead_code, reason = "共享测试辅助函数由各测试目标按需取用")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// 测试临时目录：唯一名，离开作用域时删除。
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let unique = format!(
            "yiyin-inbox-{tag}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&path).expect("创建临时目录");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录");
    }
    std::fs::write(path, content).expect("写临时文件");
}

pub fn set_mtime(path: &Path, millis: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("打开文件改时间");
    file.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(millis))
        .expect("设置修改时间");
}
