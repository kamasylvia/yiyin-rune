# T6a — 字体簿、字体串解析与文字测量

## 第三轮收尾说明（2026-12-17 09:10，先读这一节）

第二轮在 08:37 被模型接口的 401 中断。代码与报告主体已经写完，**对照全部达标**（评审人复跑的结果，记录在 `runs/T6a-measure/review-run.round2.log`）：

- `measure_parity`：比较了 537 对，宽度逐位相同 537（不走系统回退的 510 对逐位相同；系统回退 27 对宽度最大差 0）；墨迹框最大差：非合成粗体 6.104e-5，合成粗体 228 对 1.878e-1（容差 0.25）。
- `yiyin-cli measure` 对黄金表的独立对照：PASS（宽度逐位相同 510/510，交给系统字体的 27 对最大差 0，墨迹框各项最大差 0）。

**测量公式、字面分配、平台 crate 的查询都不要动。** 这一轮只做下面五件事，按序。

### 1. 提示字符：问过就放弃，不跳过去找下一个

评审人核对了 Chromium 112 的 `font_fallback_iterator.cc`（第 242 到 286 行）与 `harfbuzz_shaper.cc`（第 576 到 626 行）：

- 提示列表是未分配簇的全部字符，到第一个有确定文字系统的字符为止（`CollectFallbackHintChars` 的捷径）；`ChooseHintIndex` 取它，没有就取第 0 个。所以「第一个有确定文字系统的字符，没有就取第一个字符」这一半是对的，**不改**。
- 选出来之后才判断：`if (!hint || previously_asked_for_hint_.Contains(hint)) return nullptr;`。问过就**放弃**，进入兜底（Times New Roman，再是首候选的 0 号字形），不会跳过它去找别的字符。

现在 `crates/yiyin-core/src/font/resolve.rs` 的 `choose_hint`（第 258 到 277 行）在扫描时跳过问过的字符（第 271 行的 `!asked.contains(&ch)`），第 276 行的缺省分支也过滤问过的字符。这和 Blink 不一样：`A⃝` 后面跟着 `한`、`A` 已经问过时，Blink 放弃，`한` 由首候选的 0 号字形画；现在的实现会接着问 `한`，拿到 Apple SD Gothic Neo。

改法：先按原规则选出提示字符（这一步不看 `asked`），再看它是不是 `'\0'` 或已经在 `asked` 里，是就返回 `None`。

`crates/yiyin-core/src/font/resolve_tests.rs` 第 160 到 163 行的断言写反了：`choose_hint(&['\u{200B}'], &[(0, 1)], &[0], &['\u{200B}'])` 期望 `Some`，而 Blink、第二轮任务书第 1 条、实现三方都是「不重复问」。改成期望 `None`。再补一个用例钉住新规则：`word = ['A', '\u{20DD}', '한']`、`clusters = [(0, 2), (2, 3)]`、`pending = [0, 1]`、`asked = ['A']` 时返回 `None`（不跳到 `한`）。

改前改后各跑一遍 `measure_parity`，两次的数字都写进报告；537 对应当照旧通过。

### 2. clippy 的 14 个错误

`cargo clippy --all-targets --all-features --locked -- -D warnings` 现在过不了，逐项：

| 位置 | 规则 | 怎么改 |
|---|---|---|
| `font/book.rs:115` `Face::build`、`:245` `insert_loaded`、`:274` `select_face`、`font/glyph.rs:88` `glyph_bounds`、`font/resolve.rs:237` `resolved_for_system_face`、`text/shape.rs:55` `renders_with`、`text/word.rs:221` `word_end` | `fn_params_excessive_bools`（`clippy.toml` 规定函数参数里不许有布尔值） | 把布尔参数换成两值枚举，或装进一个选项结构体；名字要说明含义（字重、是否剥离老式 `kern` 各有自己的枚举），不要用 `Yes`/`No` 这种没有信息的名字。公开接口的签名变了，同步改调用处与测试。确实要保留布尔参数的地方写 `#[expect(clippy::fn_params_excessive_bools, reason = "…")]`，原因要具体 |
| `font/sfnt.rs:119` | `collapsible_if` | 合成一个带 `let` 链的 `if` |
| `font/book.rs:508` | `panic`（这个测试故意毒化缓存锁） | 在测试函数上加 `#[expect(clippy::panic, reason = "测试要靠 panic 毒化缓存锁")]` |
| `font/sfnt.rs:146`、`:169` | `cast_possible_truncation`（`tags.len() as u16`） | 用 `u16::try_from`，转不了时走已有的「数据不合法，原样返回」路径，不要 `unwrap` |
| `font/resolve_tests.rs:45` | `cast_possible_truncation` | 用 `f32::try_from`，或写 `#[expect]` 并说明字号文本的来源 |
| `font/resolve_tests.rs:56` | `excessive_precision` | 写成 `60.011_993_f32`（同一个 f32 值） |
| `yiyin-platform/tests/platform.rs:39` | `bool_comparison` | 本意是 `assert!(!emoji.bold && !emoji.italic);` |

### 3. fmt

`cargo fmt --all` 之后 `cargo fmt --all -- --check` 要干净。差异在 `font/book.rs`、`resolve.rs`、`glyph.rs`、`sfnt.rs`、`resolve_tests.rs`、`text/shape.rs`、`word.rs`、`measure.rs`、`tests/font_public.rs`、`yiyin-platform/src/macos.rs`、`yiyin-platform/tests/platform.rs`。

