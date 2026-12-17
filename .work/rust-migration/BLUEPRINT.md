# 架构蓝图 — yiyin Rust 全量重写

> Stage 1 产物，按 migrate-to-rust 的 6 节规范编写。日期 2026-12-16。
> 配套文件：`GOAL-STATE.md`（续接点）、`legacy-ui-inventory.md`（界面契约）、`migration_telemetry.json`（度量账本）、`rust-anything-analyze-whole-app.md`（全仓分析）。

## 1. 代码审计、遗留普查与发现的潜在缺陷

### 1.1 普查结果

`migration_telemetry.json` 的 `census.before`（范围：`electron/`、`web/`、`common/` 三目录的手写源码，不含生成的 logger 与发版脚本）：

| 指标 | 值 |
|---|---|
| 源文件 | 71（TypeScript 55，Svelte 16） |
| 代码行 | 4957 |
| 注释率 | 7.9% |
| 最大文件 | 610 行（`web/main/components/actions/index.svelte`） |
| 最大嵌套深度 | 7 |
| 平均函数长度 | 11 行 |
| 400 行以内的文件 | 97.2% |
| 测试 | 0 |

工具说明：`telemetry.py` 原生不识别 TypeScript 扩展名，本次经 `tools/telemetry_ts.py` 垫片扫描；它统计的「内存/状态风险」把 TypeScript 的 `new`、`delete` 也算进去，该指标只在前后对比时有意义。

rust-anything 的全仓分析把代码分成 41 个单元，其中 12 个核心单元互相 import（2154 行），需要作为一个整体理解、按依赖顺序拆开移植。

### 1.2 现有数据流

一张图的生成要跨两个进程、落四次盘：

1. 主进程 `ImageTool.init()`：sharp 读尺寸与 density，按宽高比与横屏开关换算重置宽高，exiftool 解析 EXIF。
2. `clacBgImgSize()`：先按图片高度估一个背景尺寸。
3. `genTextImg()`：经 IPC 把字段、模板、配置发给渲染进程；渲染进程用 canvas 2D 测量并绘制每个文字图层，以 PNG dataURL 回传；主进程超时上限 20 秒。
4. `genMainImg()`：sharp 自动转正后存成 lossless WebP 中间文件。
5. `calcContentHeight()`：由阴影、边距、文字高度算内容高度。
6. `genBgImg()`：纯色背景直接生成；模糊背景先用 sharp 把原图拉伸成 3025×3025 的 JPEG，再调 ffmpeg `boxblur`，再 resize 到背景尺寸。
7. `genMainImgShadow()`：经 IPC 让渲染进程用 canvas 画阴影遮罩并回传；背景宽超过 10240 时先缩小再放大。
8. `composite()`：sharp 在白色画布上依次叠主图、居中遮罩、自底向上堆叠的文字图层，编码为 JPEG 或 WebP。

预览走同一条管线，质量固定 70，输出 dataURL。

### 1.3 潜在缺陷与处理原则

处理原则分三类：

- **照搬**：缺陷已经进入输出，改掉就破坏 parity，Rust 版原样复刻。
- **修正**：与输出无关的纯缺陷，Rust 版直接修正，并记为有意偏离。
- **消失**：由 Electron 架构带来的问题，换架构后自然不存在。

