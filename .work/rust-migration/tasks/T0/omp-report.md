# T0 遗留批量基线 harness 实施报告

## 改动文件与插桩点

### 新增 `scripts/legacy-batch/`

- `scripts/legacy-batch/cli.ts`：命令行入口。`--job <path>` 以 `dist-electron` 为应用根目录启动 Electron，并注入环境变量 `YIYIN_BATCH_JOB=<任务文件绝对路径>`；`--make-fixtures <dir>` 调用 fixtures 生成器。
- `scripts/legacy-batch/bootstrap.ts`：主进程早期引导模块。在 `@src/path`、`@src/config` 求值前读取任务文件，创建并清空隔离的 `<outDir>/userdata`，调用 `app.setPath('userData', <outDir>/userdata)`，并调用 `app.disableHardwareAcceleration()` 消除 GPU 文字光栅化的亚像素漂移。同时监听渲染进程的 `batch:ready` 消息。
- `scripts/legacy-batch/runtime.ts`：主进程批量开关与钩子注册表。`batchEnabled = Boolean(process.env.YIYIN_BATCH_JOB)`；`batchHooks` 提供 `onDump`、`onTaskStart`、`onTaskDone`，以及几何转储类型定义。
- `scripts/legacy-batch/main.ts`：批量主进程执行器。清空旧产物，应用任务文件配置（固定 `config.output = <outDir>/output`、`config.cacheDir = <outDir>/.cache`），等待渲染进程就绪，用现有 `ImageTool` 构造任务并加入现有 `imageToolQueue`，调用 `imageToolQueue.run()` 执行；写 `dump/` 与 `timing.json`，结束时关闭队列并清空 `.cache/`。
- `scripts/legacy-batch/fixtures.ts`：确定性 fixtures 生成器。使用固定种子 mulberry32 伪随机数、渐变与几何色块生成 12 张 JPEG，通过 `dist-electron/exiftool/exiftool` 写入 EXIF，并输出 `manifest.json`。
- `scripts/legacy-batch/example-job.json`：示例任务文件，包含完整配置对象（`options`、`tempFields`、`customTempFields`、`temps`、`fontMap`）与 12 张 fixtures 的输入路径，输出目录 `/tmp/yiyin-batch-out`。
- `scripts/legacy-batch/README.md`：中文使用说明、输出布局、隔离与确定性说明、已知限制。

### 修改的现有文件与插桩点

- `electron/main/index.ts`：
  - 在 `@src/path` 导入之前静态导入 `scripts/legacy-batch/bootstrap`，保证 userData 在任何路径/配置模块求值前完成重定向。
  - 在 `mainApp.start()` 之后，仅当 `process.env.YIYIN_BATCH_JOB` 设置时动态导入并执行 `runBatch(mainApp)`，失败时 `app.exit(1)`。
- `electron/main/app.ts`：
  - 批量模式跳过单例锁，允许批量进程与界面进程并存。
  - 批量模式跳过 `ready-to-show` 的 `checkAssetsUpdate()`，避免网络请求与写配置。
  - 在现有 `imageToolQueue.on` 处理器中，仅批量模式汇报 `batchHooks.onTaskStart` / `onTaskDone`（含错误）。
  - 批量模式创建窗口时设置 `opts.show = false`。
- `electron/src/modules/image-tool/index.ts`：
  - 批量模式保留渲染进程回传的文字 `segments`。
  - 在 `composite()` 中按实际合成循环记录每个文字图层的 `left`、`top`、`w`、`h` 与 `segments`，并记录最终合成的宽高、格式、质量。
  - 在 `genMainImgShadow()` 的队列处理器中接收渲染进程回传的 `maskMeta` 并保存。
  - 在 `genWatermark()` 调用 `delCacheFile()` 之前，仅批量模式通过 `batchHooks.onDump` 交出完整转储（几何、Exif、文字 PNG buffer、遮罩 PNG buffer）。
- `electron/src/modules/image-tool/interface.ts`：`Img` 增加可选 `segments` 字段（批量模式专用）。
- `electron/src/common/queue.ts`：`genMainImgShadowQueue` 的负载类型增加可选 `maskMeta` 字段（批量模式专用）。
- `electron/preload/index.ts`：仅当 `YIYIN_BATCH_JOB` 设置时额外暴露 `window.batchApi.ready()`，默认窗口 `window.api` 结构不变。
- `web/main/app.svelte`：
  - `genMainImgShadow` 回调在批量模式下回传 `maskMeta`；默认模式消息形状不变。
  - 新增 `onMount`：仅批量模式等待 `configReady` 与 `waitBatchFonts()` 完成后发送 `batch:ready`。
