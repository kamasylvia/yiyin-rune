# T6c — 文字图层的栅格

## 背景

T6a 做出了「量」，T6b 做出了「排」。本任务做「画」：把每个文字图层（T6b 的 `texts.json`）画成一张透明底的 RGBA 图，与遗留 canvas 的 `toDataURL('image/png')` 结果一致。图层里有两类段：文本段用 `fillText` 画，图标段用 `drawImage` 画 SVG。

macOS 上，字形掩码走 CoreGraphics：Chromium 112 自带的 Skia 在 macOS 上就是这样出掩码的，评审人按同一流程用 pyobjc 复现后，PingFang 文字图层与黄金的交并比 ≥ 0.999、平均绝对差 ≤ 0.051。纯 Rust 的路径填充作为其它平台（以及平台 crate 取不到掩码时）的降级，**降级路线不在黄金对照范围内**。

像素只能按容差对齐，容差来自评审人参考流程的实测成绩（见「通过标准」）。不要为了贴合黄金去调参数：规则都写在本任务书里，照做。

## 行为依据

上游源码的副本在 `.work/rust-migration/runs/t6c-prep/refs/`（只读，不进 workspace）：

- Chromium 112 `third_party/blink/renderer/core/svg/graphics/svg_image.cc`：`SVGImage::DrawInternal` 第 550–576 行（图标怎么画）。
- Skia m112 `src/ports/SkScalerContext_mac_ct.cpp`：第 118–149 行（字体与文字变换）、176–294 行（`Offscreen::getCG`，小位图上下文与落点）、300–379 行（`generateMetrics`，字形边界）、381–434 行（线性化表与 `rgb_to_a8`）、479–561 行（`generateImage`）、644–695 行（`generatePath`，合成粗体的轮廓）。
- Skia m112 `src/core/SkScalerContext.cpp`：第 62–72 行与 140–149 行（预混合表的选择）、746–790 行（合成粗体在用户空间描边）、1051–1066 行（描边宽度）；`src/core/SkMaskGamma.cpp`（预混合表的构造）；`src/core/SkTextFormatParams.h`（描边宽度的插值常数）；`src/core/SkStrokeRec.cpp`（斜接限制的缺省值）。
- 评审人的参考流程：`tools/cg-raster-probe2.py`（CoreGraphics 字形掩码、预混合表、按颜色逐段合成）、`runs/t6c-prep/icon-fit6.py`（图标）、`runs/t6c-prep/composite-fit.py`（逐字形查表再合成的顺序）。这三份脚本是本任务书各条规则的来源，遇到歧义以它们为准。

遗留源码：`web/modules/text-tool/index.ts` 第 266–284 行（`fillText`、`drawImage`、`toDataURL`）。

## 对照数据

- `.work/rust-migration/golden-meta/<用例>/effective-config.json`、`dump/<夹具>/geometry.json`、`dump/<夹具>/exif.json`：同 T6b。
- `.work/rust-migration/golden/<用例>/dump/<夹具>/text_N.png`：每个图层的黄金图，**非预乘的 RGBA**，宽是图层几何的 `w`，高是图层的**画布高**（T6b 第 3 节第 6 条的值）。注意 `geometry.json` 里最后一层的 `h` 是加过底部间距的（例：`default` 的 `sony_a7m4_square` 第二层 `h` 是 185.018，PNG 高是 95），不能拿来当画布高；其余各层的 `h` 就是画布高。
- 图标文件：`web/public/logo/<厂商小写>-b.svg` 与 `-w.svg`。
- 对照范围是九个用例的全部夹具：`default`、`font-chunfeng`、`font-qiantu`、`font-fredericka`、`font-neoneon`、`temp-italic-color`、`temp-center`、`field-sign-custom`、`field-iso-red-big`。全语料是 353 个图层、1737 段（1568 个文本段、169 个图标段）；图标段的 `x` 恒为整数、`y` 几乎都是两位小数，宽高是整数。

这些文件不得改动。

## 目标

在 `crates/yiyin-core` 加 `text::raster` 模块组，在 `yiyin-platform` 加取字形掩码与轮廓的接口，并给 CLI 加子命令：

| 位置 | 内容 |
|---|---|
| `yiyin-core::text::raster::canvas` | 预乘 RGBA8888 画布：低精度 src-over 合成、反预乘 |
| `yiyin-core::text::raster::gamma` | 预混合查表（八档）与选档规则 |
| `yiyin-core::text::raster::glyph` | 字形掩码的取用、缓存、位置取整、合成；合成粗体的轮廓描边；降级路线 |
| `yiyin-core::text::raster::icon` | SVG 图标的解析、映射、光栅化、根视口裁剪 |
| `yiyin-core::text::raster` | 把 T6b 的 `text::layers` 与上面几件串起来：图层 → RGBA 图 |
| `yiyin-platform` | `glyph_mask`、`glyph_outline`（macOS 用 CoreGraphics/CoreText；其它平台返回 `None`） |
| `yiyin-cli` | `render-text` 子命令（契约见下） |