| 编号 | 位置 | 问题 | 处理 |
|---|---|---|---|
| L1 | `electron/src/router/query.ts:56` | `delFont` 用 `font.path`（json 文件）而不是 `font.dir` 拼路径，字体文件永不删除 | 修正 |
| L2 | `electron/src/utils/common.ts:79,95` | 版本号按字符串比较；更新资产名按 `darwin`/`win32` 加 `x64` 匹配，与实际产物名错位，下载链接恒为空 | 修正 |
| L3 | `electron/main/app.ts:109` | 更新检查按小时节流，变量名却叫 `dayTs` | 修正（按天） |
| L4 | `web/main/components/actions/index.svelte:525` | 背景模糊帮助写「默认值： 15」，代码默认 100 | 修正 |
| L5 | `web/store/config.ts:20,25,26` | 渲染层与主进程各有一份默认值，`origin_wh_output`、`bg_rate_show`、`font` 三处不一致 | 消失（只留一份默认值，以主进程为准） |
| L6 | `electron/src/modules/image-tool/interface.ts:22` | `solid_bg` 类型写成字面量 `false` | 修正（`bool`） |
| L7 | `electron/src/modules/exiftool/index.ts:159` | `'highlight-weighted '` 末尾多一个空格，永远匹配不上 | 修正 |
| L8 | `electron/src/modules/exiftool/index.ts:121` | 用 `new Date(字符串)` 解析非标准日期格式 | 修正（严格解析 `YYYY:MM:DD HH:MM:SS`，剔除次秒与时区） |
| L9 | `electron/src/router/query.ts:15-23` | `setConfig` 不保存 `output`，只有目录选择框会落盘 | 修正 |
| L10 | `electron/main/app.ts:151-154`、`create-window.ts:12` | `webSecurity: false` 加 `nodeIntegration: true`，安装包未签名 | 消失 |
| L11 | `electron/src/modules/exiftool/index.ts` | 依赖外部 exiftool 进程（Perl，约 7 MB） | 消失（纯 Rust 解析；代价见开放问题 Q4） |
| L12 | `electron/src/modules/image-tool/index.ts` | 依赖外部 exiftool 进程（Perl，约 7 MB） | 消失（纯 Rust 解析；代价见开放问题 Q4） |
| L13 | `electron/src/modules/image-tool/index.ts:275-283, 459-464` | 文字图层与遮罩以 base64 dataURL 跨进程往返，中间文件四次落盘 | 消失 |
| L14 | `electron/src/modules/image-tool/index.ts:456` | 背景模糊半径写作 `bg_blur \|\| 100`，0 被当成 100；界面允许填 0，用户选 0% 仍是默认模糊 | 修正（有意偏离，已登记豁免表） |
| L15 | `common/modules/exif-format/base.ts` | exiftool 打印的 `Center-weighted average` 转小写后与 `center-weighted` 不等，switch 没有命中，测光模式被置成空串 | 修正（有意偏离，已登记豁免表） |
| B1 | `web/modules/text-tool/index.ts:199-201` | 图标类字段的高度取自样例串 `'QSOPNYuiyl90'` 的上升高度 | 照搬 |
| B2 | `electron/src/modules/image-tool/index.ts` | 文字底部间距是背景高度乘以魔数 0.027 | 照搬 |
| B3 | `electron/src/modules/image-tool/index.ts:360-363, 386-388` | 模糊源被强制拉伸成 3025×3025 再拉伸回背景尺寸，背景比例失真 | 照搬 |
| B4 | `electron/src/modules/image-tool/index.ts:422-425` | 背景宽超过 10240 时遮罩先缩小生成再放大，边缘变糊 | 照搬 |
| B5 | `web/modules/text-tool/index.ts:269-300` | 字体串总是追加 `PingFang SC` 作为回退 | 照搬 |
| B6 | `electron/src/modules/image-tool/index.ts:601` 与 `web/modules/image-tool/index.ts:62` | 阴影强度为 0 时两处默认值不同：内容高度按 `shadow \|\| 0` 不留阴影空间，遮罩模糊按 `shadow \|\| 6` 照画，阴影被画布边缘裁掉 | 照搬（两处各按各的） |
| B7 | `electron/src/modules/image-tool/index.ts:597-604` | 上下留白与阴影高度取较大者，留白不超过主图高的阴影百分比时不起作用（默认 6% 阴影下 5% 留白与默认等价） | 照搬 |
| B8 | `web/modules/text-tool/index.ts:339-356` | 字段字体与模板字体合并时用真值判断，字段里 `bold: false`、`size: 0` 覆盖不了模板的设置；字段级字体要以 `font.use` 为门控 | 照搬 |
| B9 | `common/utils/temp.ts:1-23` | `matchFields` 按字段名建对象，模板里同一字段出现两次时只有第一处被替换成槽位 | 照搬 |
| D1 | 多处 | 死通道 7 个、`web/util/model-map.ts` 无引用、`processing` 恒 false、`toRoman` 两份、MD5 两套、`OutputOption` 三份 | 不移植 |

