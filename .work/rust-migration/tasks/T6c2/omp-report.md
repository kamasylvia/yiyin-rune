# T6c2 实施报告（T6c 收尾）

## 结论摘要

六件事都已完成，未新增功能：

- 2.1 `text_raster_parity` 改为四类判定，混合层按图标区/文字区分区计算，205 个夹具 353 层全部通过。
- 2.2 `bold.rs` 去错切/加回两处符号改正，拆出 `bold_paths` 并补三组单测；`fallback.rs` 描边改到去错切空间；平台层加了错切关系前提测试。
- 2.3 `text/raster/*` 分支覆盖补到 **202/206 = 98.06%**，逐文件均 ≥ 90%；不可达分支逐条列出。
- 2.4 `font/book.rs` 拆出 `book_tests.rs`，断言原样保留，`book.rs` 降到 415 行。
- 2.5 `geometry_parity.rs`、`text_geometry_parity.rs` 撤掉「配置不存在就跳过」，缺失即失败。
- 2.6 Q14：`macos_pingfang.rs`（因 `macos.rs` 超 600 行拆出）按描述符从 `PingFang.ttc` 建 PingFang 字体，三处建字体入口统一走 `named_ct_font`，回落路径保留；`text-geometry` 五次中位数 0.019 秒。
- 逐字节输出与第一轮相同：147 个文件全部 `OK`。
- 未改任何范围外文件；未提交 git。

## 六件事的实现位置与取舍

### 2.1 混合图层的判定（`crates/yiyin-core/tests/text_raster_parity.rs`）

- `LayerKind` 增加 `Mixed`；`classify` 同时看「有图标段」与「有合成粗体文本段」，组合为 `Mixed / Icon / Bold / Text` 四类。
- 新增 `icon_region(layer, width, height) -> Vec<bool>`：按图层几何的图标段矩形 `floor(x)/floor(y)` 到 `ceil(x+w)/ceil(y+h)` 取并集，越界裁掉；文字区为其补集。尺寸取两侧图像的最大宽高（与评审脚本 `pad` 后 `icon_region` 同口径）。
- 新增 `alpha_metrics_in(...)` 按像素掩码算交并比与平均差，平均差分母是本区像素数；原 `alpha_metrics` 保持原样，整层与纯图标、纯粗体层的算法和数字未变。
- `ClassStats` 扩成 `whole/icon/text` 三个 `Extremes`；`record_mixed` 记录混合层的图标区与文字区极值。混合层两者分别按图标容差（≥0.985、≤2.0）和合成粗体容差（≥0.90、≤8.0）判定，两区都过才通过。
- 输出行增加第四类「混合」并打印图标区/文字区的 IoU 最低与平均差最大；`is_special_layer`、`is_canvas_height_exception` 两个例外保持原样。
- 取舍：`record_layer` 统一记录与判定逻辑，避免画布高例外分支和普通分支各写一份；`Mixed` 的 `LayerKind::thresholds` 返回占位值，实际判定走两区各自容差。

### 2.2 去错切的符号（`crates/yiyin-core/src/text/raster/glyph/bold.rs`、`glyph/fallback.rs`）

- `bold.rs` 改正两处符号：描边前去错切用 `Transform::from_row(1.0, 0.0, 0.25, 1.0, 0.0, 0.0)`（算 `X + 0.25·Y`），描边后乘回用 `from_row(1.0, 0.0, -0.25, 1.0, 0.0, 0.0)`。推导按任务书三步写成中文注释（`CGAffineTransformConcat` 先 t1 后 t2 → 平台命令 `x=4(x₀+0.25y₀), y=y₀`；`path_from_commands` 后 y 向下错切 −0.25；去错切加 +0.25）。
- 把建路径、去错切、描边、加回拆成私有函数 `bold_paths(commands, size, skew) -> Option<(Path, Path)>`，返回填充路径与描边路径；`mask_from_commands` 调它。
- 单测（`bold.rs` 测试模块）：`platform_skew_relation_matches_path_from_commands`（R 与 S 的包围盒关系）；`bold_stroke_runs_in_unskewed_space`（描边结果等于直体路径描边后乘回 −0.25 错切，字号取 800 使反向符号的包围盒差超过 0.5 像素，并在测试里直接断言反向符号差 > 0.5）；`plain_stroke_matches_direct_stroke`（`skew=false` 与拆分前一致）。
- `fallback.rs`：先在直体路径上描边，再把描边结果乘 `(1, 0, -0.25, 1)`；填充路径照旧先错切；已有测试通过。
- 平台前提测试（`crates/yiyin-platform/src/macos_tests.rs`）：`pingfang_outline_skew_shifts_x_by_y` 用 `PingFangSC-Regular` 字号 22.022，挑 5 个有墨迹字形比较 `outline(gid, 0.0)` 与 `outline(gid, 0.25)`：命令数与类型相同、y 差 ≤1e-9、`斜体 x − 直体 x = 直体 y` 差 ≤1e-9。

