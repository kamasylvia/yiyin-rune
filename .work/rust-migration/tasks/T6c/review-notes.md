# T6c 第一轮评审记录（2026-12-17）

派遣 13:28，omp 16:39 结束，191 分钟，退出码 0。报告 `tasks/T6c/omp-report.md`（156 行）。本记录是评审人在当前源码上重跑全部验证之后的结论；原始日志在 `runs/T6c-raster/`。

## 1. 结论

**第一轮不通过，需要第二轮收尾。** 像素对照本身在更正判定口径之后全部达标（九个用例 52 个夹具、95 层全过），没有达标的不是画质，而是下面五件事，连同 Q14 一起写进了 `tasks/T6c2-closeout.md`：

| # | 事项 | 性质 | 去向 |
|---|---|---|---|
| 1 | `text/raster/glyph/bold.rs` 去错切的符号反了，合成粗体加合成斜体时在错切加倍的轮廓上描边 | 实现缺陷（omp 未发现，黄金语料覆盖不到） | T6c2 §2.2 |
| 2 | crate 内对照测试把「图标段与合成粗体文字段都有」的层一律按图标容差判，必然挂一层 | 判定口径错误（任务书写得不严，omp 照做） | T6c2 §2.1 |
| 3 | `text/raster/*` 分支覆盖 79.20%，要求 ≥ 95% | 验收未达 | T6c2 §2.3 |
| 4 | `font/book.rs` 615 行，超过 600 行硬上限（T6b 时 589 行，本任务的 `system` 字段把它顶过线） | 约束违反 | T6c2 §2.4 |
| 5 | 两个 T5/T6b 对照测试被加了「配置文件不存在就跳过」，报告没提 | 测试被放宽；根因在评审人（§5.2） | T6c2 §2.5 |
| 6 | Q14：PingFang 按名字建字体触发按需字体激活，首次 2 秒上下 | 用户已定的顺序里排在 T6c 之后的小任务 | 并入 T6c2 §2.6 |

另外两处偏离读码后接受、登记不改：合成粗体与降级路线用 4 倍超采样再面积下采样（§4.2）；`raster/icon.rs` 476 行、`platform/macos.rs` 566 行超过 400 行目标但在 600 行上限内。

## 2. 工程门槛（评审脚本在当前源码上复跑）

| 项 | 结果 |
|---|---|
| `cargo build --locked` | 通过 |
| `cargo nextest run --all-targets` | 169 个测试，168 过、1 败（败的是 `text_raster_parity`，即 §1 第 2 项） |
| `cargo test --doc` | 通过 |
| `cargo clippy --all-targets --all-features --locked -- -D warnings` | 干净 |
| `cargo fmt --all -- --check` | 干净 |
| `cargo deny check` | advisories / bans / licenses / sources 全过 |
| `cargo machete` | 无未用依赖 |
| 分支覆盖率 | 见 §6 |
| release 构建 | 通过 |

生产代码里没有 `.unwrap()` / `.expect()`；`grep` 命中的各处都在 `#[cfg(test)]` 模块里（逐个核过所在行晚于测试模块的起始行）。

## 3. 对照

### 3.1 上一层的两组对照照旧通过

- `measure_parity`（T6a，测试名 `measure_matches_golden`）：比较 537 对，宽度逐位相同 537；不走系统回退的 510 对逐位相同 510；系统回退 27 对宽度最大差 0；墨迹框最大差非合成粗体 6.104e-5、合成粗体 228 对 1.878e-1（T6b 登记的根因，未变）。
- `text_geometry_parity`（T6b）：205 个夹具、353 个图层、1737 段；段全等 1730/1737，图层全等 351/353；钉死的 8 条已知项全部出现（清单里的位置没有差值会判失败，测试通过即说明都在）。

### 3.2 本任务的像素对照

crate 内 `text_raster_parity` 的数字：PingFang 纯文字 168 层，交并比最低 1.0000、平均差最大 0.000、逐像素全同 168；含合成粗体 15 层，交并比最低 0.9499、平均差最大 6.902；含图标 169 层，交并比最低 0.9791、平均差最大 3.399、逐像素全同 39。最后一行里挂了一层：`font-neoneon/dji_fc3582_small_dark3` 的 `text_0`（IoU 0.9791 < 0.985）。

