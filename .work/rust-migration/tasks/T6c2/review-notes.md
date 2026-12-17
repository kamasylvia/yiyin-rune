# T6c2 评审记录

日期：2026-12-17 22:20。评审依据：任务书 `tasks/T6c2-closeout.md`、omp 报告 `tasks/T6c2/omp-report.md`、评审脚本 `tools/review-t6c2.sh` 在当前源码上的输出（`runs/T6c2-raster/review-run.log`）、omp 会话的改动记录、读码。

## 1. 结论

**验收清单十条在当前源码上逐条实测都成立；但第 2 件事背后是评审人的规格错误，T6c2 有条件通过。**

- 通过的五件：2.1 混合层分区判定、2.3 `text/raster/*` 分支覆盖、2.4 `font/book.rs` 拆分、2.5 撤掉两个对照测试的跳过、2.6 Q14（PingFang 按描述符从文件建）。
- 2.2「去错切的符号」：omp 把符号改正了（平台轮廓在 y 向下坐标里的错切是 −0.25，这一步推导没错），也照任务书把顺序改成了「先描边再错切」。**而任务书要求的这个顺序是评审人写反的**，Chromium 112 的实际行为是「先错切，再在错切后的轮廓上描边」。omp 没有责任：它按任务书实现，并用单元测试 `bold_stroke_runs_in_unskewed_space` 把任务书的顺序钉住了。证据见 §8.1。
- 黄金语料里没有「合成粗体 + 合成斜体」的段，所以所有对照数字与逐字节清单都不受这个错误影响；用户在内置字体上同时开粗体与斜体时，墨迹框偏 0.02 到 0.38 像素（随字号与字形）。
- 交给 T6c3（`tasks/T6c3-stroke-order.md`）：把顺序改回来、换测试、加一个拿 Electron 实测数当期望值的测试；另有两件收尾一并在 T6c3 做：`text_raster_parity.rs` 第 492 行还留着「配置不存在就跳过」，以及两个测试文件超过 600 行硬上限（`tests/text_raster_parity.rs` 705 行是本轮改出来的，`tests/text_geometry_units.rs` 791 行是 T6b 留下、T6b 评审时我漏掉的）。

## 2. omp 的运行情况

- 19:08 派遣，21:38 结束，用时 150 分钟整：`runs/T6c2-closeout/dispatch.log` 只有一行「第 1 次尝试结束，exit=1」，标准错误末尾是 `--max-time reached before the run ended`。是时限到了，不是 401。
- 报告 21:33 写完（120 行，六件事、验收十条逐条有数字）。报告定稿之后 21:33:20 又改了一次 `crates/yiyin-platform/src/macos_tests.rs`（把 `named_font_falls_back…` 拆成两个测试），随后重跑 clippy（21:34）、平台 crate 的 nextest（21:36）、全量 nextest（21:38，被掐断）。所以报告里「最后一次改代码之后全部重新跑过」对全量测试这一项没有它自己的证据；评审脚本在当前源码上重跑，补上了这一条（§4）。
- omp 在时限内没做完的只有最后那一轮全量测试的收尾，报告本身完整。

## 3. 改动范围

