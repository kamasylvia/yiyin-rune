# T6a 实施报告 — 字体簿、字体串解析与文字测量

## 模块清单

- `crates/yiyin-platform/src/lib.rs`：平台字体事实的公开接口（`FallbackFont`、`has_font`、`font_tables`、`fallback_font`、`font_in_family`）。
- `crates/yiyin-platform/src/macos.rs`：macOS 上用 CoreText / `objc2-core-text` / `objc2-core-foundation` 实现的字体查询、表数据读取与字族变体匹配。
- `crates/yiyin-platform/src/stub.rs`：非 macOS 的空实现。
- `crates/yiyin-core/src/font/book.rs`：`FontBook` 与 `Face`，内置四族 + 系统 PingFang SC 的装载、族/字重选择、系统回退字面的拼表与缓存。
- `crates/yiyin-core/src/font/resolve.rs`：CSS font 字符串解析、有效字号与 HarfBuzz 16.16 比例、字面候选、按字素簇分配字面、系统回退队列、兜底字面、运行切分。
- `crates/yiyin-core/src/font/resolve_tests.rs`：`resolve` 的单元测试与 proptest。
- `crates/yiyin-core/src/font/sfnt.rs`：把平台给出的表拼成单字面 sfnt，以及剥离老式 `kern` 表（支持单字体与 TTC）。
- `crates/yiyin-core/src/font/glyph.rs`：字形轮廓取框、合成粗体描边、合成斜体错切。
- `crates/yiyin-core/src/font/mod.rs`：字体模块公开接口。
- `crates/yiyin-core/src/text/word.rs`：Blink 的切词规则与字符归一。
- `crates/yiyin-core/src/text/shape.rs`：rustybuzz 整形、能画判定（含 U+3000 空格字形顶替规则）、前进宽度计算。
- `crates/yiyin-core/src/text/measure.rs`：词 → 运行 → 字形累积宽度与墨迹框。
- `crates/yiyin-core/src/text/mod.rs`：文字模块公开接口。
- `crates/yiyin-core/tests/measure_parity.rs`：与 `measure-golden.json` 的 537 对逐对比较。
- `crates/yiyin-core/tests/measure_props.rs`：测量性质测试。
- `crates/yiyin-cli/src/main.rs`：`yiyin-cli measure` 入口（第一轮已有）。

## 规格对应实现位置

### 1. 字体簿与系统字体

- 内置四族映射、PostScript 名、PingFang SC 两个字面：`font/book.rs` 的 `BUILTINS`、`PINGFANG_FACES`。
- `FontBook::load` 读取四个内置文件；文件缺失跳过；PingFang SC 经平台 crate 判断存在并读表拼 sfnt；用 `sfnt::build_sfnt` 拼表。
- `FontBook::empty`、`add_font`（运行时按路径追加，IO 错误返回）、`insert_font`（内存字面，按字重替换/排序）。
- `select_face`：CSS 400 / 700 字重匹配、选不到时的上/下回落、字重不到 600 时合成粗体。
- 老式 `kern` 剥离：仅内置 Neoneon 在 `FontBook::load` 中标记剥离；`FontBook::add_font`、`insert_font`、`load_fallback` 都传入 `strip_legacy_kern = false`，自定义字体和系统字面不改名。
- 系统表白名单（`font/macos.rs` 与 `font/sfnt.rs` 同步）：`head`、`hhea`、`hmtx`、`maxp`、`cmap`、`glyf`、`loca`、`CFF `、`GSUB`、`GPOS`、`GDEF`、`trak`、`sbix`，以及 AAT 的 `kern`、`kerx`、`morx`、`mort`、`ankr`、`feat`、`prop`、`bsln`、`lcar`。
- `sfnt::without_legacy_kern` 支持单字体与 TTC 集合；数据不合法或下标越界时原样返回。

### 2. CSS font 字符串

- `parse_font`：`[bold ][italic ][<数字>px ][<族名>(, <族名>)*]`，族名按逗号切分并 `trim`，缺省字号 0。
- `effective_size`：十进制文本 → f64 → f32，`floor(f32(size) × 100f32) / 100f32`，全程 float32。
- `hb_scale`：`int(size × 65536f32)`。

### 3. 字面选择与合成

- `resolve::candidates` 按 CSS 族列表逐个 `select_face`，未知族名跳过。
- 每个字素簇在候选列表里取第一个 `shape::renders` 为真的字面；合成粗体来自 `select_face`，合成斜体按 `!face.italic_trait` 判断。