T6a、T6b 已有的东西**复用，不要重写**：`font::resolve`（字面候选、运行切分、`effective_size`、`hb_scale`）、`text::shape::shape_run`（字形与位置）、`text::measure` 里的累加层级、`font::glyph` 的轮廓读取、`text::layers`（T6b）。

## 实际接口对照

下表是评审人 2026-12-17 派遣前按当前源码核对的结果（`crates/yiyin-core/src/font/` 与 `text/`、`crates/yiyin-platform/src/`、`crates/yiyin-cli/src/`）。前文提到的名字以此为准。

| 前文的说法 | 实际接口 | 说明 |
|---|---|---|
| `font::resolve` 的字面候选 | `resolve::candidates(book, &css, style) -> Vec<Candidate>`，`Candidate { face: Arc<Face>, synthetic_bold }` | `pub(crate)` |
| 运行切分 | `resolve::split_runs(book, &word, &candidates, style) -> Vec<Run>`，`Run { face, text, synthetic_bold, skew }` | 第 2 节 (a) 的「是否合成斜体」与第 4 节的「需要合成粗体」直接读 `Run.skew` 与 `Run.synthetic_bold`，不要再去问 `select_face` |
| 字号 | `parse_font(font).size` | `CssFont.size` 已经是 `effective_size` 的结果（float32）；比例用 `resolve::hb_scale(size)`；样式是 `Style { bold: css.bold, italic: css.italic }` |
| `text::shape::shape_run` | `shape_run(&run.face, &run.text, size, scale) -> Vec<ShapedGlyph>`，`ShapedGlyph { gid: u16, advance: f32, x_offset: f32 }` | 没有 y 偏移 |
| `text::measure` 里的累加层级 | `measure(book, font, text) -> Metrics` 只有总量，**没有逐字形的位置** | 见下面「允许的四处重构」第 2 条 |
| `font::glyph` 的 `OutlineSink` | `font/glyph.rs` 里的私有类型：坐标乘 `scale`、y 取反后交给 `PathBuilder` | 见下面第 4 条 |
| `text::layers` | `build_layers(config, exif, image_width, image_height, book, logo_path, logo_exists, read_logo) -> Result<Vec<LayerGeometry>, Error>`，`LayerGeometry { left, top, w: u32, h: f64, segments }` | **返回值里没有画布高**：见下面第 1 条 |
| 段 | `TextSegment { kind, value, src, x, y, w, h: f64, font, color }` | `kind.as_str()` 是 `"text"` 或 `"img"`；图标段的 `src` 只有文件名；`x` 恒为整数 |
| 字面的来路 | `font::book::Face { data, index, family, postscript_name, weight, weight_trait, known, bold_trait, italic_trait }`，每个字面都同时有 `postscript_name` 与 `data` | 分不清系统字体与文件字体：见下面第 3 条 |
| 平台 crate | 现有 `has_font`、`font_tables`、`fallback_font`、`font_in_family`；没有返回 CoreText 字体对象的接口 | 新接口怎么拿到字体见第 3 条 |

**允许的四处重构。** 这四处不加就做不成，或者要另抄一遍；都是纯重构，行为不变，改完 `measure_parity` 537 对与 `text_geometry_parity` 必须照旧通过（见「通过标准」与「验收清单」）。

1. **画布高。** `build_layers` 内部对每个图层先得到 `TextGeometry { canvas_w, canvas_h, baseline, segments }`，再把 `canvas_h` 交给 `geom::layout`。非最后一层的 `LayerGeometry.h` 就是画布高；**最后一层的 `h` 被加上了底部间距，画布高在返回值里丢了**。允许给 `text::layers` 加一个同参数的函数，返回每层的 `LayerGeometry` 与画布高（例如 `Vec<(LayerGeometry, u32)>`），让 `build_layers` 调它之后丢掉画布高。不要为了拿画布高把 `gen_text_img`、`create_text_img`、`geom::layout` 的调用另写一遍。
2. **逐字形的位置。** 累加链写在 `measure` 的函数体里（`text/measure.rs` 第 95 到 117 行）：运行内每个字形的横向位置是 `origin + x_offset`，然后 `origin += advance`、`run_width += advance`；运行结束 `word_width += run_width`；词结束 `width += word_width`。全是 float32 的逐次 `+=`，每一步的顺序都不能变。允许在 `text/measure.rs` 里加一个 `pub(crate)` 的遍历（回调式的 `for_each_glyph`，或返回带 `face`、`GlyphStyle`、`gid`、`x` 的列表），把这段循环搬进去，`measure` 改为调它；`text::raster` 用同一个遍历取字形号与位置。**不要另抄一份累加链**。遍历按 `word_ranges` → `normalize_space` → `split_runs` → `shape_run` 的顺序走，与现在一致。
3. **字面的来路。** 第 2 节 (a) 的两条建字体的路线要能分辨。PingFang SC 两个字面与系统回退字面的 `data`，是用平台 crate 取来的 22 张表重拼的 sfnt（`sfnt::build_sfnt`），**不能拿它去建 CGFont**，必须按 PostScript 名用 `CTFontCreateWithName`；四个内置族与运行时加入的自定义字体是文件字节，走 `CGFontCreateWithDataProvider`。`Face` 现在没有记录这一点。允许给 `Face` 加一个只读字段（例如 `system: bool`），在它的四个来路填上：`FontBook::load` 的内置循环（文件）、同一函数里的 PingFang 循环（系统）、`add_font` 与 `insert_font`（文件）、`load_fallback`（系统）。其余不动。平台 crate 的新接口按这个标记取 `postscript_name` 或 `data`，让调用方自己决定走哪条路线也可以；`objc2` 的类型不要出现在 `yiyin-core` 里，轮廓用命令列表传回来（`MoveTo`、`LineTo`、`QuadTo`、`CurveTo`、`Close`，坐标是 f64，曲线照搬不拉直）。
4. **私有的小函数。** `font/glyph.rs` 的 `OutlineSink` 与 `bold_stroke_ratio` 可以改成 `pub(crate)` 供 `text::raster` 调用（逻辑不改）。`bold_stroke_ratio` 就是第 4 节的 `interp`；`glyph_bounds` 里的 `Stroke` 字面量（`miter_limit: 4.0`、`LineCap::Butt`、`LineJoin::Miter`、`dash: None`）就是第 4 节的描边参数。注意 `glyph_bounds` 只描边取框，不做「描边加填充」，那部分是本任务新写的。