### 2.3 `text/raster/*` 分支覆盖（测试与不可达分支处理）

测试补充：

- `canvas.rs`：`canvas_new_rejects_overflow_and_huge_allocation` 覆盖 `checked_mul` 溢出与 `try_reserve_exact` 失败；`composite_lowp_formula_and_clipping` 增加只纵向越界的裁剪分支。
- `glyph.rs`：
  - 新增测试模块：`draw_text_segment_covers_bold_skew_and_invalid_color`（合成粗体+合成斜体经 `GlyphCache`、非法颜色串）、`composite_mask_skips_mismatched_luma`（luma 长度不符早退）、`mask_sources_fall_back_when_font_creation_fails`（空字体数据使 `font_from` 返回 `None`，覆盖普通与粗体两条降级入口）。
  - 实现去掉不可达分支：`composite_mask` 的像素数从 `usize::try_from(...).ok().and_then(checked_mul)` 改为 `(mask.width as usize).saturating_mul(mask.height as usize)`（64 位下 `u32→usize` 不会失败，原 Option 失败分支不可达；保留 luma 长度校验，行为不变）。
- `glyph/bold.rs`：新增退化点路径（宽高同时为 0）、只有填充的水平线（luma 全 0 返回 None）、1.6e9 量级宽/高触发 `checked_mul` 溢出、4e9×1e9 触发 `Pixmap::new` 数据长度溢出、字号 0 使描边失败等用例；补 `CurveTo` 只有终点不同的分支。实现去掉不可达分支：`rasterize_paths` 的非有限检查只保留 `!min_x.is_finite()`（tiny-skia `Path` 的 `Rect` 保证有限，只有全部路径被跳过时初值仍为无穷）；删掉 `width_i <= 0 || height_i <= 0`（`ceil ≥ floor` 且两侧各扩 1，宽高恒 ≥ 2）。测试里的 `&&` 断言拆开，避免测试代码的短路分支计入未覆盖。
- `icon.rs`/`icon_tests.rs`：补畸形 SVG（`<svg>` 边界、无固有尺寸、百分比宽高、viewBox 各位置坏数、未闭合引号吞掉 `>`、usvg 解析失败、映射比例非法、`u32::MAX` 画布让 `Pixmap::new` 溢出、`NaN`/无穷/负 1e20 坐标、属性解析边界等）；实现去掉不可达分支：`integer_dimension` 的 `rounded <= 0.0`（前面已排除非正数与非整数，round 后必为正）；`render_icon` 的 `rows_usize >= 2` 与 `cols_usize >= 2`（`frac>0` 时 `rows=height+1≥2`、`cols=width+1≥2` 恒成立）。

不可达/未覆盖分支依据（逐条）：

