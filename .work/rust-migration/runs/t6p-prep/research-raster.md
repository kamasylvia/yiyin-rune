# 纯 Rust 字形掩码保真度调研报告(纵向 hinting 与解析抗锯齿光栅器)

日期:2026-12-17。范围:只读调研(本地 cargo registry 源码 + crates.io/GitHub/docs.rs 网络资料),未运行任何构建。
背景:yiyin 从 Electron 迁纯 Rust,硬约束为「不绑定 C 库、不调用系统框架」。黄金图来自 Chromium 112 + Skia/CoreGraphics 路线;已量得 PingFang SC(CID-keyed CFF,位于 .ttc)常规文字 CG 路线逐像素全同,纯 Rust 无 hint 轮廓填充对合成粗体图层 IoU 0.69–0.936(CoreText hinted 路线 0.925–0.987),字号 12–40 px,亚像素横向定位 + 纵向 hint + 灰度 AA(Skia 对 CG 的 RGB 覆盖做 `(c*c+128)/255` 线性化再取亮度 `(54r+183g+19b)>>8`)。

---

## 一、逐项结论

### 1. fontations 的 hinting 能力:不存在独立的 `hinting` crate,实现内嵌在 skrifa / read-fonts 里

- crates.io 上不存在名为 `hinting` 的 crate(API 查询 NOT-FOUND);github.com/googlefonts/fontations 仓库根目录也没有 `hinting` 目录(成员为 read-fonts、skrifa、font-types、font-codegen、fauntlet、skera、incremental-font-transfer 等)。hinting 实现分布在:
  - `skrifa/src/outline/hint.rs`——公共 API(`HintingInstance` / `HintingOptions` / `Engine` / `Target` / `SmoothMode`);
  - `skrifa/src/outline/glyf/hint/`——完整的 TrueType 字节码解释器(engine、graphics state、execution zones、value_stack、round、definition,即 FreeType `ttinterp` 的 Rust 移植);本机 registry 中 skrifa-0.44.0 与 skrifa-0.40.0 均含此目录;
  - `skrifa/src/outline/autohint/`——运行时自动 hinting(FreeType autofit 逐行移植,注释逐条引用 `afhints.c`、`aflatin.h`、`afcjk.h`、`afloader.c`;`QuirksMode::Jit` 匹配 FreeType、`QuirksMode::Aot` 匹配 ttfautohint;含 `ScriptClass::Cjk`,metrics 中明确「CJK doesn't hint advances」);
  - `read-fonts/src/ps/`(0.41)——PostScript 侧:`ps/hinting.rs` 定义 `Blues` / `StemSnaps` / `HintingParams`(引用 FreeType `psaux/psblues.h`),`ps/cff/` 含 CID(`Ros`、`FDSelect` 格式 0/3、fd_array)、CFF2 + blend、seac 支持。
- 版本与许可证:skrifa 最新 0.50.0(2026-11-10),read-fonts 最新 0.47.0(2026-11-10),均为 MIT OR Apache-2.0(crates.io API)。本机 registry 有 skrifa 0.40.0(2026-01-07,已含 `outline/cff/hint.rs`,即 CFF stem/blues hint)与 0.44.0(2026-07-04,完整形态);read-fonts 0.37.0(2026-01-07)尚无 `ps` 目录,`ps` 模块首次提交 2026-03-31,首发于 read-fonts 0.39.0(2026-04-03)。TrueType hinting 公共代码最早提交 2024-04-02,autohint 目录最早提交 2024-07-03(GitHub commits API)。
- 成熟度:高。Chrome 已把 skrifa 作为 FreeType 替代在生产环境用于 Android/Linux 字体渲染(约 Chrome 133 起灰度),官方声明「与 FreeType 逐字形对拍」(Chrome 官方博客 Memory safety for web fonts;Phoronix 报道;chromestatus FontationsFontBackend;crates.io skrifa 页面文案)。fontations 还自带对拍工具 `fauntlet`(比较 skrifa 与 FreeType 的轮廓与 advance,文档写明三类「正规化」差异的来源)。fontations issue #1407(2025-03)明确目前不支持 stem darkening——这是当前已知的最大功能缺口(见第 5 节)。
- 只做纵向 + 亚像素定位:支持,而且有两个独立旋钮(`skrifa-0.44.0/src/outline/hint.rs:92-181`):
  - `SmoothMode::Light`——对应 FreeType `FT_LOAD_TARGET_LIGHT`(自 FreeType 2.7 起等价于 `FT_LOAD_TARGET_NORMAL`,即轻量网格拟合);
  - `Target::Smooth { preserve_linear_metrics: true }`——「阻止水平方向的调整并保持字间距」,**FreeType 没有对应设置**(FreeType 恒为禁用),这是 skrifa 自己加的显式纵向-only 开关,正好匹配 Chromium 的「x 不 hint、y hint」需求;
  - `symmetric_rendering` 控制 TrueType `GETINFO` 的 ClearType 对称渲染位(对解析面积光栅器应设 false 以免字体把横笔加宽,见其文档与 fontations issue #1080)。
- skrifa 用法(哪个 API、哪个版本起):`HintingInstance::new(outlines, size, coords, target)` → `OutlineGlyphCollection` / `OutlineGlyph::draw(DrawSettings::hinted(&instance, is_pedantic), pen)`;`Engine::AutoFallback` 按 FreeType 规则选引擎(CFF 恒走 PS 解释器;TrueType 当 `fpgm`/`prep` 非空走字节码,否则 autohint;`skrifa-0.44.0/src/outline/hint.rs:36-79`)。swash 就是这样用的(见第 2 项)。docs.rs 证实 skrifa 0.30.0(2025-03-29)已公开 `HintingInstance`/`Engine`/`Target`/`SmoothMode`/`GlyphStyles` 全套 API;TrueType 解释器与 autohint 更早(2024 年内)即已存在。

### 2. 各库 hinting / CFF / 纯度逐个核实

判定纯 Rust 的标准:依赖树无 `*-sys`、无 `cc` 构建脚本、无 `bindgen`(经 /tmp scratch 工程 `cargo tree --target all` 实测,树文件存 /tmp/deptree/tree.txt)。

- **skrifa(+read-fonts)**:三种 hint 全有——TrueType 字节码解释器、CFF(Type 2)hstem/vstem + blues 执行(`outline/cff/hint.rs` 的 stem/counter zones 与 `psblues.h` 对应)、以及给「无 hint 轮廓」用的 autohinter(含 CJK 脚本类)。纯 Rust(依赖仅 bytemuck、core_maths、read-fonts)。详见第 1 项。
- **swash 0.2.10/0.2.11(Apache-2.0 OR MIT,dfrg/swash,890 stars,2026-12-14 更新)**:光栅化走 zeno,hinting 转发给 `skrifa::outline::HintingInstance`。**`scale::Hinting` 枚举从未存在过**:查 v0.1.5、v0.1.9、v0.2.0 三个 tag 的 `src/scale/mod.rs` 源码均无该枚举,docs.rs/swash/0.2.0 的 enum.Hinting 页面 404。真实 API 一直是 `ScalerBuilder::hint(bool)`;v0.1.5(早期)时代这个布尔只是被存下来传进自研的 cff/glyf scaler,而那两个文件里 grep 不到任何 hint/stem/blue 逻辑——即多年的**空壳参数**;从 0.1.19 起接 skrifa,`hinting_cache.rs` 里硬编码 `HintingMode::Smooth { lcd_subpixel: None, preserve_linear_metrics: false }`,API 不暴露模式选择(要 Light/纵向-only 得直接用 skrifa)。作者为 Chad Brokaw(GitHub dfrg)——**不是**「Chaos/yisibl」,任务里的这一猜测有误。
- **zeno 0.3.3(Apache-2.0 OR MIT,dfrg/zeno)**:纯光栅器,不做 hinting。核心是单元(cell)化解析面积覆盖:`raster.rs` 中 `coverage() >> PIXEL_BITS*2+1-8`、`area += (fy2-fy1)*(fx1+fx2)`、`PIXEL_BITS = 8`(820 行)——即 256 级解析覆盖率,与 FreeType gray / font-rs / libart 同族。**「flex / hyper-flexbox」在 zeno 0.3.3 源码、README 和公开网络上都查不到**,应属记忆偏差;README 只说「256x anti-aliased rasterization」「high performance」,无基准数字。
- **cosmic-text 0.19.0(MIT OR Apache-2.0,pop-os/cosmic-text)**:排版库。shaping 用 harfrust(HarfBuzz 的纯 Rust port),字形光栅化经 swash(`src/swash.rs` 中 `.hint(!flags.contains(CacheKeyFlags::DISABLE_HINTING))`,默认开 hint),底层即 skrifa hinting + zeno。依赖树纯 Rust。
- **parley 0.14 / fontique 0.14(Apache-2.0 OR MIT,linebender/parley)**:只做布局与字体枚举/回退,**不做字形光栅化**。注意 fontique 的 `system` feature 在 macOS 用 `objc2-core-text`、Linux 用 `yeslogic-fontconfig-sys`、Windows 用 DirectWrite(`windows` crate)——枚举系统字体时绑系统框架;自带字体文件(本项目的场景)则可以绕开 system 后端。
- **ttf-parser 0.25.1(MIT OR Apache-2.0,harfbuzz/ttf-parser,2024-11-29)**:纯解析库,不执行任何 hinting、不光栅化。CFF 支持完整:CID(`CIDMetadata`、fd_array、fd_select、CID 本地 subr,`cff1.rs:325-331, 489-491, 802+`)、seac(`cff1.rs:506-542` 的 endchar 处理)、CFF2(`cff2.rs`)。
- **truetype 0.57 / opentype 0.51(bodoni,Apache-2.0 OR MIT)**:表级解析库,不做 hinting/光栅化(按其仓库定位)。
- **cff 0.5.0(glyph-rs/cff,Apache-2.0)**:CFF 解析器,2019 年后未再更新(v0.5.0,2019-01-02);无 hinting。
- **fontdue 0.9.5(MIT OR Apache-2.0 OR Zlib,mooman219/fontdue)**:font-rs 的生产化分支,无 hinting(README 未声明 hinting;实现为无 hint 轮廓 + 面积光栅);依赖 ttf-parser + hashbrown,纯 Rust。vger 就用它出字形掩码。
- **ab_glyph 0.2.33(Apache-2.0,alexheretic/ab-glyph)**:无 hinting;其 `ab_glyph_rasterizer` 自述「zero dependency coverage rasterization」。纯 Rust。
- **rusttype 0.9.3(2022 年后停更)**:无 hinting。
- **font-rs 0.1.3(google/font-rs,2018)**:面积累积光栅器的原型(libart 式,README 自述与 FreeType 对比性能「extremely promising」),无 hinting。注意其可选 SIMD 累加模块是 C SSE3 intrinsics——按本项目标准不算纯,但 zeno/fontdue 已是它的纯 Rust 后继。
- **font-kit 0.14.3(servo)**:macOS 依赖 `core-text 20.1.0` + `core-graphics` + `core-foundation` 绑定(cargo tree 实测),Linux 走 FreeType 绑定。绑系统框架,不符合本项目约束。其 wiki FAQ 也解释过当年为什么必须包 FreeType(「matching Linux system rendering required the C FreeType autohinter」)——这段历史现在被 skrifa 改写了。
- **gpui 0.2.2(zed-industries/zed,Apache-2.0)**:macOS 文字路径直接依赖 `core-text`(Cargo.toml 的 target-specific dependencies),Linux 用 cosmic-text + zed-font-kit。macOS 侧是系统框架绑定,不符合约束。
- **servo/webrender**:字形光栅化按平台走 FreeType/CoreText 绑定(wr 的 glyph_rasterizer 平台后端)。本次两次抓取 servo/webrender 仓库相关文件路径均 404/搜索无结果(仓库结构调整),此条置信度中等,但与其多年公开源码结构一致。servo 孵化的 pathfinder 见下。
- **pathfinder(servo/pathfinder)**:GPU 光栅izer(compute/shader),未归档(2026-11-23 有推送)。纯 Rust,但产出走 GPU 管线,不适合作逐字节 CPU 掩码对齐的路线。
- **wgpu_text 30.0.1 / glyphon 0.12**:分别基于 glyph_brush + ab_glyph、cosmic-text,配 wgpu 做 GPU glyph atlas;无 hinting;依赖树里的 `*-sys` 全部来自 wgpu 家族的平台 FFI(windows-sys、wayland-sys、jni-sys 等),没有字体相关的 C 库绑定。
- **vger 0.4.0(MIT,audulus/vger-rs)**:GPU SDF + 反向 Loop-Blinn 片元着色路径填充;文字掩码在 CPU 侧由 fontdue 出(无 hinting)。
- **nalgene**:crates.io 无此 crate(NOT-FOUND),也没查到相关项目——如实记「没查到」。
- **pathkit 5.1.0(kiki-kanri/rs-pathkit,MIT)**:是 pathlib 风格的**文件系统**路径库,与 2D 路径/字形光栅化无关——排除。

### 3. FreeType auto-hinter / Adobe CFF 引擎的 Rust 移植

- **存在,而且已经落地两处**:
  1. **skrifa 的 autohint**:就是 FreeType autofit(light 模式对应 `SmoothMode::Light`;JIT 模式注释逐行对齐 `afloader.c`/`afhints.c`/`aflatin.h`,并有完整的 `afcjk` 对应物:`ScriptClass::Cjk`、CJKV ideographs Unicode 区段、`afcjk.h` 各常量引用)。许可证 MIT OR Apache-2.0——是重新实现而非代码拷贝,不携带 FTL/GPL 义务。
  2. **fontdone(appunni-m/fontdone,v2.14.3,2026-10,FTL 许可)**:自称 FreeType 兼容 API 的 Rust 实现,版本号跟随 FreeType,源码树里有 `src/autohint/{latin,cjk,blue_strings,loader,...}`——是把 FreeType(含 autofit)移植过来的项目,许可证直接用 **FreeType License(FTL)**。FTL 是宽松许可(带署名条款),FSF 认定其与 GPL-2/GPL-3 兼容;FreeType 本体为 FTL / GPLv2-or-later 双许可(https://www.freetype.org/license.html)。用在 GPL-3.0 项目里许可证上可行,但它不是 MIT/Apache 且项目较新、生态小,需评估成熟度。
- **Adobe CFF 引擎**:没有查到独立的 Rust 移植项目。同一能力域由 skrifa 的 CFF hinting(psaux/psblues/pshints 对应物)覆盖;Chrome 用 skrifa 替换 FreeType 也覆盖了 CFF 引擎场景。「没查到独立移植」如实记录。

### 4. 接近解析面积覆盖率的光栅器

- **zeno 0.3.3**:解析面积法,8 bit(256 级)覆盖率(源码见第 2 项)。与黄金图所代表的「解析覆盖」语义最接近;swash/cosmic-text 生产环境在用。zeno 无公开基准数字(README 只称 high performance);参考其原型 font-rs 的 README:与 FreeType/freetype-go 对比「extremely promising performance」。12–40 px 字号下,每行累计面积的代价很小。
- **tiny-skia 0.11.4(BSD-3-Clause,已迁 linebender;最新 0.12.0,2026-02)**:无解析 AA 分支。`src/scan/path_aa.rs:21` `SUPERSAMPLE_SHIFT = 2` → y 方向 4x 超采样、x 方向 4 个子像素 → 16 级(1/16 档);0.12 主分支该常量未变(实测 linebender/tiny-skia main 同文件)。`src/path64/` 是 64 位溢出防护的几何处理,不是解析 AA;hairline AA 是细线特例。它是 Skia 扫描线光栅器的移植,定位就是「Skia 的 CPU 部分」。
- **lyon 1.0.x(nical/lyon,MIT OR Apache-2.0)**:面向 GPU 的网格细分(tessellation),发布的 crate 里没有 CPU 覆盖率掩码光栅器;AA 依赖下游 MSAA/采样,不满足「解析覆盖掩码」需求。
- **vger**:片元着色器内逐像素解析(SDF + 反向 Loop-Blinn,README 自述避免 tessellation),语义上接近解析,但走 GPU,不做 CPU 掩码。
- **kurbo 0.13**:只有几何(BezPath/flatten),无光栅化;自写 font-rs 式行扫描面积累加(约一两百行)即可与之配对。
- **pathfinder / glyphon / vello 系**:GPU;vello issue #1692 讨论的「fast CPU glyph rasterization」引用的正是 zeno/swash 这条 CPU 解析路线。
- 小结:纯 Rust 里**唯一现成的解析覆盖率字形光栅器就是 zeno(font-rs 家族)**;fontdue/ab_glyph 同族(面积法)但无 hinting 配套;tiny-skia 是 16 级超采样。

### 5. CoreText / CoreGraphics 纵向 hinting 的公开与逆向资料

- **Skia 源码注释(`src/ports/SkScalerContext_mac_ct.cpp`,已抓取原文)**,要点逐条:
  - `#define kScaleForSubPixelPositionHinting (4.0f)`,注释:「Our subpixel resolution is only 2 bits in each direction, so a scale of 4 seems sufficient…」;`generatePath` 注释:「For subpixel positioning, we want to return an unhinted outline…」但「if the baseline of the (horizontal) text is axis-aligned… we want to retain hinting in Y. The way we remove hinting is to scale the font by [4x],要回 path 后再『scale the path back down』」。**即:Skia 通过把字号放大 4 倍向 CTFontCreatePathForGlyph 要 path,拿到的是带网格拟合的轮廓,再缩回 1/4——这就是 Chromium「x 亚像素、y 有 hint」的实现机制**,说明 CoreText/CG 的 hint 是缩放相关的内建自动行为,不依赖字体自带指令格式。
  - `generateImage`:「FIXME: lcd smoothed un-hinted rasterization unsupported」;`bool requestSmooth = fRec.getHinting() != SkFontHinting::kNone;`——CG 路线的「hinting」与「font smoothing」在 Skia 里是联动的;A8 掩码可以由 LCD 结果反推(`generateA8FromLCD`)。
  - `gLinearCoverageFromCGLCDValue` 注释:「This will invert the gamma applied by CoreGraphics… CoreGraphics obscurely defaults to 2.0 as the subpixel coverage gamma value」——正是黄金管线里 `(c*c+128)/255` 线性化的出处。
  - `generateMetrics`:「CG dilates the outlines by some percentage」(轮廓外扩比例未知,边界要外推 1px)——CG 存在类似 stem darkening 的加粗效应,官方无参数文档。
- **无 hint 字体是否被自动纵向对齐**:Apple 无任何官方文档;社区与逆向证据一致指向「CoreText 大幅绕开字体自带 TrueType 指令、依赖自己的亚像素/AA/粗细对齐策略」——r/fonts 讨论(macOS 对 hint 的处理不同于 Windows,主要在 ppem 边界生效)、skip.house 博客(开 AA 时忽略 hint 指令)、mmcirvin 的 OS X 观察(不同 OS X 版本对字节码的态度不同)、Glyphs 论坛(非 Retina macOS 上 TT hint 不生效的讨论)。jckarter(Joe Groff)、Behdad Esfahbod、Thomas Phinney 关于 CoreText hinting 内部的**专题文章没有查到**(检索多轮无果,不编造);「yisibl 是 swash 作者」的说法也不成立(见第 2 项,dfrg = Chad Brokaw)。
- **CFF(PingFang)是否用 stem hint / stem darkening**:FreeType 的 CFF stem darkening 默认开启、参数就是为「贴近 Adobe/苹果渲染」而设(freetype.org 的 text-rendering-general 文档:「slight hinting」与 stem darkening 专章);fontations issue #1407 开着,明说「Skrifa doesn't support stem darkening」,并指出 FreeType TTF 驱动的 darkening 只能在字节码结果之后做、Adobe 工程师在 FreeType 邮件列表谈过「对只纵向 hint 的字体在字节码之后横向 darkening」;Reddit 讨论确认 macOS 默认带 stem darkening。结合 Skia 的「CG dilates the outlines」注释,**可以判定黄金图里含 CG 的加粗/微胀效应,而这一效应目前 skrifa 没有对应物**——这是保真路线必须自己补的一块。
- **font smoothing 在灰度 A8 里的作用**:如上,它主要不是网格拟合,而是 CG 的覆盖率 gamma(2.0)+ 阈值/膨胀;Skia 拿 LCD 结果线性化反推 A8,等于复刻了这条 gamma 链。Apple 的「Use LCD font smoothing when available」历史沿革见 Witherden《Treatise on Font Rasterisation》(macOS 走「exclusively un-hinted, freely scalable text」哲学 + 亚像素定位,与 Skia 4x trick 并不矛盾——后者正是为了在亚像素定位下保住纵向拟合)。

### 6. skrifa / read-fonts 的 CID-keyed CFF 完整性与 ttf-parser 0.25

- **read-fonts 0.41**:`src/ps/cff/` 有 v1/v2、dict(`Ros` CID 操作符)、`fd_select.rs`(格式 0/3)、charset/encoding/index、charstring 解释器(`ps/cs.rs`,含 seac)、CFF2 blend(变体)。`ps/hinting.rs` 提供私有字典的 Blues/FamilyBlues/OtherBlues/StemSnaps 数据模型。
- **skrifa 0.44**:`outline/cff/mod.rs` 有 `implied_seac` / `implied_seac_clears_hints` 测试;`outline/cff/hint.rs` 执行 stem/counter zones。subroutinize(gsubr/subr 经 index 解释)与 seac 均覆盖。
- **PingFang SC 是 CID-keyed CFF 装 .ttc**:skrifa 对 TTC 集合的标准入口(`FontRef`/`CollectionRef`)即可取到;**结论:skrifa/read-fonts 读 PingFang 轮廓(含 subr、seac、CID)完整可用**。
- **ttf-parser 0.25.1**:同样完整(见第 2 项),但只解析;若后续 hinting 需求走 skrifa,则没必要再引入 ttf-parser(除非只用它做指标/枚举)。

---

## 二、对比表

| 库名 | 最新版本 | 许可证 | 纯 Rust(无 *-sys/cc/bindgen) | hinting | CFF 支持 | 抗锯齿方式 |
|---|---|---|---|---|---|---|
| skrifa (+read-fonts) | 0.50.0 / 0.47.0(2026-11) | MIT OR Apache-2.0 | 是(Chrome 生产验证) | TrueType 字节码解释器 + CFF hstem/vstem/blues 解释器 + autohint(含 CJK;`SmoothMode::Light`、`preserve_linear_metrics` 支持纵向-only) | 完整(CID/CFF2/subr/seac) | 不含(出轮廓/掩码交给光栅器) |
| swash | 0.2.11(2026-12-14) | Apache OR MIT | 是 | `hint(bool)` → skrifa HintingInstance(Smooth 固定;无 `scale::Hinting` 枚举,早期是空壳) | 经 skrifa | zeno 解析面积(256 级) |
| zeno | 0.3.3(2025-05) | Apache OR MIT | 是 | 无(纯光栅器) | 不相关 | 解析面积覆盖率,8 bit/256 级 |
| cosmic-text | 0.19.0 | MIT OR Apache-2.0 | 是(shaping=harfrust) | 默认开(经 swash→skrifa),可 DISABLE_HINTING | 经 skrifa | zeno(经 swash) |
| parley / fontique | 0.14.0 | Apache OR MIT | 布局纯;**fontique system 后端绑 objc2-core-text / fontconfig-sys / DirectWrite** | 无(不做光栅化) | 读轮廓经 fontations | 不含 |
| ttf-parser | 0.25.1(2024-11) | MIT OR Apache-2.0 | 是 | 无(只解析) | 完整解析(CID/seac/CFF2) | 不含 |
| truetype / opentype(bodoni) | 0.57 / 0.51 | Apache OR MIT | 是 | 无 | 解析 | 不含 |
| cff(glyph-rs) | 0.5.0(2019,停更) | Apache-2.0 | 是 | 无 | 只解析 | 不含 |
| fontdue | 0.9.5 | MIT OR Apache OR Zlib | 是 | 无 | 轮廓解析(ttf-parser) | 面积累积解析式 |
| ab_glyph | 0.2.33 | Apache-2.0 | 是 | 无 | 经 owned_ttf_parser 解析 | coverage 光栅 |
| rusttype | 0.9.3(2022 停更) | MIT OR Apache-2.0 | 是 | 无 | 无(只 TrueType 简单字形) | 面积法 |
| font-rs | 0.1.3(2018 停更) | Apache-2.0 | 否(可选 C SSE3 模块) | 无 | 无 | 解析面积(256 级,font-rs 原型) |
| tiny-skia | 0.12.0(2026-02) | BSD-3-Clause | 是 | 无(纯光栅) | 不相关 | **4x4 超采样 = 16 级**,无解析 AA 分支 |
| lyon | 1.0.x | MIT OR Apache-2.0 | 是 | 无 | 不相关 | tessellation(网格,非 CPU 掩码) |
| vger | 0.4.0(2024-09) | MIT | 是(wgpu 家族 *-sys 为 GPU 平台 FFI) | 无(文字掩码来自 fontdue) | 经 fontdue | GPU 片元解析(SDF/反向 Loop-Blinn) |
| pathfinder | active(2026-11) | (Apache/MIT,repo) | 是 | 无 | 有(GPU 管线) | GPU compute 覆盖 |
| font-kit | 0.14.3 | MIT OR Apache-2.0 | **否**(macOS core-text/core-graphics 绑定;Linux FreeType 绑定) | 无自身(平台 API) | 平台 API | 平台 API |
| gpui(zed) | 0.2.2 | Apache-2.0 | **macOS 否**(core-text 绑定);Linux cosmic-text | 平台(CoreText)/Linux 经 skrifa | 平台 API | 平台 API / zeno |
| servo/webrender | (repo) | Apache-2.0 等 | **否**(按平台 FreeType/CoreText 绑定;本次未能直接定位现文件,置信度中) | 平台 API | 平台 API | 平台 API |
| wgpu_text | 30.0.1 | MIT | 是 | 无(ab_glyph) | 经 ab_glyph | GPU atlas(ab_glyph 面积光栅) |
| glyphon | 0.12.0 | MIT OR Apache OR Zlib | 是 | 经 cosmic-text(→skrifa) | 经 skrifa | GPU atlas(zeno 掩码) |
| fontdone | 2.14.3(2026-10) | **FTL**(GPL 兼容,非 MIT/Apache) | 是 | FreeType 移植,含 autohint(latin/cjk) | 有(建 fixtures,深度未核) | 未深核 |
| FreeType(对照,非 Rust) | — | FTL / GPLv2-or-later | 否(C 库) | 字节码 + CFF Adobe 引擎 + autohint(light) + stem darkening | 完整 | 解析面积 gray |

---

## 三、「纯 Rust 字形掩码高保真」可行路线评估

### 路线 A(推荐主路线):skrifa hinted 轮廓 + zeno 解析光栅 + 复刻 Skia 后处理链

- **做法**:`skrifa` 读 PingFang(.ttc 的 CID CFF);对每个 (字号, 合成粗体) 建 `HintingInstance`,引擎选 `Engine::Auto`(autohint,CJK 脚本类自动生效;PingFang 这类 Apple 出厂 CFF 大概率不带 stem hint,`AutoFallback` 会走空解释器,等于没 hint)或实测对比两种引擎;target 用 `Target::Smooth { mode: Light 或 Normal, symmetric_rendering: false, preserve_linear_metrics: true }`(x 不动保持亚像素定位,y 网格拟合);出的 hinted 轮廓喂 zeno(256 级解析覆盖)出 A8;再复刻 Skia 的 `(c*c+128)/255` 线性化 + `(54r+183g+19b)>>8` 亮度链。
- **依据**:Chrome 生产环境已用同一条 skrifa 链与 FreeType 逐字形对拍(fauntlet 工具可直接借来做自家回归);纵向-only 两个旋钮都是现成 API;zeno 是公开纯 Rust 里唯一 256 级解析覆盖率光栅器;全部 MIT/Apache。
- **风险**:① CoreText ≠ FreeType——即便 hinting 与 FreeType 完全一致,对 CG 黄金图也难到逐像素全同,合理预期是把 IoU 从 0.69–0.936 抬到 0.92–0.98 一带,「全同」不该写进验收;② PingFang 无 hint 时走 autohint,而 CoreText 的自动对齐算法是自己的,残差主要来自这里;③ stem darkening/CG 轮廓膨胀 skrifa 没有(issue #1407 开着),小字号笔画粗细会有系统性偏差。
- **工作量**:小到中;`yiyin-platform` 里 CG/CoreText 依赖可整体退役,符合硬约束。

### 路线 B:路线 A + 自研「CoreText 行为拟合层」(冲更高 IoU)

- **做法**:在 A 之上补两件:① 自实现 stem darkening/膨胀(算法参照 FreeType CFF 驱动的 per-PPEM strength 表与 `FT_Outline_EmboldenXY`,公开文档/源码可读,自行实现规避许可问题;issue #1407 里也给了方向:对纵向-hint 字体在字节码后做横向 darkening);② 用黄金语料回归 CG 的膨胀强度参数(等价于把「CG dilates the outlines by some percentage」拟合出来)。可选:对 CFF 有 Private dict blues 的字体(如有)直接用 `read-fonts::ps::hinting::HintingParams` 做定向 blue-zone snap,替代/补充 autohint。
- **依据**:第 5 节证据链表明黄金图的三个成分 = 纵向拟合 + gamma 链 + 膨胀;gamma 链已复刻,膨胀是最后一个未建模项。
- **风险**:膨胀参数是逆向拟合值,换字体/换系统版本可能漂移;维护面比 A 大;建议只在 A 的 IoU 数据出来后、且业务确需 >0.98 时再投入。

### 路线 C(对照/兜底):不 hinting,只换 zeno 解析光栅

- **做法**:保留现有无 hint 轮廓管线,光栅器换 zeno(或按 zeno 算法自写 256 级面积光栅),先量一轮 IoU 提升幅度。
- **依据**:当前 0.69–0.936 的差距中,hinting(纵向错位)与光栅器量化档位(1/16 vs 1/256)两个因素未解耦;先解耦再决定 A/B 的投入是最低风险路径。
- **风险**:单独换光栅器对 12–40 px 字号的提升有限(覆盖率更平滑,但纵向错位仍在),大概率达不到验收线;作为一步实验而非终点。

### 其他要点

- 许可:推荐栈(skrifa/read-fonts/zeno/swash)全部 MIT/Apache,无 FTL/GPL 传染;fontdone(FTL)与 FreeType 本体(FTL/GPLv2+)若引入需走许可评审,且与「纯 Rust」约束冲突,不推荐。
- 查不到、如实记录:独立 `hinting` crate(不存在);zeno 的「flex/hyper-flexbox」(公开资料无);`swash::scale::Hinting` 枚举(从未存在);CoreText hinting 内部官方文档(无);jckarter/Behdad/Phinney 的 CoreText hinting 专题文章(未检索到);`nalgene`(crates.io 无);PingFang 是否内嵌 CFF hint 指令(可离线用 skrifa 读 Private dict 实测,建议作为路线 A 的第一步验证)。
- 环境注:全部源码证据取自 `/Volumes/UNITEK/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`(skrifa-0.44.0、read-fonts-0.41.0、swash-0.2.10、zeno-0.3.3、tiny-skia-0.11.4、ttf-parser-0.25.1、cosmic-text-0.19.0、gpui-0.2.2、font-kit 0.14.3 经 cargo tree),版本/许可证元数据取自 crates.io API,历史提交取自 GitHub API;依赖树解析在 /tmp/deptree 完成,未在仓库内执行任何构建。

### 主要来源

- fontations/skrifa 本地源码:registry 路径 `skrifa-0.44.0/src/outline/{hint.rs,autohint/,glyf/hint/,cff/}`、`read-fonts-0.41.0/src/ps/`;autohint 的 FreeType 引用注释(如 `autohint/mod.rs:117`、`outline.rs:25`)
- https://github.com/googlefonts/fontations (仓库结构、fauntlet README)
- https://github.com/dfrg/swash (tags v0.1.5/v0.1.9/v0.2.0 源码对比)、https://github.com/dfrg/zeno、https://github.com/dfrg (Chad Brokaw)
- https://developer.chrome.com/blog/memory-safety-fonts ; https://www.phoronix.com/news/Google-Chrome-Going-Skrifa ; https://chromestatus.com/feature/5717358869217280 ; https://issues.chromium.org/40045339
- https://github.com/googlefonts/fontations/issues/1407 (stem darkening 缺口)
- https://raw.githubusercontent.com/google/skia/main/src/ports/SkScalerContext_mac_ct.cpp (4x hint trick、gamma 2.0、CG dilates)
- https://freddie.witherden.org/pages/font-rasterisation/ (macOS 渲染哲学)
- https://freetype.org/freetype2/docs/hinting/text-rendering-general.html (slight hinting / stem darkening)
- https://github.com/servo/font-kit/wiki/FAQ ; https://www.reddit.com/r/fonts/comments/1frj9oa/macos_font_rendering ; https://skip.house/blog/macos-font-rendering ; https://mmcirvin.livejournal.com/303795.html ; https://forum.glyphsapp.com/t/question-about-truetype-hinting-rendering-on-macos-non-retina/31711
- https://github.com/appunni-m/fontdone (FTL 移植,含 autohint)
- https://github.com/kiki-kanri/rs-pathkit (文件系统路径库,排除)
- crates.io API(hinting NOT-FOUND;skrifa/swash/zeno/ttf-parser/fontdue/ab_glyph/cff/truetype/opentype/parley/fontique/vger/pathkit/font-rs/wgpu-text/cosmic-text/tiny-skia/lyon_tessellation/kurbo/rusttype/glyphon 版本与许可证;fontdone)
- 本地 `cargo tree`(纯度判定)/tmp/deptree/tree.txt