另外几条：

- CLI 里 `text_geometry.rs` 的 `read_exif`、`segment_json`、`layer_json`、`json_number` 是私有函数。`render-text` 要写出与 `text-geometry` 完全相同的 `texts.json`，就把它们改成 `pub(crate)` 或挪进一个共用模块，不要抄一份。`exif.json` 的内容可以是 `null`（没有 EXIF 的夹具），按全空处理；数值只在「有限且是整数」时按整数输出。
- `text::word::{word_ranges, normalize_space}` 与 `font`、`text::shape` 的内部类型都是 `pub(crate)`；`text::raster` 在同一个 crate 里，直接用。
- 每个进程第一次用到 PingFang 要等 2 到 4 秒（系统按需激活字体，期间 CPU 为零），`FontBook::load` 里就付了。`render-text` 每个夹具一个进程，评审脚本全量要跑十来分钟，属预期。不要为此改 `font` 模块，也不在本任务里处理。

## 输出契约

```
yiyin-cli render-text --geometry <geometry.json> --config <effective-config.json> --exif <exif.json> --font-dir <目录> --logo-dir <目录> --out <目录>
```

- 输入与 T6b 的 `text-geometry` 相同。`--out` 目录不存在就创建。
- 在 `--out` 下写 `texts.json`（内容与 T6b 的 `text-geometry` 输出完全相同）和每个图层一张 `text_N.png`（序号是图层下标）：8 位 RGBA、**非预乘**、宽 `w`、高是画布高（`create_text_img` 返回的 `canvas_h`，也就是 `build_layers` 内部交给 `geom::layout` 的 `h`，拿法见「实际接口对照」第 1 条；`texts.json` 里最后一层的 `h` 已被 `layout` 加上底部间距，不是画布高）。
- `geometry.json` 只用 `input.orientedWidth`、`input.orientedHeight`，`texts` 不读。
- 任何一段画不出来（图标文件不存在、SVG 没有固有尺寸、SVG 解析失败、颜色串不合法）时以非零退出码退出，把原因写到标准错误。没有图层的夹具只写 `{"texts": []}`，不写 PNG。
- `--font-dir`、`--logo-dir` 的用法同 T6b。

## 行为规格

### 1. 画布与合成

- 画布是预乘的 RGBA8888，每个图层新建，初始全 0，尺寸取图层的 `w` 与画布高（都是整数；画布高的含义见「输出契约」）。
- 段按几何里的顺序画。每个字形、每个图标产生一个「源」（预乘 RGBA 的小块，带它在画布上的整数落点），用 Skia 低精度管线的 src-over 合成到画布：对每个通道
  `out = min(255, src + ((dst × (256 − src_a)) >> 8))`，其中 `src_a` 是源的 alpha 通道，三个颜色通道和 alpha 通道都用这一个 `src_a`。
- 纯色文字的源：掩码值 `m`（0–255 的 alpha），段颜色的通道 `c`，预乘成 `src_c = (c × m + 127) / 255`（整除），`src_a = m`。颜色带透明度时先把颜色与 `alpha` 预乘成 `c_a = (c × alpha + 127) / 255`，再 `src_c = (c_a × m + 127) / 255`、`src_a = (alpha × m + 127) / 255`（`alpha` 的来历见第 3 节的选档规则）。
- 写 PNG 前反预乘（Skia 的 `SkUnPreMultiply::Scale`）：`a == 255` 时取 `c`；`a == 0` 时取 0；否则 `(c × 255 + a / 2) / a`，超过 255 取 255。这里的 `a / 2` 是整除。
- 全程按 8 位整数、sRGB 处理，不做线性光混合。