### 4. 缺字回退

- 字素簇切分在 `resolve.rs::cluster_ranges`：一个基字加紧跟其后的 `Mn`/`Mc`/`Me` 记号（`is_cluster_mark`）。
- `shape::renders`：用与 `shape_run` 相同的从左到右、无特性整形，结果含 0 号字形则不能画；簇文本恰为 U+3000 且结果是空格字形时不算能画（`renders_last_resort` 放开这一条）。
- `resolve_fallback_queue`：
  - 按顺序处理未分配簇；提示字符取当前及之后未分配簇中第一个有确定文字系统的字符（`ChooseHintIndex` 语义），没有则取第一个字符。按 Blink `FontFallbackIterator::Next` 的做法，选出提示字符之后才检查它是不是 `'\0'` 或已经问过：若是就返回 `None` 放弃这一轮，不跳过它去找后面的字符，剩余簇进入 Times New Roman／首候选兜底。
  - 以候选列表的**首个**字面（主字面）作为平台 `fallback_font` 的基准；变体存在且覆盖该提示字符就用 `font_in_family` 的变体，否则用 `fallback_font` 返回的字面。
  - 得到的系统字面分配给队列里所有 `renders` 的簇；剩下的继续找。
  - 系统回退没有结果时，用 `font_in_family("Times New Roman", bold, italic, base.weight_trait, "")` 取兜底字面；若它能画（含 U+3000 放宽）就分配给对应簇，画不了则退回队列首个候选字面并使用其 0 号字形。这是按 Blink `FontFallbackIterator` 的最后一步（`first_candidate_`）对齐黄金表的结果。
  - 回退字面是否够粗：`face.weight >= 600`、`face.bold_trait` 或同一字面来自 `fallback_font` 且 `fallback.bold` 都算粗体；Apple Color Emoji 不合成粗体。

### 5. 字符归一与切词

- `word::word_ranges` / `word_end`：8 bit 文本按空白切；非 8 bit 按 Blink 的 CJK 符号/记号/ZWJ/emoji 组件/扩展象形区间规则切词。
- `word::normalize_space`：控制空白、不换行空格变普通空格；软连字符、零宽空格、BOM、对象替换符、方向控制符变 U+200B。长度保持不变。

### 6. 整形与前进宽度

- `shape::shape_run` 用 rustybuzz 从左到右整形。
- 已知字面：`units = rustybuzz::Face::glyph_hor_advance(gid)`；若 `units != 0` 而 `pos.x_advance == 0`（被置零的记号）宽度取 0；否则 `known_advance(units) + delta`，其中 `shaper_default` 按 `units × scale / upem` 整除，`delta = pos.x_advance(缩放为 16.16) − shaper_default`，在 16.16 定点里相加后转 float32。未知字面直接用 `pos.x_advance`。
- `trak` 且无 `sbix` 的字面走 `units × scale / upem` 整除；否则 `float32(units × size / upem) × 65536` 向零截断。

### 7. 字形墨迹框

- `glyph::glyph_bounds`：ttf-parser 取轮廓（y 向上转 y 向下）、按 `size / upem` 缩放；合成粗体按 `size × bold_stroke_ratio(size)` 描边（斜接、限制 4、平头）；合成斜体错切 -0.25；框取 tiny-skia 路径控制点包围盒；空框返回 `None`。
- `bold_stroke_ratio`：≤9 取 1/24，≥36 取 1/32，中间线性。

### 8. 测量累加

- `measure::measure`：切词 → 归一 → 字素簇分配 → 运行整形 → 每个字形按 `x_offset + 当前 origin` 平移墨迹框并合并、累加前进宽度；词内合并运行，词间按已累计宽度平移后合并；输出 `width`、`left = -bounds.x`、`right = bounds.right()`、`ascent = -bounds.y`、`descent = bounds.bottom()`。

### 9. 平台 crate

- `yiyin-platform/src/lib.rs`：`#![deny(unsafe_code)]`（`objc2` 绑定内部带 `#[expect(unsafe_code, reason=...)]`）与 `#![deny(missing_docs)]`。
- `macos.rs`：
  - `has_font` / `font_tables` 经 CoreText 按 PostScript 名查字体并取白名单表。
  - `fallback_font` 用 `CTFontCreateForString`，用符号特征返回粗/斜事实；`.LastResort` / `LastResort` 视为无字体。
  - `font_in_family` 用 CoreText 描述符匹配（`kCTFontFamilyNameAttribute`、`kCTFontTraitsAttribute`、`kCTFontSymbolicTrait`、`kCTFontWeightTrait`），并用 `CTFontGetGlyphsForCharacters` 检查文本覆盖；文本为空时只匹配不求覆盖。