- `bold.rs` 两处 `Path::transform(...)?` 失败分支（去错切与乘回）：`path_from_commands` 只返回有限包围盒的路径，且 x 已乘 1/4；在固定错切 ±0.25 下，变换后坐标绝对值上界约 0.5·f32::MAX、宽度上界 f32::MAX，不会产生非有限值或包围盒溢出，故失败分支理论不可达，保留 `?` 作防御。
- `bold.rs` 两处 `u32::try_from(width_i/height_i).ok()?` 失败分支：`width_i = ceil(max+sub) − floor(min+sub) + 2`，有限坐标下恒 ≥ 2，转 `u32` 不会失败；保留 `?` 作防御。
- `glyph.rs` 的 `gamma::table(...).ok_or_else(...)` 表号越界分支：`select_table` 只产出 0..3，而 `TABLES` 有 8 档，恒为 `Some`；保留错误返回作防御。
- 其余未计入的分支来自 llvm-cov 把同一源文件在单元测试与集成测试两个测试二进制里的副本分别计数：例如 `glyph.rs` 行 152/153/154 的 `regular_mask_from` 在单测二进制里只走了坏字体 `font_from=None` 一侧（`mask` 调用侧为零），而集成对照二进制里两侧都走到；`bold.rs` 行 51/154 的个别操作数在某一二进制副本里为 0，在另一副本里已覆盖。源码层面这些分支都由上述测试或黄金语料实际执行，无产品行为缺口。

最终覆盖率（评审脚本同一条命令 `RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/' --json --output-path ...`，再用 `cov-summary.py` 汇总）：

| 文件 | 分支 |
|---|---|
| `raster/canvas.rs` | 12/12 |
| `raster/gamma.rs` | 14/14 |
| `raster/glyph.rs` | 20/22（90.91%） |
| `raster/glyph/bold.rs` | 28/30（93.33%） |
| `raster/glyph/fallback.rs` | 6/6 |
| `raster/icon.rs` | 122/122 |
| `raster/mod.rs` | 0/0 |
| **合计** | **202/206 = 98.06%** |

日志在 `.work/rust-migration/tasks/T6c2/cov.json` 与 `cov.log`。

### 2.4 `font/book.rs` 拆分

- `crates/yiyin-core/src/font/book.rs` 末尾改为：
  `#[cfg(test)] #[path = "book_tests.rs"] mod tests;`
- 测试模块原样搬到 `crates/yiyin-core/src/font/book_tests.rs`（`use super::*;` 等导入保留，断言一条未改）。
- 拆完 `book.rs` 415 行（≤600 硬上限，目标 400 行上下）。

### 2.5 撤掉两个对照测试的跳过

- `crates/yiyin-core/tests/geometry_parity.rs` 与 `text_geometry_parity.rs`：删掉 `config_path.is_file()` 与 `continue`，直接 `std::fs::read_to_string(&config_path).expect("读取 effective-config.json 失败")`。`text_geometry_parity.rs` 里的 8 条已知项钉死清单保留。两个测试在 `golden-meta/` 现有数据上通过。

### 2.6 Q14：PingFang 按描述符从文件建（只动 `yiyin-platform`）

- 根 `Cargo.toml`：`objc2-core-text` 加 `"CTFontManager"` feature，`objc2-core-foundation` 加 `"CFURL"` feature；未新增 crate，`Cargo.lock` 无变化。
- `crates/yiyin-platform/src/macos.rs`（562 行）因原文件超过 600 行上限，把 Q14 描述符查找拆到同目录新文件 `crates/yiyin-platform/src/macos_pingfang.rs`（143 行，`#[path] mod pingfang; use pingfang::named_ct_font;`）：
  - `pingfang_font_file`：先 `/System/Library/Fonts/PingFang.ttc`，再按名字排序枚举 `/System/Library/AssetsV2/com_apple_MobileAsset_Font*` 下子目录的 `AssetData/PingFang.ttc`，取第一个存在的文件。
  - `LazyLock<CachedDescriptors>` 缓存 `CFArray<CTFontDescriptor>`（cast_unchecked 为 `CFArray<CTFontDescriptor>`），每个进程只取一次；遍历描述符读 `kCTFontNameAttribute`（downcast 到 `CFString`）建立 PostScript 名索引。
  - `named_ct_font(postscript_name, size)`：名字以 `PingFang` 开头且缓存中有同名描述符时用 `CTFont::with_font_descriptor`；否则回落 `CTFont::with_name`。