### 2. 字形掩码（macOS，CoreGraphics）

**(a) 字体对象。** 每个（字面、字号、是否合成斜体）对应一个 CoreText 字体，按字面缓存：

- 字号是 `effective_size` 的值（float32），按 CGFloat 传给 CoreText。
- 系统字体（字面带 PostScript 名）：`CTFontCreateWithName(name, size, NULL)`。
- 文件字体（字面带字体数据）：`CGDataProviderCreateWithCFData` → `CGFontCreateWithDataProvider` → `CTFontCreateWithGraphicsFont(cg, size, NULL, NULL)`。
- **文字变换** `T`：直体是单位矩阵；合成斜体是 `CGAffineTransformMake(1, 0, 0.25, 1, 0, 0)`。`0.25` 是 Skia 的 `MatrixToCGAffineTransform` 取 `c = −skewX` 得来的（合成斜体的 `skewX` 是 −1/4）。合成粗体不进 `T`。

**(b) 位置取整。** 每个字形的设备位置是 T6a 测量时的字形起点（float32 累加，规则同 `text::measure`）加上段起点的 `(x, y)`：

- 横向四舍五入到 1/4 像素：`shifted = x + 0.125`；`ix = floor(shifted)`；`sub_x = floor((shifted − ix) × 4) / 4`。
- 纵向基线取整：`iy = floor(y + 0.5)`；`sub_y = 0`。

**(c) 掩码。** 输入（字体、字形号、`sub_x`、`sub_y`、`T`），输出 `{left, top, width, height, luma}`；`left`、`top` 是小位图左上角相对字形原点的整像素偏移（y 向下），`luma` 是 `height × width` 的字节。没有墨迹返回 `None`。

1. 边界：`CTFontGetBoundingRectsForGlyphs(font, kCTFontOrientationHorizontal, [gid])` 得 `(x, y, w, h)`（y 向上），过 `CGRectApplyAffineTransform(rect, T)`（结果已是变换后的包围盒），翻成 y 向下：`bx = x`，`by = −y − h`，`bw = w`，`bh = h`。宽或高为 0 → 无墨迹。
2. `right = bx + bw + sub_x`，`bottom = by + bh + sub_y`；`left_i = floor(bx)`、`top_i = floor(by)`、`right_i = ceil(right)`、`bottom_i = ceil(bottom)`；小位图 `left = left_i − 1`、`top = top_i − 1`、`width = right_i − left_i + 2`、`height = bottom_i − top_i + 2`（四边各扩 1 像素）。
3. 小位图上下文：尺寸取不小于 `width`、`height` 的 2 的幂（各取各的）；`CGBitmapContextCreate(…, 8, context_width × 4, CGColorSpaceCreateDeviceRGB(), kCGBitmapByteOrder32Host | kCGImageAlphaNoneSkipFirst)`。设置：`CGContextSetAllowsFontSubpixelQuantization(false)`、`CGContextSetShouldSubpixelQuantizeFonts(false)`、`CGContextSetAllowsFontSubpixelPositioning(true)`、`CGContextSetShouldSubpixelPositionFonts(true)`、`CGContextSetTextDrawingMode(kCGTextFill)`、`CGContextSetGrayFillColor(0, 1)`、`CGContextSetTextMatrix(T)`、`CGContextSetShouldAntialias(true)`、`CGContextSetShouldSmoothFonts(true)`。把上下文**最下面** `height` 行、左边 `width` 列擦成白（字节 `0xFFFFFFFF`）；其余部分不用管。
4. 落点：`device_y = top + height − sub_y`，`p = (−left + sub_x, device_y)`，`p` 过 `T` 的逆变换，`CTFontDrawGlyphs(font, [gid], [p], 1, context)`。
5. 读回小位图，每像素 4 字节，顺序是 `[B][G][R][X]`。
6. 线性化：`lin(c) = (c × c + 128) / 255`（整除），查 256 项的表。
7. 亮度：`luma = ((255 − lin(R)) × 54 + (255 − lin(G)) × 183 + (255 − lin(B)) × 19) >> 8`。

同一个（字面、字号、字形号、`sub_x`、`sub_y`、是否合成斜体）只取一次，缓存。

**合成斜体**：掩码照上面出，只是 `T` 带错切；前进宽度不变（T6a 已处理）。

### 3. 预混合查表与文字的合成

字形掩码的亮度还要过一张表，表随文字颜色选。表是 Skia 的 `SkTMaskGamma_build_correcting_lut`，对比度取 0、亮度空间取 sRGB：

```
src = src_i / 255
lin_src = to_luma(src); dst = 1 − src; lin_dst = to_luma(dst)
对 i = 0..255：
    srca = i / 255
    lin_out = lin_src × srca + (1 − srca) × lin_dst
    out = from_luma(lin_out)
    table[i] = round(255 × (out − dst) / (src − dst))
```

