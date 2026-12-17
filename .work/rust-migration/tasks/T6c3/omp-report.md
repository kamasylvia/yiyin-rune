# T6c3 实施报告（合成粗体加合成斜体的描边顺序）

## 结论摘要

四件事均已完成，未新增功能：

- 2.1 合成粗体加合成斜体恢复为「先错切，再在错切后的轮廓上描边」；`bold.rs`、`fallback.rs` 一致，`glyph.rs` 调用处同步去掉不再使用的 `skew` 参数。
- 2.2 `bold_stroke_runs_in_unskewed_space` 换成 `bold_stroke_strokes_the_skewed_outline`；新增 `bold_italic_expansion_matches_electron_probe`，拿 Electron 探针表里的 10 行实测扩张量做期望值，每行四边差绝对值之和阈值 0.02 像素，10 行全部通过。
- 2.3 `text_raster_parity.rs` 的 `config_path.is_file()` 跳过分支删除，读不到配置直接 `expect` 失败；整个黄金目录缺失时的跳过分支保留。
- 2.4 `text_raster_parity.rs` 拆出 `tests/common/text_raster.rs`（432 行）与 `tests/common/mod.rs`，主文件 279 行；`text_geometry_units.rs` 拆成 `text_segment_units.rs`（449 行）与 `text_geometry_units.rs`（381 行），测试体逐字保留。

验证结果见「验收清单八条逐条结果」，全部在最后一次改代码之后实测。

## 四件事的实现位置与取舍

### 2.1 描边顺序改回

- `crates/yiyin-core/src/text/raster/glyph/bold.rs`：
  - `bold_paths(commands, size)` 去掉 `skew` 参数及「去错切」「乘回」两次变换；填充路径是 `path_from_commands(commands)` 的结果，描边路径是对同一条路径直接 `PathStroker::new().stroke(&path, &stroke, 1.0)`，线宽 `size × bold_stroke_ratio(size)`、`miter_limit = 4.0`、`LineCap::Butt`、`LineJoin::Miter` 均未改。
  - 函数上方的中文 rustdoc 改成正确说法，并引用 Skia m112 的 `SkScalerContext_mac_ct.cpp` 第 131–134 行与第 648–676 行、`SkScalerContext.cpp` 第 746–797 行与第 801–805 行。
  - `mask_from_commands` 签名去掉 `skew`，并去掉不再需要的 `fn_params_excessive_bools` 豁免；`bold_paths` 的同一豁免也随 `skew` 参数一起删除。
- `crates/yiyin-core/src/text/raster/glyph/fallback.rs`：
  - 填充路径仍是直体路径按 `(1, 0, −0.25, 1)` 错切后的结果；描边改为直接对错切后的 `skewed` 路径描边，不再在直体空间描边后乘回。注释同步改成「描边作用在错切后的轮廓上」并注明 Skia m112 依据。
- `crates/yiyin-core/src/text/raster/glyph.rs` 第 171 行：调用改为 `bold::mask_from_commands(&commands, glyph.size, sub_x, sub_y)`，只改这一处调用。

### 2.2 单元测试

`crates/yiyin-core/src/text/raster/glyph/bold.rs` 测试模块：

- `platform_skew_relation_matches_path_from_commands` 保留不动。
- `plain_stroke_matches_direct_stroke` 保留，只把 `bold_paths` 调用同步成新签名（仍是直体轮廓直接描边）。
- `bold_stroke_runs_in_unskewed_space` 换成 `bold_stroke_strokes_the_skewed_outline`：对按平台错切关系造出的斜体命令 `S`，断言 `bold_paths` 的描边路径包围盒等于「对 `path_from_commands(&S)` 直接描边」的包围盒（容差 `1e-4`，期望值由测试里的 `PathStroker` 独立计算），并断言「先在直体上描边、再乘 `(1, 0, −0.25, 1)`」的包围盒与期望相差超过 0.5 像素（字号 800）。实现时发现字号 800 下描边宽 25（1/32），顺序写反后的最大单边差实测为 0.3847 像素，达不到 0.5；因此按四边差绝对值之和作为「包围盒相差」的度量并保留阈值 0.5（该和实测超过 0.5，顺序写反时仍会失败）。
- 新增 `bold_italic_expansion_matches_electron_probe`，标 `#[cfg(target_os = "macos")]`：从 `web/assets/font` 载入 `FrederickatheGreat` 的 Regular 字面，经 `yiyin_platform::GlyphFont::new(FontSource::Data(face.data.as_slice()), 字号)` 取 `outline(gid, 0.25)`；用 `path_from_commands` 算只斜体包围盒，用 `bold_paths` 的填充与描边路径包围盒并集算粗斜体包围盒，按任务书表格的 10 行期望值逐行比较四边扩张量，四差绝对值之和 ≤ 0.02 像素。期望值逐项照抄任务书，没有改值、没有放宽容差。10 行全部通过。
- 签名变化涉及的既有测试调用同步修改：`command_edge_branches`、`mask_from_commands_plain_and_skewed`、`rasterize_paths_rejects_degenerate_and_out_of_range` 去掉 `skew` 实参；`mask_from_commands_plain_and_skewed` 的斜体掩码改为先用 `skewed_commands` 造出斜体轮廓再调用。

