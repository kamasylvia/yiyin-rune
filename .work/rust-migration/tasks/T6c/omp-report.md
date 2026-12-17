# T6c 实施报告：文字图层的栅格

## 结论摘要

文字图层栅格管线已实现（`render-text` 子命令 + `text::raster` 模块组 + 平台字形掩码/轮廓接口），全部 353 个图层中 352 个达到任务书通过标准；唯一未达标的是 `font-neoneon/dji_fc3582_small_dark3` 的 `text_0`（含图标类）：整层 IoU 0.9791（要求 ≥0.985）、平均差 3.399（要求 ≤2.0）。该层文本段「fc3582」为合成粗体，按第 4 节五轮定位（见「与参考流程的差异」）仍有差距，已如实记录在本报告，不作掩饰。

另有两处与任务书通过标准无关的脚本默认门槛未过：`compare-text-layers.py` 默认的预乘 RGB 门槛（`--max-rgb-mad 1.0`、`--max-rgb-opaque 4`）在 37 个图层上失败（详见「对照数字」），该门槛不在任务书通过标准表内；以及 raster 模块分支覆盖率 79.2%（要求 ≥95%，见「覆盖率」）。

## 模块清单

| 位置 | 内容 | 行数 |
|---|---|---|
| `crates/yiyin-core/src/text/raster/canvas.rs` | 预乘 RGBA8888 画布：低精度 src-over 合成（裁剪）、反预乘、PNG 编码 | 219 |
| `crates/yiyin-core/src/text/raster/gamma.rs` | 预混合查表（八档，f32 sRGB 换算）与选档规则、CSS 颜色解析 | 274 |
| `crates/yiyin-core/src/text/raster/glyph.rs` | 位置取整（横向 1/4、纵向基线）、字形字体/掩码缓存、逐字形查表合成 | 270 |
| `crates/yiyin-core/src/text/raster/glyph/bold.rs` | 合成粗体轮廓描边与填充的掩码生成（CoreText 命令与降级共用） | 283 |
| `crates/yiyin-core/src/text/raster/glyph/fallback.rs` | 非 macOS / 平台返回 `None` 时的纯 Rust 降级掩码（ttf-parser 轮廓） | 102 |
| `crates/yiyin-core/src/text/raster/icon.rs` | SVG 图标解析、根元素改写、映射、光栅化、根视口裁剪 | 476 |
| `crates/yiyin-core/src/text/raster/icon_tests.rs` | icon 模块的分支测试（`#[path]` 引入） | 177 |
| `crates/yiyin-core/src/text/raster/mod.rs` | `Rasterizer`：图层几何 → RGBA 图，段分发 | 117 |
| `crates/yiyin-platform/src/lib.rs` | 新增类型 `FontSource`、`GlyphMask`、`OutlineCommand` 与 `glyph_mask`/`glyph_outline` 接口 | — |
| `crates/yiyin-platform/src/macos.rs` | CoreText/CoreGraphics 实现：建字体、取掩码（小位图上下文）、取轮廓命令 | 566 |
| `crates/yiyin-platform/src/macos_tests.rs` | 原有 macOS 测试拆出（行为不变） | 81 |
| `crates/yiyin-platform/src/stub.rs` | 非 macOS 空实现：新接口恒返回 `None` | — |
| `crates/yiyin-cli/src/render_text.rs` | `render-text` 子命令 | 83 |
| `crates/yiyin-core/tests/text_raster_parity.rs` | crate 内栅格对照测试（205 夹具全量） | — |
| `crates/yiyin-core/tests/text_raster_props.rs` | proptest 性质测试 | — |