- omp 会话目录的 `changes.jsonl` 共 70 条（19:15 到 21:38），其中源码与配置的改动 35 次。用 `runs/t6c2-review/list-changes.py` 压成清单逐条核过：全部落在任务书「硬约束」第 1 条的允许清单里。经 bash 写入的只有一次：`font/book.rs` 用 `head -n 415` 截断，把测试模块从第 416 行起切掉。
- 哈希清单：开工前 `runs/T6c2-crates-before.txt` 88 个文件，现在 90 个（`runs/t6c2-review/crates-after.txt`）。新增两个（`crates/yiyin-core/src/font/book_tests.rs`、`crates/yiyin-platform/src/macos_pingfang.rs`），消失零个，内容变了 12 个：`font/book.rs`、`text/raster/canvas.rs`、`text/raster/glyph.rs`、`text/raster/glyph/bold.rs`、`text/raster/glyph/fallback.rs`、`text/raster/icon.rs`、`text/raster/icon_tests.rs`、`tests/geometry_parity.rs`、`tests/text_geometry_parity.rs`、`tests/text_raster_parity.rs`、`platform/macos.rs`、`platform/macos_tests.rs`。与报告第 10 条一致。
- 根 `Cargo.toml` 只多两个 feature（`objc2-core-foundation` 的 `CFURL`、`objc2-core-text` 的 `CTFontManager`）；`Cargo.lock` 与开工前逐字节相同。受保护文件检查通过（896 个）。
- 拆分核对（验收第 4 条「断言原样保留」）：哈希清单只能说明 `book.rs` 变了，没有改动前的副本。omp 会话的主记录里存着那次改动的差异（`runs/t6c2-review/extract/03_204.txt`，用 `extract-session.py` 抽出）：从 `book.rs` 删掉的是第 416 到 617 行，去掉模块的 4 格缩进后，前 201 行与现在的 `book_tests.rs` 201 行**逐行相同**，第 617 行是模块的闭括号。

## 4. 工程门槛（`review-t6c2.sh`，21:41 到 22:16）

| 项 | 结果 |
|---|---|
| `cargo build --locked` | 通过 |
| `cargo nextest run --all-targets` | 通过（185 个测试） |
| `cargo test --doc` | 通过 |
| clippy `-D warnings`、fmt、deny、machete | 通过 |
| `cargo build --release --locked` | 通过 |
| 行数上限 | `font/book.rs` 415、`platform/macos.rs` 559、`platform/macos_pingfang.rs` 142、`raster/glyph/bold.rs` 490。**超过 600 行的两个都是集成测试文件**：`tests/text_geometry_units.rs` 791、`tests/text_raster_parity.rs` 705（见 §8.3） |
| 生产代码里的 `unwrap` / `expect` | 扫描列出的全部在 `#[cfg(test)]` 模块或 `tests/` 目录里 |
| `git status` | 遗留侧的改动与开工前相同（T0 的插桩，13 个文件），没有新的遗留文件被改 |

## 5. 覆盖率（分支，`--ignore-filename-regex '(tests|benches)/'`）

| 文件 | 分支 | 行 |
|---|---|---|
| `raster/canvas.rs` | 12/12 | 139/149 |
| `raster/gamma.rs` | 14/14 | 168/168 |
| `raster/glyph.rs` | 20/22（90.91%） | 246/248 |
| `raster/glyph/bold.rs` | 28/30（93.33%） | 353/360 |
| `raster/glyph/fallback.rs` | 6/6 | 78/78 |
| `raster/icon.rs` | 122/122 | 340/340 |
| **`text/raster/` 合计** | **202/206 = 98.06%** | |

验收第 3 条成立（合计 ≥ 95%，单文件 ≥ 90%）。没执行到的 4 个分支与报告的逐条说明一致：`bold.rs` 两处 `Path::transform(…)?` 的失败分支（第 200、214 行）、两处 `u32::try_from(…).ok()?` 的失败分支（第 76、77 行），都是有限坐标下到不了的防御分支，保留 `?`。`uncovered.py` 另外列出的 `bold.rs` 第 342 到 350 行与 `glyph.rs` 第 251 行的零计数区域在测试代码里，不计。