### 4. deny（评审人已处理，你不用动）

`cargo deny check` 报了 `ttf-parser` 与 `rustybuzz` 的两条「无人维护」公告（RUSTSEC-2026-0192、RUSTSEC-2026-0206）。评审人已经在根 `deny.toml` 的 `[advisories]` 里登记忽略并写明原因，`cargo deny check advisories` 通过。**不要换依赖，也不要改 `deny.toml`。**

### 5. 报告与验证

- `tasks/T6a/omp-report.md` 的「对照数字」「验证记录」两节还是待补，填上最终一轮的数字；第 4 节「缺字回退」里讲提示字符的那句改成第三轮的规则。
- 报告里补两处对任务书的更正（都是任务书写错，你的处理对）：`left >= 0` 不成立（`actualBoundingBoxLeft` 在墨迹起点位于原点右侧时是负数，黄金表 374/537 对如此）；系统回退的基准字面取族列表的首个候选（黄金表 `한` 在两种字体串下的字重不同，只有取首个候选才对得上）。
- 门槛七项逐项跑过：`cargo build --locked`、`cargo nextest run --all-targets`、`cargo test --doc`、clippy、fmt、deny、machete。`nextest` 上次因为先遇到失败而只跑了 15 个就停了，`yiyin-platform/tests/platform.rs` 的测试还没被跑到过，修完第 2 项后要确认它们真的通过。
- 分支覆盖率：`RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/' --json --output-path <文件>`，再用 `uv run python3 .work/rust-migration/tools/cov-summary.py <文件> /crates/yiyin-core/src/font/ /crates/yiyin-core/src/text/ /crates/yiyin-platform/src/` 汇总；`font/`、`text/`、`yiyin-platform` 的分支覆盖率要 ≥ 95%，数字写进报告。上一轮的覆盖率因为那个失败的测试没有出结果。
- `git status --short` 里不得出现遗留文件（`electron/`、`web/`、`scripts/legacy-batch/`、`rust/`）的新改动。

不是门槛、报告里记一笔就行：`font/book.rs`（513 行）、`font/resolve.rs`（462 行）、`text/word.rs`（430 行）超过了「单文件目标 400 行」，这一轮不用拆。

## 第二轮续做说明（2026-12-17 07:40）

第一轮在 05:52 被模型接口中断，代码基本写完，报告只有骨架。**不要重写，在现有代码上收尾。**

盘上已有：`crates/yiyin-platform`（`lib.rs`、`macos.rs`、`stub.rs`）、`yiyin-core` 的 `font/`（`book`、`resolve`、`glyph`、`sfnt`）与 `text/`（`measure`、`shape`、`word`）、`yiyin-cli measure`、测试 `measure_parity.rs` 与 `measure_props.rs`，根 `Cargo.toml` 已登记依赖。`cargo build --locked` 通过。

评审人跑过对照测试（记录在 `runs/T6a-measure/measure-parity-first-look.log`），现状：

- **宽度：321 对逐位相同。这部分已经达标，不要动它的公式。**
- 另外六对（文本都是 `κόσμε`）不达标：宽度多 1.18 到 1.59 像素，上沿多 7.93 到 10.63 像素。
- 四个内置字体在合成粗体下的墨迹框差 0.06 到 0.19 像素。

**黄金表已经扩充**（评审人做的）：`tasks/T6/measure-inputs.json` 现在是 537 对，原来的 327 对之外新补了 210 对，专门覆盖字素簇、归一化分解、U+3000、老式字距和系统回退。每对多了一个 `system_fallback` 布尔字段：字素簇要交给系统字体的为真（27 对），这些对的宽度按 0.01 像素容差验收；其余 510 对的宽度要求逐位相同。`tools/compare-measure.py` 已按这个规则改好，对当前的 debug 构建跑出来有 138 对不达标，都是下面的规则还没实现的缘故。新补的用例已由评审人用 HarfBuzz 15 独立整形核对过 383 对（`runs/t6a-prep/omicron-probe/golden-vs-hb.py`），没有对不上的。

评审人把六对查清了。**原因是我第一轮任务书里三条规则不完整，不是代码写错了方向**；下面按查清后的事实重写，与正文冲突处以这一节为准。

### 1. `κόσμε` 不走系统回退：字面分配要看整形结果，单位是字素簇

把 `ό` 画出来看（草稿探针 `runs/t6a-prep/omicron-probe/render-omicron-fallback.png`），Chromium 画的是「一个 `ο`，加一个甩到右上角的组合重音」，两个字形都来自 PingFang SC。机制是两层：

- **HarfBuzz 归一化**（5.3.1 的 `hb-ot-shape-normalize.cc` 第 124 到 218 行，rustybuzz 的 `ot_shape_normalize.rs` 是同一算法的移植）：字体没有这个字时做规范分解，分解出的基础部分与组合部分都有字形才分解，否则留作缺字。PingFang SC 没有 U+03CC，但有 U+03BF（`ο`）和 U+0301（组合重音），于是 `ό` 变成这两个字。组合重音没有字距调整，落在 `ο` 后面，所以墨迹右沿伸到 0.959 em、上沿 0.722 em。
- **Blink 分配字体的判据**（`harfbuzz_shaper.cc` 第 442 到 574 行 `ExtractShapeResults`）：用候选字体整形这一段文字，**按字素簇判定**，簇里出现一个 0 号字形，整簇的字符就留给下一个字体。归一化分解发生在整形里，所以 `ό` 在 PingFang SC 里整形后没有缺字，不会交给别的字体。