`sRGB` 的换算（float32）：`to_luma(v) = v / 12.92`（`v ≤ 0.04045`），否则 `((v + 0.055) / 1.055) ^ 2.4`；`from_luma(l) = l × 12.92`（`l ≤ 0.0031308`），否则 `1.055 × l ^ (1/2.4) − 0.055`。`^` 用 `f32::powf`。

八档的 `src_i` 是 `(k << 5) | (k << 2) | (k >> 1)`，`k = 0..7`，即 0、36、73、109、146、182、219、255。

<!-- LUT-RULE-START -->
**选档规则**（评审人用探针 `probes/lut-probe` 实测，260 个颜色点全部命中，留出验证的 205 个点里有 80 个随机颜色；结果在 `probes/lut-probe/result.json`、`out2/result.json`、`out-cpu/result.json`）：

```
q(k) = (k << 5) | (k << 2) | (k >> 1)          k 取 0 到 3，得 0、36、73、109
k = (54 × q(r >> 6) + 183 × q(g >> 6) + 19 × q(b >> 6)) >> 13
```

`r`、`g`、`b` 是文字颜色的 8 位通道值，每个通道**只取高两位**（在 64、128、192 处跳变），代入 Skia 的 3 位展开式 `q`，再按 Skia 的亮度公式 `(54R + 183G + 19B) >> 8` 取亮度、`>> 5` 得表号 `k`。表号只会是 0 到 3。

几点说明：

- Skia m112 的源码字面上是「颜色按 3 位规范化 → 亮度 → `>> 5`」，照字面白色应落第 7 张（近似恒等的表）。实测不是：白色落第 3 张，灰阶在 64、128、192 处换表。上面的式子等价于「颜色先减半、再按 3 位规范化」。减半发生在哪一步没有查清，**规则以实测为准**，不要改成源码的字面读法。
- 别用更简单的近似：`(54r + 183g + 19b) >> 14` 在 240 个点里错 54 个，`(r + 3g) >> 8` 错 52 个（第一批 35 个点两者都能全对，是留出验证否掉的）。
- **颜色带透明度**（`rgba(...)`；遗留的颜色选择器带 `showAlpha`）：表号只看 RGB，与 alpha 无关；像素照第 1 节合成，只是文字颜色先与 alpha 预乘（`rgba(r, g, b, a)` 的 `a` 乘 255 四舍五入成 `alpha`，预乘色是 `(c × alpha + 127) / 255`，源 alpha 是 `alpha`）。重叠的字形各自查表后按绘制顺序 src-over，所以 `rgba(255,255,255,0.5)` 的两个字形重叠处 alpha 是 192，不是 128。依据 `probes/lut-alpha-probe`（20 个用例）。黄金语料里没有带透明度的文字颜色，这一条没有黄金对照。
- GPU 光栅化与 CPU 光栅化（画布加 `willReadFrequently`）选表相同（`probes/lut-probe` 的 `cpu` 一批）。
<!-- LUT-RULE-END -->

字形的 alpha 就是 `table[luma]`。按第 1 节合成，落点是 `(ix + left, iy + top)`。

### 4. 合成粗体

字面需要合成粗体时（T6a `select_face` 的结论），不走 CoreGraphics 的掩码，而是「轮廓 → 描边 → 填充」，这是 Skia 的做法：

- **轮廓**：`xform = T × scale(4, 1)`；`CTFontCreatePathForGlyph(font, gid, &xform)`；把 CGPath 的元素转成 tiny-skia 路径：坐标取 `(x, −y)`，线段、二次曲线、三次曲线照搬；Skia 的 sink 在元素的目标点与当前点相同时跳过这个元素，在还没开始时先 `moveTo` 当前点；最后把路径乘 `scale(1/4, 1)`（横向去掉 hint，纵向保留）。
- **描边**在去掉 `T` 的空间里做（Skia 把路径乘 2×2 矩阵的逆、描边、再乘回去）：先按上一步得到路径，若 `T` 带错切，先把错切去掉，描边后再乘回去。直体时就是直接描边。
- **参数**：线宽 `size × interp(size)`，`interp` 在字号 ≤ 9 时是 1/24、≥ 36 时是 1/32、中间线性（float32）；斜接连接（miter），斜接限制 4，平头（butt）；描边之后与原轮廓一起填充（stroke-and-fill）。
- **光栅化**：描边后的路径包围盒 `roundOut` 后四边各扩 1 像素，得到小位图；用 tiny-skia 把路径画到透明底的小位图上（抗锯齿、不透明白），取 alpha 通道当掩码，再按第 3 节查表、按第 1 节合成。
- 保真上限：Chromium 画这条路径用的是解析抗锯齿，tiny-skia 是 4 × 4 超采样，所以这一类图层只能按容差验收（见「通过标准」）。评审人用 Skia 自己的解析抗锯齿去拟合，交并比也只有 0.925 到 0.987。

### 5. 图标（SVG）

