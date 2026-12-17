# T6x — 跨平台文字栈：三个平台走同一条纯 Rust 的路，`yiyin-platform` 退役

## 背景

用户 2026-12-18 定的口径（`PLAN.md` §1、§3.3）：Rust 版不强求与 Electron 一致，也不要求三个平台的输出相同；要的是交互体验一致、流畅、不崩溃，并且**不能只在 macOS 上成立**。现在文字栈有一半是 macOS 专有的：`crates/yiyin-platform` 用 CoreText 查系统字体、取表、做缺字回退，用 CoreGraphics 出字形掩码；其它平台是一份桩实现（`stub.rs`，所有查询返回 `None`），所以 Windows 与 Linux 上系统字体这一半是空的。

本任务把这半个栈换成纯 Rust，三个平台走同一条路，然后删掉 `yiyin-platform`。整形、测量、分段、排版（T6a、T6b 的成果）不动。

先读：`PLAN.md` §3.3；`runs/t6p-prep/pure-rust-text-proposal.md` 的 §3.1 到 §3.3（fontdb 覆盖哪些目录、要补扫的三处、回退模型、光栅化的候选，都带实测）；`runs/t6p-prep/research-fonts.md`（字体来源与回退的调研）。

### 现在平台层对外的东西（评审人 2026-12-18 从源码抄的，行号是 R0 改名之后的）

`crates/yiyin-platform/src/lib.rs`：

- 类型：`FontSource<'a>`（`System(&str)` 按 PostScript 名，`Data(&[u8])` 按字体字节）、`GlyphMask { left, top, width, height, luma }`、`OutlineCommand`（`MoveTo`、`LineTo`、`QuadTo`、`CurveTo`、`Close`；坐标 y 向上、已按字号缩放的 f64）、`FallbackFont { family, postscript_name, bold, italic }`。
- `GlyphFont::new(FontSource, size) -> Option<Self>`；`mask(&self, gid, sub_x, sub_y, skew) -> Option<GlyphMask>`；`outline(&self, gid, skew) -> Option<Vec<OutlineCommand>>`。
- `has_font(postscript_name) -> bool`；`font_tables(postscript_name) -> Option<Vec<(u32, Vec<u8>)>>`（22 张表：head、hhea、hmtx、maxp、cmap、glyf、loca、CFF、GSUB、GPOS、GDEF、trak 等，清单在 `macos.rs` 第 29 行起）；
- `fallback_font(base_postscript_name, text) -> Option<FallbackFont>`；`font_in_family(family, bold, italic, weight: f64, text) -> Option<String>`（`weight` 是 CoreText 的字重特征值，常规 0.0、粗体约 0.4；粗体请求配小于 0.3 的字重时按 0.4 去配；变体必须覆盖 `text`，否则 `None`）。

核心里的调用处：

- `src/font/book.rs` 第 254–255 行（内置字族 PingFang 两个字面）、第 390–393 行（`load_fallback`）：`has_font` 加 `font_tables`，表交给 `sfnt::build_sfnt`。
- `src/font/resolve.rs` 第 318–326 行、第 360 行：`fallback_font` 与 `font_in_family`。
- `src/text/raster/glyph.rs` 第 120–214 行、第 319 行；`glyph/bold.rs` 第 7 行与第 425 行起的测试；`glyph/fallback.rs` 第 6 行：`GlyphFont`、`GlyphMask`、`OutlineCommand`。

`glyph/fallback.rs` 是 T6c 留下的纯 Rust 降级路线（从轮廓出掩码，走 `bold.rs` 的 `rasterize_paths`），可以拿来当起点。

## 要做的五件事

### 1. 新模块 `font::system`：字体发现（三个平台同一条路）

新模块放在 `crates/framing-core/src/font/system/`（文件长了就拆：`mod.rs`、`cascade.rs`）。对外：

```rust
pub struct SystemFonts { /* fontdb::Database */ }

impl SystemFonts {
    pub fn scan() -> Self;                 // 扫系统字体目录
    pub fn empty() -> Self;                // 没有系统字体，给测试与「只用内置字体」的场合
    pub fn load_dir(&mut self, dir: &Path); // 额外扫一个目录（给测试用）
    pub fn len(&self) -> usize;            // 字面数，报告与日志用
    pub fn has(&self, postscript_name: &str) -> bool;
    pub fn tables(&self, postscript_name: &str) -> Option<Vec<(u32, Vec<u8>)>>;
    pub fn fallback(&self, base_postscript_name: &str, text: &str) -> Option<FallbackFont>;
    pub fn in_family(&self, family: &str, bold: bool, italic: bool, weight: f64, text: &str) -> Option<String>;
}
```

