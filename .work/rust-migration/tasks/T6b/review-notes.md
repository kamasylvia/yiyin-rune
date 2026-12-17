# T6b 评审记录（文字分段与图层几何）

> 评审人写的记录，与 omp 的实施报告 `omp-report.md` 并列。日志在 `../../runs/T6b-layout/`（`review-run.log`、`compare-text-geometry.json`；登记表的验证在 `../../runs/t6b-prep/verify-known.log`）。
> 评审日期：2026-12-17。结论：**通过，带 8 处登记在册的已知偏差**——偏差的根因在 T6a 的合成粗体墨迹框，不在 T6b 的分段与排版。

## 1. 派遣经过

- 第一次 10:14 派遣，10:25 被模型接口的 401 掐断，一个文件都没写（日志留作 `omp-*.dispatch1.log`）。
- 给 `dispatch-omp.sh` 加了「401 自动重派」后，10:29 重派；一次跑完，12:02 以退出码 0 结束，用时 93 分钟。

## 2. 验收清单实测（`review-t6b.sh`，`review-run.log`）

| # | 条目 | 结果 | 证据 |
|---|---|---|---|
| 1 | `text_geometry_parity` 达到通过标准 | **部分达成，其余登记为已知偏差（§3）** | `TEXT_GEOMETRY_PARITY_EXIT=0`：205 个夹具、353 个图层、1737 段；段全等 1730/1737（全部逐位精确），图层全等 351/353。差的 7 段与 1 个图层宽度全在两个内置字族粗体图层里 |
| 2 | `yiyin-cli text-geometry` 经 `compare-text-geometry.py` 独立对照 | 同上；带登记表后通过 | `COMPARE_TEXT_GEOMETRY_EXIT=1`（不带表）：203/205 个夹具全等，8 处差异与 crate 内对照逐条相同。带登记表重跑（`verify-known.log`）：205/205、图层 353/353、段 1737/1737，登记的已知偏差 8 处，`RESULT: PASS` |
| 3 | T3 默认配置逐字节、T5 几何对照照旧通过 | 通过 | `default_serialization_matches_js_number_and_key_order`、`geometry_parity` 在 131 个通过之列 |
| 4 | 门槛 | 七项全过，release 构建也过 | `BUILD_LOCKED`、`NEXTEST`（131 个测试通过，0 跳过）、`TEST_DOC`、`CLIPPY`、`FMT`、`DENY`、`MACHETE`、`BUILD_RELEASE` 的退出码都是 0 |
| 5 | proptest | 在，七项都有 | `tests/text_geometry_props.rs`：`get_font_spelling_matches_reference`、`merge_font_param_truth_table`、`get_max_font_param_reference`、`segment_x_chain_and_canvas_width`、`js_trim_differs_only_on_feff_and_0085`、`svg_natural_size_units`、`svg_natural_size_view_box`、`template_height_parse_and_serialize` |
| 6 | 新增模块分支覆盖率 ≥ 95% | 任务书点名的三个模块达标；另两个新增文件有一个没到 | `segment.rs` 32/32、`layout.rs` 44/44、`layers.rs` 3/4，合计 79/80 = 98.75%；`text/` 整体 95.58%。omp 另外拆出的 `font_param.rs` 36/36，`icon.rs` 71/80 = 88.75%（§4 第 2 条） |
| 7 | 报告 | 完整 | 模块清单、实现位置对照表、`Template.height` 改动说明、已知误差单列、对任务书的更正三条、可疑但照搬的地方九条、没做的事、验证记录 |
| 8 | 没有遗留文件被修改 | 成立 | `PROTECTED_CHECK` 只报了 `tools/compare-text-layers.py` 与 `tools/selftest-compare.py`，都是评审人在 omp 运行期间自己改的；`rust/`、`scripts/legacy-batch/`、语料、对照数据没变。根 `Cargo.toml`、`Cargo.lock` 与派遣前相同 |

## 3. 8 处已知偏差：合成粗体墨迹框越过整数边界