- **解析**用 `usvg`（`resvg` 0.45，关掉 text 特性）。固有尺寸：根元素 `width`、`height` 换算成像素后**取整**，规则与 T6b 的第 4 节相同，复用 T6b 的实现。
- **映射**：设备坐标 `(px, py) = (x + fx(u), y + fy(v))`，`(u, v)` 是 SVG 用户坐标，`W × H` 是取整后的固有尺寸。
  - 没有 `viewBox`（十二个品牌的图标里只有 fujifilm 有）：`fx(u) = u × w / W`，`fy(v) = v × h / H`。也就是把根元素的宽高当 viewBox，非均匀拉伸到 `w × h`。
  - 有 `viewBox`（`(vb_x, vb_y, vb_w, vb_h)`）且 `preserveAspectRatio` 是缺省的 `xMidYMid meet`：`s = min(W / vb_w, H / vb_h)`，`off_x = (W − vb_w × s) / 2`，`off_y = (H − vb_h × s) / 2`，`fx(u) = ((u − vb_x) × s + off_x) × w / W`，`fy(v) = ((v − vb_y) × s + off_y) × h / H`。
  - 有 `viewBox` 且是 `none`：`fx(u) = (u − vb_x) × w / vb_w`，`fy(v) = (v − vb_y) × h / vb_h`。
  - 其它取值（`slice`、各种对齐）本任务不要求，遇到返回错误。
- **做法**（评审人验证过的）：不改 usvg 的内部，而是**改写根元素**再交给 usvg。画布是 `rows × w` 的透明底 pixmap，从设备的 `floor(y)` 行起，`rows = h + (y > floor(y) ? 1 : 0)`；设备列 `x + fx(u)` 对应画布列 `fx(u)`（`x` 是整数，不用偏移；以后遇到 `x` 带小数，按纵向同样的办法加偏移），设备行 `y + fy(v)` 对应画布行 `f + fy(v)`，`f = y − floor(y)`。改写后的根元素去掉原有的 `viewBox`、`preserveAspectRatio`、`width`、`height`，写上 `preserveAspectRatio="none"`、`width="w"`、`height="rows"` 和 `viewBox="<u0> <v0> <du> <dv>"`，使画布列 `= (u − u0) × w / du`、画布行 `= (v − v0) × rows / dv`：

  | 情形 | `u0` | `du` | `v0` | `dv` |
  |---|---|---|---|---|
  | 无 `viewBox` | 0 | `W` | `−f × H / h` | `H × rows / h` |
  | 有 `viewBox`，`meet` | `vb_x − off_x / s` | `W / s` | `vb_y − off_y / s − f × H / (s × h)` | `H × rows / (s × h)` |
  | 有 `viewBox`，`none` | `vb_x` | `vb_w` | `vb_y − f × vb_h / h` | `vb_h × rows / h` |
- **光栅化**：用 resvg 把改写后的 SVG 画到 `rows × w` 的透明底 pixmap 上，形状的填充色照 SVG（白色或黑色），抗锯齿。这是在目标坐标空间里直接画，**不要**先按整数尺寸画成位图再重采样。
- **根视口裁剪**：画完后对这块 pixmap 整行乘系数。设 `f = y − floor(y)`：`f > 0` 时第 0 行乘 `c_top = round((1 − f) × 4) / 4`，第 `h` 行乘 `c_bot = round(f × 4) / 4`；乘法是 `SkMulDiv255Round(v, round(255 × c))`，即 `(v × round(255 × c) + 127) / 255`（整除），颜色通道与 alpha 都乘。横向对 `x`、`w` 的处理相同（黄金里没有这种情况）。
- 最后把这块 pixmap 当作源（已是预乘），落点 `(x, floor(y))`，按第 1 节合成。图标段没有查预混合表这一步。

### 6. 降级路线（非 macOS，或平台 crate 返回 `None`）

- 字形掩码：用 ttf-parser 读轮廓（T6a `font::glyph` 的 `OutlineSink` 已有），合成粗体用 `Canvas::stroke_path` 描边后填充，合成斜体错切；按第 2 节 (b) 的位置取整后，用 tiny-skia 把路径画到透明底的小位图上（抗锯齿），取 alpha 通道当 `luma`；之后查表、合成都同第 3 节。
- 图标与平台无关，各平台一样。
- 降级路线只要求不 panic、尺寸正确、能出图；**没有黄金可对**，报告里写明没验。

## 对照与验证

- crate 内的对照测试 `crates/yiyin-core/tests/text_raster_parity.rs`：语料路径是 `env!("CARGO_MANIFEST_DIR")` 下的 `../../.work/rust-migration/golden-meta` 与 `../../.work/rust-migration/golden`，字体目录 `../../web/assets/font`，图标目录 `../../web/public/logo`。语料不存在时打印「跳过：无黄金语料」并返回。存在时对九个用例的全部夹具出图层，读黄金 `text_N.png` 比 alpha（解码 PNG 用 `png`），按「通过标准」分三类打印「比较了 N 个夹具、M 个图层：PingFang 纯文字 …，含合成粗体 …，含图标 …」并断言。
- 评审脚本会另外用 `yiyin-cli render-text` 走一遍独立对照（`tools/compare-text-layers.py`，带 T6b 的已知偏差登记表）。「T6b 带来的一层例外」见「通过标准」。