- **扫描**：`fontdb::Database::load_system_fonts()`，再补扫 fontdb 不扫的 macOS 目录（`/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/Fonts/` 下的 `ApplicationSupport`、`Subsets`、`Reserved`，存在才扫）。macOS 按需下载的字体在 `/System/Library/AssetsV2/com_apple_MobileAsset_Font*`，调研记的是 fontdb 0.23 已经覆盖（前缀匹配）；**你要在 0.24 的源码里确认**，没覆盖就自己按前缀补扫，并在报告里写明。TTC 合集要能读出里面每个字面（本机的更纱黑体就是一个 `Sarasa-SuperTTC.ttc`，480 个字面）。
- **`tables`**：`Database::with_face_data(id, |data, index| …)` 拿到整个文件的字节与字面序号，用 `ttf_parser::Face::parse(data, index)` 的 `raw_face().table(Tag)` 取**同一份 22 张表的清单**，返回 `(tag, bytes)`。表不存在就不返回那一项。
- **`has`**：按 PostScript 名查（`fontdb::Query` 的 `post_script_name`）。
- **`in_family`**：按字族名加粗斜与字重查（`Query { families, weight, style }`）。`weight` 是 CoreText 的特征值（−1 到 1，常规 0.0），换算成 fontdb 的 100 到 900 用 CoreText 的公开对应（300/−0.4、400/0、500/0.23、600/0.3、700/0.4、800/0.56、900/0.62，中间线性插值）；`bold && weight < 0.3` 时按 700 去配，与现在的规则一致。查到的字面必须覆盖 `text` 里的全部字符（查 cmap），否则 `None`。
- **读文件只发生在 `scan` 与 `load_dir` 里**。构造完之后所有查询都不碰文件系统（fontdb 把要用的表读进内存，或者你把需要的字节读进来）。模块里不开线程，也不落盘：核心里不放数据库（用户 2026-12-18 定），`fontdb::Database` 只是进程内存里的字体索引，不要加任何磁盘缓存。

### 2. 缺字回退：按文字系统的一段一段试

`fallback(base_postscript_name, text)` 现在是问 CoreText「系统会选谁」。换成自己选，规则固定、三个平台一样：

1. 看 `text` 里第一个不被基准字面覆盖的字符，定它的文字系统（`unicode-script`，已是依赖）。汉字、日文假名、韩文谚文各自一类；**CJK 标点与全角形式并入汉字**（不这样做，全角逗号会被等宽的日文字体接走）。
2. 按文字系统与本平台（`std::env::consts::OS`）取候选字族，依次找第一个「系统里有这个族，并且族里选出的字面覆盖 `text` 里全部字符」的。第一版的表：

   | 文字系统 | macOS | Windows | Linux |
   |---|---|---|---|
   | 汉字（含 CJK 标点与全角） | PingFang SC | Microsoft YaHei | Noto Sans CJK SC、Source Han Sans SC、WenQuanYi Micro Hei |
   | 假名 | Hiragino Sans | Yu Gothic、Meiryo | Noto Sans CJK JP |
   | 谚文 | Apple SD Gothic Neo | Malgun Gothic | Noto Sans CJK KR |
   | 其它一切（拉丁、希腊、西里尔、阿拉伯、天城文……） | 系统界面字体（`.AppleSystemUIFont`），没有就 `Helvetica Neue` | Segoe UI | Noto Sans、DejaVu Sans |

   表里写得不确定的名字由你核实：在三个平台的「常见系统字体」上不要凭印象，拿不准的就从表里删掉，交给第 3 步兜底，并在报告里写明删了什么。
3. **兜底**：表里都找不到时，遍历库里所有字面，取第一个 cmap 覆盖 `text` 全部字符的（同一字族里优先常规字重）。
4. 都没有才返回 `None`（这个字系统里确实没有字体能画）。

返回的 `FallbackFont`：`family`、`postscript_name`、`bold`（OS/2 `usWeightClass ≥ 600`，与字体簿判粗体的规则一致）、`italic`（`fsSelection` 的斜体位或 `head.macStyle`）。

**已知限制，写进模块文档与报告**：彩色 emoji（macOS 的 Apple Color Emoji 是 sbix 位图、Windows 的 Segoe UI Emoji 是 COLR、Linux 的 Noto Color Emoji 是 CBDT）这条路线第一版不支持，会落到兜底里能覆盖它的单色字面，或者 `None`。

### 3. 字体簿接上新模块

- `FontBook` 里存一个 `Arc<SystemFonts>`。`FontBook::load` 的签名改成 `load(font_dir: &Path, system: &SystemFonts)`；`FontBook::empty()` 与 `Default` 用 `SystemFonts::empty()`。`add_font`、`insert_font` 不变。
- 第 254–255 行与第 390–393 行改成 `self.system.has(...)`、`self.system.tables(...)`，其余逻辑（`sfnt::build_sfnt`、`PINGFANG_FACES`、`fallback_weight`）不动。
- `resolve.rs` 的两处改成走 `book` 里的 `SystemFonts`。
- `yiyin-cli` 里用到 `FontBook::load` 的子命令：启动时 `SystemFonts::scan()` 一次，传进去。
- 测试里同理：要用系统字体的（`measure_parity`、`text_geometry_parity`、`text_raster_freeze`、`font_public` 等）用 `SystemFonts::scan()`；只验内置字体的用 `SystemFonts::empty()`。

