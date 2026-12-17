# 跨平台文字栈方案：Skia

日期：2026-12-18。起因：用户看完纯 Rust 文字栈方案（`pure-rust-text-proposal.md`）后答复「可以放弃纯 rust，但是不能只在 mac 上成立。有跨平台成立的方案吗？」。本文回答三件事：有哪几条跨平台的路、Skia 在 macOS 上对黄金能对到什么程度（全部带实测数字）、建议怎么做。

## 1. 结论

**有，而且比纯 Rust 更好的那条路是 Skia。** Skia 是 Chromium 自己的渲染引擎，Windows、macOS、Linux 都有，Rust 侧的绑定是 `skia-safe`（MIT，Skia 本体 BSD-3）。实测（Skia m144，经 skia-python）：

- 九个带文字的用例里 63 层不含合成粗体的文字图层，交给 Skia 直接画，**RGBA 四个通道全部逐像素相同**（含黄色斜体、红色大字、混合层的文字部分）；
- 32 层含合成粗体的图层还不相同：36 像素以上的 24 层交并比最低 0.9808、平均差最大 1.08，36 像素以下的 8 层最低 0.9582、平均差最大 2.03。原因已从 Skia m112 的源码看清，照它的流程在 Skia 的零件上仿制后，在 m116 上是 24 层里 1 层全同、交并比中位 1.0000、平均差不超过 0.13；m144 上剩下的差来自 Skia 自己的路径光栅化在 m116 到 m144 之间的变化。

作为对照：现在的 Rust 实现（T6c3）常规文字 168 层逐像素全同（走 CoreGraphics），合成粗体 15 层交并比最低 0.9499、平均差最大 6.90；纯 Rust 候选模型常规文字交并比最低 0.9331、中位 0.9626，做不到逐像素相同。

## 2. 三条跨平台的路

| 方案 | 组成 | 对 macOS 上的黄金 | Windows / Linux | 代价 |
|---|---|---|---|---|
| 纯 Rust | fontdb + rustybuzz + zeno/skrifa + 手调的加粗模型 | 阈值：常规文字交并比 0.9331 到 0.9816 | 三平台输出完全相同，但与各平台的原生文字渲染都不同 | 多两次派遣做拟合；加粗模型是拟合，换字体可能要重量 |
| **Skia** | Skia 出字形掩码与轮廓（各平台自己的字体后端）+ 已验证的 Rust 整形 | 常规文字逐像素相同；合成粗体 0.958 到 0.99 | Windows 走 DirectWrite、Linux 走 FreeType + FontConfig，与 Electron 在该平台是同一套引擎与后端 | 引入 C++ 依赖；合成粗体要照 m112 的流程自己拼；包体与构建耗时未测 |
| FreeType | freetype-rs + rustybuzz + fontdb | 与纯路径填充相当（约 0.91，没有量），因为 FreeType 没有 CoreGraphics 的字体平滑 | 三平台一致，与原生都不同 | 没有比纯 Rust 强的地方，不推荐 |

「跨平台成立」有两种口径，要先说清楚，因为它们只能选一个：

1. **与各平台上的 Electron 一致**：输出随平台变，就像遗留应用自己在 Windows 上和 macOS 上输出本来就不同。Skia 用各平台原生的字体后端就是这个口径。
2. **各平台输出完全相同**：纯 Rust 是这个口径；Skia 也能做（`skia-bindings` 有 `freetype-alongside-native` 特性，三平台都用 FreeType 后端，字体文件由自己找到后交给它），但那样在 macOS 上就放弃了逐像素相同。

## 3. 实测

工具（都在 `runs/t6p-prep/`，从仓库根用 `uv run --with uharfbuzz --with fonttools --with numpy --with skia-python --with pillow python3 <脚本>` 跑）：