- `stub.rs`：非 macOS 全部返回 `None` / `false`。

### 10. CLI

- `yiyin-cli measure --font-dir <dir> --inputs <json>`：读输入数组，输出与黄金表同结构的 `{"out":[{width,left,right,ascent,descent},...]}`。

## 平台 crate 与 unsafe

- `yiyin-platform` 根 `lib.rs` 是 `#![deny(unsafe_code)]`，没有 crate 级 `forbid`，因为 `macos.rs` 调 CoreText 的 `extern static` 与 `objc2` 的 unsafe 绑定需要 unsafe 块；每处都加了 `#[expect(unsafe_code, reason = "...")]` 并写了 `// SAFETY:` 注释。
- `yiyin-core` 保持 `#![forbid(unsafe_code)]`，没有 unsafe。
- 生产代码没有 `.unwrap()` / `.expect()`（测试代码除外）。

## 对任务书的更正

1. **系统回退的提示字符**（评审人补记）：第二轮任务书只写了怎么选提示字符，没写问过之后怎么办。Chromium 112 的 `font_fallback_iterator.cc`（第 262 到 286 行）是选出来之后才判断，问过就放弃；第三轮按这个改了 `choose_hint`，并补了单元测试 `choose_hint_gives_up_when_hint_already_asked`。
2. **`left >= 0` 不成立**：任务书验收清单第 4 条要求任意文本满足 `left >= 0`，但 `actualBoundingBoxLeft = -bounds.x`，墨迹起点位于原点右侧时 `left` 为负数（黄金表 374/537 对如此，例如 `Auto` 为负数）。实现按 Blink/Canvas 定义保留 `left = -bounds.x`；`measure_props` 改为验证 `width >= 0`、`ascent + descent >= 0`、`right >= 0`、四量有限与 `left + right >= -1e-4`。
3. **系统回退的基准字面取族列表首个候选**：任务书第 4 节要求以族列表最后一个字面作为 `fallback_font` 基准，但黄金表里 `한` 在 `bold 100.02px FrederickatheGreat, PingFang SC` 与 `bold 100.02px Neoneon, PingFang SC` 下是 `AppleSDGothicNeo-Bold`，在 `bold 100.02px PingFang SC, PingFang SC` 下是 `AppleSDGothicNeoSemiBold`；只有用族列表首个候选（Regular 字面，带合成粗体语义）的字重与粗体状态去匹配变体才能全部对上。实现改取首个候选。

## 有意放宽与已知差异

1. **回退基准字面用首个候选而不是最后一个**：黄金表里 `bold 100.02px FrederickatheGreat/Neoneon, PingFang SC` 的 `한` 用 `AppleSDGothicNeo-Bold`，而 `bold 100.02px PingFang SC, PingFang SC` 的 `한` 用 `AppleSDGothicNeoSemiBold`。只有把主字面（列表首个）的字重与粗体状态交给系统回退变体匹配才能区分；用最后一个候选时两者都会得到 SemiBold。按黄金表为准采用首个候选。
2. **Times New Roman 兜底后的最后一步**：任务书说没有系统字面能画时用 Times New Roman 画缺字框；实际 Blink `FontFallbackIterator` 在 Times New Roman 也画不了（例如 `A⃝`）后会退回首个候选字面并用它的 0 号字形（黄金表 6 对 `A⃝` 的宽度/墨迹正是首候选字面加 .notdef）。实现里 Times New Roman 只在它能 `renders`（对 U+3000 放宽）时接管，否则退回首候选；黄金表通过。
3. **`font_in_family` 的粗体字重抬升**：CoreText 描述符匹配以 `kCTFontWeightTrait` 为主，粗体请求配常规字重 0.0 时会选回 Regular；为与 Blink 用的 `NSFontManager fontWithFamily:traits:weight:` 一致，`bold && weight < 0.3` 时匹配字重用 0.4。只有这样才能得到 `AppleSDGothicNeo-Bold` / `Menlo-Bold` 等黄金表结果。
4. **合成粗体墨迹框容差 0.25 像素**：tiny-skia 的描边器与 Skia 对偏移曲线逼近不同；四个内置字体在 `bold` 下的墨迹框按 0.25 验收，宽度仍逐位相同。当前最大差 0.1878。
5. **墨迹框与 Chromium 的微小差**：Chromium 路径由 CoreText 生成，本实现按 `size / upem` 缩放轮廓，差 1e-5 像素量级（`ό` 的验证值差在 4e-6 像素以内），因此单元测试对墨迹框按 1e-4 钉住验证值，宽度逐位相等。任务书第 8 节已列出这一差异来源。
6. **`measure_props` 的 `left >= 0` 不成立**：黄金表里大量文本（包括 `ℤ`、`A` 加记号、斜体空格等）的 `actualBoundingBoxLeft` 为负数（374/537 对），这是 Blink/Canvas 的定义；产品函数必须匹配黄金表，因此性质测试验证 `width >= 0`、`ascent + descent >= 0`、`right >= 0`、四量有限与 `left + right >= -1e-4`，没有断言与契约矛盾的 `left >= 0`。
7. **自定义字体的 `kern` 表**：任务书第二轮要求自定义字体不改名 `kern`，而第一轮的判断只看 PostScript 名，运行时加入同名 `Neoneon` 的自定义字体会被误改名。已改为由 `FontBook::load` 只对内置 Neoneon 传入剥离标记，自定义字面（`add_font` / `insert_font`）不剥离；它们若带 AAT 状态机格式 `kern` 可能与 Chromium 112 差一个字距，按任务书记为已知差异。
8. **`left`/`right` 符号**：`left = -bounds.x`，因此墨迹起点在原点燃右边时 `left` 为负数，与黄金表一致。