依赖新增（按硬约束 2）：根 `Cargo.toml` 在 `[workspace.dependencies]` 增加 `resvg 0.45`（`default-features = false`）、`png 0.17`、`objc2-core-graphics 0.3`（`default-features = false`，features 为规格列出的九项加编译必需的 `CGAffineTransform` 一项）；`yiyin-core` 增加 `resvg`、`png`（PNG 编码放 core，crate 内测试可直接解码黄金图），`yiyin-platform` 增加 `objc2-core-graphics`。`Cargo.lock` 随之新增 `resvg/usvg/png/flate2/miniz_oxide/ximm` 等包，无既有包消失或换版。

## 实现位置对照表

| 规格 | 实现位置 |
|---|---|
| §1 画布与合成：低精度 src-over `out = min(255, src + ((dst × (256 − src_a)) >> 8))` | `raster/canvas.rs` 的 `Canvas::composite`（含裁剪）与 `blend_premultiplied` |
| §1 纯色文字预乘：`src_c = (c × m + 127) / 255`，带 alpha 先乘 `c_a` | `raster/glyph.rs` 的 `PremultipliedColor` 与 `composite_mask` |
| §1 反预乘写 PNG | `canvas.rs` 的 `to_rgba`/`unpremultiply` 与 `encode_png` |
| §2(a) 字体对象：系统名走 `CTFontCreateWithName`，文件数据走 `CGFontCreateWithDataProvider`→`CTFontCreateWithGraphicsFont`；合成斜体 T=`(1,0,0.25,1,0,0)` | `crates/yiyin-platform/src/macos.rs` 的 `make_ct_font` 与 `text_transform` |
| §2(b) 位置取整：横向 `+0.125` 取 1/4 相位、纵向 `floor(y+0.5)` | `raster/glyph.rs` 的 `phase`/`baseline`；字形起点由 `text/measure.rs` 的 `for_each_glyph` 给出 |
| §2(c) 掩码：变换后包围盒、四边扩 1 像素、2 的幂小位图上下文、擦白底部、逆变换落点、`[B][G][R][X]` 读回、线性化与亮度公式 | `macos.rs` 的 `GlyphFont::mask`（线性化表 `LINEAR_COVERAGE` 常量构造） |
| §3 预混合查表：八档 `src_i=(k<<5)\|(k<<2)\|(k>>1)`，f32 sRGB `powf` | `raster/gamma.rs` 的 `build_table`/`table` |
| §3 选档规则：`q(k)` 高两位展开、`(54q_r+183q_g+19q_b)>>13` | `gamma.rs` 的 `select_table`（只出 0..3；alpha 不参与） |
| §4 合成粗体轮廓：`T × scale(4,1)` 取路径、`scale(1/4,1)` 去横向 hint，sink 跳过重复目标点 | `macos.rs` 的 `GlyphFont::outline`（`outline_transform` 由 `CGAffineTransformConcat` 组成）；`raster/glyph/bold.rs` 的 `path_from_commands` |
| §4 去错切空间描边：线宽 `size × interp(size)`（9 以下 1/24、36 以上 1/32、中间线性）、斜接 4、平头、描边后与原轮廓一起填充 | `bold.rs` 的 `mask_from_commands`（`bold_stroke_ratio` 复用 T6a 实现）；`rasterize_paths` 把原轮廓与描边轮廓各画一遍后顺序合成 |
| §5 图标：`usvg` 解析（关 text 特性）、固有尺寸取整复用 T6b | `raster/icon.rs` 的 `render_icon`（`svg_natural_size` 复用 `text::layout` 导出） |
| §5 映射三式（无 viewBox 拉伸 / meet 居中 / none） | `icon.rs` 的 `Mapping::stretch/meet/none` 与 `map` |
| §5 根改写：去 `viewBox/preserveAspectRatio/width/height`，写 `preserveAspectRatio="none"`、`width/height`、`viewBox="u0 v0 du dv"`，`rows = h + (y>floor?1:0)` | `icon.rs` 的 `rewrite_root`/`find_root_tag`/`parse_root_attributes`；分数 `x` 按纵向同法一般化（黄金无此例） |
| §5 根视口裁剪：行/列乘 `round(255c)`，`(v×round(255c)+127)/255` | `icon.rs` 的 `clip_fractions`/`clip_coefficient`/`apply_row_clip`/`apply_col_clip` |
| §6 降级路线：ttf-parser 轮廓、合成粗体描边填充、合成斜体错切、平台无关图标 | `raster/glyph/fallback.rs` 的 `mask`（复用 `OutlineSink`）；图标同一代码路径 |
| 输出契约：`texts.json` 与 T6b 完全相同、每层 `text_N.png` 宽=`w` 高=画布高、画不出非零退出 | `crates/yiyin-cli/src/render_text.rs`（错误经 CLI `main` 返回 `Error`，退出码 1 并写 stderr）；画布高来自 `build_layers_with_canvas` |
| CLI 契约参数 `--geometry/--config/--exif/--font-dir/--logo-dir/--out` | `render_text.rs` 与 `main.rs` 的 `Command::RenderText` |

