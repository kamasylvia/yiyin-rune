# T6c3 — 合成粗体加合成斜体的描边顺序（T6c2 评审遗留）

## 背景

T6c2 的评审记录在 `tasks/T6c2/review-notes.md`，先读它的结论与「带进下一份任务书」两节。一句话：T6c2 的六件事里五件达标；第 2.2 件你是照任务书做的，但**任务书的规格是评审人写反的**——Chromium 112 的实际行为是「先错切，再在错切后的轮廓上描边」，不是任务书写的「先描边再错切」。本任务把它改回来，顺带把三件收尾做掉。不新增功能。

### 规格为什么反了：三条证据

1. **Skia m112 源码**（预研时下载在 `runs/t6c-prep/refs/skia/`）：
   - `SkScalerContext_mac_ct.cpp` 第 131–134 行，`computeMatrices` 算出的 `skTransform` 交给 CoreText（`fTransform`），它已经含字号、横向缩放与伪斜体错切 `fPreSkewX`；第 648–676 行 `generatePath` 用它调 `CTFontCreatePathForGlyph`。所以 `generatePath` 交出来的路径**已经带错切**。
   - `SkScalerContext.cpp` 第 746–797 行 `internalGetPath`：有描边（伪粗体把 `fFrameWidth` 设成线宽）时，先用 `getMatrixFrom2x2` 的逆矩阵把路径变到「只含字号的用户空间」，描边，再乘回去。而 `getMatrixFrom2x2`（第 801–805 行）**只含设备矩阵 `fPost2x2`**，不含 `fPreSkewX`。所以描边作用在带错切的轮廓上。
2. **Electron 24.8.8（Chrome 112.0.5615.204）的留出验证**：探针 `probes/bold-italic-probe/`（`main.js` 录 `result.json`，四个内置字体、五个字号、四种字体串、十个字符，共 800 项），`analyze.py` 把「italic bold 减 italic」的墨迹框四边扩张量与两种顺序的预测逐项比。40、73.35、148 像素下「先错切再描边」四个数逐项相等（误差 0.000），「先描边再错切」每边差 0.02–0.38 像素；全部 200 项里 188 比 12，那 12 项是 12、20 像素下纵向 hint 的干扰。
3. **skia-python 的真实缩放器**（`runs/t6c2-review/skew-stroke-order.py`）同样的结果。注意它自带的是 Skia m144：伪粗体线宽恒为字号的 1/32，而 m112 是 9 像素 1/24 到 36 像素 1/32 的插值（`SkTextFormatParams.h` 第 19–26 行）。36 像素以上两者相同，顺序的结论不受影响；线宽仍然按现在的 `bold_stroke_ratio`，不要改。

第一轮的降级路线（先错切再描边）本来是对的。T6c2 把 `crates/yiyin-core/src/text/raster/glyph/bold.rs` 与 `glyph/fallback.rs` 都改成了先描边再错切，并用单元测试 `bold_stroke_runs_in_unskewed_space` 钉住了这个顺序。黄金语料里没有「合成粗体 + 合成斜体」的段，所以对照数字一直看不出来。

**不许变的数字**（任何一项变了都是回退，要在报告里单列）：

- `yiyin-cli render-text` 对九个用例 52 个夹具的输出，与清单 `runs/T6c-raster/render-output.sha256`（147 个文件，路径相对 `runs/T6c-raster/rust/`）逐字节相同。黄金语料里没有粗体加斜体，所以这次改动不该动任何输出。
- `text_raster_parity`：PingFang 纯文字 168 层逐像素全同；含合成粗体 15 层 IoU 最低 0.9499、平均差最大 6.902；含图标 153 层 IoU 最低 0.9879、平均差最大 0.759；混合 16 层图标区 IoU 最低 0.9978、平均差最大 0.311，文字区 IoU 最低 0.9670、平均差最大 4.025。
- `measure_matches_golden`：537 对宽度逐位相同；墨迹框最大差非合成粗体 6.104e-5、合成粗体 1.878e-1。
- `text_geometry_parity`：205 个夹具、353 个图层、1737 段；段全等 1730/1737，图层全等 351/353；8 条已知项全部出现。

## 要做的四件事

### 2.1 描边顺序改回来

- `bold.rs::bold_paths`（现在第 195 行起）：去掉「去错切」与「乘回」两步。填充路径照旧是 `path_from_commands` 的结果（y 向下坐标里带 −0.25 错切）；描边路径就是对**这条路径本身**描边（`PathStroker::stroke(&path, &stroke, 1.0)`），线宽 `size × bold_stroke_ratio(size)`、斜接 4、平头、斜接连接都不变。`skew` 参数如果因此用不上了就去掉，`mask_from_commands` 的签名跟着改，`glyph.rs` 第 171 行的调用处同步。函数上方的注释改成正确的说法（中文散文，引用上面第 1 条的文件与行号）。
- `glyph/fallback.rs`（现在第 35–58 行）：恢复成「填充路径 = 直体路径错切后；描边路径 = 对**错切后的路径**描边」，不再在直体空间描边后乘回。

