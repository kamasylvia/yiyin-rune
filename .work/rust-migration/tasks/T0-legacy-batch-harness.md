# T0 — 遗留批量基线 harness

## 背景

yiyin（壹印）即将全量重写为 Rust。重写期间原版（Electron + Svelte + TypeScript）必须保持可运行，作为基线使用：产出黄金输出图片、几何转储、耗时与峰值内存。

现有应用只有图形界面入口：选图、点「生成印框」，没有脚本化入口，无法在无人工介入的情况下重复跑同一组输入。本任务补一个**批量模式**，它是后续所有 parity 对照与性能基准的遗留侧驱动器。

## 目标

新增批量模式：给定一个任务文件（完整配置 + 输入图片列表），在不开可见窗口的情况下，跑完与界面「生成印框」**完全相同**的管线，并写出三类产物：

1. 最终输出图片，口径与界面产物一致（同样的命名规则、同样的格式与质量参数）。
2. 每张输入图的转储：几何 JSON、解析后的 Exif JSON、每个文字图层 PNG、阴影遮罩 PNG。
3. 计时 JSON。

另外提供一个确定性 fixtures 生成器，用来造带 EXIF 的测试照片。

## 硬约束

1. **只做插桩，不改默认行为。** 不带批量开关启动时，应用的每一条代码路径的行为必须与现在一致。所有新增逻辑都以环境变量为条件，开关未设置时一行新逻辑都不执行。
2. **复用现有管线。** 必须走现有的 `ImageTool`、`Queue`，以及渲染进程里现有的 `TextTool` 与阴影生成代码。不允许复制一份管线逻辑到 harness 里，否则基线就不再是「原版」。
3. **隔离用户数据。** 批量模式必须使用独立的用户数据目录与缓存目录。配置、字体映射、素材目录都挂在 `app.getPath('userData')` 下（见 `electron/src/config.ts` 与 `electron/src/path.ts`），优先考虑在应用就绪前用 `app.setPath('userData', …)` 整体重定向到任务输出目录下的隔离文件夹；若不可行，再逐项用环境变量覆盖。不得读取、更不得写入用户真实的配置文件与字体目录。批量模式下 `config.output` 固定为 `<outDir>/output`，`config.cacheDir` 固定在输出目录下的隐藏子目录并在结束后清空。
4. **确定性。** 同一任务文件连续跑两次，所有输出文件与转储文件必须逐字节一致。任何进入产物的时间戳、随机数都要消除或固定。任务 id 里的 `Math.random()` 与 `Date.now()` 只用于缓存文件名，不进入产物，可以保留。
5. **等渲染进程就绪再开工。** 文字图层与阴影遮罩都在渲染进程里用 canvas 画，打包字体由界面组件在启动时注册。批量模式必须等页面完成初始化、字体注册完毕后再投递任务，否则文字会回退到系统字体，基线失真。就绪判据写进报告。
6. **不加新的 npm 依赖。** 现有的 `sharp`、exiftool、ffmpeg 足够。
7. 代码风格沿用仓库现状（TypeScript、现有别名、现有 ESLint 配置）。注释与文档用中文，标识符保持英文。
8. 遮罩的几何参数在渲染进程的 `genMainImgShadow` 里计算，主进程拿不到。批量模式下允许把这些参数附加在回传消息里带回主进程，由主进程落盘；开关未设置时消息形状不变。
9. **不要执行任何 git 提交或推送。** 改动留在工作区，由评审人处理。

## 交付物

- `scripts/legacy-batch/` 目录：批量模式入口与辅助模块、fixtures 生成器、一个示例任务文件、一份简短 README（中文）。
- `package.json` 的 `scripts` 增加两条：`batch`（跑任务文件或生成 fixtures）。
- 主进程与渲染进程中必要的最小插桩点。每个插桩点都要有注释说明「批量模式专用」。
- 一份实施报告，写到 `.work/rust-migration/tasks/T0/omp-report.md`，内容见文末。

## 任务文件格式（契约，后续 Rust CLI 会按同一契约对跑）

```json
{
  "config": { "...": "与持久化配置同构的完整配置对象（options、tempFields、customTempFields、temps、fontMap 等）" },
  "inputs": ["/absolute/path/to/a.jpg", "/absolute/path/to/b.jpg"],
  "outDir": "/absolute/path/to/out"
}
```