现在的 `resolve_char` 只按 cmap 查字（`Face::has_glyph`），所以把 `ό` 送去了系统回退。改成这样：

- **字素簇** = 一个基字加紧跟其后的记号（`unicode-general-category` 里 `Mn`、`Mc`、`Me` 的字符）。不实现完整的 UAX #29，写进已知差异。
- **能画与否** `renders(face, 簇文本)`：对这个簇的文本整形（设置与 `shape_run` 相同：从左到右、不带特性），结果里没有 0 号字形就算能画。**直接调整形器来判，不要自己复刻归一化的判定**，rustybuzz 自带这套算法。
- **族列表内的分配**：每个簇按族列表顺序取第一个 `renders` 的候选字面。合成粗体、合成斜体照旧按簇所在的字面判断。
- **系统回退**：族列表里的候选都不行，簇进入回退队列。按顺序处理队列：提示字符取当前簇及之后未分配的簇里第一个有确定文字系统的字符（不是 Common、Inherited、Unknown），都没有就取第一个字符；用平台 crate 的 `fallback_font` 加 `font_in_family` 找到系统字面（基准仍是族列表的最后一个，与正文第 4 节相同）；然后把这个系统字面分配给队列里所有它 `renders` 的簇。剩下的簇继续找下一个系统字面。
- **兜底**：没有任何系统字面能画时，Blink 用 Times New Roman 的对应字重（`font_cache_mac.mm` 第 242 行起 `GetLastResortFallbackFont`）画缺字框，不是基准字体。`font_in_family` 传空文本即可拿到字面，不做覆盖检查。现在的 `base_fallback_style` 改成这个。
- **U+3000 特例**：字体缺 U+3000 时，HarfBuzz 会用它的空格字形顶替；Blink 把这种情况当作缺字交给下一个字体（`ExtractShapeResults` 第 481 到 488 行），只有到了兜底字体才接受。`renders` 里要照做：簇文本是 U+3000 而整形结果是空格字形（U+0020 的字形号）时，不算能画。

验证数据（Chromium 112 实测，`runs/t6a-prep/omicron-probe/`）：PingFang SC Semibold 的 `ό` 宽 60.0119934082，墨迹左 −4.0007996559、右 95.9191741943、上 72.2144393921、下 1.4002838135；Regular 与斜体宽 58.6117095947、右 93.2186279297。评审人把 `ό` 手工写成 `ο` 加 `U+0301` 交给当前的 `yiyin-cli measure`，墨迹四量已经与这些数逐位相同，只有宽度不对，原因见下一条。

### 2. 已知字面的前进宽度：被置零的记号要取整形器的结果

正文第 6 节写「已知字面一律换公式宽度」，漏了一种情况：HarfBuzz 在横向整形末尾把 GDEF 记号类字形的前进宽度置为 0（`zero_width_marks_by_gdef`），Blink 累加的是整形后的值。`shape.rs` 对已知字面用 `hmtx` 重算，把组合重音的 0.5 em 加了回去（`ο` 加 `U+0301` 量出 110.02，应为 60.01）。

改成以整形器的结果为准，公式只负责把「整形器自己的缺省宽度」换成 Blink 的缺省宽度：

- `shaper_default`：整形器的缺省前进宽度，即 `rustybuzz::Face::glyph_hor_advance(gid)`，它按 `units × scale / upem` 整除；
- `delta = pos.x_advance − shaper_default`：整形器对宽度的调整（GPOS、老式字距）；
- `hmtx` 的前进宽度不为 0 而 `pos.x_advance` 为 0（被置零的记号）时，宽度取 0；
- 其余取 `known_advance(units) + delta`，在 16.16 定点里相加，再换成 float32。未知字面维持直接用 `pos.x_advance`。

### 3. 老式 `kern` 表：Neoneon 改名，系统字面保留

rustybuzz 自带 AAT 模块（`aat_layout*.rs`），会应用老式 `kern` 表。评审人在 31 个字族上把 Chromium 112 的字距与 HarfBuzz 15（rustybuzz 的同源版本）对照（`runs/t6a-prep/omicron-probe/kern-compare.py`）：

- **Neoneon**：Chromium 112 不应用它的 `kern` 表（`AV` 零字距），新版 HarfBuzz 应用（`AV` 收紧 0.104 em）。所以 Neoneon 的 `kern` 表必须改名，否则 Rust 的宽度与浏览器对不上。
- **Helvetica、Helvetica Neue、Times New Roman、Palatino、Baskerville、Didot、Optima、Verdana、Trebuchet MS、Hoefler Text、Charter**：Chromium 112 应用它们的 `kern` 表，数值与新版 HarfBuzz 带表整形逐项相同。所以**系统字面的 AAT 表必须保留并交给整形器**。

改法：

- `crates/yiyin-platform/src/macos.rs` 的 `FONT_TABLE_TAGS` 与 `crates/yiyin-core/src/font/sfnt.rs` 的 `ALLOWED_TAGS` 加上 AAT 的表：`kern`、`kerx`、`morx`、`mort`、`ankr`、`feat`、`prop`、`bsln`、`lcar`（`trak`、`sbix` 已有）。
- `Face::build` 里的 `without_legacy_kern` 只对 Neoneon 做（按 PostScript 名判断），其它字面一律不改名。运行时经 `add_font` 加入的自定义字体也不改名；它们若带 AAT 状态机格式的 `kern` 表，可能与 Chromium 112 差一个字距，记进已知差异。
- 正文第 1 节「交给整形器之前把 `kern` 表改名」到此作废。