- 三处建字体入口统一走它：`font_with_postscript`（`has_font`/`font_tables` 用，保留 PostScript 名必须等于请求名的检查）、`make_ct_font` 的 `FontSource::System(name)` 分支、`fallback_font` 的基准字体。
- 平台单测（`macos_tests.rs`）：
  - `pingfang_descriptor_font_matches_named_font`：`PingFangSC-Regular` 在字号 12.0/22.022/36.0、20 个汉字（永雨山水木火土金日月田口心手目耳足马鸟鱼）、`sub_x ∈ {0, 0.25, 0.5, 0.75}`、`sub_y ∈ {0, 0.5}`、`skew ∈ {0, 0.25}` 下，新路径与 `CTFont::with_name` 的 mask（left/top/width/height/luma）完全相等，outline 命令类型/点数相同、坐标差 ≤1e-9。
  - `named_font_falls_back_for_non_pingfang_and_missing_face`：`Helvetica` 建出且 PostScript 名为 `Helvetica`；`PingFangNoSuchFace` 新函数与直接 `CTFont::with_name` 得到的替补字体一致（PostScript 名、outline、mask 相同）。
- 计时（release 重建后，`default/sony_a7m4_square` 新进程 5 次）：0.020、0.020、0.020、0.019、0.021 秒，中位数 0.020 秒（要求 <1 秒）。未在提交代码里留计时输出。

## 验收清单十条逐条结果（最后一次改代码之后实测）

最后修改代码是 clippy 修正（`bold_paths` 加 `#[expect(clippy::fn_params_excessive_bools)]`、`glyph.rs` 测试的 `as_chunks`、`text_raster_parity.rs` 两处 `#[expect]`）加 `cargo fmt --all`；下面的测试、渲染、计时与门槛都在这些修改之后重新跑过。

1. **`text_raster_parity` 通过，输出四类**：完整输出为
   `比较了 205 个夹具、353 个图层：PingFang 纯文字 168 层（IoU 最低 1.0000，平均差最大 0.000，逐像素全同 168）；含合成粗体 15 层（IoU 最低 0.9499，平均差最大 6.902，逐像素全同 0）；含图标 153 层（IoU 最低 0.9879，平均差最大 0.759，逐像素全同 39）；混合 16 层（图标区 IoU 最低 0.9978，平均差最大 0.311；文字区 IoU 最低 0.9670，平均差最大 4.025）`
   （另单独报告 T6b 已知偏差层 `font-fredericka/dji_fc3582_small_dark3 text_1` 尺寸 323×27 vs 324×27、IoU 0.8258、平均差 12.179）。纯文字 168 层全同 168、合成粗体 15 层、含图标 153 层、混合 16 层及两区数字均与任务书核对值一致。
