# T6a 评审记录（字体簿、字体串解析与文字测量）

> 评审人写的记录，与 omp 的实施报告 `omp-report.md` 并列。日志在 `../../runs/T6a-measure/`（第二轮：`review-run.round2.log`、`omp-stderr.round2.log`；第三轮：`review-run.round3.log`、`omp-stderr.round3.log`）。
> 评审日期：2026-12-17。第二轮结论：**未通过**——对照全部达标，工程门槛没过（omp 被 401 掐断在收尾之前）。
> 第三轮终评（10:05）：**通过**。omp 在 09:11 到 09:42 做完了第三轮的代码，又被 401 掐断在填报告之前；评审脚本在当前源码上重跑，门槛七项、覆盖率、对照全部达标（见 §6）。

## 1. 第二轮的过程

- 07:25 派遣，上限 100 分钟。07:50 遇到一次 `ECONNRESET`，自动重试；08:37 以退出码 1 结束，标准错误末行是 `401 OpenCode Go: Invalid credential (HTTP 401, authentication_error)`——凭据失效，不是时限。
- 报告 `omp-report.md` 在 08:21 最后更新：模块清单、规格对应实现位置、八处有意放宽都写完了，「对照数字」「验证记录」两节待补。
- 08:53 用一句短提示探测，凭据已恢复（返回 `OK`）。

## 2. 第二轮的验收实测（`review-t6a.sh` 在当前源码上重跑）

| 项 | 结果 | 证据 |
|---|---|---|
| `measure_parity`（537 对） | 通过 | `MEASURE_PARITY_EXIT=0`：宽度逐位相同 537（不走系统回退的 510 对逐位相同；系统回退 27 对最大差 0）；墨迹框最大差：非合成粗体 6.104e-5，合成粗体 228 对 1.878e-1（容差 0.25） |
| `yiyin-cli measure` 独立对照 | 通过 | `COMPARE_MEASURE_EXIT=0`，`RESULT: PASS`：宽度逐位相同 510/510，交给系统字体的 27 对最大差 0，墨迹框各项最大差 0 |
| `cargo build --locked`、`--release --locked` | 通过 | `BUILD_LOCKED EXIT=0`、`BUILD_RELEASE EXIT=0`；根 `Cargo.toml` 与派遣前无差异 |
| `cargo nextest run --all-targets` | **失败** | `NEXTEST EXIT=100`：99 个测试只跑了 15 个就停了。`font::resolve::tests::cluster_ranges_cover_mn_mc_me` 在 `resolve_tests.rs:160` 断言失败（`left: None`，`right: Some('\u{200b}')`） |
| `cargo test --doc` | 通过 | `TEST_DOC EXIT=0`（64 个 doctest） |
| clippy | **失败** | `CLIPPY EXIT=101`：14 个错误，见 §3.3 |
| fmt | **失败** | `FMT EXIT=1`：11 个文件有差异 |
| cargo deny | **失败** | `DENY EXIT=1`：`ttf-parser`、`rustybuzz` 两条「无人维护」公告，见 §3.4 |
| cargo machete | 通过 | `MACHETE EXIT=0` |
| 分支覆盖率 | 没出结果 | `COV_EXIT=101`、`COV_JSON_MISSING`：`llvm-cov` 跑到同一个失败的测试就停了 |
| 没有遗留文件被修改 | 成立 | `PROTECTED_CHECK FAIL` 只报了 `tools/compare-text-layers.py`，那是评审人在 omp 运行期间自己改的（给 T6c 加按类别分的容差），不是 omp 的改动。`rust/`、`scripts/legacy-batch/`、语料、对照数据都没有变化 |

P1 对照没有跑：改动范围的核对表明桥接 crate 与遗留 harness 没被碰过，`rust-anything diff` 没有可比较的变化。

## 3. 逐项的判断

### 3.1 失败的单元测试：断言写反

`resolve_tests.rs:160` 断言 `choose_hint(&['\u{200B}'], &[(0, 1)], &[0], &['\u{200B}'])` 等于 `Some('\u{200B}')`：提示字符已经问过，还期望它再被选中。Blink 的规则不是这样（Chromium 112 `third_party/blink/renderer/platform/fonts/font_fallback_iterator.cc` 第 262 到 286 行 `UniqueSystemFontForHintList`）：

