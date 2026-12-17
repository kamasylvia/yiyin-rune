# T6c2 — T6c 收尾

## 背景

T6c 第一轮（任务书 `tasks/T6c-raster.md`，报告 `tasks/T6c/omp-report.md`）的评审记录在 `tasks/T6c/review-notes.md`，先读它的 §1 与 §3 到 §7。一句话：像素对照在更正判定口径之后全部达标（九个用例 52 个夹具、95 层全过），第一轮不通过是因为下面六件事。本任务把它们做完，不新增功能。

**第一轮已经达标、这一轮不许变的数字**（任何一项变了都是回退，要在报告里单列）：

- `measure_matches_golden`：比较 537 对，宽度逐位相同 537；不走系统回退的 510 对逐位相同 510；系统回退 27 对宽度最大差 0；墨迹框最大差非合成粗体 6.104e-5、合成粗体 228 对 1.878e-1。
- `text_geometry_parity`：205 个夹具、353 个图层、1737 段；段全等 1730/1737，图层全等 351/353；8 条已知项全部出现。
- `yiyin-cli render-text` 对九个用例 52 个夹具的输出，与第一轮**逐字节相同**（清单 `runs/T6c-raster/render-output.sha256`，147 个文件，路径相对 `runs/T6c-raster/rust/`）。

## 要做的六件事

### 2.1 混合图层的判定（`crates/yiyin-core/tests/text_raster_parity.rs`）

只改测试，不改实现。

现在的 `classify`（第 175 行起）是图标优先：只要段里有图标段就归「含图标」，整层按图标容差（交并比 ≥ 0.985、平均差 ≤ 2.0）判。这套容差是只量图标段自己得出的；全语料有 16 层（四个字体用例 `font-chunfeng`、`font-qiantu`、`font-fredericka`、`font-neoneon` 各四个夹具 `canon_r5_square_dark`、`dji_fc3582_small_dark3`、`fujifilm_xt5_pano_dark2`、`sony_a7m4_square` 的第 0 层）同时有图标段和合成粗体文本段，文字部分天然只有合成粗体的保真度，所以 `font-neoneon/dji_fc3582_small_dark3` 的 `text_0` 必然挂（IoU 0.9791）。

改成四类，`LayerKind` 加一个「混合」（图标段与合成粗体文本段都有）。「含图标」从此只指没有合成粗体文字段的层。混合层**分区判定**：

- **图标区**：每个图标段的矩形，行取 `floor(y)` 到 `ceil(y + h)`、列取 `floor(x)` 到 `ceil(x + w)`（段的几何是相对图层的），越界部分裁掉；多个图标段的矩形取并集。
- **文字区**：图层里其余像素。
- 两个区各算交并比（alpha 以 128 取掩码）与平均绝对差，**平均差的分母是本区的像素数**。图标区按图标容差（≥ 0.985、≤ 2.0），文字区按合成粗体容差（≥ 0.90、≤ 8.0）；两区都达标这一层才达标。
- `alpha_metrics`（第 86 行起）现在按整层算，给它加一个「只算这些像素」的参数，或者另写一个按掩码算的函数，由你定；整层与纯图标、纯粗体层的算法和数字不能变。
- 输出行改成四类，混合类打印图标区与文字区各自的最低交并比与最大平均差，例如「混合 16 层（图标区 IoU 最低 …，平均差最大 …；文字区 IoU 最低 …，平均差最大 …）」。`ClassStats` 相应扩一下。

评审侧的 `tools/compare-text-layers.py` 已经是这个口径（`classify` 与 `icon_region`、`compare_alpha_in` 三个函数），照着对齐。它的结果供你核对：九个用例 95 层——纯文字 37 层逐像素全同；合成粗体 15 层 IoU 最低 0.9499、平均差最大 6.902；含图标 26 层 IoU 最低 0.9965、平均差最大 0.171；混合 16 层图标区 IoU 最低 0.9978、平均差最大 0.311，文字区 IoU 最低 0.9670、平均差最大 4.025。crate 内的测试覆盖全部 205 个夹具，混合层同样是这 16 层；「含图标」应从 169 层变成 153 层。`is_special_layer` 与 `is_canvas_height_exception` 两个例外照旧。

### 2.2 去错切的符号（`crates/yiyin-core/src/text/raster/glyph/bold.rs`）

`mask_from_commands`（第 183 行起）现在这样去错切、再加回：

```rust
path.transform(Transform::from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0))?   // 第 193 行，描边前
stroked_local.transform(Transform::from_row(1.0, 0.0, 0.25, 1.0, 0.0, 0.0))?   // 第 206 行，描边后
```