### 4. 合成粗体的墨迹框按 0.25 像素容差

四个内置字体在合成粗体下的墨迹框差 0.06 到 0.19 像素。**这不是写错**：宽度公式与描边参数都对（评审人用 Skia 量过，Fredericka 的 `m` 左侧外扩 0.4039，正是「描边宽度 / 2」的 0.4035）；差别来自 tiny-skia 与 Skia 的描边器对偏移曲线的逼近方式不同，而墨迹框取的是路径控制点的框，换一个描边器实现就必然有。

处理办法：`measure_parity` 与通过标准里，**合成粗体字面的四个墨迹量按 0.25 像素容差**验收，并在输出与报告里列出最大差；宽度仍要求逐位相同；其余字面的墨迹框仍按 0.01 像素。「合成粗体字面」指四个内置字体在 `bold` 下的字面。评审人已把 `tools/compare-measure.py` 改成同样的规则。

### 第二轮按序做

1. 第 1 条：按字素簇分配字面（`font/resolve.rs`、`text/measure.rs`），兜底字体，U+3000 特例。`resolve.rs` 末尾的 `debug_tests::debug_fallback` 只打印不断言，改成断言的单元测试或删掉。
2. 第 2 条：`text/shape.rs` 的前进宽度。
3. 第 3 条：两处表白名单，Neoneon 改名的范围。
4. 单元测试至少钉住：粗体 `100.02px PingFang SC` 下 `ό` 的五个量与上面的验证数据逐位相同，且没有调用系统回退；基字加组合重音的簇整体分配；Neoneon 的 `AV` 与单字相加的宽度相同；系统有 Helvetica 时它的 `AV` 比单字相加窄。
5. 改 `measure_parity` 的容差规则（第 4 条），让测试通过。`measure_parity.rs` 里 `let is_fallback = text == "κόσμε";` 这个特判删掉，改成读每对输入的 `system_fallback` 字段：为真的宽度按 0.01 验收，其余（含六对 `κόσμε`）要求逐位相同。
6. 补完 `omp-report.md`：模块清单、每条规格的实现位置、有意放宽与已知差异（至少这几条：字素簇不实现完整的 UAX #29；rustybuzz 是比 Chromium 112 自带版本新的 HarfBuzz，归一化与空格顶替的细节差异只在黄金表覆盖不到的字符上可能出现；自定义字体的 AAT `kern` 表；系统字面缺省宽度的取整与 Blink 差 1 个单位；合成粗体墨迹框的容差；简化切段；emoji 不做）、平台 crate 用没用 `unsafe`、对照数字。
7. 跑门槛七项与分支覆盖率，补验收清单第 4 条的 proptest，确认 `git status --short` 中没有遗留文件被修改。

下面的正文是第一轮的任务书，规格仍然有效，与上面冲突处以这一节为准。

## 背景

水印上的文字行在遗留版里由 canvas 2D 量、canvas 2D 画。Rust 版把「量」做成纯逻辑：输入 CSS font 字符串与文本，输出与 `measureText` 一致的五个量——宽度、墨迹左右沿、墨迹上下沿。量出来的宽度经过取整决定每段的宽高和整个版面，所以宽度要**逐位**一致。

评审人已经把 Chromium 112（Electron 24.8.8 自带的版本）在 macOS 上量文字的全部规则钉死，写在下面。每一条都有源码出处或真实运行时的实测佐证，**照做即可，不需要再校准**。评审人用同样的规则写的参考模型，宽度在 1737 段排版几何和 321 对 `measureText` 上与浏览器逐位相同。

参考实现可以读（只读，不要改）：`.work/rust-migration/tools/text-reference.py`，它的 `measure()`、`shape()`、`Face.advance()`、`word_end()`、`normalize_space()`、`RectF` 与本任务的规格一一对应。可以拿它当对照来调试，但 Rust 版要按本任务书实现。

## 对照数据

- `.work/rust-migration/tasks/T6/measure-inputs.json`：327 个对象，每个是 `{"font": "<CSS font 字符串>", "text": "<文本>"}`。
- `.work/rust-migration/tasks/T6/measure-golden.json`：`{"chromium": "...", "out": [...]}`，`out` 与输入逐项对齐，每项是 `{"width", "left", "right", "ascent", "descent"}` 五个数，都是在 Chromium 112 里 `measureText` 的原始浮点数（JS 双精度，值本身是 float32 的精确值）。
- 327 对里 321 对只用到四个内置字体、PingFang SC 与 Menlo；其余 6 对（文本都是 `κόσμε`）用到别的系统字体，走平台 crate。
- `.work/rust-migration/tasks/T6/font-inventory.md`：字体盘点（各字面的 PostScript 名、em、字形数）。

这两个文件不得改动。

## 目标

新增一个平台 crate，并在 `crates/yiyin-core` 里加 `font`、`text` 两组模块：

