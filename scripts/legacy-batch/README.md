# 遗留批量基线 harness

用于在不打开可见窗口的情况下，让原版 Electron 应用跑完与界面「生成印框」相同的管线，产出黄金输出图片、几何转储、生效配置快照与耗时/内存数据。仅在设置环境变量 `YIYIN_BATCH_JOB` 时启用；未设置时应用行为与原先一致。

## 用法

先构建，再生成 fixtures 与运行任务：

```bash
yarn build
yarn batch --make-fixtures /tmp/yiyin-batch-fixtures
yarn batch --job scripts/legacy-batch/example-job.json
```

`scripts/legacy-batch/example-job.json` 假定 fixtures 位于 `/tmp/yiyin-batch-fixtures`，输出到 `/tmp/yiyin-batch-out`。任务文件格式：

```json
{
  "config": { "options": {}, "tempFields": [], "customTempFields": [], "temps": [], "fontMap": {} },
  "inputs": ["/abs/a.jpg"],
  "outDir": "/abs/out"
}
```

`inputs` 中的路径可以是绝对路径或相对当前工作目录的路径（运行时解析为绝对路径）。

## 输出目录

```
<outDir>/
  output/<文件名>.jpg|webp     # 命名沿用 getFileName
  dump/<输入文件名去扩展名>/
    geometry.json
    exif.json
    text_0.png, text_1.png ... # 与 geometry.texts 顺序一致
    mask.png
  effective-config.json        # 任务配置应用后的主进程配置（两空格缩进）
  timing.json                  # 逐任务耗时、总耗时与峰值内存
  userdata/                    # 隔离的 Electron userData（含配置、字体、素材、日志）
  .cache/                      # 运行期缓存，结束后清空
```

`timing.json` 格式：

```json
{
  "tasks": [1234, 5678],
  "total": 9000,
  "peakWorkingSetKb": 812345,
  "processCountAtPeak": 6
}
```

- `tasks`：每个输入从开始处理到结束的毫秒数，顺序与 `inputs` 一致。
- `total`：整批墙钟时间（毫秒）。
- `peakWorkingSetKb`：运行期间每 200 毫秒调用一次 `app.getAppMetrics()`，所有进程 `workingSetSize` 之和（KB）的峰值。
- `processCountAtPeak`：取得峰值时的进程数。

每次运行会清空 `output/`、`dump/`、`.cache/` 和隔离的 `userdata/`，保证同一任务重复运行得到逐字节一致的产物；`timing.json` 中的耗时与内存采样除外。

## 隔离与确定性

- 启动入口为 `scripts/legacy-batch/cli.ts`，通过环境变量 `YIYIN_BATCH_JOB=<任务文件绝对路径>` 启动 Electron。
- 主进程最先执行 `scripts/legacy-batch/bootstrap.ts`，在 `@src/path`、`@src/config` 求值前调用 `app.setPath('userData', <outDir>/userdata)`，并关闭硬件加速以避免 GPU 文字光栅化的亚像素漂移。
- 批量模式覆盖 `config.output = <outDir>/output`、`config.cacheDir = <outDir>/.cache`；配置、字体映射、素材目录默认位于隔离 `userData` 下。
- 任务配置（`config` 中的 `options`、`tempFields`、`customTempFields`、`temps`、`fontMap`）在创建窗口之前应用到主进程 `config`，因此渲染进程首次 `getConfig()` 读到的就是任务配置；应用后立即把主进程 `config` 以两空格缩进写入 `<outDir>/effective-config.json`，供对照遗留默认值与排查配置生效情况。
- 等待渲染进程初始配置加载完成、所有打包字体 `load()` 完成并加入 `document.fonts` 后，才发送 `batch:ready` 开始投递任务。

## fixtures

`yarn batch --make-fixtures <dir>` 使用固定种子的伪随机数、渐变与几何色块生成 12 张 JPEG，并调用 `dist-electron/exiftool` 写入 EXIF。覆盖 NIKON / SONY / Canon / Fujifilm / DJI / Apple 与无 EXIF，尺寸覆盖横图、竖图、方图、全景、小图及一张 Orientation=6，亮度覆盖 `<15`、`15-20`、`20-40` 与普通档位。同目录重复生成时图片与 `manifest.json` 逐字节一致。

## 同名输入保护

同一任务里若两个输入去扩展名后同名，`dump/` 子目录会互相覆盖。CLI 在启动 Electron 之前检查全部输入的 basename 去扩展名结果，发现冲突时以非零退出码结束并在 stderr 打印冲突的文件名，不会启动应用。

## 已知限制

- 自定义字体映射只读取隔离 `userData/font` 下的文件；任务文件本身不携带字体二进制。
- 任务配置中的 `output`、`cacheDir`、`dir`、`staticDir`、`font` 路径字段会被批量模式固定覆盖。
