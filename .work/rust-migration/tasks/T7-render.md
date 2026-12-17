# T7 — 渲染各步与编解码

## 背景

文字之外，遗留管线还有四步像素操作：解码并转正输入图、做背景（纯色或模糊）、画阴影遮罩、把各层合成并编码。它们现在分散在 sharp、ffmpeg 与 canvas 三处。本任务用纯 Rust 重做，并对齐到蓝图 §4.3 的容差。

遗留源码是行为依据，通读：

- `electron/src/modules/image-tool/index.ts`：`genMainImg()` 的 `:270-286`、`composite()` 的 `:347-428`、`genBlurImg()` 的 `:436-470`、`genSolidImg()` 的 `:472-483`、`genMainImgShadow()` 的 `:496-551`
- `web/modules/image-tool/index.ts` 的 `genMainImgShadow()`（第 21–122 行）与 `calcAverageBrightness()`（第 130–142 行）
- sharp 0.32.6 与 libvips 8.14.2 的几处默认行为（`node_modules/sharp/` 下）：`lib/constructor.js:270`（JPEG 色度采样未指定时硬编码 `4:2:0`，任何质量都是）、`lib/input.js:262-268`（`create` 用 3 通道，颜色的 alpha 被丢弃）、`src/pipeline.cc:791-808`（`withMetadata` 时给成品附加 lcms 生成的 sRGB 配置并设置密度）
- FFmpeg 4.1.5（`node_modules/@ffmpeg-installer/darwin-arm64`）盒式模糊的源码副本在 `.work/rust-migration/runs/t7-prep/refs/`（只读）：`ffmpeg-n4.1.5-vf_boxblur.c.txt`（`BLUR` 宏第 126–153 行、`blur_power` 第 167–199 行、`filter_frame` 第 227 行起）、`ffmpeg-n4.1.5-boxblur.c.txt`（第 66–71 行：色度的半径与强度未指定时照抄亮度的）
- `.work/rust-migration/tasks/T6c/review-notes.md` 与 `tasks/T6c3/review-notes.md`（T6 拆成了 T6a、T6b、T6c 三次派遣，没有整体的 T6 报告。文字图层的像素对照结果记在这两份里：PingFang 纯文字 168 层逐像素全同，含合成粗体的 15 层交并比最低 0.9499，含图标的 153 层最低 0.9879。合成层是缩到 1/8 之后比，这些差异都在容差内，不需要为例外登记什么）

这份任务书 2026-12-17 派遣前按源码逐条核对过一轮，下列几条是核对后改过的，照现在的写法做：第 4、5、6、7、14、19、20、22 条。

对照数据在 `.work/rust-migration/golden/<用例>/`：成品 `output/`、各夹具的 `mask.png` 与 `geometry.json`。

## 目标

在 `crates/yiyin-core` 实现：

| 模块 | 内容 |
|---|---|
| `codec::decode` | 解码 JPEG、PNG、WebP 为 RGB8；读出嵌入的 ICC 配置 |
| `codec::encode` | 编码 JPEG（质量、色度采样可控）与 WebP |
| `codec::metadata` | 把原图的 EXIF 段拷到成品里并修正方向、像素尺寸、密度；成品恒写 sRGB 配置（第 22 条） |
| `render::orient` | 按 EXIF 方向 1 到 8 转正；有 ICC 时转到 sRGB |
| `render::bg` | 纯色背景；模糊背景（自写盒式模糊） |
| `render::mask` | 阴影遮罩 |
| `render::composite` | 白底 → 主图 → 遮罩 → 文字图层，输出 RGB8 |
| `geom::mask`、`geom::types`（T5 的模块，只改这一处） | `MaskGeometry` 的 `rect_x`、`rect_y` 从 `u32` 改成 `f64`。遗留是 `rectX = contentOffsetX \|\| ctx.shadowBlur`：偏移量为 0 时退回阴影模糊量，而模糊量可以是小数（`ceil(main.h * rate)` 乘百分比）。T5 把这个退回值截断成了 `u32`，画遮罩时路径的坐标（`moveTo`、`lineTo`、`arcTo`）接受小数，所以渲染前要改回来。偏移不为 0 时照旧是整数，T5 的几何对照测试与 `yiyin-cli layout` 的输出不能变（黄金语料里 `rect_x`、`rect_y` 都是整数）。补一个单元测试：`content_offset_x`、`content_offset_y` 都为 0 而 `blur` 带小数时，`rect_x`、`rect_y` 等于那个带小数的模糊量 |