## 2. 目标安全 Rust 架构与模块图

### 2.1 仓库布局

Cargo workspace 放在仓库根目录，与遗留代码并存，直到 parity 验证结束：

```
Cargo.toml                      workspace：members = crates/* 与 rust/*
crates/
  yiyin-core/                   领域模型 + 纯管线，不依赖 GUI
    src/lib.rs                  #![forbid(unsafe_code)]
    src/error.rs
    src/config/                 model.rs defaults.rs normalize.rs
    src/fields.rs               内置字段表与字段项模型
    src/template/               model.rs expand.rs resolve.rs
    src/exif/                   model.rs parse.rs format.rs
    src/font/                   book.rs params.rs
    src/text/                   measure.rs layout.rs
    src/geom/                   bg.rs content.rs
    src/render/                 orient.rs bg.rs blur.rs mask.rs text.rs composite.rs
    src/codec/                  decode.rs encode.rs metadata.rs
    src/pipeline/               watermark.rs preview.rs
    src/naming.rs
  yiyin-cli/                    无头批处理：parity 对照、基准负载、PGO 负载
  yiyin-app/                    rune GUI 壳
rust/                           rust-anything 桥接 crate（parity 层）
.work/rust-migration/           过程文件
```

### 2.2 设计原则

1. **管线纯化。** `yiyin-core::pipeline::render_watermark` 接收已解码的图片、配置、字体与图标资源，返回成品像素、几何与各图层；不碰文件系统、不开线程。文件读写、线程、进度、取消都在外层（CLI 或 GUI）。
2. **一份默认值。** 配置模型与默认值只存在于 `yiyin_core::config`，GUI 与 CLI 共用。
3. **几何与渲染分离。** 所有尺寸、位置先在 `geom` 与 `text::layout` 里算成整数或两位小数，渲染只负责按数画。这样几何可以脱离像素做精确 parity。
4. **每一步可转储。** 管线每一步的产物（几何、各图层、遮罩、成品）都能单独取出，供 parity 逐层对照。
5. **非法状态不可表示。** 配置反序列化时校验与归一化（对应遗留的 `normalize()`）；结果类型用 `Result` 与 `thiserror` 枚举，不用数字返回码。

### 2.3 依赖选型

| 领域 | crate | 说明 |
|---|---|---|
| 图片解码/缩放/PNG | `image` 0.25 | JPEG 解码走 zune-jpeg |
| JPEG 编码 | `jpeg-encoder` 0.7 | 可控质量与色度采样，对齐 libvips 的行为 |
| WebP 编码 | `image-webp` 0.2 | 纯 Rust；有损编码能力在 T7 前验证，见开放问题 Q5 |
| EXIF 读取 | `kamadak-exif` 0.6 | 纯 Rust |
| EXIF 写回 | 自写 JPEG 段复制 | 把原图的 APP1/APP2 元数据段拷到成品，修正方向与密度 |
| 文本整形 | `rustybuzz` 0.20 | HarfBuzz 移植，与浏览器同源算法，前进宽度可对齐 |
| 字形轮廓 | `swash` 0.2 | 取字形边界与轮廓 |
| 栅格化 | `tiny-skia` 0.12 | 路径抗锯齿填充 |
| SVG 图标 | `resvg` 0.51 | 品牌标志按目标尺寸栅格化 |
| 并行 | `rayon` | 批处理与行级并行 |
| 序列化 | `serde`、`serde_json`、`indexmap` | 配置里数组与键序要保持 |
| 错误 | `thiserror`（库）、`anyhow`（可执行程序） | |
| CLI | `clap` 4 | |
| 日志 | `tracing` | |
| 测试 | `proptest` 1.12、`cargo-nextest`、`cargo-llvm-cov` | |
| GUI | `anomalyco/rune`、`rune-kit` | git `rev` 固定；T1b 探针后定下具体 rev |