| 位置 | 内容 |
|---|---|
| `crates/yiyin-platform`（新 crate） | macOS 上通过 CoreText 取系统字体的少量事实：某个 PostScript 名的字体在不在、它的表数据、缺字时系统会选哪个字体、按字族与粗斜要一个变体。其它平台全部返回 `None` |
| `yiyin-core::font::book` | `FontBook`：字体名到字体数据的映射，内置四个按文件路径加载，`PingFang SC` 经平台 crate 加载；运行时可按路径追加 |
| `yiyin-core::font::resolve` | 解析 CSS font 字符串；按族列表选字面；缺字时问平台 crate 要回退字体 |
| `yiyin-core::font::glyph` | 字形轮廓与墨迹框：取轮廓、合成粗体（描边）、合成斜体（错切），输出控制点框 |
| `yiyin-core::text::measure` | `measure(book, font, text) -> Metrics`：整形、切词、归一、累加 |

`yiyin-cli` 加开发用子命令（契约固定，评审脚本要用）：

```
yiyin-cli measure --font-dir <目录> --inputs <measure-inputs.json>
```

从标准输出打印一行 JSON：`{"out": [{"width": …, "left": …, "right": …, "ascent": …, "descent": …}, …]}`，与输入逐项对齐。**每个数必须是 `f64::from(那个 f32)`**，也就是 float32 值展开成双精度（例如 `134.16f32` 要打印成 `134.16000366210938`），这样才能与黄金表逐位比较。量不了的对（见下面「已知不做」）输出五个 `null`。

## 行为规格

### 1. 字体数据

一个字面用 `FontData { bytes: Vec<u8>, index: u32 }` 表示（`index` 是字体集合里的第几号）。

- 内置四个：直接读文件，`index = 0`。族名与文件名的对应是一张常量表：`春风楷` → `春风楷.ttf`，`千图小兔` → `千图小兔体.ttf`，`FrederickatheGreat` → `FrederickatheGreat.ttf`，`Neoneon` → `Neoneon.otf`。文件在 `web/assets/font/`，测试时通过 `--font-dir` 或构造参数传入路径。
- `PingFang SC`：系统字体，是按需下载的字体资源，不在常规字体目录里，fontdb 扫不到。经平台 crate 取表数据后拼成一个 sfnt。PostScript 名是 `PingFangSC-Regular`（常规）与 `PingFangSC-Semibold`（粗体）。
- 拼 sfnt：平台 crate 给出若干 `(tag, bytes)`。写 sfnt 头（版本 `0x00010000`、表数、三个搜索字段填 0）、表目录（每项 tag、校验和 0、偏移、长度；按 tag 升序）、表数据（4 字节对齐，补 0）。ttf-parser 不校验搜索字段与校验和。需要的表：`head`、`hhea`、`hmtx`、`maxp`、`cmap`、`glyf`、`loca`、`CFF `、`GSUB`、`GPOS`、`GDEF`、`trak`、`sbix`（有哪个给哪个）。
- 交给整形器之前，把字面表目录里 `kern` 表的名字改掉（4 字节 tag 改成任意 HarfBuzz 不认识的名字）。Neoneon 带一张 AAT 格式的 `kern` 表，Chromium 112 在任何字体开关下都不应用它（实测 8836 对相邻可打印 ASCII 零字距），而新版整形器会应用。其余已知字面（另外三个内置字体、PingFang SC、Menlo）没有 `kern` 表，这一步对它们没有影响；对系统回退的其它字面统一照做。

### 2. CSS font 字符串

形如 `[bold ][italic ][<数字>px ][<族名>(, <族名>)*]`，例如 `bold 134.16px PingFang SC, PingFang SC`、`bold 100.02px Neoneon, PingFang SC`、`italic 18.018px PingFang SC, PingFang SC`。

- 字号按十进制文本解析成 f64，再转 f32。
- **有效字号** = `floor(float32(字号) × 100f32) / 100f32`：先转 f32，在 f32 里乘 100（乘完舍入到 f32），向下取整，再在 f32 里除以 100（Blink `FontDescription::EffectiveFontSize`）。每一步都在 float32 里做。例：`30.029999999999998px` 的有效字号是 30.03，`15.014999999999999px` 是 15.01。之后一律用有效字号，下面写作 `size`。
- 比例 `scale = int(size × 65536f32)`（float32 乘法后向零截断；Blink `SkiaScalarToHarfBuzzPosition`）。

### 3. 字面选择与合成

| 族 | 常规（没有 `bold`） | 粗体（有 `bold`） |
|---|---|---|
| 四个内置字体 | Regular 字面 | Regular 字面 + **合成粗体** |
| `PingFang SC` | `PingFangSC-Regular` | `PingFangSC-Semibold`，不合成 |

判据：请求粗体而选中的字面字重不到 600 时合成粗体；Semibold（600）算粗体。四个内置字体与 PingFang SC 都没有斜体字面，所以有 `italic` 时一律**合成斜体**。

族名不在 `FontBook` 里就跳过这个族（浏览器的行为是忽略未知族名）。

### 4. 缺字回退

一个字符由哪个字面出，按族列表逐个找（用整形器的 cmap 查找，保证与整形一致）。都没有时问平台 crate：

1. 基准是族列表的最后一个字面（yiyin 里恒为 PingFang SC）。
2. `fallback_font(基准的 PostScript 名, 这个字符)`：公开接口 `CTFontCreateForString`，返回系统选中的字族名、PostScript 名、是否粗体、是否斜体。它返回的是 `.LastResort` 或 `LastResort` 时当作「没有字体覆盖这个字」。
3. 拿到字族后按基准的字重、倾斜、字号再要一次变体（`font_in_family`）：变体存在且覆盖这个字就用它；否则用第 2 步选中的那个字面。
4. 回退字面不够粗（请求了粗体而它不是粗体字面）时叠合成粗体，Apple Color Emoji 除外；不够斜（请求了斜体而它不是斜体字面）时叠合成斜体。
5. 没有任何字体覆盖这个字：用基准字面的 0 号字形（`.notdef`）量与画，宽度和墨迹框都取 0 号字形的。这是与浏览器的一处已知差异（浏览器用 Times 的 `.notdef`），记进报告即可。