`yiyin-cli` 加两个开发用子命令：

- `yiyin-cli render-steps --golden <用例目录> --fixture <夹具名> --out <目录>`：对单个夹具依次产出 `oriented.png`、`bg.png`、`mask.png`、`composite.png`（未编码的合成结果）与 `steps.json`（平均亮度等中间值），供逐层对照。
- `yiyin-cli encode --in <png> --format jpeg|webp --quality <n> --out <文件> [--source <原图>]`：单独测编码器；给了 `--source` 就连同原图的元数据一起写入。

## 行为规格

行号对应 `electron/src/modules/image-tool/index.ts`。

### 解码与转正

1. 用 `sharp(path).rotate()` 的语义：读取 EXIF 方向并转正（`:273-277`）。8 种方向的翻转组合按 EXIF 规范。
2. 输入带 ICC 配置时，sharp 默认把它转到 sRGB。Rust 版优先用纯 Rust 的 `moxcms`；若某张图转不动，保持原像素并在结果里标注。先不做 CMYK 配置。
3. 输入解码后不缩放，整张留作主图（遗留写了一个 lossless WebP 中间文件，Rust 版留在内存里）。

### 纯色背景（`:472-483`）

4. 生成 `bg.w × bg.h` 的纯色图。颜色取 `this.outputOpt.solid_color || '#fff'`（`genSolidImg` 的 `color` 形参从未被传入），是 CSS 颜色字符串（`#fff`、`#222222`，界面的取色器还可能给出 `rgb()`、`rgba()`），用 `csscolorparser` 解析。`rgba()` 颜色的 alpha **直接丢弃**，按 RGB 画成不透明：遗留建纯色图用 3 通道（sharp `lib/input.js:262-268`），没有铺白底这一步。照搬，写进报告的「可疑但照搬」。
5. 遗留把纯色背景存成 JPEG 再读回来，质量是 sharp 的缺省 80。均匀色块过一遍 JPEG 会有 ±1 的舍入；Rust 版直接用精确色，这点差异在容差内，写进报告即可。

### 模糊背景（`:436-470`）

6. 源图强制拉伸成正方形 `3025 × 3025`（`:440-443`，比例因此失真，属既有行为，照做），缩放核用 Lanczos3，存成质量 50 的 JPEG（色度采样按 sharp 的缺省是 4:2:0）再读回。
7. 盒式模糊，照 FFmpeg 4.1.5 的 `boxblur` 做。半径 `R = ceil(200 * bg_blur / 100)`（`:456`，`this.blur` 是 200），强度 2。
   - ffmpeg 在 YUV 平面上做，**三个平面用同一个数值半径 `R`、同一个强度**：色度的半径与强度未指定时照抄亮度的（`boxblur.c` 第 66–71 行）。色度平面在 4:2:0 下宽高各约为亮度的一半（向上取整），所以同一个 `R` 在色度平面上覆盖的图像范围是亮度的两倍。每个平面先横向、后纵向（`filter_frame` 里先 `hblur` 后 `vblur`），强度 2 就是横、纵各连做两遍。
   - **一维模糊照 `BLUR` 宏用 32 位整数逐位复刻**（`vf_boxblur.c` 第 126–153 行）：窗口长 `length = 2R + 1`，倒数 `inv = ((1 << 16) + length / 2) / length`（整除）；行首的滑动和是 `src[R] + 2 × (src[0] + … + src[R − 1])`，再 `sum = sum × inv + (1 << 15)`；之后每个位置累加 `(src[进窗位置] − src[出窗位置]) × inv`，输出 `sum >> 16`。**边缘按镜像补窗，分母恒为整窗长**：左端 `x ≤ R` 时出窗位置取 `R − x`（下标不为负，等于把 `src[−k]` 当 `src[k]`），右端 `x ≥ len − R` 时进窗位置取 `2 × len − R − x − 1`。不按窗口内实际像素数重算分母。
   - Rust 版先把第 6 条读回的图转成 JPEG 的全范围 YCbCr（亮度、蓝色差、红色差三个 8 位平面，转换用 libjpeg 的定点近似，即 JPEG 标准 K.1 的整数式；报告里写明用的是哪一套），在三个平面上各做横、纵两遍，再转回 RGB。`R` 为 0 时三个平面都不动。用滑动窗口实现，复杂度与半径无关。
   - 第 6 条那次 JPEG 往返（libjpeg-turbo 编码、解码）与第 23 条的单元级对照会检验这一步；JPEG 的 4:2:0 下采样与上采样方式向 libjpeg 的缺省靠（下采样取平均，上采样用三角插值），报告里写明所选的实现支不支持。