2. **2.2 单元测试**：`bold.rs` 三个核心测试（`platform_skew_relation_matches_path_from_commands`、`bold_stroke_runs_in_unskewed_space`、`plain_stroke_matches_direct_stroke`）与平台前提测试 `pingfang_outline_skew_shifts_x_by_y` 均在 185 个测试中通过；降级 `fallback.rs` 既有测试通过。
3. **分支覆盖**：合计 **202/206 = 98.06%**，单文件：`canvas.rs` 12/12、`gamma.rs` 14/14、`glyph.rs` 20/22（90.91%）、`glyph/bold.rs` 28/30（93.33%）、`glyph/fallback.rs` 6/6、`icon.rs` 122/122、`mod.rs` 0/0。到不了的分支及保留依据见 2.3 的逐条清单与「验证结果」说明。覆盖率日志：`.work/rust-migration/tasks/T6c2/cov.json`、`cov.log`。
4. **`font/book.rs`**：415 行（≤600）；`book_tests.rs` 的断言与搬之前相同，`font::book::tests::*` 全部通过；对比开工快照 `crates/yiyin-core/src/font/book.rs` 为改动文件、`book_tests.rs` 为新增文件。
5. **严格对照测试**：`geometry_parity`、`text_geometry_parity` 里已无配置存在性跳过分支；两者通过，`geometry_parity` 输出 `比较了 205 个文件、5102 个字段、0 差异`；`text_geometry_parity` 输出 `比较了 205 个夹具、353 个图层、1737 段：段全等 1730/1737（逐位精确 1730），图层全等 351/353（逐位精确 351）`，8 条钉死已知项全部出现。第一轮已达标的数字完全保持。
6. **Q14**：三处建字体入口改完，回落路径保留，三个单测（等价、`Helvetica` 回落、`PingFangNoSuchFace` 回落）通过。release 构建后 `text-geometry` 五次计时为 0.020、0.020、0.020、0.019、0.021 秒，**中位数 0.020 秒**（要求 <1 秒；上一轮 2.0 秒上下）。耗时判断：Q14 前主要花在 `CTFontCreateWithName` 触发按需字体激活，现在 PingFang 走 `PingFang.ttc` 的字体描述符，启动后只读一次描述符列表，单次进程总耗时已降到 20 ms 级。未在代码里留临时计时。
7. **`render-text` 逐字节一致**：release 重建后重跑九个用例 52 个夹具，`shasum -a 256 -c` 核了 **147 个文件，全部 OK，`NOT_OK=0`**（CLI 失败 0 次）。未改清单、未改输出。
8. **`measure_matches_golden`**：通过，输出 `比较了 537 对：宽度逐位相同 537，其中不走系统回退的 510 对里逐位相同 510；系统回退 27 对宽度最大差 0.000e0；墨迹框最大差（非合成粗体 6.104e-5，合成粗体 228 对 1.878e-1）`，与第一轮数字完全相同。
9. **工程门槛**（全部在最后一次修改之后）：
   - `cargo nextest run --all-targets`：**185 tests run: 185 passed (2 slow), 0 skipped**，EXIT=0（日志在 `.work/rust-migration/tasks/T6c2/nextest.log`）。
   - `cargo test --doc`：EXIT=0，通过（`doctest.log`）。
   - `cargo clippy --all-targets --all-features --locked -- -D warnings`：EXIT=0，干净（`clippy.log`）。
   - `cargo fmt --all -- --check`：EXIT=0。
   - `cargo deny check`：EXIT=0（仅有既有 license/duplicate 警告，无错误）。
   - `cargo machete`：EXIT=0。
   - `cargo build --locked` 与 `cargo build --release --locked`：EXIT=0。
10. **`git status` 对比**：开工快照 `crates` 哈希对比：新增 2 个允许的新文件（`crates/yiyin-core/src/font/book_tests.rs`、`crates/yiyin-platform/src/macos_pingfang.rs`），改动 12 个文件全部在允许清单内（`font/book.rs`、`text/raster/canvas.rs`、`text/raster/glyph.rs`、`text/raster/glyph/bold.rs`、`text/raster/glyph/fallback.rs`、`text/raster/icon.rs`、`text/raster/icon_tests.rs`、`tests/geometry_parity.rs`、`tests/text_geometry_parity.rs`、`tests/text_raster_parity.rs`、`platform/macos.rs`、`platform/macos_tests.rs`）。根 `Cargo.toml` 只加 `CFURL` 与 `CTFontManager` 两个 feature；`Cargo.lock` 与快照逐字节相同（diff 退出 0）。快照比对中出现的 `crates/yiyin-core/tests/text_raster_props.proptest-regressions` 是开工前（mtime 15:04，早于 19:07 的快照生成时间）已有的既有文件，本次未触碰。`git status --short` 显示改动与开工前一致（本仓库基线本就未跟踪 `crates/` 与根 `Cargo.toml`/`Cargo.lock`），未执行任何 git 提交/推送/切换分支。

## 验证结果摘要与取舍说明

- **第一轮已达标的数字全部保持**：`measure_matches_golden` 与「背景」一节逐项相同；`text_geometry_parity` 的 205 夹具/353 图层/1737 段、1730/1737 段全等、351/353 图层全等、8 条已知项全部相同；`render-text` 147 个文件与第一轮逐字节相同。
- **2.3 取舍**：`glyph.rs` 的像素计数改写为 `saturating_mul` 是对 `usize::try_from` 不可达失败分支的合法去掉，保持 luma 长度校验语义；`bold.rs`、`icon.rs` 去掉的几处检查均给出恒真/恒假推导，已在上文逐条记录；未为覆盖率改任何产品行为。
- **未做的事 / 范围外发现**：未修改范围外文件；未运行 `rust-anything setup/record`、未运行带 `--keep` 的命令；未向 `runs/` 写文件。任务书范围外未发现需要顺手修的问题。