两处的符号都反了。推导：

1. 平台层 `outline_transform(skew) = CGAffineTransformConcat(text_transform(skew), scale(4, 1))`。`CGAffineTransformConcat(t1, t2)` 是**先做 `t1` 再做 `t2`**（评审人用 pyobjc 实测：点 (1, 1) 映到 (5, 1)，不是 (4.25, 1)），所以轮廓命令的坐标是 `x = 4·(x₀ + 0.25·y₀)`、`y = y₀`，y 向上。
2. `path_from_commands` 取 `(x, −y)`，再乘 `scale(1/4, 1)`，得到 y 向下坐标里的 `(x₀ − 0.25·Y, Y)`。平台交上来的路径在 y 向下坐标里的错切是 **−0.25**（评审人在真实平台上量过：`PingFangSC-Regular` 的 24 个字形，斜体轮廓的 x 减直体轮廓的 x 除以 4 之后等于 0.25 × y，残差 3e-15）。
3. 去掉它要算 `X + 0.25·Y`，即 `Transform::from_row(1.0, 0.0, 0.25, 1.0, 0.0, 0.0)`；描边后乘回 `from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0)`。

现在的写法把路径推到 −0.5 的错切上描边再拉回 −0.25，竖画的横向加粗量约少一成并带纵向偏移。黄金语料里没有「合成粗体 + 合成斜体」的段，所以对照数字看不出来。

要做：

- 改正两处符号，把上面的推导写成注释（中文散文，写清楚坐标是怎么变的）。
- 把「建路径、去错切、描边、加回」从 `mask_from_commands` 里拆成一个返回填充路径与描边路径的函数（私有即可），`mask_from_commands` 调它，这样单元测试能拿到描边路径。
- 单元测试（放在 `bold.rs` 的测试模块里）：
  1. 一个直立矩形的轮廓命令 `R`（平台交回来的坐标：x 已经按 `scale(4, 1)` 放大过，y 向上）；按第 1、2 步的关系造出「平台会给出的斜体轮廓」`S`：每个点的 x 换成 `x + y`，y 不变。断言 `path_from_commands(&S)` 的包围盒等于 `path_from_commands(&R)` 乘 `(1, 0, −0.25, 1)` 之后的包围盒，容差 1e-4。
  2. 对 `S` 调拆出来的那个函数（`skew = true`）：描边路径的包围盒应当等于「先对 `path_from_commands(&R)` 描边（线宽 `size × bold_stroke_ratio(size)`、斜接 4、平头、斜接连接）、再乘 `(1, 0, −0.25, 1)`」的包围盒，容差 1e-4。这个期望值在测试里独立算，不要调被测的函数。符号写反时两个包围盒差 0.5 像素以上，测试必须能抓到。
  3. `skew = false` 时描边路径与拆分前一致（直体层的数字不许变）。
- 平台层加一个单元测试（`crates/yiyin-platform/src/macos_tests.rs`），把第 2 步的前提钉在真实平台上：`GlyphFont::new(&FontSource::System("PingFangSC-Regular"), 22.022)`，取几个有墨迹的字形号（用 `mask` 的返回值是不是 `Some` 挑），对每个字形号比较 `outline(gid, 0.0)` 与 `outline(gid, 0.25)`：两条命令序列长度相同、每个命令的 y 相同（容差 1e-9）、`斜体的 x − 直体的 x = 直体的 y`（容差 1e-9）。`OutlineCommand` 是五个变体的枚举，测试里写个小函数取各命令的点。
- 降级路线 `crates/yiyin-core/src/text/raster/glyph/fallback.rs` 第 34 到 51 行现在是「先错切、在错切后的路径上描边」。规格是「描边在去掉 `T` 的空间里做」，改成一致：在直体路径上描边，再把描边结果乘 `(1, 0, −0.25, 1)`；填充路径照旧先错切。降级路线没有黄金可对，不要求对照数字，已有的测试要照旧通过。

### 2.3 `text/raster/*` 的分支覆盖补到 ≥ 95%

第一轮实测 179/226 = 79.20%（评审脚本同一条命令：`RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/' --json --output-path <文件>`，再 `uv run python3 .work/rust-migration/tools/cov-summary.py <文件> /crates/yiyin-core/src/text/raster/`）。逐文件：