8. 模糊后拉伸到 `bg.w × bg.h`，Lanczos3（`:466-469`）。遗留在这一步前后各过了一次 JPEG，Rust 版省略这两次，写进报告。
9. **`bg_blur` 为 0（有意偏离）**：遗留写的是 `(this.outputOpt.bg_blur || 100)`，0 是假值，被当成 100。界面上滑块与输入框都允许填 0，用户选 0% 得到的仍是默认模糊，这是缺陷。Rust 版修正：`bg_blur` 为 0 时 `R` 为 0，亮度与色度都不模糊，但仍经过第 6 条的 3025 缩放与质量 50 的 JPEG。黄金语料的 `blur-0` 用例固定的是缺陷本身（它与 `default` 用例逐字节相同），Rust 版在这个用例的背景、合成、编码三层上必然与黄金不同，已登记在 `.work/rust-migration/parity-allowlist.json`。`blur-1` 用例（`R = 2`）才是可对照的小半径。

### 阴影遮罩（渲染进程的 `genMainImgShadow`）

10. 画布是 `floor(bg.w * rate) × floor(bg.h * rate)`。把背景图画进画布（`rate` 为 1 时原样）。
11. 非纯色背景时（`web/modules/image-tool/index.ts:35-58`）：算全图平均亮度 `(r + g + b) / 3` 的均值；按 `< 15`、`< 20`、`< 40` 三档选灰度 180、158、128，其余取 0；以 0.2 的透明度铺满整张画布。纯色背景时不加覆盖层。
12. 阴影：`shadow_show` 为真时模糊量 `blur = ceil(主图高 * rate) * (shadow || 6) / 100`，否则 0。以圆角矩形（位置、尺寸、圆角来自 T5 的 `mask_geometry`）为形状，画一个不带偏移的黑色阴影；浏览器的 `shadowBlur = blur` 对应高斯 `sigma = blur / 2`。随后把形状本身填成黑色。
13. 以同一个圆角矩形裁剪并清空内部，使照片区域透明。输出是非预乘 RGBA。
14. **遮罩的 alpha 实质上是二值的**（黄金语料实测：照片矩形内全 0，外部主体全 255；只有矩形边框线上约 0.004% 的像素是路径抗锯齿与清空边缘留下的中间值，`shadow-0` 的 `sony_a7m4_square` 共 455 个）。阴影与 0.2 的覆盖层不在 alpha 里，而是烙在外部像素的 RGB 里：外部像素等于「背景 × 覆盖层」再被阴影压暗，alpha 保持 255。合成时这层不透明像素会**完全盖住**背景图，所以成品里照片以外的背景全部来自遮罩这一层（背景图文件本身不参与合成）。Rust 版的遮罩要按同样的结构生成，对照脚本的遮罩 RGB 一层比的就是它。
15. **`shadow` 为 0 时的不一致（照搬）**：内容高度那一步用 `shadow || 0`（`electron/src/modules/image-tool/index.ts:604`），这里用 `shadow || 6`。阴影强度填 0 时主图上下不留阴影空间，但阴影仍按 6% 画出，被画布边缘裁掉。两处各自照搬，不要统一。黄金语料的 `shadow-0` 用例固定了这个行为（`sony_a7m4_square`：主图 `top` 只有 14 像素，遮罩模糊量 180）。
16. 大模糊量（sigma 可达上百像素）不要在原分辨率上直接做：先按比例缩小形状遮罩、模糊、再放大回原尺寸，缩放倍数在保证缩小后 sigma 不小于 4 的前提下取最大。浏览器自身在大 sigma 下也会降采样，精确逐位对齐不可能，目标是蓝图容差。
17. `rate` 小于 1 时，主进程会把遮罩 Lanczos3 放大到背景尺寸（`:521-528`），Rust 版同样放大。