### 4. 光栅化：`zeno` 换掉 CoreGraphics

- `FontSource`、`GlyphMask`、`OutlineCommand`、`FallbackFont`、`GlyphFont` 这些类型搬进核心（建议 `GlyphFont` 放 `text::raster::glyph`，其余放 `font`），语义不变。
- `GlyphFont::outline(gid, skew)`：`ttf-parser` 取字形轮廓（曲线不拉直），按字号缩放，`skew` 不为 0 时做伪斜体错切（与现在 `bold.rs` 里的 `path_from_commands` 同一个约定）。`FontSource::Data` 用字节里的那个字面，`FontSource::System` 从 `SystemFonts` 取（所以 `GlyphFont::new` 需要能拿到 `SystemFonts`——签名怎么改由你定，写进报告）。
- `GlyphFont::mask(gid, sub_x, sub_y, skew)`：轮廓经错切、加上亚像素偏移（`sub_x`、`sub_y`，横向落点仍按现在的 1/4 像素量化、基线取整，见 `glyph.rs` 的 `phase` 与 `baseline`）后交给 `zeno` 渲染成 8 位覆盖率，装进 `GlyphMask`（`left`、`top` 是小位图左上角相对字形原点的整像素偏移，y 向下）。没有墨迹返回 `None`。**不做 hinting。**
- `bold.rs` 里 `rasterize_paths`（现在是 tiny-skia 画四倍再下采样）内部换成 `zeno` 的填充与描边，函数签名、线宽规则、斜接与平头的设置都不变；`bold_paths` 的「先错切，再在错切后的轮廓上描边」不变（T6c3 刚改对的，`bold_stroke_strokes_the_skewed_outline` 等 4 个测试必须原样通过）。
- 平台 crate 里的 `glyph_mask`、`glyph_outline` 两个自由函数只被平台层自己的测试用到，不搬。

### 5. 删掉 `yiyin-platform`

- 删除 `crates/yiyin-platform/` 整个目录；根 `Cargo.toml` 的 `[workspace.dependencies]` 去掉 `yiyin-platform`、`objc2-core-foundation`、`objc2-core-graphics`、`objc2-core-text` 四行；`Cargo.lock` 随之更新（不要跑 `cargo update`：在仓库根跑一次不带 `--locked` 的 `cargo metadata --format-version 1 > /dev/null` 就够）。
- `macos_tests.rs` 里的测试是平台层自己的，随 crate 删掉；其中有两条的语义要留下来，改写成新模块的测试：PingFang 的两个字面在 macOS 上能被找到（`scan()` 之后 `has("PingFangSC-Regular")` 与 `has("PingFangSC-Medium")` 为真，标 `#[cfg(target_os = "macos")]`）；`FontSource::Data` 与 `FontSource::System` 指向同一个字面时，轮廓相同。
- 整个核心里不许再出现 `objc2`、`CoreText`、`CoreGraphics`、`core_graphics`、`core_text`。

依赖：`fontdb` 0.24（`default-features = false, features = ["std"]`——不要 `fontconfig`，那是 C 库；Linux 的字体目录由 fontdb 的内置清单给）、`zeno` 0.3.3。都按仓库约定写进根 `Cargo.toml` 的 `[workspace.dependencies]`。fontdb 自己依赖一份 `ttf-parser`：若它引入了与仓库现有 0.25.1 不同的第二个版本，退回能对齐的 fontdb 版本并在报告里说明。

## 硬约束

1. 只改 `crates/` 下与上面五件事直接相关的文件、根 `Cargo.toml`、`Cargo.lock`，以及 `.work/rust-migration/tasks/T6x/` 下的报告与你的日志。不动 `.work/rust-migration/tools/`、`golden-meta/`、`golden-rust/` 里 T6r 之外的文件、`probes/`、`electron/`、`web/`、`scripts/`、`package.json`。发现范围外的问题只记录到报告。**不要往 `runs/` 下写任何文件。**
2. 整形、测量、分段、排版的代码不改：`text/shape.rs`、`text/measure.rs`、`text/segment.rs`、`text/word.rs`、`text/layout.rs`、`text/layers.rs` 一个字符都不动，除非只是类型搬家的 `use` 行。列出你动过的每一行。
3. **数字层面的对照不许放宽**：`measure_matches_golden`（537 对）、`text_geometry_parity`（205 个夹具、353 个图层、1737 段，8 条已知项）、`geometry_parity` 的期望值、容差、已知项登记表一个都不许改。达不到的逐条列进报告（见验收第 3、4 条）。
4. `framing-core` 保持 `#![forbid(unsafe_code)]`。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason。单文件硬上限 600 行。核心里不开线程，不放数据库，不写缓存文件（`fontdb::Database` 只是内存里的字体索引）；读文件只在 `SystemFonts::scan`、`load_dir` 与原有的 `FontBook::load` 里。
5. 不要执行任何 git 提交或推送。一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。
6. Python 一律 `uv run python3`。
7. 不许为了让某个检查通过而删测试、加 `#[ignore]`、把断言改成打印。