`fast_image_resize` 只在性能阶段（T10）作为候选，默认用 `image` 自带的 Lanczos3，先求对再求快。

### 2.4 模块图

```
yiyin-cli ──┐
            ├─▶ yiyin-core::pipeline ──┬─▶ geom ────────┐
yiyin-app ──┘   (rune GUI)             ├─▶ text::layout ─┤
                                       ├─▶ render ──────┤
                                       │    ├ text ─────┤
                                       │    ├ mask     │
                                       │    ├ bg ─ blur │
                                       │    └ composite│
                                       ├─▶ codec       │
                                       ├─▶ naming      │
                                       └─▶ template ─┬─▶ fields ─▶ exif::format
                                                    └─▶ font::params
config ─▶ (所有模块读取)
font::book ─▶ text / render::text
```

### 2.5 映射表

| 遗留文件与符号 | 目标 Rust 模块 | 变换要点 |
|---|---|---|
| `electron/src/config.ts`、`common/utils/object.ts::normalize` | `config::{model, defaults, normalize}` | 单一默认值；serde；载入即归一化 |
| `common/const/def-fields.ts`、`electron/src/interface.ts::IFieldInfoItem` | `fields` | 常量表 + 强类型 |
| `common/const/def-temps.ts`、`common/utils/temp.ts`、`web/modules/temp-field/index.ts` | `template::{model, expand, resolve}` | 正则换成手写扫描；`{Field}` 匹配规则不变 |
| `common/modules/exif-format/*`、`common/utils/translate.ts` | `exif::format` | 类继承改成按厂商分派的枚举 |
| `electron/src/modules/exiftool/index.ts`、`electron/src/utils/date.ts` | `exif::{parse, format}` | 外部进程换成 `kamadak-exif`；格式化规则照搬 |
| `web/modules/text-tool/index.ts` | `text::{measure, layout}` + `render::text` | 测量与绘制分离；canvas API 换成 rustybuzz + tiny-skia |
| `web/util/util.ts::importFont`、`font-select` | `font::book` + `yiyin_app::fonts` | 字体名到字体数据的显式映射 |
| `ImageTool.init` / `clacBgImgSize` / `calcContentHeight` | `geom::{bg, content}` | 抽成纯函数 |
| `ImageTool.genMainImg` | `render::orient` | 取消中间文件 |
| `ImageTool.genBgImg` / `genBlurImg` / `genSolidImg` | `render::bg` + `render::blur` | ffmpeg 换成自写盒式模糊 |
| `web/modules/image-tool/index.ts` | `render::mask` | canvas 阴影换成高斯模糊 alpha 遮罩 |
| `ImageTool.composite` | `render::composite` | |
| `ImageTool.genWatermark` / `genPreview` | `pipeline::{watermark, preview}` | 纯函数，进度用回调 |
| `electron/src/utils/common.ts::getFileName`、`getFormatExt` | `naming` | |
| `electron/src/modules/queue/index.ts` | `yiyin_app::tasks` | 固定并发的工作池 + 取消令牌 |
| `electron/src/router/*`、`preload`、`router-config.ts` | `yiyin_app` 直接调用 `yiyin_core` | IPC 层消失 |
| `electron/src/utils/common.ts::hasNewVersion` | `yiyin_app::update` | 语义化版本比较（修 L2） |
| `web/store/config.ts` | `yiyin_app::state` | 订阅即持久化 |
| `web/**/*.svelte`、`*.scss` | `yiyin_app::ui`（rune-kit） | 按 `legacy-ui-inventory.md` 逐屏重建 |
| `electron/src/modules/logger/**` | `tracing` | |

## 3. API 人体工学与调用点现代化

### 3.1 生成一张图

遗留：主进程发 IPC、等渲染进程回传、落中间文件，超时靠定时器。