### 合成与编码（`:347-428`）

18. 白色不透明画布 → 主图在 `(left, top)` → 遮罩居中 → 文字图层各自 `(left, top)`。全部是 source-over，8 位整数的舍入差异在容差内。
19. 编码为 JPEG 或 WebP。质量取 `quality`：正式输出是 `this.outputOpt.quality || 100`，预览固定 70（`:407`）。**JPEG 的色度采样恒为 4:2:0**，与质量无关：sharp 0.32.6 把 libvips 的自动采样关掉了，未指定时硬编码 `4:2:0`（`lib/constructor.js:270`），黄金 `default` 用例质量 100 的成品实测采样因子是 2×2、1×1、1×1。`jpeg-encoder` 要显式 `set_sampling_factor(SamplingFactor::F_2_2)`，它自己的缺省是质量 ≥ 90 用 4:4:4。
20. WebP 有损编码用**纯 Rust 的 `image-webp`**（0.2.5）：`WebPEncoder::set_params(EncoderParams { use_lossy: true, lossy_quality, .. })`（`lossy_quality` 是 0 到 100，缺省 95），ICC 与 EXIF 块用它的 `set_icc_profile`、`set_exif_metadata`。**这是用户的决定（2026-12-17）：能用纯 Rust 的都用纯 Rust**，所以不用绑定 libwebp 的 `webp` crate。它的有损编码器自述实现简单、压缩率不如 libwebp；编码层与黄金 WebP 成品（libvips 带的 libwebp 编的）的平均绝对差、文件大小之比如实写进报告。**达不到「编码器」那一层的标准（平均绝对差 ≤ 2）就停下报告，不要自行换成 C 实现**，由评审人转交用户裁决。
21. **证明质量参数真的生效**。整图像素差验不出质量设置（黄金语料实测：JPEG 质量 80 与 100 的成品，全分辨率平均绝对差只有 0.19），所以要单独证明：JPEG 解析输出文件里的量化表（DQT），断言同一张图在质量 80 与 100 下的量化表不同，且与质量 100 对应的标准表一致；WebP 断言质量 80 的文件明显小于质量 100 的文件，且解码后与原图的差更大。把数字写进报告。
22. 元数据。JPEG 输出要带上原图的 APP1 EXIF，并把 EXIF 里的方向改成 1、像素宽高改成成品尺寸（`ExifImageWidth`、`ExifImageHeight`）、`XResolution`/`YResolution` 改成原图密度（对应 `withMetadata({ density })`，`:273-277` 与 `:405`）。只改已存在的标签，缺失的不补。来源（评审人查清）：成品的 EXIF 是 libvips 合成时从主图层回拷的（主图的 lossless WebP 中间文件带着原图 EXIF），方向 1 是转正管线删掉方向标签后、保存时按缺省写回的。**ICC**：成品恒写一份 sRGB 配置，不是原图的，是 libvips 在 `withMetadata` 时附加的 lcms 生成的那份（`src/pipeline.cc:791-800`）。黄金输入都没有 ICC，成品里却有 6922 字节的 APP2 ICC，JPEG 与 WebP 成品逐字节相同。评审人把它抽出来放在 `.work/rust-migration/golden-meta/libvips-srgb.icc`（直接放在根下，不要建子目录：crate 里的对照测试把 `golden-meta/` 的一级子目录当成用例），Rust 版原样拷一份进 `crates/yiyin-core/assets/`（`include_bytes!`），JPEG 写成 APP2、WebP 写成 ICCP 块。XMP（APP1）与 IPTC（APP13）：遗留经 libvips 也会回拷，黄金语料的输入没有这两段、覆盖不到；做了就写明没验，没做列进已知缺口。PNG、WebP 输入的元数据保留先列为已知缺口，在报告里量化。

### 单元级对照：两处整图验不到的地方

整图像素差对下面两项不敏感，必须用单元级对照钉死。数据见 `.work/rust-migration/golden-meta/tolerance-calibration.json`（由 `tools/calibrate-tolerances.py` 生成）。

