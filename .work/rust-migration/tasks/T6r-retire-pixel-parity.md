# T6r — 退役像素对照，建立自回归冻结

## 背景

用户 2026-12-18 03:20 定了：Rust 版与遗留 Electron 版**不做像素对照**（`.work/rust-migration/PLAN.md` §3）。之后文字栈、渲染管线的改动不必再对齐 Chromium 的像素。原来的验收里「与 Electron 逐像素比」的那部分要退掉，但回归保护不能没有：**改成对 Rust 自己的输出冻结**（`PLAN.md` §3.4）——第一次把现在的输出记成清单，之后的改动必须逐字节相同；有意改文字栈、字体或编码器时显式解冻，重新目检后再冻结。

本任务只动文字图层这一块（T6c 留下的像素对照）。整图对照（T7、T8 的）由评审人修订那两份任务书与评审脚本时处理。

先读 `PLAN.md` §3.1 到 §3.4。

### 保留什么、退掉什么

- **保留**（它们比的是数字与文本，不是像素）：`measure_parity.rs`（537 对宽度）、`text_geometry_parity.rs`（205 个夹具、353 个图层、1737 段，带 `tasks/T6b/known-deviations.json` 的 8 条已知项）、`geometry_parity.rs`、`text_raster_props.rs`（画布、亮度表、基线相位、图标裁剪的属性测试）。
- **退掉**：`crates/framing-core/tests/text_raster_parity.rs` 整个文件。它拿 Rust 的文字图层与 `.work/rust-migration/golden/` 下 Electron 出的 `text_N.png` 比 alpha，分四类给容差。这是仓库里唯一一处读 `golden/` 像素目录的测试（评审人数过）。
- **不动**：`golden/` 下的图片、`tools/` 下的对照脚本、`parity-allowlist.json`、`tasks/T6b/known-deviations.json`。停用对照脚本是评审人的事，你不要删也不要改。

## 要做的三件事

### 1. 删掉像素对照

删除 `crates/framing-core/tests/text_raster_parity.rs`。`crates/framing-core/tests/common/text_raster.rs` 是 T6c3 从它里面搬出去的辅助函数，只为它服务；第 2 条的新测试还用得上的留下（`sorted_dirs`、`read_exif`），其余（`decode_png_rgba`、`alpha_metrics`、`icon_region`、`alpha_metrics_in`、`LayerKind`、`first_family`、`classify`、`Extremes`、`ClassStats`、`is_special_layer`、`is_canvas_height_exception`、`record_layer`）一并删掉。删完 `common/mod.rs` 与 `common/text_raster.rs` 里不许有没人用的项（`cargo clippy --all-targets` 会报 dead code）。

### 2. 新增冻结测试 `text_raster_freeze`

新文件 `crates/framing-core/tests/text_raster_freeze.rs`，一个测试 `text_raster_freeze`。它跑的管线与 `yiyin-cli render-text` 完全相同（参照 `crates/yiyin-cli/src/render_text.rs`）：

- 遍历 `.work/rust-migration/golden-meta/<用例>/dump/<夹具>/`（按名字排序），读上一级的 `effective-config.json`、夹具里的 `geometry.json`（只取 `input.orientedWidth` 与 `input.orientedHeight`）与 `exif.json`；
- `FontBook::load(<仓库>/web/assets/font)`，`build_layers_with_canvas`，`Rasterizer::render_layer`，每个图层 `encode_png()`，对 PNG 的字节算 SHA-256；
- 清单在 `<仓库>/.work/rust-migration/golden-rust/text-layers.sha256`，每行 `哈希  宽x高  用例/夹具/text_序号.png`（两个空格分隔），按第三个字段排序；文件开头两行注释（`#` 开头）：一行说明这是 `framing-core` 文字图层的自回归冻结，一行写怎么重冻结（`FRAMING_REFREEZE=1 cargo nextest run -E 'test(text_raster_freeze)'`）；
- **判定**：环境变量 `FRAMING_REFREEZE` 的值是 `1` 时，重写整个清单并打印「已重冻结：N 个夹具，M 个图层」，测试通过。没有这个变量时逐行比清单：缺的、多的、哈希不同的都列出来（每类最多列 20 条），有任何差异就失败；全部相同就打印「冻结一致：N 个夹具，M 个图层」。清单文件不存在也算失败，并提示怎么重冻结；
- 顺带两条便宜的行为断言：图层数等于 `geometry.json` 里 `texts` 的个数（原来那个测试就有）；每个图层 `encode_png` 成功；
- `.work/rust-migration/golden-meta` 目录不存在时跳过并打印原因（与其它对照测试一致）；
- 比的是哈希，没有任何容差。

