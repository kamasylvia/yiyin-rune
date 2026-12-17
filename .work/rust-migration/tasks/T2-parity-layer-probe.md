# T2 — parity 层探针（rust-anything）

## 背景

重写要证明 Rust 版与遗留版行为一致。能直接在 Node 里调用的遗留纯函数，用 rust-anything 的 `record` 录下输入输出，之后用 `diff` 对照 Rust 实现（蓝图 §4.2 的 P1 层）。本任务只做探针：摸清哪些单元能录、哪些不能，并把能录的录下来。**不实现任何 Rust 移植。**

## 硬约束

1. rust-anything 只允许用这几个子命令：`analyze`、`bridge`、`record`、`map`、`doctor`。**禁止** `setup`、`enable`、`disable`、`go`、`app`、`shadow`、`lift`，它们会改写遗留源码或各 harness 的配置。
2. 不手改任何遗留源文件。`bridge` 自己在仓库里生成的文件可以保留，但要在报告里逐个列出。
3. 新增文件只允许出现在 `rust/`、仓库根的 `rust-anything.json`，以及 `.work/rust-migration/tasks/T2/`。例外只有下一节「顺带的修正」里点名的文件。
4. 不要把 `rust/` 下的 crate 加进根 workspace 的 `members`，是否纳入由评审人在读完报告后决定。
5. 不要执行任何 git 提交或推送。
6. **保护根配置文件**：根 `Cargo.toml`、`Cargo.lock`、`deny.toml`、`clippy.toml`、`rust-toolchain.toml`、`package.json`、`tsconfig.json`、`svelte.config.ts`、`vite.config.ts`、`eslint.config.ts`、`.gitignore`，除了下一节点名的改动外一律不动。`bridge` 或 `record` 若改写了它们，用 `git diff` 看清改了什么，恢复原状，并把文件名与被改内容原样记进报告。

## 顺带的修正（T1 评审留下）

T1 已通过评审，留了两处小修正，一并做掉：

1. **许可证声明**。仓库根 `LICENSE` 是 GPL-3.0 全文，`package.json` 写的是 `MIT`，两者矛盾；T1 按 `package.json` 给 Rust crate 声明了 `MIT`。改成与 `LICENSE` 文件一致：根 `Cargo.toml` 的 `[workspace.package]` 里 `license = "GPL-3.0-only"`，`deny.toml` 的 `[licenses] allow` 里补上 `"GPL-3.0-only"`。不要动 `LICENSE` 与 `package.json`。这是评审人的临时决定，最终取哪个许可证由仓库所有者定。
2. 根 `Cargo.toml` 的 `[workspace.lints.clippy]` 上方留着一行模板注释 `# Copy into Cargo.toml (or [workspace.lints] in a workspace)`，删掉。
3. 根 `Cargo.toml` 的 `[workspace]` 里加 `exclude = ["probes"]`，让探针目录不参与根 workspace 的解析。

改完后在仓库根跑一遍 `cargo deny check` 与 `cargo clippy --all-targets --all-features --locked -- -D warnings`，确认仍然干净，命令输出摘要进报告。

## 候选单元（按优先级）

1. `common/utils/temp.ts`（`matchFields`、`matchAnyStrFields`）
2. `common/modules/exif-format/`（`ExifFormat`、`ExifBase`、`NikonExif`、`SonyExif`）
3. `common/utils/translate.ts`（`toRoman`）
4. `common/utils/object.ts`（`normalize`）
5. `common/utils/calc.ts`（`roundDecimalPlaces`）
6. `web/util/util.ts`（只有 `toRoman`、`charToNumberChar` 是纯函数；其余依赖 DOM）
7. `web/util/model-map.ts`
8. `electron/src/utils/date.ts`（`formatDate`）
9. `electron/src/utils/common.ts`（`getFileName` 读目录、`getFormatExt`）
10. `electron/src/modules/exiftool/index.ts`（预期因依赖 Electron 路径与外部进程而录不了，照实记录）

## 步骤

1. `rust-anything analyze . --lang ts`，把单元计划存到 `.work/rust-migration/tasks/T2/analyze-units.md`。
2. 逐个候选单元尝试 `bridge`（TS 单元用 napi 桥）。被计划标为 blocked 或 keep 的单元不加 `--force`，直接记录原因。
3. 对桥接成功的单元跑 `record`。要点：
   - 源码是 TypeScript 且用了路径别名（`@common/utils` 等）。找到能在 Node 里加载它们的办法：优先试 `record --module` 指向用 esbuild（`node_modules` 里有）打包出的临时模块，或 `--node-arg` 加载 TS 转译器。把可复现的命令原样写进报告。
   - 除了自动生成的用例，再用 `--inputs` 喂一份手写 JSONL，覆盖中文、空串、边界数字、厂商机型字符串（如 `NIKON CORPORATION`、`NIKON Z 6_2`、`SONY`、`ILCE-7M4`、`Canon`、`Fujifilm`）。
   - 录制的返回值里如果有浮点数，设 `--float-tolerance`，并在报告里写明取值与理由。
4. `rust-anything map` 的输出存到 `.work/rust-migration/tasks/T2/map.txt`。

## 验收清单

1. 报告里有一张覆盖全部 10 个候选的矩阵：能否 `bridge`、能否 `record`、用例数、失败原因（照抄命令输出里的关键行）。
2. 至少 3 个单元录制成功，用例文件在磁盘上，评审人抽查其中一份的内容与数量。
3. 报告里给出可复现的加载与录制命令。
4. `git status --short` 显示：没有被本任务修改的遗留源码文件；`bridge` 生成的每个文件都在报告里有清单。
5. 报告给出建议：哪些单元进 P1（rust-anything 对照），哪些只能落到 P2（夹具级对照），理由各一句。
6. 报告给出建议：`rust/` 下的 crate 是否应纳入根 workspace（说明两者各自的代价）。

## 实施报告

`.work/rust-migration/tasks/T2/omp-report.md`，内容即上面的矩阵、命令、清单与建议，外加没做的事。