命令行：

```
yarn batch --job /abs/job.json
yarn batch --make-fixtures /abs/fixtures-dir
```

输出目录布局：

```
<outDir>/
  output/<文件名>.jpg|webp        # 与界面输出一致，命名规则沿用 getFileName
  dump/<输入文件名去扩展名>/
    geometry.json
    exif.json
    text_0.png, text_1.png ...    # 每个文字图层，顺序与合成顺序一致
    mask.png                      # 阴影遮罩
  timing.json
```

`geometry.json` 至少包含以下字段，数值一律取管线里实际使用的值，不要在 harness 里重算：

| 字段 | 含义 |
|---|---|
| `input` | 输入宽、高、EXIF 方向、density |
| `reset` | 重置宽高比后的 `resetW`、`resetH` |
| `bg` | 背景宽、高 |
| `contentHeight` | 内容高度 |
| `main` | 主图的 `left`、`top`、`w`、`h` |
| `texts` | 数组，每个文字图层的 `left`、`top`、`w`、`h`，以及该图层内的分段数组 `segments`（每段的类型 text/img、文本值、`x`、`y`、`w`、`h`、CSS font 字符串、颜色） |
| `mask` | 遮罩画布宽高、`rate`、`rectX`、`rectY`、`rectWidth`、`rectHeight`、`cornerRadius`、`blur`、覆盖层颜色（未加覆盖层时为 `null`）、平均亮度 |
| `exif` | 解析后的 14 个 Exif 字段原值（即主进程 `this.exif`） |
| `composite` | 最终合成宽、高、输出格式、质量 |

`timing.json`：每个任务的耗时（毫秒）数组，以及总耗时。

## fixtures 生成器

生成约 12 张 JPEG，内容用固定种子的伪随机数与渐变、几何色块合成，保证重新生成时逐字节一致，然后调用 exiftool（`static/` 里的压缩包，或 `dist-electron/exiftool`）写入 EXIF。覆盖面：

- 厂商与机型：NIKON（Make 形如 `NIKON CORPORATION`，Model 形如 `NIKON Z 6_2`）、SONY（`ILCE-7M4`）、Canon、Fujifilm、DJI、Apple、无 EXIF。
- 方向与尺寸：横图 6048×4024、竖图 4024×6048、方图 3000×3000、全景 8000×2000、小图 1200×900；其中至少一张的 Orientation 为 6。
- 亮度：至少一张整体平均亮度低于 15、一张在 15 到 20 之间、一张在 20 到 40 之间，其余为普通亮度。这三张用于触发阴影遮罩里不同颜色的覆盖层分支。

生成器同时输出一份 `manifest.json`，记录每张图的路径、尺寸、写入的 EXIF 标签、预期亮度档位。

## 验收清单

评审人将逐项实测，不是只看报告：

1. `yarn build` 成功；`yarn batch --job <示例任务>` 退出码为 0，三类文件齐全。
2. 同一任务跑两次，对 `output/` 与 `dump/` 下所有文件做 `shasum`，两次结果全等。
3. 批量运行前后，用户真实配置目录下文件的修改时间不变。
4. `git diff` 逐 hunk 核对：开关未设置时不改变任何现有路径的行为。
5. 三张暗图在 `geometry.json` 的 `mask` 段里对应到不同的覆盖层颜色，普通图为 `rgba(0, 0, 0, 0.2)`。
6. 带 Orientation 6 的那张图，输出方向已转正。

## 实施报告

`.work/rust-migration/tasks/T0/omp-report.md` 需包含：

- 改了哪些文件、每个插桩点的位置与作用。
- 配置与缓存目录的隔离方式（具体环境变量名与覆盖点）。
- 实测的验收清单结果，逐条附命令与输出摘要。
- 已知限制与没做的事。

## 参考

先读这些文件再动手：`electron/main/index.ts`、`electron/main/app.ts`、`electron/src/config.ts`、`electron/src/path.ts`、`electron/src/modules/queue/index.ts`、`electron/src/modules/image-tool/index.ts`、`electron/src/router/*.ts`、`web/main/app.svelte`、`web/modules/text-tool/index.ts`、`web/modules/image-tool/index.ts`、`web/store/config.ts`、`vite.config.ts`。