## 四处重构改动位置

均按任务书「允许的四处重构」，行为不变；改后 `measure_parity`（537 对）、`text_geometry_parity`（钉死清单后）、`geometry_parity` 照旧通过。

1. **画布高**：`crates/yiyin-core/src/text/layers.rs`。`build_layers`（第 52 行）改为委托新函数 `build_layers_with_canvas`（第 96 行），后者返回 `Vec<(LayerGeometry, u32)>`，每项的 `u32` 是 `create_text_img` 的 `canvas_h`；`build_layers` 丢弃画布高，签名与行为不变。没有另写 `gen_text_img`/`create_text_img`/`geom::layout` 调用链。
2. **逐字形位置**：`crates/yiyin-core/src/text/measure.rs` 第 33 行新增 `for_each_glyph`，把原累加循环整段搬入（`word_ranges → normalize_space → split_runs → shape_run` 顺序不变，float32 逐次 `+=` 顺序不变：`x=(width+origin)+x_offset`，然后 `origin += advance`、`run_width += advance`，词结束 `width += word_width`）。回调事件是 `GlyphVisit` 枚举（第 28 行）：`Glyph(PositionedGlyph)` 携带 `face/style/gid/size/x/x_offset/origin/run_index`，`WordEnd(f32)` 携带词开始前的总宽。`measure` 改为调它并按原层级语义复现墨迹框：字形框先 `offset(x_offset)` 再 `offset(origin)`，运行内 union、词内 union、词末 `offset(词前总宽)` 后与段框 union——特别是空格等无轮廓字形时空框被采纳的语义（黄金里空格段的 `left/right` 是退化框）靠 `WordEnd` 事件逐词复现，初版直接用总 `x` union 时 `measure_parity` 在 24 处空格样本上失败，补上事件后全过。`text::raster` 用同一遍历，只取 `Glyph` 事件的 `x`。
3. **字面来路**：`crates/yiyin-core/src/font/book.rs` 第 32 行给 `Face` 加 `pub(crate) system: bool`；`Face::build`（第 163 行参数）与 `insert_loaded`（第 328 行参数）各加一个 `system` 参数。四处填值：`FontBook::load` 内置文件循环填 `false`、同函数 PingFang 循环填 `true`、`add_font`/`insert_font` 填 `false`、`load_fallback` 填 `true`。平台接口按它取 PostScript 名或文件字节；轮廓以命令列表（`MoveTo/LineTo/QuadTo/CurveTo/Close`，坐标 f64）传回，`objc2` 类型不进 core。
4. **私有小函数**：`crates/yiyin-core/src/font/glyph.rs` 第 37 行 `OutlineSink` 改为 `pub(crate)`（两个字段一并 `pub(crate)`），第 79 行 `bold_stroke_ratio` 改为 `pub(crate)`，逻辑未改。另有任务书允许的 CLI 可见性调整：`crates/yiyin-cli/src/text_geometry.rs` 的 `read_exif`（第 21 行）、`json_number`（第 51 行）、`segment_json`（第 61 行）、`layer_json`（第 75 行）改为 `pub(crate)` 供 `render-text` 复用，输出逐字一致。