```ts
// electron/src/modules/image-tool/index.ts:138
async genWatermark() {
  await this.init()
  this.clacBgImgSize()
  await this.genTextImg()        // 发 IPC，等 20 秒
  await this.genMainImg()        // 写 webp 中间文件
  this.calcContentHeight()
  await this.genBgImg()          // 调 ffmpeg
  await this.genMainImgShadow()  // 发 IPC，等 20 秒
  await this.composite()
}
```

Rust：一次纯函数调用，错误走 `Result`。

```rust
let rendered = yiyin_core::pipeline::render_watermark(
    &input,          // 已转正的像素 + EXIF
    &config.options,
    &texts,          // 字段与模板
    &assets,         // 字体与品牌图标
    &cancel,
)?;
codec::write_output(&rendered.image, &rendered.geometry, &output_spec)?;
```

### 3.2 添加字体

遗留返回数字码 0/1/2/3（`electron/src/router/query.ts:36-52`）。

```rust
pub enum AddFontError { MissingArgument, DuplicateName, FileNotFound }
pub fn add_font(&mut self, name: &str, path: &Path) -> Result<FontId, AddFontError>;
```

### 3.3 配置归一化

遗留 `normalize()` 靠 `JSON.parse(JSON.stringify())` 与运行时类型判断。

```rust
let config: Config = serde_json::from_str(&raw)
    .or_else(|_| Ok(Config::default()))?   // 损坏即回默认，对应「重置配置信息」
    .normalized();
```

### 3.4 进度

遗留用 `EventEmitter` 加 IPC 转发。Rust 管线接受一个回调：

```rust
pub fn render_watermark(…, on_progress: impl FnMut(Stage)) -> Result<Rendered>;
pub enum Stage { Init, BgSize, Text, Main, ContentHeight, Bg, Mask, Composite }
```

## 4. 测试、属性 fuzz 与 parity 策略

### 4.1 三层验证

| 层 | 对象 | 工具 | 通过标准 |
|---|---|---|---|
| 单元测试 | `yiyin-core`、`yiyin-cli` 全部公开项 | `cargo-nextest`、doctest | 0 失败 |
| 属性测试 | 模板匹配、EXIF 格式化、命名、几何整数运算 | `proptest` | 0 失败 |
| 覆盖率 | `yiyin-core`、`yiyin-cli` | `cargo llvm-cov --branch` | ≥ 95% 分支 |

GUI crate 的覆盖率单列，见开放问题 Q7。

### 4.2 parity 分两层，各管一类单元，不重叠

**P1：rust-anything `record` / `diff`，管能在 Node 里直接调用的纯函数。**

| 单元 | 遗留来源 | 用例来源 |
|---|---|---|
| 模板字段匹配 | `common/utils/temp.ts` | 自动生成 200 例 + 给定中文与边界输入 |
| EXIF 展示格式化 | `common/modules/exif-format/*` | 自动生成 + 给定厂商机型 |
| 罗马数字与数学字母映射 | `common/utils/translate.ts`、`web/util/util.ts` | 自动生成 |
| 配置归一化 | `common/utils/object.ts::normalize` | 给定缺键、多键、坏类型输入 |

规则：一个单元一份用例、一个容差，由 `record` 固定下来；`diff` 结果写入 telemetry。

**P2：夹具级 A/B 对照，管 canvas、sharp、ffmpeg 这些 rust-anything 录不到的步骤。**

遗留侧由 T0 的批量 harness 产出黄金语料：成品图、`geometry.json`、各文字图层 PNG、遮罩 PNG、`exif.json`。Rust 侧 `yiyin-cli` 按同一任务文件契约产出同名转储。对照脚本逐层比较，结果用 `log-parity-run` 入账。

为什么需要第二层：文字测量与绘制、图像解码缩放、盒式模糊、JPEG 编码都发生在原生库或 DOM 里，没有可在 Node 里调用的函数签名可供 `record` 挂钩。两层覆盖的单元不相交。

### 4.3 P2 的分层容差（初值，T6、T7 实测后定稿到 `parity-policy.json`）

遮罩的 alpha 是二值的：照片矩形内全透明，外部全不透明，阴影与覆盖层都烙在外部像素的 RGB 里，合成时完全盖住背景图。所以「模糊背景」经遮罩的 RGB 一层来评，alpha 一层只负责照片矩形的形状。