23. **模糊量**。`bg_blur` 不在几何转储里，而模糊量差一倍在整图上只造成 0.5 的平均绝对差（3000×3000 的夹具；1200×900 的小图上只有 0.05）。做法：集成测试里对同一张 3025×3025 的中间图，分别用你的盒式模糊和遗留自带的 ffmpeg（`node_modules/@ffmpeg-installer/` 下的二进制，版本 4.1.5，参数 `-vf boxblur=<R>:2`）各做一遍，逐像素比较亮度与两个色度平面。先跑一次带 `-v verbose` 的，把 ffmpeg 实际协商出的像素格式写进报告（评审人从源码推断是全范围的 `yuvj420p`，没有实测），Rust 侧按它来。半径取 2、20、100、200、300 各测一次；ffmpeg 二进制不存在时测试标为忽略并在报告里写明。容差：平均绝对差 ≤ 0.5，99 分位 ≤ 4。一维模糊本身照第 7 条复刻后应当逐像素相同，差值只该来自 JPEG 往返；数字全部进报告。
24. **缩放核**。Lanczos3 的实现差异会体现在遮罩 RGB 上。报告里对大图夹具（`nikon_z62_landscape`）给出 `rate` 小于 1 的用例（`main-rate-50`、`margin-15`）的遮罩 RGB 各块差的均值与 99 分位。

## 实际接口对照

评审人 2026-12-17 按当前源码核对的结果；T6c 落地后（同日 19:20）补了文字图层的三行；2026-12-18（T6c3 之后）又核了一遍，改了 CLI 的行号，补了 `rect_x`、`rect_y` 小数化的改动面与 `render_layer` 的 `&mut self`。

| 本任务要用到的东西 | 实际接口 | 说明 |
|---|---|---|
| `geom::layout` | `layout(image_width, image_height, options, &[TextLayer { w: u32, h: f64 }]) -> Layout`；`Layout { reset, bg, content_height, main: MainPlacement, texts: Vec<TextPlacement>, mask: MaskGeometry }` | T5 的模块，只读不改。遮罩几何也在返回值里（`Layout.mask`），不必另外调 `mask_geometry` |
| `geom::mask_geometry` | `mask_geometry(bg: BgSize, main_width: u32, main_height: u32, main_top: u32, options: &Options) -> MaskGeometry`，在 `crates/yiyin-core/src/geom/mask.rs` 第 35–100 行：模糊量在第 59–63 行，退回值在第 64–74 行，截断在第 93–94 行（`geom/mod.rs` 第 44–46 行的 `to_u32` 是 `value as u32`，直接截掉小数） | 本任务只把 `MaskGeometry.rect_x`、`rect_y` 改成 `f64`。改动面：定义在 `geom/types.rs` 第 94、96 行（连同第 83–84 行的文档），`geom/mask.rs` 第 93–94 行的截断、第 22 行的文档与第 31 行的 doctest；跟着改字面量的测试有 `tests/geometry_units.rs` 第 40–41、282、320、323、350 行，`tests/geometry_parity.rs` 第 183–184 行要去掉 `f64::from`。`canvas_width`、`canvas_height`、`rect_width`、`rect_height` 仍是 `u32`，不动 |
| CLI 输出遮罩几何 | `crates/yiyin-cli/src/main.rs` 第 192–231 行的 `layout_json`，`rectX`、`rectY` 在第 223、224 行 | 改成 `f64` 后输出不能变。serde_json 会把整值的 `f64` 打成 `582.0`，所以这两项是整值时要按整数输出（`compare-geometry.py` 按数值比，不受写法影响；`texts[].h` 现在就是 `95.0` 这种写法，不用动它） |
| `geom::bg_size`、`reset_size`、`content_height` | T5 的函数，签名见各自文件头 | 只读不改 |
| 配置里的选项 | 键名见 `golden-meta/<用例>/effective-config.json` 的 `options`：`bg_blur`、`bg_rate`、`main_img_w_rate`、`quality`、`radius`、`shadow`、`shadow_show`、`solid_bg`、`solid_color`、`text_margin`、`output_format`、`mini_top_bottom_margin`、`landscape`、`origin_wh_output` | T3 的模型；默认配置逐字节测试 `default_serialization_matches_js_number_and_key_order` 不能受影响 |
| `text::layers::build_layers_with_canvas` | `build_layers_with_canvas(config, exif, image_width, image_height, book, logo_path, logo_exists, read_logo) -> Result<Vec<(LayerGeometry, u32)>, Error>>`（`crates/yiyin-core/src/text/layers.rs` 第 96 行起）。`LayerGeometry { left: u32, top: u32, w: u32, h: f64, segments: Vec<TextSegment> }`；元组的第二项是这一层的画布高 | T6c 的接口，只读不改。`left`、`top` 就是遗留 `composite()` 里 `Math.round((bg.w − text.w) / 2)` 与自下而上累加出的 `top`（`electron/src/modules/image-tool/index.ts` 第 362–376 行），T5 的几何对照已经验过 |
| `text::raster::Rasterizer` | `Rasterizer::new(&book)`（`Rasterizer<'a>` 借着字体簿）；`render_layer(&mut self, &layer, canvas_height, read_logo: &dyn Fn(&str) -> Option<String>) -> Result<RasterImage, Error>`，要用 `mut` 的栅格化器调；`RasterImage { width: u32, height: u32, pixels: Vec<u8> }` 是非预乘的 RGBA8888、行主序，另有 `encode_png()` | 把一个文字图层画成透明底图。`read_logo` 收到图标段的文件名（`segment.src`，形如 `dji-b.svg`），返回 SVG 文本；图标目录是 `web/public/logo`。同一个 `Rasterizer` 跨图层复用字形缓存，一个任务只建一次。两个图标回调怎么接见 `crates/yiyin-cli/src/render_text.rs` |
| 文字图层怎样进 `render::composite` | 遗留把每个文字图层画成透明底 PNG（宽是图层的 `w`，高是画布高），经 sharp 的 `composite({ input, left, top })` 贴上去，**不缩放**（`index.ts` 第 364–367 行没有给 `width`、`height`）。Rust 侧：对 `build_layers_with_canvas` 的每个 `(layer, canvas_h)` 调 `render_layer`，得到的 RGBA 图按 src-over 贴到 `(layer.left, layer.top)`，尺寸就是 `(layer.width, layer.height)`；**不要拿 `layer.h` 当图高**，最后一层的 `h` 带着底部间距，比图高 | 贴图顺序照遗留：主图 → 遮罩（居中）→ 文字图层。文字图层自下而上排列、互不重叠。源图是非预乘的，合成前要预乘；libvips 的 over 模式是整数运算，8 位的舍入差在容差内 |
| `png` | 工作区已有 `png = "0.17"`（T6c 加的，在 `[workspace.dependencies]`）；`image` 0.25 内部另依赖 `png ^0.18` | 解码输入图与文字图层用 `image` 即可；直接用 `png` 时在 `crates/yiyin-core/Cargo.toml` 加 `png.workspace = true` |