- `skia-parity.py`：字形位置沿用 `tools/text-raster-fit.py`（也就是参考模型的整形与累加层级），透明画布、按每段的颜色直接画、基线取整。开关是字形边缘（灰度 `aa` / 子像素 `lcd`）与合成粗体的画法（Skia 自带 `skia` / 画笔描边 `stroke112` / 不加粗）。
- `skia-bold112.py`：照 Skia m112 的流程仿制合成粗体（见 §4），比较 alpha。`--ratio m112|m144` 选线宽系数。
- `skia-bold112-debug.py`：排查用，对着墨范围与像素和。

九个用例（`default`、四个字体用例、`temp-italic-color`、`temp-center`、`field-sign-custom`、`field-iso-red-big`），含图标段的层只比图标矩形以外的像素：

| 画法 | Skia 版本 | 常规文字 63 层 | 合成粗体 36 像素以上 24 层 | 合成粗体 36 像素以下 8 层 |
|---|---|---|---|---|
| Skia 直接画，灰度边缘，Skia 自带合成粗体 | m144 | RGBA 全同 63 | 交并比 0.9638 / 中位 0.9859，平均差 3.92 | 0.9253 / 0.9505，平均差 7.61 |
| 同上，子像素边缘 | m144 | RGBA 全同 63 | 0.9808 / 0.9918，平均差 1.08 | 0.9599 / 0.9737，平均差 1.99 |
| 同上，子像素边缘，画笔描边（m112 线宽） | m144 | RGBA 全同 63 | 0.9808 / 0.9918，平均差 1.08 | 0.9602 / 0.9737，平均差 1.94 |
| 照 m112 流程仿制（alpha） | m144 | 全同 63 | 0.9808 / 0.9918，平均差 1.08，差 1 的像素占 1.9% | 0.9582 / 0.9737，平均差 2.03 |
| 照 m112 流程仿制（alpha） | **m116** | 全同 63 | **1 层全同**，0.9964 / **1.0000**，平均差 0.13，差 1 的像素占 0.04% | 0.9936 / 1.0000，平均差 0.33 |

所有合成粗体的画法里，两侧都不透明的像素上 RGB 最大差都是 0。

另外两条事实：

- `tools/text-raster-fit.py --case all`（40 个用例 184 个纯文字图层）：Skia 缺省 hinting 时 alpha 逐像素全同 168/184，正是 PingFang 常规文字那 168 层；hinting 设成「不做」时 0/184、交并比中位 0.9324。也就是 CoreGraphics 的字体平滑由 hinting 开关控制，关掉就是纯路径填充的水平。
- `text-raster-fit.py` 里有一处错：skia-python 的 `toarray()` 出的就是 RGBA，它按 BGRA 又换了一次通道顺序。灰度颜色看不出（交换后相同），黄色与红色的文字才露馅（`skia-parity.py` 第一版因此报 8 层 RGB 全错）。只影响那个脚本的 RGB 数字，它历来只按 alpha 打分。

## 4. 合成粗体为什么对不上，以及怎么对上

m112 的 `SkScalerContext.cpp`：

1. `MakeRecAndEffects`（第 1051–1084 行）：`font.isEmbolden()` 时把画笔改成「描边加填充」，线宽 = 字号 × 系数（9 像素以下 1/24，36 像素以上 1/32，中间线性），斜接连接、斜接限 4；这是通过 `fFrameWidth` 传给字形上下文的。
2. `internalGetPath`（第 746–797 行）：字形路径先按亚像素相位平移，再描边（`SkStrokeRec::applyToPath`，分辨率比例 1），所以合成粗体的轮廓就是 CoreText 的路径加一圈描边，合成斜体的错切在描边之前（T6c3 定案的那条）。
3. `getImage`（第 586–603 行）→ `GenerateImageFromPath`（第 463–557 行）：A8 且带「从 LCD 生成」标记时，路径按横向 4 倍的分辨率光栅化（`dstW = 4 × srcW − 8`，矩阵 `x' = 4x − 4(left + 1)`、`y' = y − top`），再由 `pack4xHToMask`（第 297–415 行）做横向 FIR 滤波得到 r、g、b，A8 取 `(r + g + b) / 3`，然后套源色的亮度表 `fG`。
4. 「从 LCD 生成」标记在 `MakeRecAndEffects` 第 1088–1099 行：请求的是子像素边缘、而表面做不了 LCD（透明画布的像素几何是未知）时降级而来。

