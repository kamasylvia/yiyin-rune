# T6c3 评审记录

日期：2026-12-18 00:10。评审依据：任务书 `tasks/T6c3-stroke-order.md`、omp 报告 `tasks/T6c3/omp-report.md`（86 行）、评审脚本 `tools/review-t6c3.sh` 在当前源码上的输出（`runs/T6c3-raster/review-run.log`，23:32 到 00:04）、omp 会话的改动记录、读码。

## 1. 结论

**通过。** 四件事都做完，验收清单八条在当前源码上逐条实测成立；黄金语料覆盖不到的那条规则（合成粗体加合成斜体先错切再描边）现在有一个拿 Electron 实测数当期望值的测试守着。「T6c 收尾」到此完成，T6a、T6b、T6c（三轮）全部通过。

omp 报告了三处对任务书的偏离，都成立，见 §5。

## 2. omp 的运行情况

22:25 派遣，23:29 结束，用时 64 分钟，退出码 0，没有 401 重派（`runs/T6c3-stroke-order/dispatch.log` 一行）。报告 23:29 定稿，晚于最后一次代码改动（22:42）与最后一轮验证（nextest 23:22、doctest 23:25、clippy 23:26、deny 与 machete 23:28），「最后一次改代码之后实测」这句话有它自己的日志作证。

## 3. 改动范围

- omp 会话的 `changes.jsonl` 共 49 条（22:30 到 23:29），源码改动 19 次，全部落在任务书允许的文件里；其中四次经 bash 写入，是 2.4 的拆分（整段截取到新文件）。
- 哈希清单：开工前 `runs/T6c3-crates-before.txt` 90 个文件，现在 93 个。新增三个（`tests/common/mod.rs`、`tests/common/text_raster.rs`、`tests/text_segment_units.rs`），消失零个，内容变了五个（`text/raster/glyph.rs`、`text/raster/glyph/bold.rs`、`text/raster/glyph/fallback.rs`、`tests/text_raster_parity.rs`、`tests/text_geometry_units.rs`）。与报告一致。
- 根 `Cargo.toml`、`Cargo.lock` 与开工前逐字节相同；受保护文件检查通过（896 个）；`git status` 里的遗留侧改动与开工前相同。

## 4. 验收清单逐条

| # | 条目 | 结果 |
|---|---|---|
| 1 | 四个测试与 `fallback.rs` 既有测试在且通过 | 成立。`bold.rs` 里 `bold_stroke_strokes_the_skewed_outline` 1 处、旧的 `bold_stroke_runs_in_unskewed_space` 0 处；187 个测试全过 |
| 2 | `render-text` 逐字节相同 | 成立（147 个文件全部 OK） |
| 3 | 三组对照数字不变 | 成立：537 对宽度逐位相同；205 / 353 / 1737，段全等 1730、图层全等 351；像素四类的数字与 T6c2 逐项相同 |
| 4 | `text/raster/*` 分支覆盖 ≥ 95%、单文件 ≥ 90% | 成立：196/200 = 98.00%（`bold.rs` 24/26 = 92.31%，`fallback.rs` 4/4，`glyph.rs` 20/22） |
| 5 | `text_raster_parity.rs` 没有跳过分支 | 成立（三个对照测试的 `grep -c 'config_path.is_file()'` 都是 0） |
| 6 | 没有超过 600 行的 `.rs`；测试数 | 行数成立（最长的是 `macos.rs` 559、`bold.rs` 532）；测试数是 187，不是任务书写的 185，见 §5 |
| 7 | 六项门槛 | 成立（构建、nextest 187 个、doctest、clippy、fmt、deny、machete 全部退出码 0） |
| 8 | 遗留文件没被改 | 成立 |

独立对照（`compare-text-layers.py`）：52/52 夹具、95 层全达标。Q14 计时：`text-geometry` 中位数 0.020 秒。

## 5. omp 报告的三处偏离

1. **「顺序写反时相差 0.5 像素以上」改成了四边差之和大于 0.5。** 成立：字号 800 时线宽 25，先直体描边再错切与直接描边错切轮廓的单边差理论上限是 `r·(√(1 + 0.25²) − 1) ≈ 0.385`，任务书要求的单边 0.5 达不到。这是任务书出的数不对。四边差之和大于 0.5 仍然能抓住写反的顺序。
2. **拆分后各文件的 `use` 按实际使用裁剪，三个没用到的辅助函数加了带 reason 的 `#[expect(dead_code)]`。** 成立：不裁剪，clippy `-D warnings` 会挂。辅助函数两份各留，没有合并。
3. **测试数 187 对任务书的 185。** 成立：任务书的 185 抄的是 omp 上一份报告里的数，评审脚本在 T6c2 源码上实际跑的是 186（`runs/T6c2-raster/review-run.log`）；这次净增一个测试。任务书里「18 个测试」也不对，拆分前是 15 个 `#[test]`（我把四个辅助函数也数进去了）。

## 6. 读码

- `bold.rs::bold_paths(commands, size)`：填充路径是 `path_from_commands` 的结果，描边路径是对同一条路径直接 `PathStroker::stroke`，线宽、斜接 4、平头、斜接连接不变；`skew` 参数与两处变换都删了。函数上方的注释引用了 Skia m112 的四个行号，说法与评审人在 T6c2 记录 §8.1 的推导一致。
- `fallback.rs`：填充路径 = 直体路径错切后；描边路径 = 对错切后的路径描边。
- `glyph.rs` 只改了第 171 行的调用。
- 新测试 `bold_italic_expansion_matches_electron_probe`（`#[cfg(target_os = "macos")]`）：期望值表与任务书的 10 行逐项相同，判定是四边差的绝对值之和 ≤ 0.02。它在当前源码上通过，说明 tiny-skia 的描边器与 Chromium 在 Fredericka 的 H、I、1、A、N 上、73.35 与 148 像素下的墨迹框扩张量相差不超过 0.02 像素。
- 拆分：`tests/common/mod.rs` 一行 `pub mod text_raster;`；主文件 `mod common;` 加 `use common::text_raster::*;`。两次全量测试的测试名集合对比（`runs/T6c2-raster` 与 `runs/T6c3-raster` 的 `review-run.log`）：只少了 `bold_stroke_runs_in_unskewed_space`，只多了它的替换与新测试；`text_geometry_units` 二进制里的 9 个分段测试原样出现在 `text_segment_units` 二进制里，名字一个不差。

## 7. 没做到位的核对（如实记录）

- 「测试体一个字符都不改」只在测试名与测试数的层面上核了。拆分前的整份文件没有副本（哈希清单只有摘要），omp 会话主记录里是分块读的，没有逐字节比对函数体。
- 新测试的余量没量：通过时断言不打印，四边差之和离 0.02 有多远不知道。要知道的话得在测试里加输出，不值得为此再动一次产品代码。
- 平台 crate 分支覆盖仍是 43/54 = 79.63%，与 T6c2 相同，处置仍等用户对纯 Rust 文字栈方案的裁决（T6c2 评审记录 §5、§9）。

## 8. 带进后续

- **T6p-2 的任务书必须写明「先错切，再在错切后的轮廓上描边」**，并以这次加的测试（`bold_italic_expansion_matches_electron_probe` 的 10 行期望值）为验收。
- 给 omp 的任务书里凡是从别的报告抄来的数字（测试数之类），要以评审脚本最近一次的输出为准；凡是自己算出来写进去的断言阈值（「相差 0.5 像素以上」之类），先算一遍能不能达到。