## 对照

对照脚本由评审人提供，已自检过：

```
uv run --with pillow --with numpy python3 .work/rust-migration/tools/compare-render-steps.py <黄金用例目录> <夹具名> <Rust 输出目录> [--encode <Rust 编码成品>] [--json 输出路径]
```

你对这些用例各跑两张夹具（一张 `sony_a7m4_square`，一张 `dji_fc3582_small_dark3`）：`default`、`solid-white`、`solid-dark`、`blur-1`、`blur-50`、`blur-150`、`radius-off`、`radius-25`、`shadow-off`、`shadow-0`、`shadow-20`、`combo-a`、`combo-b`。`blur-0` 是有意偏离，不在对照之列。

通过标准（蓝图 §4.3）：

| 层 | 标准 |
|---|---|
| 转正后的主图 | 与黄金成品对应矩形逐像素比，平均绝对差 ≤ 1.0，99 分位 ≤ 4 |
| 纯色背景 | 成品四角 16×16 的块与期望色的平均绝对差 ≤ 1，黄金与 Rust 两侧都要满足 |
| 模糊背景 | 经遮罩 RGB 一层评：照片矩形之外缩到 1/32，各块差的均值 ≤ 6、99 分位 ≤ 12 |
| 遮罩 alpha | 缩到 1/8 后平均绝对差 ≤ 6 |
| 合成结果 | 缩到 1/8 后平均绝对差 ≤ 6 |
| 成品 EXIF | 厂商、机型、拍摄时间与原图一致；方向为 1；密度等于原图 |
| 编码器 | 同一张图与黄金成品比，平均绝对差 ≤ 2 |