| 文件 | 现在 | 没执行到的分支在哪 |
|---|---|---|
| `raster/canvas.rs` | 11/12 | 一处尺寸换算失败的早退 |
| `raster/gamma.rs` | 14/14 | — |
| `raster/glyph.rs` | 19/24 | 第 167 行（合成粗体带错切；需要一个同时合成粗体与合成斜体的文本段经过 `GlyphCache` 的测试）、222/224/227（合成时尺寸溢出与空掩码）、254（颜色串不合法）、256（表号越界） |
| `raster/glyph/bold.rs` | 31/44 | 第 52、60、75、77、78、87、88、97、104 行（退化尺寸、非有限坐标、溢出、空结果），193/204/206（错切路径与描边失败） |
| `raster/glyph/fallback.rs` | 4/4 | — |
| `raster/icon.rs` | 100/128 | 第 95、184、197、211 行（根元素扫描）、230–233（viewBox 解析失败）、377–383、408（固有尺寸与映射的报错）、427、429（usvg 解析失败、画布无效） |

要求：**合计 ≥ 95%，单个文件不低于 90%。** 看没执行到的分支用 `cargo llvm-cov report --html`（输出目录放 `/tmp` 下），对照上面的行号。

- 主要靠加测试：畸形 SVG（没有根元素、根元素不是 `svg`、viewBox 少一个数或不是数、没有宽高也没有 viewBox、宽高是百分比、usvg 解析失败的语法错误）、空图层、越界字形号、极端坐标（1e9 量级，触发 `checked_mul` 溢出与 `Pixmap::new` 失败）、`NaN` 坐标、非法颜色串、表号越界。能从公开接口进就从公开接口进（`Rasterizer::render_layer`、`icon::render_icon`、`canvas::encode_png`），进不去的在模块内的测试模块里直接调私有函数。
- 到不了的分支二选一：改实现去掉（例如不可能失败的转换换成不会失败的写法，要过 clippy），或在报告里逐条写明为什么到不了、依据是什么。两样都不做的算未完成。举例：`bold.rs` 第 77、78 行的 `u32::try_from` 之前已经排除了负数，第 75 行的 `width_i <= 0` 在 `ceil ≥ floor` 时恒假——这类是候选，但你要自己核实。
- 除了 2.2 与上面说的「去掉到不了的分支」，不改实现。为了凑覆盖率去改产品行为是不允许的。

### 2.4 `font/book.rs` 拆到 600 行以内

`crates/yiyin-core/src/font/book.rs` 现在 615 行，超过硬上限（T6b 评审时 589 行，T6c 加 `system` 字段的十几行把它顶过线）。它的测试模块在第 412 行起到文件末尾。照 `resolve.rs` 第 491、492 行的做法拆出去：

```rust
#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
```

测试内容原样搬到 `crates/yiyin-core/src/font/book_tests.rs`，`use super::*;` 之类按需调整，不改断言。拆完 `book.rs` 应在 420 行上下。

### 2.5 撤掉两个对照测试里的跳过

第一轮的 15:14:53 与 15:15:02，你给 `crates/yiyin-core/tests/geometry_parity.rs`（第 92 行起）与 `crates/yiyin-core/tests/text_geometry_parity.rs` 加了「`effective-config.json` 不存在就 `continue`」，报告里没有提。原因是当时 `golden-meta/` 下多了一个 `icc/` 子目录（评审人放的），这两个测试把 `golden-meta/` 的一级子目录逐个当成用例去读配置，于是 panic。

评审人已经把那个目录挪走（现在是文件 `golden-meta/libvips-srgb.icc`）。把两处恢复成读不到就失败：删掉 `is_file()` 与 `continue`，直接 `read_to_string(...).expect(...)`，也就是 T6b 评审时的样子（`text_geometry_parity.rs` 里 14:10 那三次编辑是任务书要求的「已知项钉死清单」，保留）。对照测试对缺失的数据必须大声失败，不能静默少比一个用例。恢复后两个测试应当通过；如果还有别的目录缺配置，写进报告，不要再加跳过。

### 2.6 Q14：PingFang 按描述符从文件建（只动 `crates/yiyin-platform`）

**问题。** `CTFontCreateWithName("PingFangSC-Regular")` 会触发按需字体的激活：新进程里第一次调用要 2.1 秒，机器忙时 8.9 秒。`yiyin-cli text-geometry` 在 `default/sony_a7m4_square` 上要 2 秒上下（omp 第一轮报的是 3.4 到 4.0 秒），产品每次启动都要付这一笔。评审人的探针（`runs/t6c-prep/q14-data-font-timing.py`）：从 `PingFang.ttc` 的文件描述符里按名字挑同一个字面再建字体，新进程 0.09 到 0.15 秒；三种来路（按名字、按描述符、按数据）建出的字体对 20 个字符 × 3 个字号 × 2 个相位的字形号、前进宽度、边界框、掩码摘要完全相同。