## 没做的事

- 没有执行任何 git 提交、推送、历史改写或分支切换；改动留在工作区。
- 没有运行 `rust-anything setup`、`rust-anything record` 或任何 `--keep` 命令。
- 没有修改任务书、黄金表、探针、工具或 `.work/` 下其它文件（仅写了本报告）。
- 没有改遗留 Electron/Web 代码，也没有解决任务范围外的既有工作区改动。
- 没有额外运行完整 gate 套餐（评审脚本会复跑）；开发过程中跑了单元测试、测量对照与覆盖率。

## 对照数字

> omp 在 09:42 被模型接口以 `401 Invalid credential` 中断，没来得及填这一节与下一节。下面的数字由评审人按 `review-t6a.sh` 在当前源码上的实测填写（2026-12-17 09:50 到 10:00，日志 `../../runs/T6a-measure/review-run.round3.log`），不是 omp 自己跑出来的。

- crate 内 `measure_parity`（537 对）：宽度逐位相同 537，其中不走系统回退的 510 对逐位相同 510；系统回退 27 对宽度最大差 0。墨迹框最大差：非合成粗体 6.104e-5，合成粗体 228 对 1.878e-1（容差 0.25）。单独运行 1 个测试通过，耗时 18 秒，没有走跳过分支。
- `yiyin-cli measure` 对 `measure-golden.json` 的独立对照（release 构建）：宽度逐位相同 510/510（不交给系统字体的对）；交给系统字体的 27 对最大差 0；墨迹框最大差（309 对按 0.01 验收）四项都是 0；合成粗体字面的墨迹框最大差（228 对按 0.25 验收）四项都是 0；未量的对 0。`RESULT: PASS`。

## 验证记录

> 同上，评审人实测。

| 项 | 结果 |
|---|---|
| `cargo build --locked`、`cargo build --release --locked` | 通过 |
| `cargo nextest run --all-targets` | 101 个测试全部通过，0 个跳过（第二轮时因一个断言写反只跑了 15 个就停了，第三轮已改） |
| `cargo test --doc` | 通过 |
| clippy（`--all-targets --all-features --locked -- -D warnings`） | 通过（第二轮的 14 个错误已清） |
| fmt | 通过 |
| `cargo deny check` | 通过（`ttf-parser`、`rustybuzz` 的两条「无人维护」公告由评审人在根 `deny.toml` 登记忽略） |
| `cargo machete` | 通过 |
| 分支覆盖率 | `font/` 153/156 = 98.08%（`resolve.rs` 81/84）；`text/` 95/98 = 96.94%；`yiyin-platform/src/` 16/16 = 100%；工作区整体 97.91% |
| 改动范围 | 受保护文件 895 个无变化；根 `Cargo.toml` 与派遣前相同；遗留文件没有被改 |

第三轮改了 `choose_hint`（问过的提示字符直接放弃，不跳过去找下一个）之后，黄金表 537 对的结果与第二轮完全相同。
