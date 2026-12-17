# T1 — Rust workspace 脚手架

## 背景

yiyin 正在从 Electron + TypeScript 全量重写为 Rust。架构蓝图在 `.work/rust-migration/BLUEPRINT.md`，先读它的 §2。本任务只搭骨架：根 Cargo workspace 与两个 crate（`yiyin-core` 库、`yiyin-cli` 可执行程序），并把工程下限配好。GUI crate 留到后面的任务。

## 目标

1. 仓库根目录成为 Cargo workspace。
2. `crates/yiyin-core`：库 crate，只含 `lib.rs` 与 `error.rs` 两个文件，后续任务往里填模块。现在不要预建空模块。
3. `crates/yiyin-cli`：二进制 crate，依赖 `yiyin-core`，目前只实现 `--version`。
4. 工程下限按 ohmyrust 配齐：lint、格式、依赖审计、CI、项目记忆文件。

## 硬约束

1. 不改任何遗留文件。允许改动的只有：新增的 Rust 文件、`.gitignore`、新增的 CI 工作流文件。T0 任务正在改 `electron/`、`web/`、`package.json` 与 `scripts/legacy-batch/`，那些改动不要碰。
2. 每个 crate 根写 `#![forbid(unsafe_code)]`。库 crate 另加 `#![deny(missing_docs)]`。
3. **先读 ohmyrust 的说明再动手**：`~/.agents/skills/ohmyrust/SKILL.md`、`references/idiomatic-and-lints.md`、`references/agent-pitfalls.md`、`references/crate-stack.md`。优先用它的脚本完成配置：`node ~/.agents/skills/ohmyrust/scripts/scaffold.mjs`、`init.mjs --apply`，参数看脚本源码或 `--help`。脚本没覆盖到的再手写。
4. lint 豁免一律 `#[expect(lint, reason = "...")]`，必须带 reason。
5. `cargo install` 只允许装 `cargo-machete`（如果缺）。`cargo-nextest` 与 `cargo-llvm-cov` 正由评审人安装，不需要你装；运行时若仍缺，用 `cargo test` 代替并在报告里写明。
6. 只允许一个 `RUSTC_WRAPPER`。本机当前没设，不要引入 `sccache`、`kache`、`cargo-steward`。
7. 不要执行任何 git 提交或推送。

## 交付物

- 根 `Cargo.toml`：`[workspace]`，`members = ["crates/*"]`，`resolver` 与 `edition` 取 ohmyrust 脚手架的默认值；`[workspace.lints]` 按 ohmyrust 的 BeautifulRust 集合。
- `crates/yiyin-core/Cargo.toml`、`src/lib.rs`（crate 级 rustdoc 说明定位：领域模型与纯管线）、`src/error.rs`（一个空的 `thiserror` 错误枚举骨架即可，不要预造变体）。
- `crates/yiyin-cli/Cargo.toml`、`src/main.rs`（`clap` derive，`--version` 输出 `yiyin-cli <版本>`；版本号用 `CARGO_PKG_VERSION`）。
- `rust-toolchain.toml`：固定 `channel = "1.100.1"`，`components = ["rustfmt", "clippy"]`。
- `deny.toml`（cargo-deny：许可证允许名单至少含 `Apache-2.0`、`MIT`、`BSD-3-Clause`、`ISC`、`Unicode-3.0`、`Zlib`；`multiple-versions` 设为 warn）。
- `clippy.toml`、`rustfmt.toml`（若 ohmyrust 脚本生成就用它的）。
- `.ohmyrust/project.json`（由 ohmyrust 脚本生成）。
- `.gitignore` 追加：`/target/`、`/pgo-data/`、`/probes/*/target/`、`/probes/.rune-src/`，以及一行 `!Cargo.lock`。注意现有 `.gitignore` 里有一条 `*.lock` 会忽略 `Cargo.lock`，`!Cargo.lock` 必须写在它之后。
- `.github/workflows/rust.yml`：在 `macos-latest` 与 `windows-latest` 上跑 `cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features --locked -- -D warnings`、`cargo nextest run --all-targets`、`cargo test --doc`、`cargo deny check`。nextest 用 `taiki-e/install-action` 安装，缓存用 `Swatinem/rust-cache`。触发条件为 push 与 pull_request，路径过滤到 `crates/**`、`Cargo.*`、`rust-toolchain.toml`、`deny.toml`、`.github/workflows/rust.yml`。
- `Cargo.lock` 要生成并保留。

## 验收清单

评审人将在仓库根目录逐条实测：

1. `cargo build --locked` 成功。
2. `cargo test --all-targets` 与 `cargo test --doc` 通过。
3. `cargo clippy --all-targets --all-features --locked -- -D warnings` 零警告。
4. `cargo fmt --all -- --check` 无差异。
5. `cargo deny check` 通过。
6. `cargo machete` 无未使用依赖。
7. `node ~/.agents/skills/ohmyrust/scripts/audit.mjs --cwd <仓库根> --json` 不报错，记下得分。
8. `node ~/.agents/skills/ohmyrust/scripts/gate.mjs --cwd <仓库根> --json` 不出现 `degraded`。
9. `target/release/yiyin-cli --version` 输出版本号。
10. `git status --short` 中 `Cargo.lock` 可见（未被忽略），`target/` 不可见。
11. `git status --short` 中除上述新增文件与 `.gitignore` 外，没有本任务产生的改动。

## 实施报告

`.work/rust-migration/tasks/T1/omp-report.md`：改了哪些文件；ohmyrust 脚本做了什么、你手写补了什么；每条验收的实测命令与输出摘要；没做的事。