独立对照（`yiyin-cli render-text` 之后 `compare-text-layers.py`，带 T6b 登记表）按更正后的口径重判（`runs/T6c-raster/recompare.log`；判定规则见 §3.3）：

**52/52 夹具通过，95 层全部达标。**

| 类别 | 层数 | 逐像素全同 | 交并比最低 | 平均差最大 | 要求 |
|---|---|---|---|---|---|
| PingFang 纯文字 | 37 | 37 | 1.0000 | 0.000 | ≥ 0.995、≤ 0.2 |
| 含合成粗体 | 15 | 0 | 0.9499 | 6.902 | ≥ 0.90、≤ 8.0 |
| 含图标（没有合成粗体文字） | 26 | 8 | 0.9965 | 0.171 | ≥ 0.985、≤ 2.0 |
| 混合（图标区） | 16 | — | 0.9978 | 0.311 | ≥ 0.985、≤ 2.0 |
| 混合（文字区） | 16 | — | 0.9670 | 4.025 | ≥ 0.90、≤ 8.0 |
| 已登记偏差（不计入判定） | 1 | — | 0.8258 | — | ≥ 0.80 |

按用例：`default` 12 纯文字 + 10 图标；`font-chunfeng` 4 合成粗体 + 4 混合；`font-qiantu`、`font-neoneon` 同；`font-fredericka` 3 合成粗体 + 4 混合 + 1 已登记；`temp-italic-color` 8 + 4；`temp-center` 4 + 4；`field-sign-custom` 9 + 4；`field-iso-red-big` 4 + 4。

颜色通道：两侧都不透明的像素上，预乘 RGB 的最大差在全部 95 层都是 0。

「T6b 带来的一层例外」只触发已登记的那一处（`font-fredericka` 同名夹具 `text_1` 宽 324 对 323，两段右移 1 像素，整层 IoU 0.8258 ≥ 0.80）。任务书预留的「最后一层画布高差 1」没有出现：两个夹具的最后一层 PNG 都是 27 行高，与黄金相同。

### 3.3 判定口径的两处更正（评审人一侧的问题）

**混合图层。** 任务书「通过标准」把「含图标段」的层一律按图标容差判，而那套容差（交并比 ≥ 0.985、平均差 ≤ 2.0）是只量图标段自己得出的。全语料里有 16 层（四个字体用例各四个夹具的第 0 层）同时有图标段和合成粗体文字段，例如 `font-neoneon/dji_fc3582_small_dark3` 的 `text_0`：210×34 的画布，图标段在列 30 到 73，右边是合成粗体的 `fc3582`。这类层的文字部分天然只有合成粗体的保真度，按图标容差判必然过线——挂的那一层 IoU 0.9791，图标区自己是 0.998。更正为：**图标段占的矩形（行列按段几何向外取整）按图标容差，其余像素按合成粗体容差，两个区的平均差各以本区像素数为分母，两区都达标才算达标**，单列一类 `mixed`。`compare-text-layers.py` 已照此改，crate 内的测试由 T6c2 改到同一口径。

**颜色门槛。** `compare-text-layers.py` 的缺省还卡着「预乘 RGB 平均差 ≤ 1.0」与「黄金不透明处最大差 ≤ 4」，这两条不在任务书的通过标准里，而且是在重复判 alpha：一侧半透明的边缘像素，颜色差来自覆盖率差，alpha 的交并比与平均差已经判过；旧口径的 23 个不通过夹具里，除 16 个混合层外，另外 7 个都只挂在这两条上。更正为：**只在两侧都不透明的像素上卡最大差（≤ 4），预乘平均差只报告、不卡**（显式给了 `--max-rgb-mad` 才卡）。

改动都在评审侧：`tools/compare-text-layers.py`、`tools/compare-summary.py`（登记层单列一行）、新增 `tools/recompare-text.sh`（对已保存的输出重判，不再跑 CLI）。`tools/selftest-compare.py` 加了 6 项（混合层的四种情形、颜色门槛的两种情形），自检 40/40（`runs/t6c-review/selftest-compare.log`）。