SHA-256 用 `sha2` 0.11.3（MIT OR Apache-2.0，纯 Rust）。按仓库的约定加进根 `Cargo.toml` 的 `[workspace.dependencies]`，crate 里写 `[dev-dependencies] sha2.workspace = true`。

### 3. 生成第一份清单

`FRAMING_REFREEZE=1 cargo nextest run -E 'test(text_raster_freeze)'`。预期是 **52 个夹具、95 个图层**（评审人数过：`yiyin-cli render-text` 现在对九个用例的 52 个夹具出 95 张 `text_N.png` 加 52 份 `texts.json`，共 147 个文件，清单在 `runs/T6c-raster/render-output.sha256`）。生成之后再不带变量跑一次，必须打印「冻结一致」。

这份清单是「现在的输出」的基线：它是 T6c 三轮评审过的状态，但**没有人目检认可过它的样子**。下一个任务 T6x 换掉光栅化之后，要先由用户目检样张，再重冻结。报告里把这句话原样写上。

## 硬约束

1. 只改下面这些文件，以及 `.work/rust-migration/tasks/T6r/` 下的报告与你自己的日志：
   - 删除 `crates/framing-core/tests/text_raster_parity.rs`；
   - `crates/framing-core/tests/common/text_raster.rs` 与 `tests/common/mod.rs`（只许按第 1 条删东西）；
   - 新文件 `crates/framing-core/tests/text_raster_freeze.rs`；
   - `crates/framing-core/Cargo.toml`（只加一行 dev-dependency）；根 `Cargo.toml`（只加一行 `sha2`）；`Cargo.lock`（只多 `sha2` 与它的依赖）；
   - 新文件 `.work/rust-migration/golden-rust/text-layers.sha256`。
   **`crates/` 下的 `src/` 一个字符都不许动**：这个任务不改任何产品行为。其余一律不动。发现范围外的问题只记录到报告。**不要往 `runs/` 下写任何文件。**
2. 不改其它测试的期望值，不删别的测试。
3. `framing-core` 保持 `#![forbid(unsafe_code)]`。集成测试里可以用 `expect`/`panic` 让测试失败（现有的 `#[expect(clippy::panic, reason = "…")]` 写法照用）。单文件硬上限 600 行。
4. 不要执行任何 git 提交或推送。一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。
5. Python 一律 `uv run python3`。

## 验收清单

1. `crates/framing-core/tests/text_raster_parity.rs` 不存在；`grep -rn 'golden/' crates/framing-core/tests` 一行输出都没有。
2. 不带 `FRAMING_REFREEZE` 跑 `cargo nextest run -E 'test(text_raster_freeze)'` 通过，输出里有「冻结一致：52 个夹具，95 个图层」。
3. `.work/rust-migration/golden-rust/text-layers.sha256` 在盘：两行 `#` 注释加 95 条记录，按路径排序；`grep -vc '^#'` 是 95。
4. `yiyin-cli render-text` 的输出与 T6c3 评审时逐字节相同：对九个用例的 52 个夹具各跑一次，与 `runs/T6c-raster/render-output.sha256`（147 行，路径相对输出目录，形如 `./default/apple_iphone15pro_landscape/text_0.png`）比，`shasum -a 256 -c` 全部 OK。命令：`target/release/yiyin-cli render-text --geometry <夹具目录>/geometry.json --config <用例目录>/effective-config.json --exif <夹具目录>/exif.json --font-dir web/assets/font --logo-dir web/public/logo --out <输出目录>/<用例>/<夹具>`。评审脚本会独立再跑一遍。
5. 测试数：删一个、加一个，其余不变，所以 `cargo nextest run --all-targets` 仍是 **187 个**；`cargo test --doc` 通过；clippy（`--all-targets --all-features --locked -- -D warnings`）、fmt、deny、machete 干净。这六项收尾前你自己必须跑过，退出码写进报告。
6. 根 `Cargo.toml` 只多一行 `sha2`；`Cargo.lock` 多出的 `[[package]]` 只有 `sha2` 与它的依赖。
7. `git status --short` 里没有遗留文件被改（与开工前对比）。

## 实施报告

`.work/rust-migration/tasks/T6r/omp-report.md`，用中文。**实现一完成就先写完报告**（三件事各做了什么、删了哪些项、新测试的判定逻辑），然后才跑验证，把验收清单七条逐条的结果与数字补进去，并原样写上第 3 条末尾那句话（这份清单没有经过目检，T6x 之后要重新目检并重冻结）。你的日志放 `.work/rust-migration/tasks/T6r/`。最后一条消息把完整报告一次性输出。

顺序与时限：按 1、2、3 的编号做。时限 120 分钟。先把报告写完再跑门槛六项（nextest 与覆盖率构建最慢）。