所以 Chromium 的合成粗体掩码带着横向的 LCD 加粗，这与常规文字里 CoreGraphics 的加粗是同一类现象。现在的 Rust 实现（tiny-skia 描边后 4 倍面积下采样）与 Skia 现成的开关都没有这一步，这是 T6c 合成粗体一直在 0.95 上下的根因。

`skia-bold112.py` 照上面四步做：路径与描边用 Skia 的（`Font.getPath`、`Paint.getFillPath`），4 倍横向的光栅化用 Skia 的 A8 表面，FIR、取平均、套表在 numpy 里按源码逐位复刻。在 m116 上几乎全同，说明流程理解是对的；m144 上差 1.9% 的像素各差 1，另有少数像素差得多，是 Skia 的路径光栅化在两个版本间变了（常规文字不经它，所以不受影响）。`skia-safe 0.159.0` 跟的是 Skia m159.1，合成粗体大概率和 m144 一个水平，要在 Rust 探针里实测。

## 5. `skia-safe` 的事实（2026-12-18 在 crates.io 与仓库的 README、Cargo.toml 上核实）

- 版本 0.159.0（2026-12-13），MIT；`skia-bindings` 同版本，跟 Skia m159.1。
- 预编译二进制：`binary-cache` 特性（缺省开）从 GitHub 的 `rust-skia/skia-binaries` 下载。覆盖 macOS x86_64 与 arm64、Windows MSVC x86_64 与 arm64、Linux（glibc ≥ 2.31）x86_64 与 arm64，另有 Android、iOS、wasm。
- 构建要求：即便用预编译二进制，构建脚本也要跑 bindgen，机器上得有 LLVM 的 libclang。源码构建（`FORCE_SKIA_BUILD=1`）要 LLVM、Python 3、Ninja；macOS 要 Xcode 命令行工具。
- 特性：缺省是 `binary-cache`、`embed-icudtl`、`pdf`、`jpeg`。`textlayout`（SkParagraph，带 HarfBuzz 与 ICU）不是缺省的，本方案用不着：字体枚举与回退的 `FontMgr` 在 crate 根上（`skia_safe::FontMgr`，`font_mgr` 模块），不依赖 `textlayout`。
- 我们自己的 crate 仍可以写 `#![forbid(unsafe_code)]`，unsafe 都在 `skia-safe` 里。
- 许可证：Skia 是 BSD-3，与仓库的 GPL-3.0-only 相容。

没核实的：构建耗时与包体（omp 的 T1c 在飞，不能跑 cargo；结束后用一个最小探针量）、`FontMgr` 在三个平台上 `match_family_style_character` 的具体行为。

## 6. 建议的做法：T6s（Skia 字形引擎）

替换 `yiyin-platform` 里出掩码与取轮廓的那一半，字体簿、整形、分段、排版（T6a、T6b，已验证 537 对宽度与 1737 段几何）不动。