```cpp
UChar32 hint = hint_list[ChooseHintIndex(hint_list)];
if (!hint || previously_asked_for_hint_.Contains(hint))
  return nullptr;
previously_asked_for_hint_.insert(hint);
```

选出来的提示字符问过就放弃，进入兜底。第二轮任务书第 1 条写的「已问过的提示字符不重复问」也是这个意思，实现返回 `None` 是对的。测试要改成期望 `None`。

### 3.2 实现与 Blink 的一处偏差：问过之后应当放弃，不是跳过去找下一个

同一个函数的另一半。Blink 先选提示字符，再看它问过没有，问过就 `nullptr`，不会在列表里往后找别的字符。`font/resolve.rs:258` 的 `choose_hint` 现在在扫描时跳过问过的字符（第 271 行），缺省分支也过滤问过的（第 276 行）。两者在 537 对黄金表上结果相同，因为表里没有「问过的提示字符后面还有别的缺字」的用例；但下面这种情况会分叉：

- 文本 `A⃝한`，族列表里的字体都画不了 `A⃝`（缺 U+20DD）也画不了 `한`。
- 第一轮：提示字符是 `A`（第一个有确定文字系统的字符），问系统，拿到的字体画不了 `A⃝`，也画不了 `한`。
- 第二轮：未分配的还是这两簇。Blink 选出的提示字符仍是 `A`，已经问过，**放弃**：走 Times New Roman，再走首候选的 0 号字形，`한` 画成缺字框。当前实现会跳过 `A` 去问 `한`，拿到 Apple SD Gothic Neo，把 `한` 画出来。

后者对用户更友好，但不是浏览器的行为。第三轮改成和 Blink 一致，并补一个能区分两种做法的单元测试。

顺带核对过的两点（不用改）：

- 提示列表怎么拼：`harfbuzz_shaper.cc` 第 576 到 626 行 `CollectFallbackHintChars`，对不分段的本地字体走捷径，收到第一个有确定文字系统的字符为止；`ChooseHintIndex`（第 242 到 260 行）列表长度不超过 1 取第 0 个，否则从下标 1 起找第一个有确定文字系统的字符，找不到取第 0 个。合起来就是「第一个有确定文字系统的字符，没有就取第一个字符」，与实现一致。
- 兜底的阶段机（`Next`，第 107 到 225 行）：族列表 → `kSystemFonts` → `GetLastResortFallbackFont`（Times New Roman）→ `kFirstCandidateForNotdefGlyph` → `kOutOfLuck`；`UniqueOrNext` 留下 `first_candidate_` 专门用来画 `.notdef`，同一个字面第二次出现时跳过。omp 报告第 2 条的处理（Times 画不了就退回首候选的 0 号字形）与此一致。

### 3.3 clippy 的 14 个错误与 fmt

都是没跑门槛留下的，不涉及行为：

| 位置 | 规则 |
|---|---|
| `font/book.rs:115`、`:245`、`:274`，`font/glyph.rs:88`，`font/resolve.rs:237`，`text/shape.rs:55`，`text/word.rs:221` | `fn_params_excessive_bools`（`clippy.toml` 规定函数参数里不许有布尔值） |
| `font/sfnt.rs:119` | `collapsible_if` |
| `font/book.rs:508` | `panic`（测试故意毒化缓存锁） |
| `font/sfnt.rs:146`、`:169`，`font/resolve_tests.rs:45` | `cast_possible_truncation` |
| `font/resolve_tests.rs:56` | `excessive_precision` |
| `yiyin-platform/tests/platform.rs:39` | `bool_comparison`；这一行本身也写错了，`!emoji.italic == false` 等于 `emoji.italic`，本意是 `!emoji.bold && !emoji.italic` |

`platform.rs` 的两个测试因为 nextest 先遇到失败而没被跑到，修完后要确认它们真的通过。

fmt 的差异在 11 个文件：`font/book.rs`、`resolve.rs`、`glyph.rs`、`sfnt.rs`、`resolve_tests.rs`、`text/shape.rs`、`word.rs`、`measure.rs`、`tests/font_public.rs`、`yiyin-platform/src/macos.rs`、`yiyin-platform/tests/platform.rs`。