### 2.2 单元测试

- `platform_skew_relation_matches_path_from_commands` 保留不动。它验的是平台轮廓的错切关系（`斜体 x − 直体 x = 直体 y`），这一条仍然成立；平台层的 `pingfang_outline_skew_shifts_x_by_y` 也保留。
- `bold_stroke_runs_in_unskewed_space` 换成 `bold_stroke_strokes_the_skewed_outline`：对 `S`（按平台错切关系造出的斜体轮廓命令），断言描边路径的包围盒等于「对 `path_from_commands(&S)` 直接描边」的包围盒，容差 1e-4，期望值在测试里独立算，不要调被测的函数。再断言「先对直体描边、再乘 `(1, 0, −0.25, 1)`」的包围盒与之相差 0.5 像素以上（字号取 800），保证顺序写反时测试能抓到。
- `plain_stroke_matches_direct_stroke` 保留（`skew = false` 的数字不许变）。
- **加一个拿 Electron 实测数当期望值的测试**（放 `bold.rs` 的测试模块，标 `#[cfg(target_os = "macos")]`）。做法：`FontBook::load(<仓库>/web/assets/font)`，`select_face("FrederickatheGreat", WeightRequest::Regular)` 取字面，`face.parsed().glyph_index(ch)` 取字形号；`yiyin_platform::GlyphFont::new(FontSource::Data(face.data.as_slice()), 字号)`，对每个字形号取 `outline(gid, 0.25)` 得到斜体轮廓命令 `C`：
  - 只斜体的路径 = `path_from_commands(&C)`，记包围盒四边 `l`、`r`、`t`、`b`（y 向下）；
  - 粗体加斜体 = `bold_paths(&C, 字号, …)` 的填充路径与描边路径两个包围盒的并集，记 `L`、`R`、`T`、`B`；
  - 扩张量 = (`l − L`, `R − r`, `t − T`, `B − b`)，依次对应探针的「向左、向右、向上、向下」。

  期望值（来自 `probes/bold-italic-probe/result.json`，FrederickatheGreat，字体串 `italic` 与 `italic bold`）：

  | 字号 | 字形 | 向左 | 向右 | 向上 | 向下 |
  |---|---|---|---|---|---|
  | 73.35 | H | 1.373116 | 1.268173 | 1.182671 | 1.266376 |
  | 73.35 | I | 1.146094 | 1.322449 | 1.216415 | 1.159054 |
  | 73.35 | 1 | 1.338561 | 1.467888 | 1.173836 | 1.178032 |
  | 73.35 | A | 2.152103 | 1.521576 | 1.146091 | 1.146095 |
  | 73.35 | N | 1.585649 | 1.302277 | 1.220707 | 1.146095 |
  | 148 | H | 2.770568 | 2.558838 | 2.386299 | 2.555199 |
  | 148 | I | 2.312500 | 2.668335 | 2.454384 | 2.338654 |
  | 148 | 1 | 2.700845 | 2.961800 | 2.368484 | 2.376938 |
  | 148 | A | 4.342348 | 3.070114 | 2.312500 | 2.312500 |
  | 148 | N | 3.199401 | 2.627625 | 2.463051 | 2.312500 |

  判定：每行四个差的绝对值之和 **≤ 0.02 像素**。顺序写反时每行的和是 0.037 到 0.377，全部会被抓到；顺序正确时应在 0.001 上下。哪一行超差，就把那一行你算出的四个数与表里的数并列写进报告，**不许改期望值、不许放宽容差**。

### 2.3 `text_raster_parity.rs` 里同类的跳过分支

`crates/yiyin-core/tests/text_raster_parity.rs` 第 491–494 行：`config_path` 不存在就 `continue`。T6c2 的 2.5 已经把 `geometry_parity.rs` 与 `text_geometry_parity.rs` 里的同类分支改成缺失即失败，这里改成一致（读不到就 `expect` 失败）。第 452 行「整个黄金语料目录不存在就跳过」保留（另外两个测试也是这样）。

### 2.4 两个集成测试文件拆到 600 行以内（只搬不改）

任务书的硬约束一直是「单文件硬上限 600 行」，集成测试文件也算。现在超的两个：