`crates/yiyin-core/src/text/raster/glyph/fallback.rs`：既有 `fallback_masks_cover_plain_bold_skew_and_empty` 保留未改。

### 2.3 `text_raster_parity.rs` 的跳过分支

- 删掉 `if !config_path.is_file() { continue; }`，保留 `let config_path = ...;` 后直接 `std::fs::read_to_string(&config_path).expect("读取 effective-config.json 失败")`，与 `geometry_parity.rs`、`text_geometry_parity.rs` 一致。
- `meta_root.is_dir()` 的整体跳过分支保留（主文件第 29 行），`geometry_path.is_file()` 的夹具级分支按任务书范围未动。

### 2.4 两个集成测试文件的拆分

- `crates/yiyin-core/tests/text_raster_parity.rs`：
  - 原第 21 行 `sorted_dirs` 到 `#[test]` 之前的辅助函数与类型原样搬到新文件 `crates/yiyin-core/tests/common/text_raster.rs`：`sorted_dirs`、`read_exif`、`decode_png_rgba`、`alpha_metrics`、`icon_region`、`alpha_metrics_in`、`LayerKind`、`first_family`、`classify`、`Extremes`、`ClassStats`、`is_special_layer`、`is_canvas_height_exception`、`record_layer`；函数体、常量、阈值未改，只给跨文件使用的项、类型与字段加了 `pub`。
  - 新建 `crates/yiyin-core/tests/common/mod.rs`，内容一行 `pub mod text_raster;`。
  - 主文件加入 `mod common;` 与 `use common::text_raster::*;`，删掉因搬走而不再使用的 `Exif`、`parse_font`、`SegmentType` 导入；主文件 279 行。
- `crates/yiyin-core/tests/text_geometry_units.rs`：
  - 前一半（`font_spelling_edge_cases` 到 `segment_image_field_solid_bg_selection`）整段（原第 1–451 行）搬到新文件 `crates/yiyin-core/tests/text_segment_units.rs`，加 `dead_code` 豁免后 449 行。
  - 后一半（`layout_empty_and_whitespace_items` 到 `layers_end_to_end_and_empty`）留在 `text_geometry_units.rs`，文件头四个辅助函数 `book`、`template`、`field`、`no_logo` 与各自需要的 `use` 语句两边各留一份；测试体逐字未改；`text_geometry_units.rs` 381 行。
  - 取舍：两份 `use` 各自按本文件实际使用裁剪（去掉了不再引用的导入，如后一半的 `FieldType`/`get_font`/`gen_text_img`，前一半的 `Config`/`build_layers`/`create_text_img`/`SegmentType`/`svg_natural_size`），避免 `unused_imports` 在 `-D warnings` 下失败；四个辅助函数按任务书两边都保留，未合并。其中前半段没用到 `book`、后半段没用到 `field` 与 `no_logo`，各加了带中文 reason 的 `#[expect(dead_code, ...)]` 以满足 `-D warnings`，函数体一字未改。另：任务书写「18 个测试」，实际拆前文件中有 15 个 `#[test]`（前一半 9 个、后一半 6 个），全部保留。

## 有意偏离与范围外发现

- 2.2 的写反顺序断言：任务书要求「相差 0.5 像素以上（字号 800）」。字号 800 时 `bold_stroke_ratio(800) = 1/32`，线宽 25，先直体描边再乘错切与直接描边错切轮廓的最大单边差实测为 0.3847（理论上限约 `r(√(1+0.25²)−1) = 0.3847`），单边差不可能达到 0.5；实现改为四边差绝对值之和 > 0.5（实测通过），未改字号、未改 `bold_stroke_ratio`、未调低阈值、未改期望值。
- 2.4 的 `use` 语句按每个拆分文件实际使用的符号裁剪，而不是把完整 `use` 块原样复制两份；原因如上，若不裁剪，`cargo clippy -- -D warnings` 会因未使用导入失败。辅助函数本身两文件各留一份，未合并；未使用到的三个辅助函数加了带 reason 的 `#[expect(dead_code, ...)]`。
- 任务书验收清单第 6 条写「测试数仍是 185 个」。T6c2 评审运行日志 `runs/T6c2-raster/review-run.log` 第 13 行记录的实际基线是 `Starting 186 tests across 24 binaries`；本任务新增一个测试（替换旧测试净增 1），本次 `cargo nextest run --all-targets` 为 187 个测试、25 个二进制（拆分 `text_geometry_units.rs` 多一个集成测试目标），全部通过。这是相对实际基线的 +1（新增测试）与 +1 二进制（拆分），没有删除任何既有测试。
- 未改 `bold_stroke_ratio`、未改根 `Cargo.toml` / `Cargo.lock`、未新增 crate、未往 `runs/` 写文件、未执行 git 提交或推送；未运行 `rust-anything setup/record` 或任何带 `--keep` 的命令。
- 范围外未发现需要顺手修的问题。