- `web/modules/text-tool/index.ts`：批量模式在 `createTextImg` 返回对象上附加 `segments`（每段 `type`、`value`、`src`（img 段）、`x`、`y`、`w`、`h`、`font`、`color`）；默认模式返回结构不变。
- `web/modules/image-tool/index.ts`：批量模式记录遮罩几何参数（画布宽高、`rate`、`rectX/Y`、`rectWidth/Height`、`cornerRadius`、`blur`、实际覆盖层颜色、平均亮度），通过 `getMaskMeta()` 提供；默认模式渲染与返回值不变。
- `web/store/config.ts`：导出初始配置加载完成信号 `configReady`。
- `web/util/util.ts`：批量模式收集打包字体加载 Promise；新增 `waitBatchFonts()` 等待所有字体加载完成及 `document.fonts.ready`。
- `package.json`：增加 `"batch": "node scripts/legacy-batch/cli.ts"`。

## 配置与缓存目录隔离方式

- 开关环境变量：`YIYIN_BATCH_JOB`（值为任务文件绝对路径）。
- 引导点为 `electron/main/index.ts` 最前面的静态副作用导入 `scripts/legacy-batch/bootstrap.ts`，在 `@src/path` 与 `@src/config` 求值前执行：
  - `fs.rmSync(<outDir>/userdata, { recursive: true, force: true })` 后重建；
  - `app.setPath('userData', <outDir>/userdata)`。
- 因为 `electron/src/path.ts` 的 `userDataPath` 以及 `electron/src/config.ts` 的 `config.dir`、`config.staticDir`、`config.font.path`、`config.font.dir` 都基于 `app.getPath('userData')`，重定向后配置、字体映射、素材目录、日志和 Electron 缓存全部落在隔离目录内；隔离目录中不存在旧 `config.json`，因此不会读取用户真实配置。
- 批量模式在 `applyJobConfig()` 中强制覆盖：
  - `config.output = <outDir>/output`
  - `config.cacheDir = <outDir>/.cache`
  - `config.dir = <outDir>/userdata/config.json`
  - `config.staticDir = <outDir>/userdata/static`
  - `config.font.path = <outDir>/userdata/font.json`
  - `config.font.dir = <outDir>/userdata/font`
- 任务文件中的 `options`、`tempFields`、`customTempFields`、`temps`、`fontMap` 应用到内存中的 `config`；不调用 `storeConfig()`，不写回真实用户配置。
- 结束后删除 `<outDir>/.cache` 并重建空目录；`<outDir>/output`、`<outDir>/dump` 在每次运行开始时清空，保证重复运行命名一致。

## 渲染进程就绪判据

批量模式下渲染进程在以下条件全部满足后，通过 preload 暴露的 `window.batchApi.ready()` 向主进程发送 `batch:ready` 的 IPC：

1. `web/store/config.ts` 中首次 `getConfig()` 已完成（`configReady`）。
2. `web/components/font-select` 启动时调用 `importFont` 注册的 4 个打包字体（春风楷、千图小兔、FrederickatheGreat、Neoneon）的 `FontFace.load()` Promise 全部完成并已 `document.fonts.add()`（`waitBatchFonts()`）。
3. `document.fonts.ready` 已 resolve。

主进程 `waitRendererReady()` 等到该消息后才创建任务并触发队列，超时 60 秒报错退出。

## 验收清单实测结果

### 1. 构建与示例任务

命令与输出摘要：

```
$ yarn build
BUILD_EXIT=0
dist-electron/main/app-ml7X25PD.cjs 300.93 kB
dist-electron/preload/index.js 1.28 kB
Done in 13.15s.

$ yarn batch --make-fixtures /tmp/yiyin-batch-fixtures
fixtures 已生成: /tmp/yiyin-batch-fixtures/manifest.json

$ yarn batch --job scripts/legacy-batch/example-job.json
RUN1_EXIT=0
```

产物统计（`/tmp/yiyin-batch-out`）：

- `output/`：12 个最终图片（`jpg`）。
- `dump/`：12 个输入目录，各含 `geometry.json`、`exif.json`、`mask.png`；11 个有文字的目录各含 `text_0.png`、`text_1.png`（`noexif_small_normal` 无文字图层，`texts` 为 `[]`）；文字 PNG 共 22 个。
- `timing.json` 存在，示例：`{"tasks":[6593,1815,649,1056,389,1772,2206,2298,5591,1645,1122,475],"total":15922}`。
- `.cache/` 运行结束后为空目录。

### 2. 两次运行逐字节一致

在同一任务连续运行两次后，对 `output/` 与 `dump/` 下全部文件计算 SHA-256 并比较：

```
RUN2_EXIT=0
OUTPUT_DUMP_IDENTICAL
```