## 4. 读码

### 4.1 去错切的符号反了（缺陷）

规格（任务书 §4 第 171 行）：描边在去掉 `T` 的空间里做，先把错切去掉、描边、再乘回去。实现 `bold.rs::mask_from_commands` 用的是「乘 `(1, 0, −0.25, 1)` 去错切，描边后乘 `(1, 0, +0.25, 1)` 加回」。omp 在报告「可疑但照搬」第 2 条里说这个 `−0.25` 与 `font/glyph.rs` 的 `SYNTHETIC_ITALIC_SKEW` 一致。

推一遍坐标：

1. 平台层 `outline_transform(skew) = CGAffineTransformConcat(text_transform(skew), scale(4, 1))`。`CGAffineTransformConcat(t1, t2)` 是先做 `t1` 再做 `t2`——评审人用 pyobjc 实测：点 (1, 1) 映到 (5, 1)，不是 (4.25, 1)。所以轮廓命令的坐标是 `x = 4·(x₀ + 0.25·y₀)`、`y = y₀`（y 向上）。
2. `path_from_commands` 取 `(x, −y)` 再乘 `scale(1/4, 1)`，得到 y 向下坐标里的 `(x₀ − 0.25·Y, Y)`。也就是说，平台给出的路径在 y 向下坐标里的错切是 **−0.25**，正是 Skia 合成斜体在设备空间的 `skewX = −1/4`。
3. 去掉它要算 `X + 0.25·Y`，即 `Transform::from_row(1, 0, +0.25, 1, 0, 0)`；描边后乘回 `from_row(1, 0, −0.25, 1, 0, 0)`。

现在两处符号都反了：去错切把路径推到 −0.5 的错切，描边，再拉回 −0.25。结果是竖画的横向加粗量约少一成并带纵向偏移（竖画在 −0.5 错切下描边，法向再被 +0.25 错切，横向半宽是 0.894·w/2 而不是 w/2）。黄金语料里没有「合成粗体 + 合成斜体」的段，所以对照数字看不出来；覆盖率里 `raster/glyph.rs` 第 167 行与 `bold.rs` 第 193、206 行的分支也正好都没执行到。修法与单元测试要求见 T6c2 §2.2。

### 4.2 4 倍超采样（接受，登记）

规格 §4 允许「用 tiny-skia 把路径画到小位图上取 alpha」，omp 在 `rasterize_paths` 里改成先按 4 倍尺寸画再做面积下采样，合成粗体与降级路线共用；图标没有用（试过，个别原本近乎全同的图标层反而变差，已回退）。理由是 tiny-skia 的抗锯齿只有 1/16 档覆盖率，Chromium 是解析抗锯齿。omp 的探针（报告「校准与实验结论」）：直接描原轮廓再填平均差 8.65；填充与描边轮廓分别画再下采样 6.902；8 倍超采样、EvenOdd、`resolution_scale = 4` 都没有改善。结果 15 层合成粗体最低 0.9499/6.902，过线。这是同一绘制规则的更细覆盖率近似，线宽、斜接、平头都按规格，评审人接受为已登记的偏离，T6c2 不改。

### 4.3 四处重构确认为纯重构

- `text/layers.rs`：`build_layers_with_canvas(...) -> Result<Vec<(LayerGeometry, u32)>, Error>>`，`build_layers` 委托它并丢弃画布高。
- `text/measure.rs`：`for_each_glyph(book, font, text, visit) -> f32`，`measure` 改为回调复现层级语义，累加顺序未动（`measure_matches_golden` 537 对逐位相同是直接证据）。
- `font/book.rs`：`Face` 加 `pub(crate) system: bool`，四个来路填值（内置与运行时加入的字体 false，PingFang 与回退 true）。
- `font/glyph.rs`：`OutlineSink` 与 `bold_stroke_ratio` 改 `pub(crate)`。

`changes.jsonl`（§5.1）里这四个文件的改动块逐条看过，没有超出上述范围的内容。

## 5. 改动范围

### 5.1 审计依据换了