| 层 | 比较方式 | 初值 |
|---|---|---|
| 几何 | `geometry.json` 逐字段比较 | 整数字段全等；两位小数字段误差 ≤ 0.01；文字图层宽高各 ≤ 1 px，且 ≥ 95% 的图层全等 |
| 主图区域 | 成品图对应矩形的逐像素差 | 平均绝对差 ≤ 1.0，99 分位 ≤ 4 |
| 文字图层 | 两张 PNG 的 alpha 通道 | 阈值 128 后的交并比 ≥ 0.95；平均绝对差 ≤ 6 |
| 纯色背景 | 成品四角 16×16 的块与期望色比 | 平均绝对差 ≤ 1，黄金与 Rust 两侧都要满足 |
| 模糊背景 | 遮罩 RGB，照片矩形之外，缩到 1/32，逐块统计 | 各块差的均值 ≤ 6，99 分位 ≤ 12；可比较区域不足 1% 判错 |
| 阴影遮罩 | alpha 缩到 1/8 | 平均绝对差 ≤ 6 |
| 合成结果 | 缩到 1/8 后比较 | 平均绝对差 ≤ 6 |
| 成品 EXIF | 标签级比较 | 厂商、机型、拍摄时间等与原图一致；方向为 1；密度等于原图 |
| 编码器 | 成品全分辨率逐像素差 | 平均绝对差 ≤ 2 |

像素值的量纲是 0 到 255。逐块统计取 99 分位而不只取均值，是因为整片取平均会把局部错误稀释掉：300×300 的区域完全错了，均值也只动 1。

**容差的盲区（用黄金语料自己量过，数据在 `golden-meta/tolerance-calibration.json`）。** 把一个用例的成品当成 Rust 版输出，去和只差一项配置的另一个用例比：

| 配置差异（3000×3000 的夹具） | 成品全分辨率平均绝对差 | 背景各块差的均值 / 99 分位 |
|---|---|---|
| 模糊量 50% 对 100% | 0.55 | 2.0 / 6.9 |
| 模糊量 1% 对 100% | 0.79 | 2.9 / 12.3 |
| 圆角关对默认 | 0.31 | 1.1 / 2.2 |
| JPEG 质量 80 对 100 | 0.19 | — |
| 圆角 25% 对默认 | 2.90 | 3.1 / 30.0 |
| 模糊量 50% 对 100%（1200×900 的小图） | 0.047 | 0.09 / 1.0 |

结论有三条。第一，模糊量与 JPEG 质量这类参数靠整图像素差验不出来，必须用单元级对照钉死：模糊量对 ffmpeg 的盒式模糊（T7 行为规格第 23 条），质量对量化表（第 21 条）。第二，其余参数都原样记在 `geometry.json` 里，几何层的精确比对能抓到参数错误，像素层只负责验证渲染结果。第三，`bg_blur` 不在几何转储里，是唯一只能靠单元级对照的参数。

有意偏离登记在 `.work/rust-migration/parity-allowlist.json`。字段级的条目只有当两边的值恰好等于登记的那一对时才豁免；用例级的条目只豁免点名的层。豁免项在对照结果里单独列出，不计入达标。

### 4.4 种子

- 夹具 12 张（厂商、方向、尺寸、亮度档位见 T0 任务书），固定在 `.work/rust-migration/fixtures/`，固定种子生成，可复现。
- 配置变体 40 组：默认、纯色背景两种、模糊量 0、1、50、150、三种宽高比、横图输出配竖图、圆角关与 5、25、阴影关与 0、20、JPEG 与 WebP 质量 80、主图占比 70 与 50、留白 5、6、15、文字间距、四种默认字体、全部模板启用、四种自定义模板、隐藏型号字段、强制签名字段、字段级字体覆盖、两组组合。
- 共 205 个夹具实例（以 `golden-meta/MANIFEST.json` 为准）。几何、Exif、生效配置、计时与带哈希的清单这些小体积 JSON 在 `golden-meta/`（约 3 MB），图片与图层 PNG 在 `golden/`（约 190 MB，已忽略）。是否提交 `golden-meta/` 随 Q1 定。

