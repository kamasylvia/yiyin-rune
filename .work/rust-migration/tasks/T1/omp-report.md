# T1 实施报告 — Rust workspace 脚手架

## 改动的文件

新增文件：

- `Cargo.toml`：根 Cargo workspace（`members = ["crates/*"]`、`resolver = "2"`、`[workspace.package]` 含 `version = "0.1.0"`、`edition = "2024"`、`license = "MIT"`，`[workspace.dependencies]` 登记 `yiyin-core` 路径依赖、`thiserror = "2"`、`clap = { version = "4", features = ["derive"] }`），并按 ohmyrust `init.mjs` 追加 BeautifulRust 的 `[workspace.lints]`。
- `crates/yiyin-core/Cargo.toml`、`crates/yiyin-core/src/lib.rs`、`crates/yiyin-core/src/error.rs`：库 crate，只含这两个源文件；`lib.rs` 带 `#![forbid(unsafe_code)]`、`#![deny(missing_docs)]` 与 crate 级 rustdoc（说明领域模型与纯管线的定位）；`error.rs` 提供空的 `thiserror::Error` 枚举 `Error`，未预造变体。
- `crates/yiyin-cli/Cargo.toml`、`crates/yiyin-cli/src/main.rs`：二进制 crate，依赖 `yiyin-core` 与 `clap`，`main` 用 `clap` derive 解析参数，`#[command(name = "yiyin-cli", version = env!("CARGO_PKG_VERSION"))]` 使 `--version` 输出 `yiyin-cli 0.1.0`；函数返回 `Result<(), yiyin_core::Error>` 以实际引用核心库类型，避免 `cargo machete` 将其判为未使用依赖。
- `Cargo.lock`：由 `cargo generate-lockfile` 生成并保留。
- `rust-toolchain.toml`：固定 `channel = "1.100.1"`，`components = ["rustfmt", "clippy"]`。
- `clippy.toml`、`deny.toml`：由 ohmyrust `init.mjs --apply` 生成，未手改。
- `rustfmt.toml`：手写，仅设 `edition = "2024"`（ohmyrust 脚本不生成此文件）。
- `.ohmyrust/project.json`：由 ohmyrust `init.mjs --apply` 生成。
- `.github/workflows/rust.yml`：在 `macos-latest`、`windows-latest` 矩阵上跑 `cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features --locked -- -D warnings`、`cargo nextest run --all-targets`、`cargo test --doc`、`cargo deny check`；用 `taiki-e/install-action` 安装 `cargo-nextest,cargo-deny`，用 `Swatinem/rust-cache` 缓存；push 与 pull_request 均按任务书指定的路径过滤。

修改文件：

- `.gitignore`：在 `*.lock` 之后追加 `/target/`、`/pgo-data/`、`/probes/*/target/`、`/probes/.rune-src/` 与 `!Cargo.lock`，保留原有未提交改动。

未改任何遗留文件（`electron/`、`web/`、`package.json`、`scripts/legacy-batch/` 均未触碰）。

## ohmyrust 脚本做了什么、手写补了什么