这些容差是起点。你的实测数字出来后由评审人校准：校准的依据是黄金语料自身的配置差异表（`tolerance-calibration.json`），容差要小于「配置取值不同」造成的差异。如果正确实现也过不了某一层，把数字和定位写进报告，不要为了过线去改遗留行为的复刻。

## 硬约束

1. 只改 `crates/` 下的文件、`Cargo.lock`、根 `Cargo.toml` 的 `[workspace.dependencies]`（只加第 2 条允许的依赖行）与 `.work/rust-migration/tasks/T7/` 下的报告。不改遗留文件，不改 `.work/` 下的其它文件（对照脚本有问题写进报告，由评审人修）。
2. 新增依赖限（版本是评审人 2026-12-17 在 crates.io 与 docs.rs 上核实的，写进根 `Cargo.toml` 的 `[workspace.dependencies]`）：
   - `image`（0.25，`default-features = false`，只开 `jpeg`、`png`、`webp`）：只用来**解码**，`ImageDecoder::icc_profile` 取嵌入的 ICC。它不可选地依赖 `moxcms ^0.8` 与 `png ^0.18`，后者会和 T6c 带进来的 `png 0.17` 并存，不要再直接依赖 `png 0.18`。它自带的 JPEG 编码器色度采样固定 4:4:4、不可调，不要拿它编码。
   - `jpeg-encoder`（0.7，纯 Rust）：质量、量化表、色度采样都能设。
   - `csscolorparser`（0.9）：`Color { r, g, b, a }` 四个分量都是 `f32`，`a` 在 0 到 1 之间。
   - `moxcms`（用 `0.8`，与 `image` 依赖的版本对齐，免得依赖树里两份）：纯 Rust。入口以你用的版本的源码签名为准，0.9.3 是这样（它 README 里的示例是过时的）：`ColorProfile::new_from_slice(&icc)`、`ColorProfile::new_srgb()`、`src.create_transform_8bit(Layout::Rgb, &dst, Layout::Rgb, TransformOptions::default())`，再对返回的执行器调 `transform(&src, &mut dst)`。
   - `little_exif`（0.6，纯 Rust）：像素尺寸的标签名是 `ExifImageWidth`、`ExifImageHeight`。
   - `image-webp`（0.2.5，纯 Rust；`image` 已经依赖它，要直接调用编码器就把它列进依赖，版本范围要与 `image` 的 `^0.2.0` 对上）。
   - `rayon`（1.12）。
   **不要引入任何绑定 C 库的 crate**（用户 2026-12-17 的决定：能用纯 Rust 的都用纯 Rust）。哪一步纯 Rust 的实现有明显缺陷、达不到标准，就停下写进报告，由评审人转交用户裁决。
   解码器与编码器和遗留（libvips 带的 libjpeg-turbo、libwebp）不是同一份实现时，像素通常有 ±1 量级的差，报告里要把你选的版本与实测差写清楚。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
4. 行级并行可以用 `rayon`，结果必须与串行一致。
5. 不要执行任何 git 提交或推送。

## 验收清单

1. 自测用例的各层数字都进了报告，并达到通过标准，或差距已定位到具体环节。
2. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
3. `proptest` 覆盖：方向 1 到 8 的转正对宽高与像素的约定（自造小图验证）；盒式模糊半径 0 时恒等；合成顺序对全透明与全不透明图层的两个极端；遮罩坐标的退回值（偏移为 0 且模糊量带小数时 `rect_x`、`rect_y` 保留小数，偏移不为 0 时等于偏移量）。
4. T5 的几何对照测试、T3 的默认配置逐字节输出、T6a 与 T6b 的对照测试照旧通过（加 `rect_x`、`rect_y` 的小数化不能动它们的输出）。
5. 本任务模块的分支覆盖率 ≥ 95%。
6. 报告写明 WebP 有损编码的实测差与文件大小（第 20 条）、元数据保留的覆盖面与缺口、质量参数生效的证明（第 21 条）、模糊量对照的数字与 ffmpeg 协商出的像素格式（第 23 条）、解码器与编码器的选型（版本、与黄金成品的实测差）、JPEG 的下采样与上采样用的是哪套实现。
7. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T7/omp-report.md`：模块清单；每条行为规格的实现位置；各用例各层的数字表；选型结论；遗留代码里可疑但照搬的地方；没做的事。