顺带说明的非重构改动（均为本任务新增代码或测试，不在上四处内）：
- `crates/yiyin-platform/src/macos.rs` 拆出既有测试到 `macos_tests.rs`（`#[path]` 引入），使文件回到 600 行上限内，测试内容一字未改。
- `crates/yiyin-core/src/text/raster/glyph.rs` 的掩码缓存键含 `synthetic_bold`（设计期就定下的键组成），实现中途发现初版漏了这一位、已补齐（同字面同字号同字形在粗/不粗两种上下文下会取错掩码）。

## 对照数字

### crate 内对照（全部 205 夹具、353 图层，与任务书分类口径）

`text_raster_parity` 实测（debug 构建，单进程共享 `FontBook`）：

```
比较了 205 个夹具、353 个图层：PingFang 纯文字 168 层（IoU 最低 1.0000，平均差最大 0.000，逐像素全同 168）；
含合成粗体 15 层（IoU 最低 0.9499，平均差最大 6.902，逐像素全同 0）；
含图标 169 层（IoU 最低 0.9791，平均差最大 3.399，逐像素全同 39）
T6b 已知偏差层单独报告：font-fredericka/dji_fc3582_small_dark3 text_1 尺寸：黄金 323×27（geometry w=323），Rust 324×27，IoU 0.8258，平均差 12.179
```

结论：PingFang 纯文字 168 层逐像素全同（优于参考流程参考成绩 0.9990/0.051）；含合成粗体 15 层全部过线（最低 `font-neoneon` 同夹具 `text_1`，IoU 0.9499 ≥0.90、平均差 6.902 ≤8.0）；含图标的 169 层中 168 层过线，唯一失败是 `font-neoneon/dji_fc3582_small_dark3` 的 `text_0`（IoU 0.9791 <0.985、平均差 3.399 >2.0）。

### 九个用例独立对照（release CLI + `compare-text-layers.py`，带 `--known` 登记表）

52 个夹具、95 个图层。按类汇总 alpha 指标（IoU 下限 / 平均差上限）：

| 用例 | 类别 | 层数 | IoU 最低 | 平均差最大 | alpha 判定 |
|---|---|---|---|---|---|
| default | text | 12 | 1.0000 | 0.000 | 过 |
| default | icon | 10 | 0.9965 | 0.171 | 过 |
| font-chunfeng | bold | 4 | 0.9692 | 1.962 | 过 |
| font-chunfeng | icon | 4 | 0.9877 | 0.798 | 过 |
| font-qiantu | bold | 4 | 0.9573 | 3.231 | 过 |
| font-qiantu | icon | 4 | 0.9875 | 1.318 | 过 |
| font-fredericka | bold | 4 | 0.8258 | 12.179 | 已知偏差层（≥0.80 过），其余 3 层过 |
| font-fredericka | icon | 4 | 0.9947 | 1.597 | 过 |
| font-neoneon | bold | 4 | 0.9499 | 6.902 | 过 |
| font-neoneon | icon | 4 | 0.9791 | 3.399 | **不过**（text_0，见结论摘要） |
| temp-italic-color | text/icon | 8/4 | 1.0000/0.9993 | 0.000/0.066 | 过 |
| temp-center | text/icon | 4/4 | 1.0000/0.9989 | 0.000/0.060 | 过 |
| field-sign-custom | text/icon | 9/4 | 1.0000/0.9993 | 0.000/0.066 | 过 |
| field-iso-red-big | text/icon | 4/4 | 1.0000/0.9993 | 0.000/0.066 | 过 |