## 验收清单

1. `crates/yiyin-platform/` 不存在；`grep -rn -i -E 'objc2|core_text|core_graphics|coretext|coregraphics' crates Cargo.toml Cargo.lock` 一行输出都没有。
2. `grep -rn 'target_os = "macos"' crates/framing-core/src` 的每一处都在 `font/system/` 里（列出）。
3. `measure_matches_golden`：510 对非系统回退的宽度逐位相同；27 对系统回退的宽度差在原容差之内。**超差的逐对列出**（字体串、文本、黄金宽度、Rust 宽度、Rust 选到的字面），不许改容差。
4. `text_geometry_parity`：205 个夹具、353 个图层、1737 段；段全等 1730/1737、图层全等 351/353；8 条已知项全部出现。若有层因为换了回退字体而变了，逐层列出（用例、夹具、层号、哪一段、原来选到谁、现在选到谁）。
5. T6c3 的 4 个描边测试（`bold_stroke_strokes_the_skewed_outline`、`bold_italic_expansion_matches_electron_probe`、`plain_stroke_matches_direct_stroke`、`platform_skew_relation_matches_path_from_commands`）原样通过。`bold_italic_expansion_matches_electron_probe` 用的是 Electron 实测的墨迹框扩张量，容差不变；换光栅化后墨迹框的扩张量理论上只差抗锯齿的边缘，若因此超差，把每一行你算出的四个数写进报告，不许改期望值与容差。
6. `text_raster_freeze`（T6r 建的）在换光栅化之后必然失败：实现完成后用 `FRAMING_REFREEZE=1 cargo nextest run -E 'test(text_raster_freeze)'` 重冻结一次，再不带变量跑一次，必须通过。报告里原样写上：「新清单是换光栅化之后的输出，还没有经过目检；目检不通过要再改再重冻结。」
7. 新测试 `system_fallback_picks_covering_font`：基准字体用一个不含这些字符的内置字体，对一组样例字符各调一次 `fallback`——一个常用汉字、一个生僻字（如「龘」）、平假名、片假名、谚文音节、西里尔字母、希腊字母、带声调的拉丁字母（如 `ό`）、CJK 标点（「、」）、全角字符（「Ａ」）——断言：返回的字面在 `SystemFonts` 里存在，并且它的 cmap 覆盖该字符；每个样例选到的字面名用 `println!` 打出来。本机缺哪个字体的样例可以断言为 `None`，但要打印说明。
8. `SystemFonts::scan()` 在本机的耗时（毫秒）与字面数写进报告（跑 3 次取中位数）；`yiyin-cli text-geometry` 在 `golden-meta/default/dump/sony_a7m4_square/` 上新进程 5 次的中位数（命令同 T6c3 评审脚本里的写法），与 T6c3 时的 0.021 秒并排。
9. `cargo build --locked`、`cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy（`--all-targets --all-features --locked -- -D warnings`）、fmt、deny、machete 干净。这六项收尾前你自己必须跑过，退出码写进报告。测试数的变化写明：删了多少（平台 crate 的测试）、加了多少。
10. 分支覆盖率（评审脚本量）：`font/` 与 `text/` 不低于 T6c3 时的 98.08% 与 96.94%，新模块的单文件不低于 90%。
11. `git status --short` 里没有遗留文件被改（与开工前对比）。

## 实施报告

`.work/rust-migration/tasks/T6x/omp-report.md`，用中文。**实现一完成就先写完报告**（五件事各怎么做的、`GlyphFont::new` 的签名怎么改的、回退表里核实后删掉了什么、类型搬到了哪里、动过的 `use` 行清单），然后才跑验证，把验收清单十一条逐条的结果与数字补进去。你的日志放 `.work/rust-migration/tasks/T6x/`。最后一条消息把完整报告一次性输出。

顺序与时限：按 1、2、3、4、5 的编号做；第 1、2 件先做并用小测试钉住（第 7 条的测试可以先写），再做第 3 件的接线，让 `measure_matches_golden` 先回到通过；第 4 件最后做，因为它一定动冻结清单。时限 240 分钟。这是个大任务，中间每做完一件就把那一件的数字写进报告，不要留到最后。