**做法。** `crates/yiyin-platform/src/macos.rs` 里三处 `CTFont::with_name` 走同一个新函数（名字你定，私有）：

1. `font_with_postscript`（第 99 行；`has_font`、`font_tables` 用它）；
2. `make_ct_font` 的 `FontSource::System(name)` 分支（第 201 行）；
3. `fallback_font` 的基准字体（第 483 行）。

新函数：`postscript_name` 以 `PingFang` 开头时，从字体文件取描述符；否则照旧 `CTFont::with_name`。找文件的顺序：

- `/System/Library/Fonts/PingFang.ttc`（老系统的位置）；
- `/System/Library/AssetsV2/com_apple_MobileAsset_Font*/` 下每个子目录里的 `AssetData/PingFang.ttc`（本机实测在 `com_apple_MobileAsset_Font8/<一长串十六进制>.asset/AssetData/PingFang.ttc`，78 MB；用 `std::fs::read_dir` 枚举，按名字排序取第一个存在的，不要引入 glob 一类的依赖）。

取到文件后：`CFURL::from_file_path` → `CTFontManagerCreateFontDescriptorsFromURL`（返回 `Option<CFRetained<CFArray>>`）→ 遍历描述符，`descriptor.attribute(kCTFontNameAttribute)` 等于 `postscript_name` 的那一个 → `CTFont::with_font_descriptor(&descriptor, size, &transform)`。找不到文件、或文件里没有同名描述符时回落到 `CTFont::with_name`（原行为，不能失败）。描述符列表每个进程只取一次（`OnceLock` 或 `Mutex` 都行），`has_font`、`font_tables`、字形缓存会反复要同一个字面。`font_with_postscript` 里「建出来的字体的 PostScript 名必须等于请求的」这个检查保留。

objc2 的接口名（评审人在 0.3.2 的源码里核过）：`objc2_core_text::CTFontManagerCreateFontDescriptorsFromURL(file_url: &CFURL) -> Option<CFRetained<CFArray>>`（要开 `CTFontManager` feature）、`CTFontDescriptor::attribute(&self, &CFString) -> Option<CFRetained<CFType>>`、`objc2_core_text::kCTFontNameAttribute`、`objc2_core_foundation::CFURL::from_file_path(路径) -> Option<CFRetained<CFURL>>`（要开 `CFURL` feature）、`CTFont::with_font_descriptor`（`font_in_family` 里已经在用）。

依赖只许这样动：根 `Cargo.toml` 的 `objc2-core-text` 那一行 `features` 里加 `"CTFontManager"`，`objc2-core-foundation` 那一行加 `"CFURL"`。不新增 crate，`Cargo.lock` 不应当有变化。**不要引入任何绑定 C 库的 crate**（用户的决定：能用纯 Rust 的都用纯 Rust；CoreText 本身是 T6a 起就在用的系统接口，这一条只改建字体的来路）。

**单元测试**（`macos_tests.rs`）：

1. 等价：`PingFangSC-Regular`，字号 12.0、22.022、36.0，20 个汉字（自定，要覆盖不同部首），`sub_x ∈ {0, 0.25, 0.5, 0.75}`、`sub_y ∈ {0, 0.5}`，`skew` 取 0 与 0.25：新函数建的字体与直接 `CTFont::with_name` 建的字体，`mask` 的结果（`left`、`top`、`width`、`height`、`luma`）逐个相同，`outline` 的命令序列逐个相同（坐标容差 1e-9）。
2. 回落：不以 `PingFang` 开头的名字（例如 `Helvetica`）仍然建得出字体，PostScript 名是 `Helvetica`。
3. 找不到描述符时回落：请求 `PingFangNoSuchFace`，新函数返回的字体与 `CTFont::with_name` 的结果相同（两者都会拿到系统替补，只要一致就行）。

**计时。** release 构建之后，对 `default/sony_a7m4_square` 跑 5 次，取中位数：

```
target/release/yiyin-cli text-geometry \
  --geometry .work/rust-migration/golden-meta/default/dump/sony_a7m4_square/geometry.json \
  --config .work/rust-migration/golden-meta/default/effective-config.json \
  --exif .work/rust-migration/golden-meta/default/dump/sony_a7m4_square/exif.json \
  --font-dir web/assets/font --logo-dir web/public/logo
```

要求中位数 **< 1 秒**（第一轮实测 2.0 秒上下）。达到不了不要去调别的地方凑数：在报告里写清楚每次的秒数，以及你判断时间花在哪里（可以临时加计时输出看，但提交的代码里不要留）。

## 硬约束