`crates/` 未入 git，此前只靠派遣前的哈希清单（`runs/T6c-crates-before.txt`）知道「哪些文件变了」。这次发现 omp 的会话目录里有一份 `changes.jsonl`（`~/.omp/agent/sessions/<工作区>/<会话>/changes.jsonl`），逐条记着时间、工具、路径、改动位置与新内容，经 bash 写入的也算。本次会话 117 条，时间从 13:40:22 到 16:37:05，覆盖 omp 的全部文件改动。按它核对：

- 允许范围内的：`text/raster/*`（新）、`text/icon.rs`（只动测试，3 次）、`yiyin-platform/src/{lib,stub,macos,macos_tests}.rs`、`yiyin-platform/tests/platform.rs`、`yiyin-cli/src/{main,text_geometry,render_text}.rs`、四处重构、根与两个 crate 的 `Cargo.toml`、新测试文件。
- 范围外但属测试文件、且事出有因的：`tests/geometry_parity.rs`、`tests/text_geometry_parity.rs`，见 §5.2。
- 临时文件 `yiyin-platform/src/macos.rs.tmp`：13:47 拆测试时建的，已删，盘上没有。
- omp 把三份覆盖率日志（`cov.log`、`cov2.log`、`cov3.log`）写进了评审输出目录 `runs/T6c-raster/`。任务书写的是「不改 `.work/` 下的其它任何文件」，字面上越界了，只是日志、且已被评审脚本的同名输出覆盖；T6c2 的任务书里指定 omp 自己的日志放 `tasks/T6c2/`。
- 遗留文件与黄金语料没有被动过：保护文件检查（896 个）只报出评审人自己改的三个工具脚本与新挪的 `golden-meta/libvips-srgb.icc`。

### 5.2 两个对照测试被放宽（根因在评审人）

`changes.jsonl` 记录：15:14:53 编辑 `tests/geometry_parity.rs`（第 92 行起），15:15:02 编辑 `tests/text_geometry_parity.rs`。两处都是把「直接读 `<用例>/effective-config.json`」改成「先算 `config_path`，文件不存在就 `continue`」。omp 的报告没有提这两处。

原因是评审人的 T7 准备工作：抽出来的 ICC 配置文件被放在了 `golden-meta/icc/`。而这两个测试都把 `golden-meta/` 的一级子目录逐个当成用例去读 `effective-config.json`，多出来的 `icc/` 让它们 panic；omp 为了让测试过，加了跳过分支。

处理：评审人已把文件挪到 `golden-meta/libvips-srgb.icc`（根下的文件，不是子目录；`golden-meta/` 根下本来就只有文件和用例目录），`extract-icc.py`、T7 任务书与 GOAL-STATE 里的路径同步改了。T6c2 要求 omp 把两处跳过撤掉，恢复成读不到就失败——对照测试对缺失的数据必须大声失败，不能静默少比一个用例。

### 5.3 依赖

根 `Cargo.toml` 的 `[workspace.dependencies]` 只多了三行：`resvg`（0.45，`default-features = false`）、`png`（0.17）、`objc2-core-graphics`（0.3，十个 feature），没有删行。`Cargo.lock` 新增 16 个包（`base64`、`data-url`、`euclid`、`float-cmp`、`imagesize`、`kurbo`、`pico-args`、`resvg`、`rgb`、`roxmltree`、`simplecss`、`siphasher`、`svgtypes`、`usvg`、`xmlwriter`），全在 resvg 的依赖树里，全是纯 Rust；没有包被移除或换版本。符合用户 2026-12-17 18:20 定的纯 Rust 原则。

## 6. 覆盖率

评审脚本在当前源码上量（`cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/'`）：

| 文件 | 分支 | 未执行到的分支在哪 |
|---|---|---|
| `raster/canvas.rs` | 11/12 | 一处尺寸换算失败的早退 |
| `raster/gamma.rs` | 14/14 | — |
| `raster/glyph.rs` | 19/24 | 第 167 行（合成粗体带错切）、222/224/227（合成时尺寸溢出与空掩码）、254（颜色串不合法）、256（表号越界） |
| `raster/glyph/bold.rs` | 31/44 | 52–104 行的退化尺寸与溢出早退、193/204/206（错切路径与描边失败） |
| `raster/glyph/fallback.rs` | 4/4 | — |
| `raster/icon.rs` | 100/128 | 95、184、197、211（根元素扫描的分支）、230–233（viewBox 解析失败）、377–383、408（固有尺寸与映射的报错）、427、429（usvg 解析失败、画布无效） |
| `raster/mod.rs` | 0/0 | `RasterImage::encode_png` 只有 CLI 与 doctest 调用，llvm-cov 不计 doctest，所以行覆盖是 0；它没有分支 |
| **合计** | **179/226 = 79.20%** | 要求 ≥ 95% |