（共 70 个文件，`diff /tmp/final1.sha /tmp/final2.sha` 无差异；`timing.json` 未纳入产物一致性比较，耗时随运行变化。）

额外验证 fixtures 生成器：同一目录连续生成两次，全部 12 张 JPEG 与 `manifest.json` 共 13 个文件 SHA-256 完全一致（`FIXTURES_SAME_DIR_IDENTICAL`）；不同目录生成时 JPEG 逐字节一致，`manifest.json` 仅 `path` 字段因输出目录不同而不同。

### 3. 真实用户配置目录不变

批量运行前后对比真实用户配置目录 `~/Library/Application Support/yiyin` 下全部 22 个文件的 `mtime` 与路径：

```
USERDATA_UNCHANGED_RUN1
USERDATA_UNCHANGED_RUN2
```

两次批量运行均未修改真实用户配置目录内任何文件的修改时间。

### 4. 默认路径行为未改变

`git diff` 逐 hunk 检查：所有新增主进程与渲染进程逻辑均位于 `batchEnabled` / `process.env.YIYIN_BATCH_JOB` / `window.batchApi` 条件内；未设置开关时：

- 不重定向 `userData`，不跳过单例锁与版本检查，窗口显示设置不变。
- 不发送/处理批量钩子，不写入转储。
- 渲染进程返回的 `textImgList` 与 `genMainImgShadow` 消息形状不变。
- `window.api` 结构不变，仅额外增加按环境变量条件暴露的 `window.batchApi`。
- 现有队列、管线代码路径保持原样。

### 5. 三张暗图覆盖层颜色

`geometry.json` 的 `mask` 段实测：

| 输入 | 平均亮度 | `overlayColor` |
|---|---|---|
| `canon_r5_square_dark.jpg` | 8.35 | `rgba(180, 180, 180, 0.2)` |
| `fujifilm_xt5_pano_dark2.jpg` | 16.77 | `rgba(158, 158, 158, 0.2)` |
| `dji_fc3582_small_dark3.jpg` | 28.15 | `rgba(128, 128, 128, 0.2)` |
| 其余普通图 | 110.42–152.89 | `rgba(0, 0, 0, 0.2)` |

三张暗图分别对应三个不同分支，普通图为 `rgba(0, 0, 0, 0.2)`。

### 6. Orientation 6 输出方向

`nikon_z62_orientation6.jpg` 原始存储尺寸 6048×4024，EXIF Orientation=6：

```
geometry.input: width=6048 height=4024 orientation=6 orientedWidth=4024 orientedHeight=6048
geometry.bg: 4818x7240
geometry.composite: width=4818 height=7240 format=jpeg quality=100
file output/nikon_z62_orientation6.jpg:
  ... orientation=upper-left ... 4818x7240 ...
```

输出图片已按旋转后的竖图方向生成（4818×7240），且输出 EXIF 中方向为 `upper-left`（已转正）。

### 其他检查

- `npx eslint` 对新增 `scripts/legacy-batch` 文件及修改的主进程/渲染进程文件（`web/store/config.ts` 除外）退出码 0；`web/store/config.ts` 存在基线遗留的 `DefaultConfig` 未使用导入告警（本次改动前已存在，未顺手修改）。
- `yarn tsc --noEmit` 在仓库基线上即存在大量 `moduleResolution: nodenext` 与路径别名相关报错（未修改前已存在），不属于本次改动引入；本次未修改 `tsconfig.json`。

## 已知限制与未做事项

- `yarn batch --job` 依赖 `yarn build` 产物，且 CLI 以 `dist-electron` 为应用根目录启动 Electron（生产路径下的 `web/`、`preload/`、`exiftool/` 都在 `dist-electron` 下）。
- 批量模式关闭了 Electron 硬件加速，以确保 canvas 文字光栅化跨重复运行逐字节一致；这可能与界面在开启 GPU 加速时的个别矢量文字抗锯齿像素略有差异。
- 同一任务中若两个输入文件名（去扩展名后）相同，`dump/` 子目录会互相覆盖；当前示例与 fixtures 均唯一命名，未做额外去重。
- 任务文件中的 `output`、`cacheDir`、`dir`、`staticDir`、`font` 路径字段会被批量模式固定覆盖；自定义字体映射不携带字体文件，只能使用隔离 `userData/font` 下存在的文件或打包字体。
- `timing.json` 只记录每任务耗时与总耗时，未实现背景段落中提到的峰值内存统计（任务书交付物与验收清单未列出该字段，按最小范围未增加）。
- 未添加新的 npm 依赖，未执行任何 git 提交、推送、分支切换操作；所有改动保留在工作区。