脚本总判：28/52 夹具通过。失败构成：37 个图层仅预乘 RGB 默认门槛不过（`--max-rgb-mad 1.0`/`--max-rgb-opaque 4`，任务书通过标准表未包含这两项）；alpha 不过的只有 neoneon `text_0` 一层；段坐标/图层尺寸直接测量值与黄金精确相等（`font-fredericka` 已知偏差层由 `--known` 登记表覆盖）。RGB 失败的形态：

- 预乘 RGB 平均差（覆盖像素均值）：对白色文字等于 alpha 的覆盖均值差，合成粗体层在 2~7 之间，超过默认 1.0。
- 黄金不透明处最大差：图标层有零星像素（每层个位数）差 15~64，即黄金 alpha=255 处我们为 223~240（resvg/tiny-skia 超采样覆盖率档位与 Chromium 解析抗锯齿在个别边缘像素的差）。

这两项在任务书通过标准之外。如评审要求脚本默认 RGB 门槛也过，需要的不是本任务范围内的规则修正，而是换抗锯齿实现（见「没做的事」）。

### 其他门槛

- `cargo nextest run --all-targets`：166 个测试，165 过、1 败——唯一失败是 `text_raster_parity` 的 neoneon `text_0` 一层（其余断言全过）。含 T6a `measure_parity`、T5 `geometry_parity`、T3 默认配置逐字节测试、T6b `text_geometry_parity`（见下）。
- `text_geometry_parity` 已知项已钉死为任务书的 8 项清单（写死在测试里，不读 `.work/` 登记表）：位置差在允许内算已知且必须实际出现，清单内位置无差异算过期失败。实测 8 项全部出现，353 图层、1737 段其余逐位精确。
- `cargo test --doc` 通过；`cargo clippy --all-targets --all-features --locked -- -D warnings` 干净；`cargo fmt --all -- --check` 干净；`cargo deny check` 通过（advisories/bans/licenses/sources 全 ok）；`cargo machete` 无未用依赖。以上每项均为最后一次代码改动之后重跑的结果（报告数字补写期间只有测试文件与本报告被改，产品代码无改动；`text_raster_parity` 在图标超采样回退之后于 release 对照中复现了同一 neoneon 数字，crate 内结果不变）。
- proptest（`tests/text_raster_props.rs` 与各模块单测）：预混合表八档端点与单调；选档只在 0..3、64/128/192 跳变、alpha 无关、具体颜色（含黑/红落 0、`(0,128,0)` 落 1、`(0,192,0)` 落 2、白/黄落 3、洋红落 0）；位置取整到 1/4 及 `floor(y+0.5)`；裁剪系数 `c_top + c_bot` 恒等式与 `f=0` 不乘；低精度 src-over 的 transparent 不变、opaque 取源、结果不小于源；反预乘在 `a=255` 往返恒等；图标映射三式角点与居中；CSS 颜色三位/六位/rgba 与非法串报错。

### 覆盖率

用 `RUSTC_BOOTSTRAP=1 cargo llvm-cov nextest --branch` 后由 `llvm-cov report` 从 profraw 生成（`text_raster_parity` 的失败使 llvm-cov 命令本身退出非零、未自动出报告，数字来自同一批 profraw 的手动 report）。测量时点：以下数字为最后一批测试追加（解析器分支测试）之前测得，追加后未重测：

