//! `yiyin-cli` 的库入口：供二进制与集成测试复用单文件任务处理与 panic 隔离。
//!
//! 命令行入口在 `main.rs`；本库只导出 [`task`] 模块，不包含命令行解析或线程池。

#![forbid(unsafe_code)]

pub mod task;