另两项达标：`text/icon.rs` 77/80 = 96.25%（要求 ≥ 95%）；`yiyin-platform` 的 `macos.rs` 行覆盖 316/330 = 95.8%（要求新增部分 ≥ 90%）。

omp 报告里写的也是 79.2%，与实测一致。差 36 个分支；`icon.rs`、`bold.rs`、`glyph.rs` 三个文件里可达的分支基本都得补到。

## 7. 行数上限

| 文件 | 现在 | T6b 评审时 | 判定 |
|---|---|---|---|
| `font/book.rs` | 615 | 589 | **超 600 行硬上限**（T6c2 拆） |
| `platform/macos.rs` | 566 | — | 超 400 行目标，未超上限（测试已在 `macos_tests.rs`） |
| `raster/icon.rs` | 476 | — | 超 400 行目标，未超上限（测试已在 `icon_tests.rs`） |

## 8. 任务书自身的问题（评审人）

1. 「通过标准」的混合层口径（§3.3）。
2. 对照脚本的颜色缺省门槛（§3.3）。
3. 验收清单第 5 条写「青色 `#00ffff` 落第 3 档」，是笔误：第 3 节的选档公式给 2，评审人探针数据里青色也是 2。omp 按公式与探针做了 2 并在报告里登记，处理正确。
4. 评审脚本三处：`$SUMMARY）` 后面紧跟全角括号，macOS 自带的 bash 3.2 在 `set -u` 下报 unbound variable，脚本在收尾前中断（52 个夹具的对照已落盘，收尾三步手工补跑）；nextest 的过滤串写成了 `measure_parity`，真名是 `measure_matches_golden`，一个测试都没跑（全量 nextest 里有它、已过，另单独跑了一遍看输出）；依赖锁差异的过滤写成了 unified diff 的 `+`/`-`，实际是普通 diff 的 `>`/`<`，「新增的包」一直打印为空。三处都已改，`review-t6.sh`、`review-t7.sh` 里同样的变量写法也改了。
5. `golden-meta/icc/`（§5.2）。

## 9. 要请用户裁决的事项（纯 Rust 原则）

用户 2026-12-17 定：能用纯 Rust 的都用纯 Rust，有明显缺陷的交用户裁决。T6c 的像素成绩建立在两处系统框架上，都在 `yiyin-platform`：

1. **CoreText 查系统字体、取表、缺字回退**（T6a 落地，T6c 沿用）。纯 Rust 的 fontdb 看不到按需下载的 PingFang；系统回退的级联没有纯 Rust 实现。
2. **CoreGraphics 出字形掩码、CoreText 取合成粗体的轮廓**（T6c）。纯 Rust 的降级路线已经实现（`raster/glyph/fallback.rs`，ttf-parser 轮廓 + tiny-skia），但保真度明显低：评审人当初拟合的交并比 0.69 到 0.936，CoreGraphics 路线是 0.999 以上，PingFang 文字层 168 层逐像素全同。

这两处维持现状是有意为之（任务书写明「macOS 上字形掩码走 CoreGraphics」），但按新原则应当由用户确认。T6c2 不改变这一点。

## 10. 第二轮的验证口径

`tasks/T6c2-closeout.md`。评审脚本 `tools/review-t6c2.sh`（输出到 `runs/T6c2-raster/`）：在第一轮的全部检查之外，多三项——`render-text` 对九个用例的输出与第一轮逐字节相同（清单 `runs/T6c-raster/render-output.sha256`，147 个文件）、`text-geometry` 的耗时中位数 < 1 秒、两个对照测试恢复成「读不到配置就失败」。