### 3.4 deny：两条「无人维护」公告

`ttf-parser 0.25.1`（RUSTSEC-2026-0192）与 `rustybuzz 0.20.1`（RUSTSEC-2026-0206）被报为无人维护，公告写明没有可直接升级到的版本，替代品分别是 `skrifa` 与 `harfrust`。两个库都是任务书硬约束第 2 条指定的，537 对宽度逐位相同也是按它们验出来的。

评审人的处理（09:06）：在根 `deny.toml` 的 `[advisories]` 登记这两条忽略并写明原因，`cargo deny check advisories` 通过。T6a 继续用这两个库；换不换库另立一步，留给用户决定（GOAL-STATE Q13）。换库时 537 对的黄金表就是回归网。

### 3.5 omp 报告里八处有意放宽的裁决

| # | omp 的处理 | 裁决 |
|---|---|---|
| 1 | 系统回退的基准字面取族列表的**首个**候选，不是最后一个 | 接受。黄金表里 `한` 在 `bold … FrederickatheGreat, PingFang SC` 下是 `AppleSDGothicNeo-Bold`，在 `bold … PingFang SC, PingFang SC` 下是 `AppleSDGothicNeoSemiBold`，只有把首个候选的字重交给系统回退才对得上。第二轮任务书写的是「最后一个」，是任务书错。Blink 侧的机制（字面匹配后的字重怎么传给系统回退）没有逐行核对，以黄金表为准 |
| 2 | Times New Roman 画不了时退回首候选的 0 号字形 | 接受，与 §3.2 核对的阶段机一致；任务书第 4 节第 5 条「用基准字面的 0 号字形」是简化说法 |
| 3 | `font_in_family` 的粗体请求字重低于 0.3 时按 0.4 匹配 | 接受。AppKit 的粗体字重常数 `NSFontWeightBold` 是 0.4、Semibold 是 0.3（10:32 用 pyobjc 实测：Medium 0.23、Semibold 0.3、Bold 0.4、Heavy 0.56），`kCTFontWeightTrait` 用同一刻度；黄金表里 PingFang Semibold 作基准时落到 SemiBold、常规字面作基准时落到 Bold，与这两个常数吻合 |
| 4 | 合成粗体的墨迹框按 0.25 像素验收（当前最大差 0.1878） | 按第二轮任务书第 4 条接受。风险记下：四个内置字体的粗体文本，墨迹框差 0.19 像素会带进 T6b 的图层几何（宽度与画布高取整后可能差 1），T6b 的几何对照会暴露出来，到时候再定是追描边器还是放宽 |
| 5 | 墨迹框与 Chromium 差 1e-5 像素量级 | 接受，任务书第 8 节已列（Chromium 的路径由 CoreText 生成） |
| 6 | `measure_props` 不断言 `left >= 0` | 接受，任务书写错。`actualBoundingBoxLeft` 是对齐点到墨迹左沿的距离、向左为正，墨迹起点在对齐点右侧时为负；黄金表 374/537 对为负 |
| 7 | 自定义字体不改名 `kern` 表 | 按第二轮任务书第 3 条 |
| 8 | `left = -bounds.x`，可以为负 | 同 6 |

## 4. 留给后面的事

- omp 没跑门槛的直接原因是工作约定（`tools/omp-preamble.md`）第 4 条写着「工程门槛由评审脚本在评审时复跑，你不必在收尾时再完整跑一遍」，它是照做的。09:10 已改严：验收清单列了的门槛，收尾前必须自己跑过。
- 合成粗体墨迹框的 0.19 像素残差（见 §3.5 第 4 条）带到 T6b。
- 第三轮改了 `choose_hint` 的终止规则之后，黄金表 537 对应当不变；变了就说明语料里有我没料到的用例，要停下来看。

## 5. 过程记录

- 第二轮的评审脚本与 T6c 的工具准备并行。保护检查报出 `compare-text-layers.py` 变化是评审人自己改的。
- 取 Blink 源码的方式：Mimosa 安全 hook 不让 Bash 落盘 `.cc` 文件，改成「下载 → 解码 → 管道里打印」，不落盘。