- **常规文字**：把整形得到的字形号与位置组成 `TextBlob`，按每段的颜色直接画到 Skia 的 CPU 表面上，Blink 在 macOS 上的字体设置是：亚像素定位开、hinting 缺省（kNormal）、边缘灰度抗锯齿、合成斜体 `skewX`。合成粗体与合成斜体的标记也通过 `Font` 的 `set_embolden` / `set_skew_x` 传进去——合成粗体的掩码另走下面一条。
- **合成粗体**：照 §4 的四步，用 Skia 的路径、描边、4 倍横向 A8 表面，FIR 与取平均在 Rust 里复刻（约 40 行），亮度表与 src-over 合成沿用 T6c 已有的 `gamma.rs` 与 `canvas.rs`；线宽用 m112 的插值（`bold_stroke_ratio` 已有）。描边在错切之后（T6c3 定案，`bold_italic_expansion_matches_electron_probe` 的 10 行期望值是验收）。
- **字形来源**：内置字体从文件数据建 `Typeface`（跨平台）。macOS 的 PingFang 照 Q14 的做法从 `PingFang.ttc` 按描述符建，避开按名字激活的 2 秒等待；Windows、Linux 的系统字体由 Skia 的 `FontMgr`（DirectWrite、FontConfig）按族名取。
- **字体表与发现**：测量要的 `hmtx`、`cmap`、GSUB 等表，macOS 上现在经 CoreText 取，改成直接读字体文件（纯 Rust 方案里调研过的 fontdb 加 FontServices 补扫），三平台一致。
- **缺字回退**：macOS 保持已验证的做法；Windows、Linux 用 `FontMgr::match_family_style_character`，各平台单独验证。
- **图层输出**：`RasterImage` 改成交付预乘的 BGRA（Skia 表面的原生格式），T7 的合成直接用；对照用的 `render-text` 按 Skia 的反预乘表导出非预乘 PNG，与黄金逐字节比。
- **图标**：resvg 不变（153 层交并比最低 0.9879，39 层全同）。Skia 的 SVG 模块（`svg` 特性）能不能更贴近可以另做探针，不在本任务里。

验收：

1. 九个用例 95 层：常规文字（含混合层的文字区）RGBA 逐像素全同；合成粗体 32 层交并比 ≥ 0.98、平均差 ≤ 2.0（m144 上量到的水平；实测更好就往上收）；图标照旧。
2. `measure_matches_golden` 537 对与 `text_geometry_parity` 205/353/1737 不变。
3. 合成粗体与合成斜体：`bold_italic_expansion_matches_electron_probe` 照旧通过。
4. 工程门槛七项、`#![forbid(unsafe_code)]`、分支覆盖 ≥ 95%；报告里写明构建耗时、`target` 体积、二进制体积（与不带 Skia 时对比）。
5. 评审通过后把 Rust 的输出冻结成 `golden-rust/`（带 sha256 清单），之后的改动必须逐字节相同。

## 7. 与纯 Rust 方案的对比

| | Skia | 纯 Rust |
|---|---|---|
| 常规文字对黄金 | 逐像素相同 | 交并比 0.9331 到 0.9816，手调系数 |
| 合成粗体对黄金 | 0.958 到 0.996（随 Skia 版本） | 0.9499（现有），加粗模型没有为合成粗体拟合过 |
| 工作量 | 一次派遣（替换掩码与轮廓的来源，合成粗体拼 m112 流程） | 两次派遣（字体发现与回退、光栅器与拟合），各预计一到两轮评审 |
| Windows / Linux | 与 Electron 同引擎、同平台后端 | 三平台完全相同，但与原生都不同 |
| 依赖 | C++（预编译二进制三平台都有；构建要 libclang） | 无 |
| 要自己维护的逆向知识 | 合成粗体的流程（已从源码看清，约 40 行） | 加粗模型、亮度公式、FIR、回退级联，都是拟合 |
| 验收 | 常规文字精确；合成粗体阈值加自回归冻结 | 全部阈值加自回归冻结 |

## 8. 需要用户裁决

1. **走不走 Skia**（建议走）。
2. **跨平台取哪种口径**：与各平台上的 Electron 一致（Skia 用各平台原生字体后端，建议），还是各平台输出完全相同（Skia 统一用 FreeType 后端，或回到纯 Rust）。
3. **任务顺序**是否改成 T1c → T6s → T7 → T8（T6s 取代原方案的 T6p-1、T6p-2）。T1c 不受影响，在飞。

Windows 与 Linux 上没有黄金语料，现在的黄金是在这台 Mac 上用 Electron 24.8.8 录的。要在那两个平台上验证「与 Electron 一致」，得在那两个系统上用遗留的批量 harness 各录一套黄金（`scripts/legacy-batch/`，跑法见 T0 的任务书），这件事需要用户在那两台机器上跑或授权我远程跑。