实测（评审人的探针）：`ℤ` 在粗体文本下是 Menlo-Bold，斜体下是 Menlo-Italic，常规下是 Menlo-Regular。公开接口 `CTFontCreateForString` 与 Blink 用的私有接口 `findFontLike` 在 445 组对比里 440 组选同一字族，剩下的差别只是上面说的 `.LastResort`。

回退字面要经平台 crate 取表数据，拼成 sfnt，同样改名 `kern` 表。

### 5. 字符归一与切词

切词按**原文**做，归一在每个词内部做。

归一（替换的是字符本身，之后再查字形）：

- U+0009、U+000A–U+000D、U+00A0 → U+0020（空格）。不换行空格按普通空格量，取当前字体的空格字形。
- U+00AD、U+200B、U+200E–U+200F、U+202A–U+202E、U+FEFF、U+FFFC → U+200B，这个字符**宽度为 0、没有墨迹**，不查字形也不整形。

切词（Blink `CachingWordShapeIterator::NextWordEndIndex`，这里按码位（`char`）走）：

- 分隔符是空格 U+0020 与制表符 U+0009。
- 设 `start` 是当前词的起点，`n` 是长度。若 `start + 1 == n` 或 `text[start]` 是分隔符，这个词到 `start + 1` 结束（不含，下同）。
- 否则，若整段文本的码位都小于 256（8 位串）：从 `start + 1` 起走到下一个分隔符或串尾，在那里结束。
- 否则（含更高码位的串）：
  - 若首字不是「CJK 字或符号」（判定表见下）：从 `start` 起逐字走，遇到分隔符、或遇到不是标记类字符的「CJK 字或符号」就结束（它不含在词里）；走到串尾就在串尾结束。
  - 否则是 CJK 词：`has_any_script = 首字不是「通用或继承」文字系统`。从 `start + 1` 起逐字看，当前字记作位置 `end`：
    - 是标记类字符（通用类别 Mn、Mc、Me、Lm、Sk）、或 U+200D、或 Emoji_Component、或 Extended_Pictographic：并入这个词，继续；
    - 是「CJK 字或符号」：若是「通用或继承」就并入、继续；否则若 `!has_any_script` 就置 `has_any_script = true`、并入、继续；
    - 其余情况：词在 `end` 结束。
    - 走到串尾就在串尾结束。

「CJK 字或符号」的判定表、Emoji_Component 与 Extended_Pictographic 的区间，抄 `text-reference.py` 里的 `CJK_SYMBOL_CHARS`、`CJK_SYMBOL_RANGES`、`EMOJI_COMPONENT_RANGES`、`EXTENDED_PICTOGRAPHIC_RANGES` 四张表（源头是 Blink 的 `character_property_data.h` 与 Unicode 15 的 emoji-data）。「通用或继承」用 `unicode-script`（`Common`、`Inherited`；`Unknown` 也按通用算）。标记类用 `unicode-general-category`。

### 6. 整形

每个词按「字面 + 文字系统 + 合成方式」切成运行。文字系统用 `unicode-script` 取；`Common`、`Inherited`（以及 `Unknown`）并入前一个字符的文字系统，词首就是通用字符时并入后面第一个有文字系统的字符。相邻字符的字面、文字系统、是否合成粗体、是否错切都相同就在同一个运行里。

每个运行用 `rustybuzz` 整形：方向固定从左到右，脚本由整形器自己判断，不带语言，不带用户特性（缺省特性，`liga`、`ccmp` 等缺省开启）。PingFang SC 的 GSUB 里有缺省开启的 `liga`，`fi`、`fl`、`ffi`、`ffl` 会连成一个字形，宽度是连字字形的——所以必须整形，不能只查 cmap。

**前进宽度不由整形器给，由公式给**。整形器只负责字形号与偏移。`units` 是 hmtx 里的原始宽度，`upem` 是 `head` 里的 unitsPerEm：

- 字体有 `trak` 表、没有 `sbix` 表（PingFang SC）：`adv16 = units × scale / upem`，用 i64 乘除，向零截断。
- 其余字体（四个内置字体、Menlo 等）：`adv16 = int(float32(units as f64 × size as f64 / upem as f64) × 65536f32)`，float32 乘法后向零截断。
- 像素宽度 `adv = adv16 as f32 / 65536f32`。

两条都截断，比「四舍五入的缩放」偏小 1 个单位是常态。依据：Blink `harfbuzz_face.cc` 的 `GetFunctions` 按 `trak`/`sbix` 分两条来路，评审人在真实运行时里逐字形核对过 8550 个字形，全部逐位相同。

**已知字面**（四个内置字体、`PingFangSC-Regular`、`PingFangSC-Semibold`、Menlo 的四个字面 `Menlo-Regular`、`Menlo-Bold`、`Menlo-Italic`、`Menlo-BoldItalic`）：整形结果里每个字形的 `x_advance` 换成上面的公式值（字形号与 `x_offset` 用整形器给的）。四个内置字体与 PingFang SC 的 GPOS 在缺省特性下不起作用（PingFang 的 GPOS 只有 `halt`、`lfbd`、`rtbd`，内置字体的 GPOS 只有 `cpsp` 或没有），所以这样换过之后与浏览器一致。`ℤ` 落到 Menlo 的那几对在「必须逐位相同」的组里，Menlo 不能例外。