## 通过标准

对九个用例的全部夹具（下面「T6b 带来的一层例外」那一层除外），按图层分三类（分类看几何：全是文本段且没有合成粗体的是「PingFang 纯文字」；含图标段的是「含图标」；其余是「含合成粗体」）。alpha 以阈值 128 取掩码后的交并比、全图层素的平均绝对差两个量：

| 类别 | 参考流程的成绩 | 要求 |
|---|---|---|
| PingFang 纯文字 | 交并比 ≥ 0.9990，平均差 ≤ 0.051 | 交并比 ≥ 0.995，平均差 ≤ 0.2 |
| 含图标（图标段本身） | 交并比 ≥ 0.9902，平均差 ≤ 1.31（按非零面积归一） | 整层交并比 ≥ 0.985，整层平均差 ≤ 2.0 |
| 含合成粗体 | Skia 自己的解析抗锯齿：交并比 0.925–0.987，平均差 ≤ 7.6 | 整层交并比 ≥ 0.90，整层平均差 ≤ 8.0 |

另外：图层的 `w`、`h` 与黄金逐层相同（T6b 的结论，例外见下；本任务不得改变它们）；PNG 宽等于 `w`、高等于画布高（最后一层拿画布高比，不拿 `h` 比）；没有夹具 CLI 失败。

**T6b 带来的一层例外。** T6b 评审通过时登记了 8 处已知偏差（`tasks/T6b/known-deviations.json`；根因在 T6a 的合成粗体墨迹框，差不到 0.19 像素，取整后跳一格）。其中影响到画图的只有 `font-fredericka` 的 `dji_fc3582_small_dark3` 的 `texts[1]`：Rust 量出的图层宽是 324（黄金 323），`segments[4].w` 是 50（黄金 49.0719），于是 `segments[5].x` 与 `segments[6].x` 各比黄金大 0.9282，按第 2 节 (b) 取整后这两段**整体右移 1 像素**（亚像素相位相同）。这是上一层几何的已知偏差，不是本任务的错，也不要去改测量。对这一层：不计入三类统计与通过判定，单独报告它的尺寸与数字，只要求整层交并比 ≥ 0.80（确认管线没有在这一层崩掉）。另一处登记（`font-chunfeng` 同名夹具的三个段 `h` 各差 1）只影响段的 `h`，`fillText` 不用它，不需要例外。还有一点：T6b 的对照不覆盖最后一层的画布高（`texts.json` 里最后一层的 `h` 是加过底部间距的），同样的残差可能让上面这两个夹具最后一层的画布高差 1。真遇到就单列报告，评审时登记；别的夹具出现画布高不等都是问题。crate 内的对照测试与评审脚本都按这条办；评审脚本的 `compare-text-layers.py` 会带登记表运行。

达不到时先怀疑位置取整与合成（整层错位、整体偏亮偏暗），再怀疑选档规则（某一种颜色的层整体偏亮或偏暗），最后怀疑掩码细节。最多 5 轮，每轮把定位结论与改动写进报告；5 轮后仍有差距就停下如实报告，附上差距最大的三个图层。

## 硬约束

1. 只改 `crates/` 下的文件、`Cargo.lock`，以及 `.work/rust-migration/tasks/T6c/` 下的报告。T6a、T6b 的模块可以读、可以调用，**行为不要改**：「实际接口对照」里允许的四处重构之外不要动它们的产品代码，发现别的问题写进报告，不要顺手改。T6a、T6b 的**测试文件可以改**（验收清单第 3、6 条要改 `text_geometry_parity.rs` 与 `text/icon.rs` 的测试）。不改遗留文件，不改 `.work/` 下的其它任何文件。
2. 新增依赖只限三个：`resvg`（0.45，`default-features = false`；`usvg` 与 `tiny-skia` 用它带进来的，不另加）、`png`（0.17）、`objc2-core-graphics`（0.3，只给 `yiyin-platform`）。根 `Cargo.toml` 只允许在 `[workspace.dependencies]` 加这三行，并给 `objc2-core-graphics` 打开用得到的 feature（`CGBitmapContext`、`CGColorSpace`、`CGContext`、`CGFont`、`CGGeometry`、`CGPath`、`CGDataProvider`、`CGImage`、`CGColor`；以编译通过为准，用不到的不开）。各 crate 的 `Cargo.toml` 只许加对应的 `workspace = true` 行：`crates/yiyin-core/Cargo.toml`（`resvg`；`png` 如果编码放在 core）、`crates/yiyin-cli/Cargo.toml`（`png` 如果编码放在 CLI）、`crates/yiyin-platform/Cargo.toml`（`objc2-core-graphics`）。PNG 编码放在哪由你定。其余不动。
3. `yiyin-core` 保持 `#![forbid(unsafe_code)]`。`yiyin-platform` 保持现在的做法：根上 `#![deny(unsafe_code)]`，每处 `unsafe` 带 `#[expect(unsafe_code, reason = "...")]` 与 `// SAFETY:` 注释。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason，公开项有 rustdoc 与 doctest，单文件目标 400 行以内。
4. 不要执行任何 git 提交或推送。
5. 一次只跑一个 `cargo` 构建。不运行 `rust-anything setup`、`rust-anything record` 或任何带 `--keep` 的命令。