1. 只改下面这些文件，以及根 `Cargo.toml`、`Cargo.lock`，以及 `.work/rust-migration/tasks/T6c2/` 下的报告与你自己的日志：
   - `crates/yiyin-core/tests/text_raster_parity.rs`、`crates/yiyin-core/tests/geometry_parity.rs`、`crates/yiyin-core/tests/text_geometry_parity.rs`；
   - `crates/yiyin-core/src/text/raster/` 下：`glyph/bold.rs`、`glyph/fallback.rs`，以及这一目录里新增或扩充的测试代码；实现只许按 2.2 改错切、按 2.3 去掉到不了的分支；
   - `crates/yiyin-core/src/font/book.rs` 与新文件 `crates/yiyin-core/src/font/book_tests.rs`；
   - `crates/yiyin-platform/src/macos.rs` 与 `crates/yiyin-platform/src/macos_tests.rs`。
   其余一律不动。发现范围外的问题只记录到报告。**不要往 `runs/` 下写任何文件**（第一轮的三份覆盖率日志写进了评审输出目录，这次放 `tasks/T6c2/`）。
2. 不新增 crate。根 `Cargo.toml` 只许按 2.6 加两个 feature 名。
3. `yiyin-core` 保持 `#![forbid(unsafe_code)]`。`yiyin-platform` 保持：根上 `#![deny(unsafe_code)]`，每处 `unsafe` 带 `#[expect(unsafe_code, reason = "...")]` 与 `// SAFETY:` 注释。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason，公开项有 rustdoc 与 doctest。单文件目标 400 行以内、硬上限 600 行（`macos.rs` 现在 566 行，这次还会长，测试一律写进 `macos_tests.rs`；实现部分如果超过 600 行，把 Q14 的描述符查找拆到同目录的新文件里）。
4. 不要执行任何 git 提交或推送。一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。
5. Python 一律 `uv run python3`。

## 验收清单

1. `text_raster_parity` 通过，输出四类：PingFang 纯文字 168 层逐像素全同 168；含合成粗体 15 层 IoU 最低 0.9499、平均差最大 6.902；含图标 153 层；混合 16 层，图标区与文字区各自的数字都在容差内。
2. 2.2 的三个核心单元测试与平台层的前提测试都在，且通过。
3. `text/raster/*` 分支覆盖合计 ≥ 95%、单文件 ≥ 90%；到不了的分支要么去掉了，要么报告里逐条有依据。行覆盖不要求。
4. `font/book.rs` ≤ 600 行，`book_tests.rs` 里的断言与搬之前相同。
5. `geometry_parity`、`text_geometry_parity` 里没有「配置不存在就跳过」的分支，两个测试通过，数字与「背景」一节相同。
6. Q14：三处建字体的来路改完，回落路径在，2.6 的三个单元测试通过；`text-geometry` 五次计时的中位数 < 1 秒。
7. `render-text` 的输出与第一轮逐字节相同。自己验一遍：

   ```
   out=/tmp/t6c2-render
   mkdir -p "$out"
   for case in default font-chunfeng font-qiantu font-fredericka font-neoneon temp-italic-color temp-center field-sign-custom field-iso-red-big; do
     for gmeta in .work/rust-migration/golden-meta/$case/dump/*/; do
       fixture="$(basename "$gmeta")"
       mkdir -p "$out/$case/$fixture"
       target/release/yiyin-cli render-text --geometry "$gmeta/geometry.json" \
         --config ".work/rust-migration/golden-meta/$case/effective-config.json" --exif "$gmeta/exif.json" \
         --font-dir web/assets/font --logo-dir web/public/logo --out "$out/$case/$fixture" || echo "CLI 失败 $case/$fixture"
     done
   done
   manifest="$PWD/.work/rust-migration/runs/T6c-raster/render-output.sha256"
   (cd "$out" && shasum -a 256 -c "$manifest" | grep -vc ': OK$')
   ```

   最后一行必须打印 0（并且 `shasum -c` 一共核了 147 个文件）。有差别的文件列出来，说明是哪一处改动引起的；不要为了对上清单去改清单或改输出。
8. `measure_matches_golden` 通过，数字与「背景」一节相同。
9. `cargo nextest run --all-targets`（这次应当全部通过）、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。这六项收尾前你自己必须跑过。
10. `git status --short` 里没有遗留文件被改（与开工前对比）。

## 实施报告

`.work/rust-migration/tasks/T6c2/omp-report.md`。**实现一完成就先写完报告**（六件事各自的实现位置、取舍、没做的事），然后才跑验证，把数字一项一项补进去（验收清单十条逐条给结果）。你的日志（覆盖率输出等）放 `.work/rust-migration/tasks/T6c2/`。最后一条消息把完整报告一次性输出。