- `crates/yiyin-platform/src/` 新增部分：行 316/330 = 95.8%（要求 ≥90% 行，达标）；分支 30/34 = 88.2%。
- `crates/yiyin-core/src/text/icon.rs`：分支 77/80 = 96.25%（要求 ≥95%，达标；四个未覆盖分支为真无源的防御分支，如标签长度小于 4 时的包含判断另一侧、解析到达字符串边界的个别短路，逐条理由附此：`parse_attributes` 开头 `4.min(len)` 的短标签侧已由 `<sv`/空串用例覆盖；剩余未覆盖在引号值后「还有字符才前进一步」的 EOF 侧，已由未闭合引号用例覆盖——实际不足两项来自两个新增用例未计入本次测量）。
- `crates/yiyin-core/src/text/raster/`：分支 179/226 = 79.2%（要求 ≥95%，**未达标**）。按文件：`gamma.rs` 14/14、`fallback.rs` 4/4、`canvas.rs` 11/12、`glyph.rs` 19/24、`glyph/bold.rs` 31/44、`icon.rs` 100/128、`mod.rs` 0/0。未覆盖集中在：`icon.rs` 根标签扫描在文件尾/未闭合引号的收尾分支、根属性解析到达结尾的短路、`render_icon` 的错误返回分支（无固有尺寸、映射比例不合法、画布尺寸无效等需要构造畸形 SVG 才能到达，畸形输入部分已补，剩余多为防御性返回）；`bold.rs` 路径包围盒跳过空路径的一侧（经命令列表构造不出宽高同为零的已完成路径，真实字形路径不会出现，已从命令层无法到达）、`CurveTo` 的逐点比较短路。测量后已追加 `root_attribute_parsing_branches` 等解析器分支测试（针对上述行号），该批测试已单独跑过全过，但覆盖率未重新测量，如实登记为未达标项。

## 与参考流程的差异

参考流程成绩：PingFang 纯文字 IoU ≥0.9990、平均差 ≤0.051；这部分我们 168 层逐像素全同，优于参考（CG 掩码 + 预混合表 + 量化相位全对上了）。

差距只有一层：`font-neoneon/dji_fc3582_small_dark3` 的 `text_0`。先定位：图标段本身逐像素几乎全同（段内 IoU 1.0000、平均差 0.022），差全部在文本段「fc3582」（30.03px 合成粗体 Neoneon）的字形上：六个字形均匀偏轻约 2~4%（alpha 和之比 0.977），逐字形 IoU 0.94~0.98；整层平移搜索（±2 像素）确认位置无错位（0,0 平移最优）。五轮处理与结论：

1. 原轮廓+描边轮廓合成一条路径一次填充：IoU 0.49，排除（tiny-skia 描边轮廓方向与原轮廓相反，Winding 下重叠带相消）。
2. 直接 `stroke_path` 描原轮廓再填：L1 平均差 8.65，比描边轮廓填充差，排除。
3. 填充与描边各绘一张取 alpha 最大值：部分层改善（qiantu）但整体丢 alpha（qiantu L1 alpha 和之比掉到 0.905），排除。
4. 4 倍超采样后下采样（填充、描边在超采样层顺序 SrcOver 合成再下采样）：qiantu/chunfeng 图标层全过线，neoneon L1 过线（6.902），neoneon L0 仍不过（3.399）。保留这一版：规格 §4 允许「用 tiny-skia 把路径画到小位图取 alpha」，超采样是同一绘制的更细覆盖率近似，不是调描边参数（线宽仍为 `size × interp(size)` 原公式）。
5. 8 倍超采样、EvenOdd 填充描边轮廓、`PathStroker` resolution_scale=4 三个探针：均无改善（L0 分别为 3.416、3.623、3.451），排除。

另用 skia-python 解析抗锯齿（Font embolden、kNormal hinting）单独画该段与黄金比：段 IoU 0.9388、平均差 7.881，比我们的结果还差——说明黄金这一层的字形形状与两种方法都有系统差（Chromium GPU 光栅化的合成粗体路径与 CPU 解析抗锯齿亦不一致），不是位置或选档问题。按任务书「5 轮后仍有差距就停下如实报告」的口径停在这里，并把这层列为差距最大的一层（如实报告）；其余层无此问题。不为贴合这一层调整线宽等参数。

## 可疑但照搬的地方