### 4.5 平台

黄金语料先在 macOS arm64 生成与对照。Windows 的字体回退与光栅化不同，语料需在 Windows 上另行生成，放到 GUI 完成之后（开放问题 Q8）。

## 5. 四阶段基准与 PGO 计划

| 阶段 | 对象 | 时点 |
|---|---|---|
| `legacy_baseline` | T0 批量 harness | Stage 0 |
| `safe_rust` | `yiyin-cli`，直译实现 | T8 结束 |
| `soa_simd` | 热点改造后的 `yiyin-cli` | T10 结束 |
| `pgo_lto` | PGO 加 fat LTO | T11 结束 |

- **负载**：6 张夹具（24MP 横图、带方向 6 的竖图、方图、全景、暗图、小图）乘默认配置，JPEG 质量 100，输出到临时目录。预热一次，正式跑三次取中位数。
- **计时口径**：主指标是纯管线耗时（不含进程启动）；另记端到端耗时备查。
- **内存口径**：遗留侧用 Electron `app.getAppMetrics()` 汇总各进程工作集的峰值；Rust 侧用 `/usr/bin/time -l` 的最大常驻集。
- **PGO**：`rustup component add llvm-tools` 提供 `llvm-profdata`，按 skill 的 `-Cprofile-generate` → `merge` → `-Cprofile-use` 加 `lto = "fat"`、`codegen-units = 1` 流程执行；工具装不上才走 `-C target-cpu=native` 兜底并在备注里写明。
- **预期热点**（T10 的候选，届时以实测为准）：遮罩的高斯模糊（画布可达 33 MP）、盒式模糊的源图 3025×3025、合成时的 alpha 混合、字形重复栅格化。

## 6. 分阶段执行路线图

### 6.1 任务包

每个任务包由 omp 按任务书实现，评审人按验收清单实测。任务书在 `tasks/`，派遣记录在 `runs/`。

| 编号 | 任务 | 产物 | 验收要点 |
|---|---|---|---|
| T0 | 遗留批量 harness 与夹具生成器 | `scripts/legacy-batch/`、`yarn batch` | 两次运行逐字节一致；不碰用户目录；默认路径行为不变 |
| T0b | 基线测量 | 黄金语料、`legacy_baseline` 入账 | 4 类夹具×配置的语料齐全；耗时与内存入账 |
| T1 | workspace 脚手架 | 根 `Cargo.toml`、三个 crate 骨架、`deny.toml`、lint 配置、`.gitignore` 修订 | ohmyrust `gate` 在空骨架上通过 |
| T1b | rune 可行性探针 | 独立示例应用 | 无边框窗口、自绘标题栏、中文界面、加载 `春风楷.ttf`、文本框中文输入、拖拽文件、文件对话框、ColorPicker、`--snap` 出 PNG |
| T2 | parity 层探针 | `rust/` 下的桥接 crate 与录制用例 | 可录性矩阵：哪些单元能 `record`，哪些不能及原因 |
| T3 | 配置、字段、模板、命名 | `yiyin_core::{config, fields, template, naming}` | 单元与属性测试通过；P1 对照通过 |
| T4 | EXIF | `yiyin_core::exif` | 12 张夹具的 `exif.json` 全等 |
| T5 | 几何 | `yiyin_core::geom` | 约 300 例几何全等 |
| T6 | 文本测量与栅格 | `yiyin_core::text`、`render::text` | 文字图层达到 4.3 的容差；据此定稿容差 |
| T7 | 渲染各步 | `render::{orient, bg, blur, mask, composite}`、`codec` | 各层达到 4.3 的容差；WebP 有损编码有结论 |
| T8 | 管线与 CLI | `pipeline`、`yiyin-cli` | P2 约 40 例全过；`safe_rust` 入账 |
| T9 | rune GUI 壳 | `yiyin-app` | 按 `legacy-ui-inventory.md` 逐屏对照；每屏有 `--snap` 基准图与 `--tree` 断言；验收样例先与用户对齐 |
| T10 | 性能 | 热点改造 | 相对 `safe_rust` 有可测提升；parity 不回退；`soa_simd` 入账 |
| T11 | PGO | 发布配置 | parity 不回退；`pgo_lto` 入账 |
| T12 | 收尾 | 最终普查、故事、infographic、CI、打包、文档 | infographic 渲染成功；CI 在 macOS 与 Windows 构建通过 |