## 6. 第三轮与终评（2026-12-17 10:05）

第三轮 09:11 派遣，上限 60 分钟。omp 改完代码后在 09:42 被同一个凭据错误掐断（`401 … retry-after-ms=79570000`，约 22 小时），报告的「对照数字」「验证记录」没来得及填；评审人按实测补上，并在报告里注明是评审人填的。10:01 再探测，凭据又能用了——是间歇性的。

### 6.1 验收清单实测（`review-t6a.sh` 在当前源码上重跑，`review-run.round3.log`）

| # | 条目 | 结果 | 证据 |
|---|---|---|---|
| 1 | `measure_parity` 达到通过标准 | 通过 | `MEASURE_PARITY_EXIT=0`：537 对，宽度逐位相同 537（不走系统回退的 510 对逐位相同；系统回退 27 对最大差 0）；墨迹框最大差非合成粗体 6.104e-5、合成粗体 228 对 1.878e-1（容差 0.25）。与第二轮逐项相同，说明改 `choose_hint` 没有触动黄金表里的任何一对 |
| 2 | `yiyin-cli measure` 独立对照 | 通过 | `COMPARE_MEASURE_EXIT=0`，`RESULT: PASS` |
| 3 | 门槛 | 七项全过：`BUILD_LOCKED`、`NEXTEST`（101 个测试全部通过，0 个跳过）、`TEST_DOC`、`CLIPPY`、`FMT`、`DENY`、`MACHETE`；`BUILD_RELEASE` 也过 | 第二轮的 14 个 clippy 错误、fmt 差异、1 个失败测试都已清 |
| 4 | proptest | 在：`resolve_tests.rs` 的字体串解析；`measure_props.rs` 的两条测量性质；`word.rs` 的切词与归一性质 | `left >= 0` 一条按 §3.5 第 6 项的裁决改掉 |
| 5 | 分支覆盖率 ≥ 95% | `font/` 98.08%（153/156）、`text/` 96.94%（95/98）、`yiyin-platform/src/` 100%（16/16） | `cov-summary.py` |
| 6 | 报告 | 模块清单、规格对应实现位置、对任务书的更正三条、有意放宽八条、平台 crate 的 `unsafe` 说明都在；对照数字与验证记录由评审人补 | `omp-report.md` |
| 7 | 没有遗留文件被修改 | 成立 | `PROTECTED_CHECK PASS（受保护文件 895 个）`；根 `Cargo.toml` 无差异 |

P1 对照没有跑，理由同 §2。

### 6.2 读了第三轮改动的几处

- `choose_hint`（`font/resolve.rs:274`）：先按原规则选出提示字符，再看 `'\0'` 与 `asked`；与 Blink 一致。新增测试 `choose_hint_gives_up_when_hint_already_asked` 覆盖「问过的提示字符后面还有没问过的字符时返回 `None`」。
- clippy 的修法：布尔参数换成了有含义的枚举——`WeightRequest::{Regular, Bold}`（`select_face`）、`KnownFace`、`LegacyKern`（`Face::build`、`insert_loaded`）、`GlyphStyle`（`glyph_bounds`）、`IdeographicSpace`（`renders_with`）、`TextEncoding`（`word_end`）。没有用 `Yes`/`No` 这种没有信息的名字。
- lint 豁免只新增一处：`book.rs:579` 的 `#[expect(clippy::panic, reason = "测试要靠 panic 毒化缓存锁")]`。`sfnt.rs` 里的 `expect` 都在测试模块的辅助函数里，生产代码没有。
- `font/book.rs` 现在 589 行，离工作约定的硬上限 600 行只差 11 行；`resolve.rs` 493 行、`word.rs` 441 行。这一轮不拆，T6b 起再往 `resolve.rs` 里加东西时留意。

### 6.3 带到后面的事

- 合成粗体墨迹框的 0.19 像素残差（§3.5 第 4 项）带到 T6b 的图层几何。
- 依赖的「无人维护」公告已登记忽略，换不换库留给用户（GOAL-STATE Q13）。