## 验收清单

1. `text_raster_parity` 达到通过标准。
2. `yiyin-cli render-text` 的输出经 `compare-text-layers.py` 比较（九个用例全部夹具）达到同一标准。
3. T6a 的 `measure_parity`、T3 的默认配置逐字节输出测试、T5 的几何对照测试照旧通过；T6b 的 `text_geometry_parity` 照旧通过，并且「已知项」改成钉死的清单（见下）。
4. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
5. `proptest` 覆盖：预混合表（`table[0] = 0`、`table[255] = 255`、单调不减，八档都成立）；选档规则（表号只在 0 到 3 之间；黑 `#000` 与红 `#ff0000` 落 0，`(0,128,0)` 落 1，`(0,192,0)` 落 2，白、黄 `#ffcc00`、青 `#00ffff` 落 3，洋红 `#ff00ff` 落 0；同一通道在 63 与 64、127 与 128、191 与 192 两侧可以不同，64 到 127 之间必须相同；alpha 不影响表号）；位置取整（四舍五入到 1/4 与向整数位的进位；基线 `floor(y + 0.5)`）；裁剪系数（`f` 取 0 到 1 之间任何值时 `c_top + c_bot` 等于 `round((1 − f) × 4) / 4 + round(f × 4) / 4`，且 `f = 0` 时不乘）；低精度 src-over 的性质（`src_a = 0` 时画布不变、`src_a = 255` 时取源、结果不小于源）；反预乘往返（`a = 255` 时不变）；图标的映射（无 viewBox 时四个角、有 viewBox `meet` 时居中）；CSS 颜色串（三位与六位十六进制、`rgba(...)`，非法串报错）。
6. 本任务新增模块（`text/raster/*`）的分支覆盖率 ≥ 95%；`yiyin-platform` 新增部分的行覆盖率 ≥ 90%。另外，T6b 拆出的 `text/icon.rs`（行覆盖 100%，分支 71/80 = 88.75%）补畸形输入的分支测试到分支覆盖 ≥ 95%，只加测试、不改实现；补不到的分支在报告里逐条说明为什么到不了。
7. 报告里有：实现位置对照表、九个用例按三类的对照数字表、与参考流程成绩的差异、遗留代码里可疑但照搬的地方、没做的事。四处重构各自改了哪个文件哪几行，单列一节。
8. `git status --short` 中没有遗留文件被修改。

**`text_geometry_parity` 的已知项。** 现在它把「内置字族粗体且差不超过 1」一律算已知（`compare_number` 的 `builtin_bold` 参数），以后这一类里再多出偏差也不会有人发现。改成一张写死在测试里的清单（不要在运行时去读 `.work/` 下的登记表），与评审侧的 `tasks/T6b/known-deviations.json` 同口径：

| 用例 | 夹具 | `texts[ ]` | `segments[ ]` | 字段 | 允许的差 |
|---|---|---|---|---|---|
| `font-chunfeng` | `dji_fc3582_small_dark3` | 1 | 1 | `h` | ≤ 1 |
| `font-chunfeng` | `dji_fc3582_small_dark3` | 1 | 2 | `h` | ≤ 1 |
| `font-chunfeng` | `dji_fc3582_small_dark3` | 1 | 6 | `h` | ≤ 1 |
| `font-fredericka` | `dji_fc3582_small_dark3` | 1 | （整层） | `w` | ≤ 1 |
| `font-fredericka` | `dji_fc3582_small_dark3` | 1 | 2 | `h` | ≤ 1 |
| `font-fredericka` | `dji_fc3582_small_dark3` | 1 | 4 | `w` | ≤ 1 |
| `font-fredericka` | `dji_fc3582_small_dark3` | 1 | 5 | `x` | ≤ 1 |
| `font-fredericka` | `dji_fc3582_small_dark3` | 1 | 6 | `x` | ≤ 1 |

规则：清单里的位置差值在允许范围内算已知；清单之外的位置照旧按 `TOLERANCE` 判；清单里的位置不再有差值算失败（修好了要回来销账）。多一处、少一处都失败。这 8 处的黄金值与 Rust 实测值见 `tasks/T6b/review-notes.md` §3，根因在 T6a 的合成粗体描边，不在本任务范围，不要去修。

## 实施报告

`.work/rust-migration/tasks/T6c/omp-report.md`。**实现一完成就先写完报告**（模块清单、每条规格的实现位置、可疑但照搬的地方、没做的事），然后才跑对照，把数字补进去。