- 运行 `scaffold.mjs workspace yiyin`（临时目录）读取其 workspace 脚手架默认值：`resolver = "2"`、`edition = "2024"` 与 BeautifulRust lint 集合；未把脚手架生成的示例 crate 复制进仓库。
- 运行 `init.mjs --cwd <仓库根> --apply`：生成 `clippy.toml`、`deny.toml`、`justfile`、`.ohmyrust/project.json`，并追加 `[workspace.lints]`。之后删除了脚本顺带生成的 `justfile`，因为它不在任务书交付物清单内。未传 `--ci github`，以免生成任务书未要求的 `.github/workflows/ci.yml`（CI 工作流按任务书手写为 `rust.yml`）。
- 现象记录：`~/.agents/skills/ohmyrust` 是指向真实目录的符号链接，`scaffold.mjs` / `init.mjs` 的 `isMain` 判断用 `path.resolve(process.argv[1])` 与 `fileURLToPath(import.meta.url)` 比较，经符号链接路径调用时不会进入主入口、静默退出 0。本次改为对 `realpath` 后的脚本路径调用。
- 手写：根 `Cargo.toml` 的 workspace 成员与依赖表、两个 crate 的 Cargo.toml 与源码、`rust-toolchain.toml`、`rustfmt.toml`、`.github/workflows/rust.yml`、`.gitignore` 追加项。
- 冲突处理：`cargo deny check` 首轮因 workspace 内两个 crate 未声明 `license` 而报 `unlicensed`。仓库根 `LICENSE` 是 GPL-3.0，而 `package.json` 声明的 `license` 是 `MIT`，两者不一致；为满足任务书给定的许可证允许名单（不含 GPL-3.0）且与 `package.json` 一致，在 `[workspace.package]` 与两个 crate 中声明 `license = "MIT"`，未改动 `LICENSE` 或 `package.json`。
- 工具安装：`cargo-machete` 原先缺失，按约束仅安装了它（`cargo install cargo-machete --locked`，得到 `cargo-machete v0.10.1`）。`cargo-nextest`、`cargo-llvm-cov`、`cargo-deny` 均已存在于 `/Volumes/UNITEK/.cargo/bin`，未重装。`rust-toolchain.toml` 固定 `1.100.1` 后 rustup 自动下载安装了该 toolchain 的组件。

## 验收清单实测

以下均在仓库根目录、改动完成后的最终状态运行：

1. `cargo build --locked`：退出码 0，`Finished dev profile`。
2. `cargo test --all-targets` 与 `cargo test --doc`：均退出码 0，`yiyin-core` 与 `yiyin-cli` 各 0 个测试通过（尚无测试）；doctest 0 个通过。
3. `cargo clippy --all-targets --all-features --locked -- -D warnings`：退出码 0，无警告输出。
4. `cargo fmt --all -- --check`：退出码 0，无差异。
5. `cargo deny check`：退出码 0，`advisories ok, bans ok, licenses ok, sources ok`；仅有 `license-not-encountered` 警告（允许名单中的 BSD-3-Clause、ISC、Zlib 等当前依赖未用到），不影响通过。
6. `cargo machete`：退出码 0，`cargo-machete didn't find any unused dependencies`。
7. `audit.mjs --cwd <仓库根> --json`：`status: "pass"`、`exit_code: 0`、`score: 100`、扫描 3 个 `.rs` 文件、0 error / 0 warning。
8. `gate.mjs --cwd <仓库根> --json`：`status: "pass"`、`exit_code: 0`、`score: 100`，`static_audit`/`fmt`/`clippy`/`nextest`/`doctest`/`deny`/`machete` 七项全部 `pass`，无 `degraded`。
9. `cargo build --release --locked` 后执行 `target/release/yiyin-cli --version`：输出 `yiyin-cli 0.1.0`。
10. `git status --short`：`?? Cargo.lock` 可见；`target/` 未出现。
11. `git status --short` 中本任务产生的新增/修改仅 `.gitignore`、`Cargo.toml`、`Cargo.lock`、`crates/`、`clippy.toml`、`deny.toml`、`rust-toolchain.toml`、`rustfmt.toml`、`.ohmyrust/`、`.github/workflows/rust.yml`（以及本报告 `.work/rust-migration/tasks/T1/omp-report.md`）；其它 `M electron/...`、`M web/...`、`M package.json`、`?? scripts/legacy-batch/`、`?? .work/` 等为 T0 与既有改动，未由本任务触碰。

## 没做的事

- 未执行任何 git 提交、推送、分支切换或历史改写。
- 未添加单元测试或 doctest 用例（任务书未要求）。
- 未修改 CI 上的实际运行结果验证（仅在本地跑了相同命令，未推送触发 GitHub Actions）。
- 未处理仓库根 `LICENSE`（GPL-3.0）与 `package.json`（MIT）的许可证不一致问题，仅在 Cargo 包元数据中按 `package.json` 声明 `MIT`；该点说明已记录在报告中供评审人决定。