- `crates/yiyin-core/tests/text_raster_parity.rs` 705 行（T6c2 加分区判定后涨出来的）。从第 21 行的 `sorted_dirs` 起到 `#[test]` 之前，是比较与统计的辅助函数和类型（`sorted_dirs`、`read_exif`、`decode_png_rgba`、`alpha_metrics`、`icon_region`、`alpha_metrics_in`、`LayerKind`、`first_family`、`classify`、`Extremes`、`ClassStats`、`is_special_layer`、`is_canvas_height_exception`、`record_layer`），把它们原样搬到 `crates/yiyin-core/tests/common/text_raster.rs`，新建 `crates/yiyin-core/tests/common/mod.rs` 写一行 `pub mod text_raster;`（`tests/` 的子目录不会被当成单独的测试二进制），主文件开头 `mod common;` 后 `use common::text_raster::*;`。搬过去的项与字段该 `pub` 的加 `pub`，函数体、常量、阈值一个字符都不改。
- `crates/yiyin-core/tests/text_geometry_units.rs` 791 行（T6b 留下的）。18 个测试，前一半是分段、字体串、模板的测试（`font_spelling_edge_cases` 到 `segment_image_field_solid_bg_selection`），后一半是排版、SVG 单位、图层的测试（`layout_empty_and_whitespace_items` 到 `layers_end_to_end_and_empty`）。拆成两个测试文件：`text_segment_units.rs`（前一半）与 `text_geometry_units.rs`（后一半）；分界是 `layout_empty_and_whitespace_items` 上方那个 `#[test]`。开头四个辅助函数（`book`、`template`、`field`、`no_logo`）与 `use` 语句两边各留一份（它们很短；以后谁改了再合并，这次不合并）。测试体一个字符都不改。

两个文件拆完都 ≤ 600 行，`cargo nextest run --all-targets` 的测试数不变（185 个）。

## 硬约束

1. 只改下面这些文件，以及 `.work/rust-migration/tasks/T6c3/` 下的报告与你自己的日志：
   - `crates/yiyin-core/src/text/raster/glyph/bold.rs`、`crates/yiyin-core/src/text/raster/glyph/fallback.rs`；
   - `crates/yiyin-core/src/text/raster/glyph.rs`（只许改 `mask_from_commands` 的调用处）；
   - `crates/yiyin-core/tests/text_raster_parity.rs`（2.3 那一处，加 2.4 的搬迁）；
   - 新文件 `crates/yiyin-core/tests/common/mod.rs`、`crates/yiyin-core/tests/common/text_raster.rs`、`crates/yiyin-core/tests/text_segment_units.rs`；
   - `crates/yiyin-core/tests/text_geometry_units.rs`（只许按 2.4 搬出后一半）。
   其余一律不动；根 `Cargo.toml`、`Cargo.lock` 不动。发现范围外的问题只记录到报告。**不要往 `runs/` 下写任何文件。**
2. 不新增 crate，不改 `bold_stroke_ratio`。
3. `yiyin-core` 保持 `#![forbid(unsafe_code)]`。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason。单文件硬上限 600 行。
4. 不要执行任何 git 提交或推送。一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。
5. Python 一律 `uv run python3`。

## 验收清单

1. 2.2 的四个测试（两个保留、一个替换、一个新增）与 `fallback.rs` 的既有测试都在，且通过。
2. `render-text` 的输出与清单逐字节相同（147 个文件全部 OK，一行 `NOT_OK` 都没有）。命令同 T6c2 任务书验收清单第 7 条，`out` 换成 `/tmp/t6c3-render`。
3. `text_raster_parity`、`measure_matches_golden`、`text_geometry_parity` 通过，数字与「背景」一节相同。
4. `text/raster/*` 分支覆盖合计仍 ≥ 95%、单文件 ≥ 90%。
5. `text_raster_parity.rs` 里 `grep -c 'config_path.is_file()'` 为 0。
6. `crates/` 下没有超过 600 行的 `.rs` 文件（`find crates -name '*.rs' -exec wc -l {} + | awk '$1 > 600'` 只剩总计那一行）；测试数仍是 185 个。
7. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。这六项收尾前你自己必须跑过。
8. `git status --short` 里没有遗留文件被改（与开工前对比）。

## 实施报告

`.work/rust-migration/tasks/T6c3/omp-report.md`。**实现一完成就先写完报告**，然后才跑验证，把数字一项一项补进去（验收清单八条逐条给结果）。你的日志放 `.work/rust-migration/tasks/T6c3/`。最后一条消息把完整报告一次性输出。

顺序与时限：按 2.1、2.2、2.3、2.4 的编号做（描边顺序最先，拆文件最后）。时限 100 分钟。T6c2 那次是验证跑到一半被掐断的：**先把报告写完再去跑覆盖率**（覆盖率那一步要 15 分钟上下）。
