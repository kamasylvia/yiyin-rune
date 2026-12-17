# R0 — 核心 crate 改名：`yiyin-core` 换成 `framing-core`

## 背景

用户 2026-12-18 定了两件事：转写出来的核心要能被别的项目复用（例子是 darktamer 的 framing 模块与 Lap 分叉计划添加的 framing 模块）；核心的 crate 名定为 `framing-core`，代码里是 `framing_core`（`.work/rust-migration/PLAN.md` §2.1）。本任务只做改名，**不改任何行为**。

三个名字里只改一个：

- `yiyin-core` 改成 `framing-core`，目录 `crates/yiyin-core/` 改成 `crates/framing-core/`。
- `yiyin-cli` 不改（它是产品的命令行入口，工具脚本与文档到处引用它的二进制名）。
- `yiyin-platform` 不改（它是只给 macOS 用的平台层，后面的任务 T6x 会让它退役）。

波及面是评审人数过的（2026-12-18）：`crates/` 下 64 个文件 249 处；根 `Cargo.toml` 第 12 行；P1 的两个桥接 crate 按路径依赖核心，也各有一处路径依赖、一处 `use`（`rust/object-rs/` 与 `rust/translate-rs/` 下的 `Cargo.toml`、`Cargo.lock`、`src/port.rs`）。仓库里别的地方没有引用这两个串（CI 工作流、`deny.toml`、`probes/`、其余的桥接 crate 都核过）。`.work/rust-migration/tools/` 下有 11 个评审脚本写着 `crates/yiyin-core` 的路径，**那是评审人的工具，你不要动**，评审人自己改。

## 要做的四件事

### 1. 目录改名

`mv crates/yiyin-core crates/framing-core`。`crates/` 没有入 git，不要用 `git mv`。

### 2. 纯机械替换

在 `crates/` 下的全部文件、根 `Cargo.toml`、`rust/object-rs/` 与 `rust/translate-rs/` 下的 `Cargo.toml`、`Cargo.lock`、`src/` 里的源码，做两个精确的替换：

- `yiyin_core` 换成 `framing_core`
- `yiyin-core` 换成 `framing-core`

只替换这两个串。`yiyin`、`yiyin-cli`、`yiyin-platform`、`yiyin_core` 之外的任何写法都不许动。字符串、注释、文档测试、路径，一律照换。

评审人在派遣前拍了快照（`runs/R0-rename-before.txt`）：对上面范围内的每个文件做了同样两个替换之后的 sha256，按新路径登记。评审时逐个比，**除了第 4 条的 `lib.rs` 文档，任何与「预期替换」不同的内容都算越界**。

### 3. 三份 `Cargo.lock`

包名变了，根 `Cargo.lock` 与两个桥接 crate 的 `Cargo.lock` 都要跟着变。做法：先在仓库根跑 `cargo metadata --format-version 1 > /dev/null`（**不带 `--locked`**），Cargo 只会把包名改掉；再到 `rust/object-rs/` 与 `rust/translate-rs/` 里各跑一次同样的命令。**不要跑 `cargo update`，也不要删掉 `Cargo.lock` 重新生成**——那会把别的依赖也升上去。预期：根 `Cargo.lock` 的差异只有 `yiyin-core` 变成 `framing-core` 的那几行，版本号与校验和都不变。

### 4. `lib.rs` 的 crate 文档

`crates/framing-core/src/lib.rs` 开头的 `//!` 文档重写成中文散文。现在写的是「yiyin 核心库」，要改成说明它是「印框核心」：给照片加相框的纯函数库，自己不碰文件系统、不开线程；现在有的部分是配置与字段模型、模板展开、EXIF 解析与格式化、字体簿与文字的测量、分段、排版、光栅；合成与编码还没做（T7、T8），**不要写成已经有**；调用它的宿主有 `yiyin-cli`，之后还有原生 GUI 与 Lap 分叉，别的项目也可以直接依赖它。`pub mod` 那几行、`pub use error::Error;`、`#![forbid(unsafe_code)]` 与 `#![deny(missing_docs)]` 一个字符都不改。这是全任务唯一允许有替换之外内容改动的地方。

## 硬约束

1. 只改第 1 到 4 条列出的文件，以及 `.work/rust-migration/tasks/R0/` 下的报告与你自己的日志。不动 `.work/rust-migration/tools/`、`probes/`、`electron/`、`web/`、`scripts/`、`package.json`、`.gitignore`、`static/`、`deny.toml`、`clippy.toml`、`rust/` 下其余的桥接 crate。发现范围外的问题只记录到报告。**不要往 `runs/` 下写任何文件。**
2. 不新增、不删除任何文件与测试，不改任何函数、类型、常量的名字，不改测试的期望值。
3. `framing-core` 保持 `#![forbid(unsafe_code)]`。无生产 `.unwrap()` / `.expect()`。单文件硬上限 600 行。
4. 不要执行任何 git 提交或推送。一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。
5. Python 一律 `uv run python3`。

## 验收清单

1. `crates/` 下没有 `yiyin-core` 目录了；`grep -rn -F -e yiyin_core -e yiyin-core crates rust/object-rs rust/translate-rs Cargo.toml Cargo.lock` 一行输出都没有（桥接目录里的 `*.node` 是编译产物，不计）。
2. 仓库根 `cargo build --locked` 成功。
3. `cargo nextest run --all-targets` 通过，测试数仍是 **187 个**；`cargo test --doc` 通过（文档测试里的 `use framing_core::…` 也要跟着换）。
4. clippy（`cargo clippy --all-targets --all-features --locked -- -D warnings`）、`cargo fmt --all -- --check`、`cargo deny check`、`cargo machete` 都干净。这六项（构建、nextest、doctest、clippy、fmt、deny、machete）收尾前你自己必须跑过，退出码写进报告。
5. 根 `Cargo.lock` 相对开工前的差异只有包名那几行，版本号与校验和都不变。做法：做第 3 条之前先 `cp Cargo.lock /tmp/R0-Cargo.lock.before`，做完之后 `diff /tmp/R0-Cargo.lock.before Cargo.lock | grep -c '^[<>]'`，把这个行数与差异本身写进报告。
6. 在 `rust/object-rs/` 与 `rust/translate-rs/` 里各跑一次 `cargo metadata --format-version 1 --locked > /dev/null`，退出码都是 0。
7. `cargo run --release --locked --bin yiyin-cli -- --help` 退出码 0，列出的子命令与改名前相同。
8. `git status --short` 里没有遗留文件被改（与开工前对比）。

## 实施报告

`.work/rust-migration/tasks/R0/omp-report.md`，用中文。**实现一完成就先写完报告**（第 1 到 4 条各做了什么、替换了多少处、`lib.rs` 的新文档原文），然后才跑验证，把验收清单八条逐条的结果与数字补进去。你的日志放 `.work/rust-migration/tasks/R0/`。最后一条消息把完整报告一次性输出。

顺序与时限：按 1、2、3、4 的编号做。时限 90 分钟。这是个小任务，别在验证之外花时间：门槛六项里 nextest 与覆盖率构建最慢，先写报告再跑它们。