### 6.2 关卡

1. **T0b 之后**：基线数字与黄金语料齐全，才允许动 Rust 侧。
2. **T1b 之后**：rune 探针任一必选项不过（中文输入、自定义字体、无边框拖拽、拖拽文件），停下来与用户重新评估 GUI 选型。
3. **T8 之后**：核心 parity 达标，再进 GUI。此处安排一轮 `/matrix --review`。
4. **T9 之后**：GUI 验收，安排一轮 `/matrix --review`。
5. **每个任务包**：评审人核对 `git diff` 与任务范围逐 hunk 一致、ohmyrust `gate` 通过、验收清单实测通过，然后才提交并进入下一个。

### 6.3 自愈预算

测试失败、lint 失败、parity 超差时，按 skill 的上限处理：每个阶段最多 5 轮或 15 分钟，每轮用 `log-test-run` 或 `log-parity-run` 入账。超预算则记录部分状态并在报告里写明缺口，不无限循环。

### 6.4 决策与开放问题

需要用户决定（尚未答复，期间按括号里的临时做法执行）：

- **Q1 提交策略。** 分支名、由谁提交、是否推送。（临时：分支 `rust-rewrite`，不提交、不推送，全部改动留在工作区。）
- **Q2 台账位置。** fork 的 issues 处于关闭状态。（临时：用 `.work/rust-migration/GOAL-STATE.md`。）
- **Q3 遗留侧插桩。** T0 在遗留代码里加了批量模式。（临时：已执行；13 个文件的全部改动都带开关门控，不带开关时行为不变，已逐 hunk 核对。撤回方法见 GOAL-STATE。）
- **Q10 许可证。** 仓库根 `LICENSE` 是 GPL-3.0 全文，`package.json` 写的是 `MIT`，两者矛盾。（临时：Rust crate 声明为 `GPL-3.0-only`，与 `LICENSE` 文件一致。若应为 MIT 或 `or-later`，改根 `Cargo.toml` 一处即可，但 MIT 需要确认上游 `ggchivalrous/yiyin` 的授权。）
- **Q11 `TOOLCHAIN.md` 的 cargo 路径。** 全局文档里写的是 `/Volumes/Ext SSD`，本机实际在 `/Volumes/UNITEK`。（临时：未改全局文档。）

后续阶段再定：

- **Q4 MakerNote。** 纯 Rust 的 EXIF 库不解析厂商私有的 MakerNote，老机型只在其中记录镜头信息时，Rust 版会读不到镜头型号。先记为已知缺口，是否补解析放到 T4 评审时定。
- **Q5 WebP 有损编码。** `image-webp` 的有损编码能力待 T7 验证；若不可用，备选是绑定 libwebp 的 `webp` crate（C 代码，非纯 Rust）。
- **Q6 更新检查目标。** Rust 版查哪个仓库的 release、产物如何命名，在 T9 前定。
- **Q7 GUI crate 覆盖率。** 95% 分支覆盖对视图代码是否适用，在 T1b 之后按探针的测试体验定。
- **Q8 Windows 语料。** Windows 的黄金语料何时生成。默认字体 `PingFang SC` 是 macOS 系统字体，Windows 上的回退不同，这一项对文字层影响最大。
- **Q9 遗留代码去向。** parity 结束后原版留在原处、移入 `legacy/`，还是删除。注意批量模式的插桩不应随版本发布，根 `Cargo.toml` 已把 `probes` 与 `rust` 排除在 workspace 之外。