**平台 crate 的分支覆盖是 43/54 = 79.63%，低于 95% 的下限，这一条 T6c2 的任务书没有要求，是我的遗漏，如实记录**：`macos.rs` 30/34（这 4 个是 T6c 第一轮就有的，第一轮评审时平台 crate 就是 88.24%，当时任务书只要求 `text/raster/`），`macos_pingfang.rs` 13/20（本轮新增 7 个）。没执行到的都是环境相关或防御性的分支：描述符装载里的老系统固定路径（第 32 行）、`/System/Library/AssetsV2` 读不到（第 36 行）、资源目录读不到（第 48 行）、找不到文件（第 62、85 行）、`CFURL` 建不出（第 90 行）、描述符数组为空（第 96 行）、属性缺失或类型不符（第 106、109 行）；`macos.rs` 里是编译期求值的 `const fn linear_coverage`（第 172 到 180 行，运行时不会执行）、`GlyphFont` 的 `Debug` 实现（第 190 行）、掩码生成里一连串 `?` 的早退路径（第 262 到 319 行）。处置等用户对纯 Rust 文字栈方案的裁决：走纯 Rust，`yiyin-platform` 的 CoreText / CoreGraphics 路线会被 T6p-2 取代，这些代码随之删除；不走，就并进下一份任务书，按 `text/raster/` 的办法把到不了的去掉或逐条说明、把测得到的补上。

## 6. 对照（全部在当前源码上重跑）

- `measure_matches_golden`：537 对，宽度逐位相同 537；不走系统回退的 510 对逐位相同 510；系统回退 27 对宽度最大差 0；墨迹框最大差非合成粗体 6.104e-5、合成粗体 1.878e-1。与第一轮相同。
- `text_geometry_parity`：205 个夹具、353 个图层、1737 段；段全等 1730/1737，图层全等 351/353；8 条已知项全部出现。与第一轮相同。
- `text_raster_parity`（crate 内，四类）：PingFang 纯文字 168 层逐像素全同 168；含合成粗体 15 层 IoU 最低 0.9499、平均差最大 6.902；含图标 153 层 IoU 最低 0.9879、平均差最大 0.759（39 层逐像素全同）；混合 16 层图标区 IoU 最低 0.9978、平均差最大 0.311，文字区 IoU 最低 0.9670、平均差最大 4.025。与任务书给的核对值逐项相同。
- 独立对照（`compare-text-layers.py`，九个用例 52 个夹具）：52/52 通过；95 层全部达标（纯文字 37 层逐像素全同、合成粗体 15 层、含图标 26 层、混合 16 层分区都过、登记层 1 层没崩）。
- 逐字节：`render-text` 输出对清单 `runs/T6c-raster/render-output.sha256` 核了 147 个文件，全部 OK。
- Q14 计时：`text-geometry` 在 `default/sony_a7m4_square` 上新进程 5 次 0.021 到 0.022 秒，中位数 0.021 秒（要求 < 1 秒；第一轮 2.0 秒上下）。

## 7. 验收清单逐条

| # | 条目 | 结果 |
|---|---|---|
| 1 | `text_raster_parity` 通过，四类数字 | 成立，见 §6 |
| 2 | 2.2 的三个核心单元测试与平台前提测试在且通过 | 在且通过；但 `bold_stroke_runs_in_unskewed_space` 钉的是任务书的错顺序，要在 T6c3 换掉 |
| 3 | `text/raster/*` 分支覆盖 ≥ 95%、单文件 ≥ 90%，到不了的有依据 | 成立，见 §5 |
| 4 | `font/book.rs` ≤ 600 行，断言原样保留 | 成立，见 §3 |
| 5 | 两个上层对照测试没有跳过分支，数字不变 | 成立（`grep -c 'config_path.is_file()'` 都是 0） |
| 6 | Q14：三处入口改完、回落在、三个单测过、计时 < 1 秒 | 成立（中位数 0.021 秒） |
| 7 | `render-text` 逐字节相同 | 成立（147 个文件） |
| 8 | `measure_matches_golden` 数字不变 | 成立 |
| 9 | 六项门槛 omp 自己跑过 | 全量 nextest 那一次被时限掐断；评审脚本重跑全过 |
| 10 | 改动范围 | 成立，见 §3 |

## 8. 读码

### 8.1 描边与错切的先后（评审人的规格错误）

T6c 任务书 §4 第 171 行写「描边在去掉 `T` 的空间里做，先把错切去掉、描边、再乘回去」，T6c2 任务书 §2.2 照此要求，并让降级路线也改成一致。这是我从 Skia 源码推出来的，推反了。三条证据：