**系统回退的其它字面**：直接用整形器给出的位置（它自己的 16.16 缩放，比例用同一个 `scale`）。这是有意的放宽：这类字体可能有 GPOS，浏览器在它们的 GPOS 调整量上用的缩放公式与整形器不同，差在 1 个 16.16 单位以内；黄金表里这类对只有 `κόσμε` 六对，按容差验收。

合成粗体与合成斜体都**不改变前进宽度**。

### 7. 累加与墨迹框

全部用 f32。照 Blink 的四层：

1. 运行内：`origin = 运行起点`；每个字形的墨迹框先平移 `(x_offset, 0)`、再平移 `(origin, 0)` 后并入运行框；`origin += adv`；`run_width += adv`（都从 0 起，逐个相加）。
2. 词内：运行的起点是前面各运行宽度之和；`word_width += run_width`。
3. 段内：词的墨迹框整体右移「前面各词宽度之和」后并入整段框；`width += word_width`。

框用 `RectF { x, y, w, h }` 存（x 是左沿，y 是上沿，基线相对、y 向下），合并照 `gfx::RectF::Union`：

```
union(self, other):
    若 self 为空（w <= 0 或 h <= 0）：self = other
    否则若 other 为空：不动
    否则：rx = min(x), ry = min(y), rr = max(right), rb = max(bottom)；
          self = RectF(rx, ry, rr - rx, rb - ry)        // right() = x + w，bottom() = y + h，每次现算
```

整段从空框 `RectF(0, 0, 0, 0)` 起合并。输出：

- `width` 就是累加出来的宽度；
- `left = -bounds.x`，`right = bounds.right()`，`ascent = -bounds.y`，`descent = bounds.bottom()`。

空文本、只有零宽字符：五个量都是 0。

### 8. 字形墨迹框

Blink 在 macOS 上取的是 `font.getPath()` 之后的 `path.getBounds()`，也就是**字形轮廓的控制点框**（曲线的极值不算，控制点都算）。合成粗体与合成斜体已经体现在路径里。

Rust 版按同样的意思做，单位是像素、基线相对、y 向下：

1. 用 ttf-parser 取字形轮廓（TrueType 的二次曲线保持二次，不要升成三次；CFF 是三次曲线），坐标是字体单位下的整数点。
2. 缩放到 `size`：像素坐标 = 字体单位坐标 × `size / upem`。合成粗体、合成斜体都没有时，墨迹框就是缩放后控制点的框：`left = xmin`，`right = xmax`，`top = -ymax`，`bottom = -ymin`，再存成 `RectF(left, top, right - left, bottom - top)`。
3. 合成粗体：把缩放后的路径描边，描边宽度 `size × k`，斜接连接，斜接限制 4，平头；`k` 在 `size <= 9` 时是 1/24，`size >= 36` 时是 1/32，中间线性（`k = 1/24 + (size - 9) × (1/32 - 1/24) / 27`）。墨迹框取**描边轮廓**的控制点框（Skia 是描边加填充，填充的框不会超出描边轮廓的框）。用 `tiny-skia` 的 `PathStroker`。
4. 合成斜体：在第 3 步之后错切，`x' = x + (-0.25) × y`。先描边后错切。
5. 没有轮廓的字形（空格等）不参与合并；宽或高不大于 0 的框也不参与。

与浏览器的差：Chromium 的路径由 CoreText 生成，浮点算术与「按比例缩放」差 1e-5 像素量级，带 TrueType 指令的系统字体（Menlo）差到 0.005 像素。所以墨迹框按容差验收，宽度按逐位验收。

### 9. 已知不做（输出五个 `null` 或按上面的差异处理，报告里列出）

- emoji 与位图字体（Apple Color Emoji 是 sbix 位图）：量不了。黄金表已经去掉了这类对。
- `locl` 这类依赖系统区域设置的字形变体：整形不带语言。
- 双向文字：方向固定从左到右。
- 增补平面字符的切词：Blink 按 UTF-16 码元走，这里按码位走，ZWJ 连接的 emoji 序列不保证切得一样。黄金表里没有这类用例。
- 系统回退字面上老式 `kern` 表与 GPOS 的精确缩放：见第 6 节的有意放宽。
- Blink 完整的按文字系统切段（括号与引号的归属、Script Extensions）：没有移植，用第 6 节的简化规则。它只影响 float32 加法的结合顺序。
- 非 macOS 平台：平台 crate 的四个函数都返回 `None`，于是没有 `PingFang SC`、没有系统回退。

## 平台 crate 的接口

```rust
// crates/yiyin-platform/src/lib.rs
pub struct FallbackFont {
    pub family: String,          // 字族名，如 "Menlo"
    pub postscript_name: String, // 如 "Menlo-Regular"
    pub bold: bool,              // 符号特征里有粗体位
    pub italic: bool,
}

/// 这个 PostScript 名的字体在不在系统里。
pub fn has_font(postscript_name: &str) -> bool;
/// 取这个字面的表数据，形如 (tag, bytes)。tag 是四字节大端的 u32，例如 b"head"。
pub fn font_tables(postscript_name: &str) -> Option<Vec<(u32, Vec<u8>)>>;
/// 缺字时系统会选哪个字体：基准是 base_postscript_name 的字面。没有任何字体覆盖时返回 None。
pub fn fallback_font(base_postscript_name: &str, text: &str) -> Option<FallbackFont>;
/// 按字族与粗斜向系统要一个变体：weight 是基准字面的 kCTFontWeightTrait 取值。
/// 变体不存在，或变体不覆盖 text 里的字时返回 None。
pub fn font_in_family(family: &str, bold: bool, italic: bool, weight: f64, text: &str) -> Option<String>;
```

