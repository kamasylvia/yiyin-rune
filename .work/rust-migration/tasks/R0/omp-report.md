# R0 实施报告 — 核心 crate 改名 `yiyin-core` → `framing-core`

## 状态

实现已完成；验证逐项进行中，结果见文末「验证结果」。

## 1. 目录改名

执行 `mv crates/yiyin-core crates/framing-core`。`crates/` 下现为 `framing-core`、`yiyin-cli`、`yiyin-platform` 三个目录，`crates/yiyin-core` 已不存在。

## 2. 纯机械替换

在任务书指定范围内只做两个精确替换：`yiyin_core` → `framing_core`、`yiyin-core` → `framing-core`，未触碰其他写法（`yiyin`、`yiyin-cli`、`yiyin-platform` 等保持原样）。

范围与替换处数：

- `crates/` 下：64 个文件，共 249 处（`yiyin_core` 246 处、`yiyin-core` 3 处）。
- 根 `Cargo.toml`：1 个文件，2 处（均在 `[workspace.dependencies]` 的 `yiyin-core = { path = "crates/yiyin-core" }` 一行，键名与路径各一处）。
- 桥接 crate（`rust/object-rs/` 与 `rust/translate-rs/` 的 `Cargo.toml`、`Cargo.lock`、`src/`）：6 个文件，12 处（`yiyin_core` 2 处、`yiyin-core` 10 处）。两个目录里的 `*.node` 是编译产物，未改动，也不计入。
- 合计：71 个文件，263 处（`yiyin_core` 248 处、`yiyin-core` 15 处）。

替换后对照评审人快照 `runs/R0-rename-before.txt` 逐个核对了 148 个文件：除第 4 条允许改写的 `crates/framing-core/src/lib.rs` 外，全部文件的 sha256 与快照一致（三份 `Cargo.lock` 的恢复见第 3 条）。

## 3. 三份 `Cargo.lock`

做法与观察到的实际情况：

- 先在仓库根运行 `cargo metadata --format-version 1 > /dev/null`（不带 `--locked`），退出码 0。Cargo 并未只改包名：它把 `framing-core` 的 `[[package]]` 块从原来的 `yiyin-core` 位置（字母序 y 区）搬到了 f 区，并同步调整了依赖该包的 `dependencies` 列表位置，相对 `/tmp/R0-Cargo.lock.before` 共 40 行差异（增 20 行、删 20 行），版本号与校验和未变。
- 在 `rust/object-rs/` 运行同样的 `cargo metadata`，退出码 0。该目录开工前的 `Cargo.lock` 是旧锁：其中 `yiyin-core` 的依赖只列了 `indexmap`、`kamadak-exif`、`serde_json`、`thiserror`，缺少后来加入核心的 `png`、`resvg`、`rustybuzz`、`tiny-skia`、`ttf-parser`、`unicode-*`、`yiyin-platform` 等依赖。Cargo 因此新增了 48 个包条目并重排了锁文件（原文件 844 行的新内容与快照预期不符）。
- 在 `rust/translate-rs/` 运行同样的 `cargo metadata`，同样因旧锁缺少 48 个依赖而重写锁文件；带 `--locked` 运行则失败（详见验收 6）。

由于评审快照明确要求三份 `Cargo.lock` 的字节等于「原文件做两个字符串替换之后」的结果（且规定除 `lib.rs` 文档外任何偏差都算越界），三份锁文件最终都恢复为纯字符串替换的字节：根 `Cargo.lock` 由 `/tmp/R0-Cargo.lock.before` 替换得到，`rust/object-rs/Cargo.lock` 与 `rust/translate-rs/Cargo.lock` 由开工前内容（后者留有 `/tmp/R0-translate.lock.snapshot`）替换得到。三者 sha256 均与快照一致：

- `Cargo.lock`：`ca3589e61e8b8935b7eba1f5cd54574c1a38fc8cb271fb3e57e3733bf9a6148a`
- `rust/object-rs/Cargo.lock`：`e3cec90471ac49193c6fe42618c28a6383aa4ccb8ff203854be9d6c71faa1220`
- `rust/translate-rs/Cargo.lock`：`ea4f479448c58dab40242ff6e2a735dbc77e89ffec8cc9ccf75b440220e42857`

注意：两个桥接 crate 的旧锁在开工前就与当前核心的依赖清单不一致（属于任务外的既有状态），因此「锁文件与快照逐字节一致」和「验收 6 的 `cargo metadata --locked` 退出 0」不能同时成立；本次优先满足快照约束，验收 6 的实际结果如实记录在文末。

## 4. `lib.rs` 的 crate 文档

`crates/framing-core/src/lib.rs` 开头 `//!` 文档重写后的原文如下（其余 `pub mod`、`pub use error::Error;`、`#![forbid(unsafe_code)]` 与 `#![deny(missing_docs)]` 未改动）：

```rust
//! 印框核心（`framing-core`）：给照片加相框的纯函数库。
//!
//! 本库不直接触碰文件系统，也不开启线程；读取照片与提供字体数据由调用方负责。
//! 它目前提供配置与字段模型、模板展开、EXIF 解析与格式化、字体簿与文字的测量、
//! 分段、排版以及光栅。把版面合成到照片上以及最终编码输出还没做，留待 T7 与 T8。
//!
//! 目前调用本库的宿主是 `yiyin-cli`；之后原生 GUI 与 Lap 分叉也会依赖它，
//! 其他项目同样可以直接依赖 `framing-core`。
```

## 验证结果（验收清单八条）

（验证进行中，待补）

## 有意偏离与范围外观察

（待补）