1. **Skia m112 源码**（`runs/t6c-prep/refs/skia/`）。`SkScalerContext_mac_ct.cpp` 第 131–134 行，`computeMatrices` 算出的 `skTransform` 交给 CoreText，它已经含字号、横向缩放与伪斜体错切 `fPreSkewX`；第 648–676 行 `generatePath` 用它调 `CTFontCreatePathForGlyph`，所以交出来的路径已经带错切。`SkScalerContext.cpp` 第 746–797 行 `internalGetPath`：有描边时先乘 `getMatrixFrom2x2` 的逆，描边，再乘回去；而 `getMatrixFrom2x2`（第 801–805 行）**只含设备矩阵 `fPost2x2`**，不含 `fPreSkewX`。所以描边作用在带错切的轮廓上。（我中途把这个函数误读成「整个二乘二矩阵」而一度认为任务书是对的；把定义读到底之后才确认写反。）
2. **Electron 24.8.8（Chrome 112.0.5615.204）的留出验证**。探针 `probes/bold-italic-probe/`：`main.js` 在真实运行时里量四个内置字体、五个字号、四种字体串、十个字符的 `measureText` 墨迹框（`result.json`，800 项）；`analyze.py` 把「italic bold 减 italic」的四边扩张量与两种顺序的预测逐项比。40、73.35、148 像素下「先错切再描边」四个数逐项相等（误差 0.000），「先描边再错切」每边差 0.02 到 0.38 像素；全部 200 项里 188 比 12，那 12 项是 12、20 像素下纵向 hint 的干扰。
3. **skia-python 的真实缩放器**（`runs/t6c2-review/skew-stroke-order.py`）同样的结果：73 像素的「A」逐像素相同。

第一轮降级路线（`fallback.rs`）的做法本来是对的。

顺带查清两件事，写进了 T6c3 任务书：skia-python 自带的是 Skia m144，不是 Chromium 112 的 m112，伪粗体线宽 m144 恒为字号的 1/32，m112 是 9 像素 1/24 到 36 像素 1/32 的插值（`SkTextFormatParams.h` 第 19–26 行；Electron 探针在 20 像素下量到的扩张量也偏向插值），36 像素以上两者相同，`bold_stroke_ratio` 不用改。另：skia-python 的 `drawTextBlob` 在 macOS 上出的字形仍经过 CoreGraphics，不是纯路径填充，此前记的「无 hinting + 色调曲线 0.9443」因此作废（已在 GOAL-STATE 更正）。

### 8.2 Q14 的实现（`platform/macos_pingfang.rs`，142 行）

- 做法：每个进程一次 `CTFontManagerCreateFontDescriptorsFromURL(PingFang.ttc)`，缓存描述符与 PostScript 名；`named_ct_font` 遇到 `PingFang` 开头且缓存里有同名描述符的名字就用 `CTFontCreateWithFontDescriptor`，否则回落 `CTFont::with_name`。三处入口（`font_with_postscript`、`make_ct_font` 的系统字体分支、`fallback_font` 的基准字体）都走它。
- 等价性有平台单测守着：`pingfang_descriptor_font_matches_named_font` 在三个字号、20 个汉字、四个横向相位、两个纵向相位、两种错切下比较掩码与轮廓；`named_font_falls_back_for_non_pingfang`、`named_font_falls_back_for_missing_pingfang_face` 守回落路径。`measure_matches_golden` 537 对与逐字节清单都没变，是独立于单测的证据。
- 两处观察（不是缺陷，记录）：① 找文件时在排序后的资源目录里取第一个含 `PingFang.ttc` 的；若机器上有多个版本的资源目录，可能取到旧的。取到后仍按 PostScript 名匹配描述符，匹配不上就回落按名建，结果正确、只是慢。② `CachedDescriptors` 上手写的 `unsafe impl Send` / `Sync` 可能是多余的：objc2-core-foundation 0.3.2 的 `retained.rs` 第 420、426 行对 `T: Send + Sync` 已有实现，`CTFontDescriptor` 是否满足没有核到，留给后面顺手看。
- `#![deny(unsafe_code)]` 加逐处 `#[expect(unsafe_code, reason = …)]` 与 `// SAFETY:` 注释，符合要求。