T6a 评审时接受过一条容差：四个内置字族（春风楷、千图小兔、FrederickatheGreat、Neoneon）没有粗字面，粗体靠描边合成，墨迹框与 Chromium 最多差 0.19 像素（`tasks/T6a/review-notes.md` §3.5 第 4 条），当时写明「会带进 T6b 的图层几何」。现在暴露出来了：

| 夹具 | 位置 | 黄金 | Rust | Rust 的实测值 |
|---|---|---|---|---|
| `font-chunfeng/dji_fc3582_small_dark3` | `texts[1].segments[1].h`（「mm f/」） | 18 | 19 | ascent + descent = 18.1146 |
| 同上 | `texts[1].segments[2].h`（「2.8」） | 14 | 15 | 14.0629 |
| 同上 | `texts[1].segments[6].h`（「400」） | 14 | 15 | 14.1070 |
| `font-fredericka/dji_fc3582_small_dark3` | `texts[1].segments[2].h`（「2.8」） | 18 | 19 | 18.0972 |
| 同上 | `texts[1].segments[4].w`（「1/125」） | 49.0719 | 50 | left + right = 49.1882，`ceil` 成 50 后大于前进宽度 49.0719 |
| 同上 | `texts[1].segments[5].x`、`[6].x` | 200.2308、257.2308 | 各多 0.9282 | 跟着上一段的 `w` 平移 |
| 同上 | `texts[1].w` | 323 | 324 | `trunc(30 + Σw)` 被推过整数 |

核对过的事实：两个图层的全部段用的都是 `bold 22.022px 春风楷` / `bold 22.022px FrederickatheGreat`；黄金语料 1568 个文本段里有 144 个是内置字族粗体，出偏差的是其中 5 个的 `h` 或 `w`（3.5%）。PingFang SC 与系统字体有现成粗字面，一个都没错。

裁决：

1. **这 8 处不是 T6b 的缺陷**。把 `ceil`、`max`、取整链逐行对照遗留 `createTextImg`（`web/modules/text-tool/index.ts` 第 126 到 249 行）没有出入；差异全部能由「测量值比真值大不到 0.19、恰好越过整数」解释。
2. **登记，不放宽产品测试**。评审侧新增已知偏差登记表 `known-deviations.json`，`compare-text-geometry.py --known` 读它：只有登记过的这 8 处算已知，别的差异照旧失败；登记了却不再出现的条目算过期，也失败。四种情形都用真实 CLI 验过（`verify-known.log`）。`review-t6b.sh` 已接上登记表。
3. **复查条件**：T6c 做合成粗体的轮廓与描边时一并看；或者另立任务把描边器对齐 Skia 的 `SkStroke`。修好后 8 条都应消失，脚本会报「过期」。**T8 之前必须二选一**：`compare-case.py` 的几何层对段的 `x` 只给 0.01 的容差，`font-fredericka` 这个夹具到时会被判失败——要么修掉描边器，要么在 `parity-allowlist.json` 里给它登记用例级豁免（后者会把整个几何层豁免掉，粗）。

## 4. 评审时发现的其它问题