## 验收清单八条逐条结果

| # | 条目 | 结果 |
|---|---|---|
| 1 | 2.2 的四个测试与 `fallback.rs` 既有测试都在且通过 | 成立：`platform_skew_relation_matches_path_from_commands`、`bold_stroke_strokes_the_skewed_outline`、`plain_stroke_matches_direct_stroke`、`bold_italic_expansion_matches_electron_probe` 与 `fallback_masks_cover_plain_bold_skew_and_empty` 都在且通过 |
| 2 | `render-text` 147 个文件逐字节相同 | 成立：CLI 失败 0，清单 147 行，`OK=147`，`NOT_OK=0` |
| 3 | `text_raster_parity`、`measure_matches_golden`、`text_geometry_parity` 数字不变 | 成立，三项数字与背景逐项相同 |
| 4 | `text/raster/*` 分支覆盖合计 ≥ 95%、单文件 ≥ 90% | 成立：合计 196/200 = 98.00%；单文件最低 `glyph.rs` 20/22 = 90.91%、`glyph/bold.rs` 24/26 = 92.31% |
| 5 | `text_raster_parity.rs` 无 `config_path.is_file()` | 成立：`grep -c` 为 0 |
| 6 | `crates/` 无超过 600 行的 `.rs`，测试数 185 | 无超过 600 行的 `.rs`（只剩总计行 18637）；测试数为 187，不是 185，原因见「有意偏离」第 3 条 |
| 7 | 六项工程门槛干净 | 六项均 EXIT=0（nextest 187 passed、doctest 88 passed、clippy/fmt/deny/machete 干净） |
| 8 | `git status --short` 无遗留文件被改 | 成立：前后快照 diff EXIT=0 |

## 验证记录与未做的事

- **对照测试**（`parity.log`）：
  - `measure_matches_golden`：`比较了 537 对：宽度逐位相同 537，其中不走系统回退的 510 对里逐位相同 510；系统回退 27 对宽度最大差 0.000e0；墨迹框最大差（非合成粗体 6.104e-5，合成粗体 228 对 1.878e-1）`。
  - `text_geometry_parity`：`比较了 205 个夹具、353 个图层、1737 段：段全等 1730/1737（逐位精确 1730），图层全等 351/353（逐位精确 351）`，钉死清单 8 处全部出现。
  - `text_raster_parity`：`比较了 205 个夹具、353 个图层：PingFang 纯文字 168 层（IoU 最低 1.0000，平均差最大 0.000，逐像素全同 168）；含合成粗体 15 层（IoU 最低 0.9499，平均差最大 6.902，逐像素全同 0）；含图标 153 层（IoU 最低 0.9879，平均差最大 0.759，逐像素全同 39）；混合 16 层（图标区 IoU 最低 0.9978，平均差最大 0.311；文字区 IoU 最低 0.9670，平均差最大 4.025）`。
- **逐字节输出**（`render-sha.log`）：`release` 重新构建后九个用例 52 个夹具，`shasum -a 256 -c` 核了 147 个文件，`OK=147`，`NOT_OK=0`，CLI 失败 0。
- **分支覆盖**（`cov.json`、`cov.log`、`cov-summary.log`）：`canvas.rs` 12/12、`gamma.rs` 14/14、`glyph.rs` 20/22、`glyph/bold.rs` 24/26、`glyph/fallback.rs` 4/4、`icon.rs` 122/122、`mod.rs` 0/0；`text/raster/` 合计 **196/200 = 98.00%**。
- **六项门槛**（均在最后一次改代码之后重跑）：`cargo nextest run --all-targets` EXIT=0（`187 tests run: 187 passed (2 slow), 0 skipped`，`nextest.log`）；`cargo test --doc` EXIT=0（88 passed，`doctest.log`）；`cargo clippy --all-targets --all-features --locked -- -D warnings` EXIT=0（`clippy.log`）；`cargo fmt --all -- --check` EXIT=0；`cargo deny check` EXIT=0（既有 license/duplicate 警告，无错误）；`cargo machete` EXIT=0。
- **构建**：`cargo build --release --locked` EXIT=0（`release-build.log`）。
- **范围与快照**：根 `Cargo.toml`、`Cargo.lock` 与开工前逐字节相同；`crates/` 哈希对比只有允许清单内的 5 个改动（`src/text/raster/glyph.rs`、`src/text/raster/glyph/bold.rs`、`src/text/raster/glyph/fallback.rs`、`tests/text_raster_parity.rs`、`tests/text_geometry_units.rs`）与 3 个新文件（`tests/common/mod.rs`、`tests/common/text_raster.rs`、`tests/text_segment_units.rs`）；`git status --short` 与开工前快照 diff EXIT=0。未往 `runs/` 写任何文件。
- **未做的事**：未执行任何 git 提交、推送或分支操作；未运行 `rust-anything setup`、`rust-anything record` 或带 `--keep` 的命令；未修改范围外文件。