### 8.3 其它观察

- `tests/text_raster_parity.rs` 第 491–494 行还有「配置不存在就 `continue`」。与 T6c2 2.5 反对的是同一类静默跳过（根因相同：评审人曾往 `golden-meta/` 放了子目录）。任务书只点了另外两个测试，omp 没有越界去改它。交给 T6c3。
- 两个集成测试文件超过 600 行硬上限：`tests/text_raster_parity.rs` 705 行（本轮加分区判定后涨出来的， omp 改了这个文件却没有按硬约束第 3 条拆）；`tests/text_geometry_units.rs` 791 行（T6b 留下，T6b 评审时我漏了）。都交给 T6c3，只搬不改。
- 混合层判定（2.1）的实现与评审侧 `compare-text-layers.py` 口径一致：图标段矩形向外取整取并集为图标区，平均差分母是本区像素数，两区各按各的容差。`classify` 用「字体串粗体且首字族不是 PingFang SC」判合成粗体，与 T6 的字面选择规则一致。
- `rasterize_paths` 去掉的三处检查（`width_i <= 0 || height_i <= 0`、`min_y` / `max_x` / `max_y` 的有限性）推导成立：宽高是上取整减下取整再加 2，恒 ≥ 2；四个极值要么都有限、要么 `min_x` 是无穷。合成粗体四个用例的对照数字没变，说明没有改到行为。

## 9. 带进 T6c3 与后续

| 事项 | 去处 |
|---|---|
| 描边顺序改回来；换测试；加 Electron 实测数当期望值的测试（容差 0.02 像素） | T6c3 §2.1、§2.2 |
| `text_raster_parity.rs` 的跳过分支改严格 | T6c3 §2.3 |
| `tests/text_raster_parity.rs`、`tests/text_geometry_units.rs` 拆到 600 行以内 | T6c3 §2.4、§2.5 |
| 平台 crate 分支覆盖 79.63%（低于 95%） | 等用户对纯 Rust 文字栈的裁决后定：走纯 Rust则随 `yiyin-platform` 的系统框架路线删除；不走则并入下一份任务书 |
| `macos_pingfang.rs` 多份 `PingFang.ttc` 时取第一个；手写的 `Send` / `Sync` 可能多余 | 记录，不单独处理 |
| 合成粗体加合成斜体的顺序，纯 Rust 光栅器（T6p-2）必须照「先错切再描边」 | 写进 T6p-2 任务书 |

## 10. 评审人这一轮自己改动的文件

- `runs/t6c2-review/`：`list-changes.py`（把 `changes.jsonl` 压成清单）、`extract-session.py`（从会话主记录抽长文本块）、`uncovered.py`（列 cov.json 里没执行到的区域）、`skew-stroke-order.py`、`crates-after.txt`、`review-run.log`、`extract/`。
- `probes/bold-italic-probe/`：`main.js`、`index.html`、`package.json`、`analyze.py`、`result.json`。
- 新任务书 `tasks/T6c3-stroke-order.md` 与评审脚本 `tools/review-t6c3.sh`。
- 产品代码（`crates/`）一处没改。

## 11. 教训（已写进 GOAL-STATE §7 与 memory）

- 黄金语料对不出来的规则，写进任务书前先用真实运行时做一次留出验证；从源码推矩阵变换时把每个构造函数的定义读到底。
- 任务书的硬约束（600 行上限、95% 覆盖下限）要同时写进验收清单，否则 omp 只对验收清单负责：平台 crate 的覆盖与测试文件的行数都是这样漏的。
- omp 跑满时限不一定丢报告：报告在实现完成时就写完了，掐断的是最后一轮验证。评审脚本在当前源码上重跑本来就是必做项，所以这类超时不影响结论，只是评审要多花半小时。