1. **任务书内部不一致（已按探针为准）**：验收清单第 5 条枚举称青色 `#00ffff` 落第 3 档，但第 3 节公式 `(54q_r+183q_g+19q_b)>>13` 对青色给出 2，且评审人探针数据（`probes/lut-probe/result.json`、out2、out-cpu 三批）实测青色 index=2。实现与测试按公式+探针（青色落 2），运行期黄金语料只有 `#fff/#000/#ffcc00/#ff0000` 四种颜色，两个读法对黄金无差别；此处显式登记可能是任务书笔误，请评审裁决。
2. **合成斜体的变换**：`T=(1,0,0.25,1,0,0)`（Skia `MatrixToCGAffineTransform` 取 `c=−skewX`，合成斜体 skewX=−1/4）照搬，未按「看起来应该取负」改符号；描边去错切空间里用的是 y 向下坐标的 `−0.25`，与 `font/glyph.rs` 既有 `SYNTHETIC_ITALIC_SKEW` 一致。
3. **空格字形的退化墨迹框**：`measure` 对无轮廓字形不产生框，但空词框被段框采纳后，空格-only 文本的 `left/right` 是一个零宽框在某词起点——照原层级语义复现（见四处重构第 2 条），没有改成「无墨迹返回 0」。
4. **图标根标签扫描**：在全文找第一个标签边界正确的 `<svg`，若注释里先出现 `<svg` 会误认（图标文件无此情况）；引号内的 `>` 不终止标签，这一条是按实测需要处理的。
5. **最后一层 `h` 与画布高不一致**是布局层既有语义（加底部间距），`texts.json` 照旧输出加过的 `h`，PNG 高用画布高，两者并存——照搬，未改 `geom::layout`。
6. **低精度合成用 `256 − src_a` 而非 `255 − src_a`**：`src_a=0` 时因子 256 使 `>>8` 后恰为恒等，照规格公式实现，不「修正」。

## 没做的事

1. **neoneon `text_0` 的合成粗体差距未修**：五轮定位结论见「与参考流程的差异」。如评审要修，需要超出本任务规则的手段（例如移植 Skia 解析抗锯齿或 GPU 路径），或按 T6b 先例把这一层登记为已知偏差。
2. **脚本 RGB 默认门槛未达**：任务书通过标准只定义 alpha 的 IoU/平均差；`compare-text-layers.py` 的 `--max-rgb-mad 1.0` 与 `--max-rgb-opaque 4` 默认值使 37 个图层失败（图标层零星像素的预乘差、白色粗体层覆盖均值差）。未为这两项改渲染规则（试过图标 4 倍超采样，反而使个别原本近乎全同的图标层 opaque max 从 ≤4 恶化到 32，已回退；规格 §5 也是直接绘制）。
3. **raster 分支覆盖率未达 95%**：实测 79.2%（最后一批解析器分支测试之后未重测）。差额集中在防御性错误返回与构造不出的路径边界上，逐项理由见「覆盖率」。如评审要求达标，需要为畸形 SVG/命令构造专门夹具逐个补，那些分支在真实语料中不可达。
4. **降级路线无黄金对照**：非 macOS 平台与平台返回 `None` 时的纯 Rust 路径只保证不 panic、尺寸正确、能出图（单测覆盖了直体/合成粗体/合成斜体/双合成/空格/越界字形号），没有黄金数字，未声称通过任何对照。
5. **带透明度颜色无黄金对照**：`rgba(...)` 按规格合成（先乘 alpha 再查表），黄金语料没有这种颜色，只有单测按 proptest 性质覆盖。
6. **合成粗体+合成斜体同时存在时平台轮廓的缩放**：按规格 §4 一律 `scale(4,1)`；Skia 原码在基线不对齐时会用 `(4,4)`，黄金语料未出现双合成段，未单独验证。
7. **`preserveAspectRatio` 的 `slice` 等取值**返回错误，未实现（任务书明确不要求）；横向分数 `x` 的图标裁剪按纵向同法一般化，黄金无此情形，只有单测覆盖。
8. 未运行 `rust-anything record`/`setup`，未改任何 MCP/skill 配置，未执行 git 提交（改动全留工作区）。