- macOS 上用 `objc2`、`objc2-core-foundation`、`objc2-core-text`：`CTFontCreateWithName`、`CTFontCopyTable`、`CTFontCreateForString`、`CTFontCopyFamilyName`、`CTFontCopyPostScriptName`、`CTFontCopyTraits`、`CTFontGetGlyphsForCharacters`、`CTFontDescriptorCreateWithAttributes` 与 `CTFontDescriptorCreateMatchingFontDescriptor`（字族名加 `kCTFontTraitsAttribute`，里面放符号特征位与 `kCTFontWeightTrait`）。不要引入 `objc2-app-kit`（编译太重）。
- `font_in_family` 对应 Blink 的 `[NSFontManager fontWithFamily:traits:weight:size:]`，这里用 CoreText 的描述符匹配做同一件事。
- 其它平台用 `cfg` 返回 `None` / `false`。
- 这个 crate 的 `unsafe` 策略：objc2 系列的绑定多数是安全函数，先按 `#![forbid(unsafe_code)]` 写；确实绕不开的地方，把 crate 根改成 `#![deny(unsafe_code)]`，只在那一个函数上写 `#[expect(unsafe_code, reason = "…")]`，并在块前写 `// SAFETY:` 说明不变量。报告里写明用到了没有。

## 对照与验证

- crate 内的对照测试 `crates/yiyin-core/tests/measure_parity.rs`：语料路径是 `env!("CARGO_MANIFEST_DIR")` 下的 `../../.work/rust-migration/tasks/T6/`，字体目录是 `../../web/assets/font`。文件不存在时打印「跳过：无黄金表」并返回。存在时量完全部 327 对，打印「比较了 N 对：宽度逐位相同 X，其中不走系统回退的 a 对里逐位相同 b；墨迹框最大差 …」，并按通过标准断言。
- 评审脚本会另外用 `yiyin-cli measure` 走一遍独立对照，并用 `tools/compare-measure.py` 比较。

## 通过标准

对 `measure-inputs.json` 的 327 对：

- **宽度**：不走系统回退的 321 对**全部逐位相同**（宽度是纯公式，必须全对）。走系统回退的 6 对差不超过 0.01 像素。
- **墨迹框**（`left`、`right`、`ascent`、`descent`）：每对、每个量与黄金的差不超过 0.01 像素。

达不到时先怀疑公式与累加顺序（宽度），再怀疑切词与归一（宽度差出现在带空格或 CJK 的串），最后怀疑轮廓（只有墨迹框差）。最多 5 轮，每轮把定位结论与改动写进报告；5 轮后仍有差距就停下如实报告，附上差最大的五对。

## 硬约束

1. 只改 `crates/` 下的文件、根 `Cargo.toml` 的 `[workspace.dependencies]`（登记新依赖）、`Cargo.lock`，以及 `.work/rust-migration/tasks/T6a/` 下的报告。不改遗留文件，不改 `.work/` 下的其它任何文件（对照数据、任务书、工具、探针都不改）。
2. 新增的直接依赖限：`ttf-parser`（0.25.1 只有 `std`、`core_maths` 两个特性，开 `std` 即可）、`rustybuzz`、`tiny-skia`、`objc2`、`objc2-core-foundation`、`objc2-core-text`、`unicode-script`、`unicode-general-category`；它们的传递依赖不算。`objc2-core-foundation` 要把用到的特性开上（`CFString`、`CFData`、`CFDictionary`、`CFNumber`、`CFArray` 等）。不引入 `cosmic-text`、`swash`、`fontdb`、`objc2-app-kit`。
3. `yiyin-core` 保持 `#![forbid(unsafe_code)]`。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason，公开项有 rustdoc 与 doctest，单文件目标 400 行以内。
4. 字体文件不嵌进 crate。
5. 不要执行任何 git 提交或推送。
6. 一次只跑一个 `cargo` 构建。`objc2` 系列第一次编译会慢，耐心等。

## 验收清单

1. `measure_parity` 达到通过标准（宽度 321/321 逐位相同，回退的 6 对在 0.01 像素内；墨迹框最大差不超过 0.01 像素）。
2. `yiyin-cli measure` 的输出与 `measure-golden.json` 经 `compare-measure.py` 比较达到同一标准。
3. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
4. `proptest` 覆盖：CSS font 串解析（粗体、斜体、字号、族列表）；任意文本测量结果满足 `width >= 0`、`ascent + descent >= 0`、`left >= 0`、`right >= 0`；切词把各词首尾相接拼回原文；归一不改变字符数。
5. 本任务新增模块（`font/`、`text/measure`、`yiyin-platform`）的分支覆盖率 ≥ 95%。
6. 报告里有：实现位置对照表、对照数字、有意放宽与已知差异的清单、平台 crate 用没用 `unsafe`。
7. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T6a/omp-report.md`。**实现一完成就先写完报告**（模块清单、每条规格的实现位置、有意放宽与已知差异、没做的事），然后才跑对照，把数字补进去。