1. **每个进程第一次解析 PingFang 要等 2 到 4 秒**（记为 GOAL-STATE 的 Q14）。现象：release 版 `yiyin-cli text-geometry` 单次 3.4 到 4.0 秒而 CPU 时间为零；独立对照 205 次调用要 7 到 12 分钟。用 pyobjc 在新进程里逐个 CoreText 调用打时间戳定位（`runs/t6b-prep/coretext-exit-timing.py`）：等待在进程里**第一次** `CTFontCreateWithName("PingFangSC-Regular")`，实测 2.1 到 3.9 秒；之后取表、取地址都只要 0.001 秒。Helvetica、Menlo 这些常规系统字体没有这个等待。原因：PingFang 是按需下载的字体资源（`/System/Library/AssetsV2/com_apple_MobileAsset_Font8/<哈希>.asset/AssetData/PingFang.ttc`），系统的字体服务要为每个新客户端先激活它。这不是 T6a 写错，但会变成产品启动时主线程的一次卡顿，T9 之前要处理。可行的修法已验证可行：不经 CoreText，直接读资源文件并用 PostScript 名（name 表第 6 号）认出 `PingFangSC-Regular` 与 `PingFangSC-Semibold`，fontTools 试过只要 0.05 秒；改完必须用 `measure_parity` 的 537 对确认表数据没变。
2. **`icon.rs` 分支覆盖率 88.75%**（71/80）。任务书的验收只点名了 `segment`、`layout`、`layers` 三个模块，`icon.rs` 是 omp 为 `layout` 拆出去的解析 SVG 根标签与 CSS 长度的代码。行覆盖 100%，缺的是畸形输入的分支。带进 T6c 任务书补。
3. **crate 内对照测试的「已知项」判得太宽**。`text_geometry_parity.rs` 把「内置字族粗体且差不超过 1」一律算已知，测试因此通过。以后这一类里再多出偏差也不会有人发现。带进 T6c 任务书：把已知项钉死为这 8 处的清单，多一处少一处都失败，与评审侧的登记表同一个口径。
4. **`text_geometry_parity` 在测试配置下要 164 秒**（`SLOW`）。release 版单夹具不到 0.1 秒 CPU，慢在测试配置没优化加上每个测试进程都要付 Q14 的那几秒。不影响结论，记录备查。

## 5. omp 对任务书的更正（都属实）

1. **样例字体的拼法**。任务书第 3 节第 4 条写成 `measure(get_font(tpl.font, max_font), …)`；遗留第 168 行是 `ctx.font = this.getFont(maxFontParam)`，把汇总结果当第一参数直接拼串。照任务书的写法会让 `field-iso-red-big` 的 15 个图层全错。是任务书抄错了，参考模型 `tools/text-reference.py` 里是对的。
2. **`exif.json` 可以是 `null`**。没有 EXIF 的夹具文件内容就是 `null`（实测 39 个），任务书的输出契约只说了对象。`null` 当全空 EXIF 处理是对的。
3. **`crates/.mimosa` 挡住 cargo**。那是评审人这个会话的安全 hook 写的：评审人为了核对接口 `cd` 进 `crates/` 跑 grep，hook 把状态文件丢在了当前目录；根 workspace 用 `crates/*` 通配，这个没有 `Cargo.toml` 的目录让 cargo 直接报错。omp 临时挪开再复原的做法没有问题。评审人已把它挪到 `/tmp`，以后不在 `crates/` 里执行命令。

## 6. 读过的代码

- `text/segment.rs`、`text/layout.rs`、`text/font_param.rs`、`text/layers.rs`、`text/mod.rs`：逐条对照遗留 `genTextImg`、`createTextImg`、`getFont`、`mergeFontParam`、`getMaxFontParam`，运算顺序与取整节点一致（`h * (natural_w / natural_h)`、`ascent + descent + 2 × margin`、先截断再加 30 都对得上）。
- `text/icon.rs`：CSS 长度（含指数与七种单位）与 SVG 根标签属性的解析，`get(..4096)` 落在字符边界外时回退到全文，处理得干净。
- `Template.height`：模型加 `Option<f64>`；解析数字取 `Some`，其余 `None`；序列化只在 `Some` 时输出且在 `type` 之后；归一化模型里补 `height: null`，否则用户配置的高度会被按模型丢掉。T3 的一个测试原先拿 `height` 当「未知键」，现已改成 `unknownHeight`，断言意图不变。
- `yiyin-cli/src/text_geometry.rs`：`exif.json` 为 `null` 时当全空；数值只在「有限且是整数」时按整数输出。
- lint 豁免都带 reason，生产代码里没有 `unwrap` / `expect`（搜到的都在测试模块）。产品文件都在 400 行以内（最长的 `layout.rs` 339 行）。

## 7. 带到后面的事

- T6c 任务书里加三件小事：`icon.rs` 补分支覆盖；`text_geometry_parity.rs` 的已知项钉成清单；说明 `render-text` 每个进程也要付 Q14 的等待，评审脚本的耗时段属预期。
- T8 之前处理 §3 第 3 条（描边器或豁免表）。
- Q14（启动卡顿）在 T9 之前处理。
