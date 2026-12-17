# T0c 遗留批量 harness 补强实施报告

## 改动文件

- `scripts/legacy-batch/main.ts`：新增 `prepareBatch()` 与峰值内存采样；`timing.json` 增加 `peakWorkingSetKb`、`processCountAtPeak`；写出 `effective-config.json`。
- `scripts/legacy-batch/cli.ts`：启动 Electron 前检查同名输入，冲突时非零退出并打印冲突文件名。
- `scripts/legacy-batch/README.md`：补充 `effective-config.json`、`timing.json` 新字段、配置应用时序说明与同名输入保护。
- `electron/main/index.ts`：批量模式下在 `mainApp.start()` 之前调用 `prepareBatch()`，从 `@src/config` 加载之后、窗口创建之前应用任务配置。

未改动 T0 在主进程与渲染进程里的其他插桩点（`electron/main/app.ts`、转储逻辑、队列、preload、`web/*` 等均保持 T0 状态）；未执行任何 git 提交或推送，未添加依赖。`.gitignore` 的改动并非本次任务所做，未触碰。

## 四件事的实现位置

### 1. 峰值内存

`scripts/legacy-batch/main.ts`：新增 `MemoryPeak` 类型与 `sampleMemory()`。`runBatch()` 在 `totalStart` 之后（投递第一个任务前）先采样一次，并用 `setInterval(sampleMemory, 200, peak)` 每 200 毫秒采样一次；回调通过 `app.getAppMetrics()` 同步读取全部进程的 `memory.workingSetSize` 并求和，仅在超过历史峰值时记录总和与进程数。全部任务 `Promise.allSettled` 完成后（或等待渲染进程就绪失败抛错时）在 `finally` 中 `clearInterval(memoryTimer)`。采样本身只做数组遍历与整数相加，不阻塞任务。`timing.json` 的 `tasks` 与 `total` 计算方式未变：`tasks` 仍为每个任务的起止毫秒数，`total` 仍为整批墙钟时间。

### 2. 生效配置落盘

`scripts/legacy-batch/main.ts` 的 `prepareBatch()`：在 `applyJobConfig(job.config, outDir)` 之后立即把主进程 `config` 对象以两空格缩进写入 `<outDir>/effective-config.json`（`JSON.stringify(config, null, 2)` 加末尾换行），字段结构与 `storeConfig` 写出的配置文件一致。

### 3. 配置应用的时序

采用**优先方案**：把任务配置的应用提前到窗口创建之前。

- 新增 `prepareBatch()`，承担原先 `runBatch()` 中清空产物目录与 `applyJobConfig()` 的职责，并写入 `effective-config.json`。
- `electron/main/index.ts` 批量分支中改为先 `prepareBatch()`，再 `await mainApp.start()`（窗口在 `start()` 内创建），最后 `await runBatch(mainApp)`。
- 依据：渲染进程在页面加载时就会调用 `getConfig()` 读取主进程配置；提前应用后，渲染进程首次读到的就是任务配置，之后即使 store 变化触发 `setConfig` 回写，写入的也是同一份任务配置，不存在被默认值覆盖的窗口期。非批量分支仍直接 `await mainApp.start()`，行为不变。

实测证据：构造非默认任务，`options` 设为 `bg_rate_show: true`、`bg_rate: {w: 1, h: 1}`、`solid_bg: true`，输入为 `nikon_z62_landscape.jpg` 与 `canon_r5_square_dark.jpg`，输出到 `/tmp/yiyin-batch-custom-out`。结果：

- `effective-config.json` 中 `bg_rate_show=true`、`bg_rate={"w":1,"h":1}`、`solid_bg=true`。
- 两个输入的 `geometry.json` 背景均为正方形：`nikon_z62_landscape` 的 `bg` 为 `6720×6720`，`canon_r5_square_dark` 的 `bg` 为 `3593×3593`，与 `bg_rate: {w: 1, h: 1}` 一致。
- 本次运行渲染进程未触发 `setConfig` 回写（隔离 `userdata/` 下未生成 `config.json`），主进程配置始终为任务配置。

### 4. 同名输入保护

`scripts/legacy-batch/cli.ts` 的 `runJob()`：在启动 Electron 子进程之前解析任务文件的 `inputs`，对每个输入取 `path.parse(path.basename(input)).name`（去扩展名后的文件名）；发现重复时在 stderr 打印 `输入文件名冲突（去扩展名后同名）: <冲突名列表>`，设置 `process.exitCode = 1` 并立即返回，不启动应用。

## 验收清单实测结果

1. **构建与示例任务**：`yarn build` 退出码 0；`yarn batch --job scripts/legacy-batch/example-job.json` 退出码 0。`timing.json` 含 `peakWorkingSetKb`（如 `2429136`、`2306352`）与 `processCountAtPeak`（`4`）；`tasks` 长度 12、`total` 为正整数。`effective-config.json` 存在，内容以两空格缩进（首行 `  "version": "1.7.1"`），为合法 JSON。
2. **重复运行一致**：连续两次运行示例任务，`output/` 与 `dump/` 下共 70 个文件 SHA-256 逐项相同（`OUTPUT_DUMP_IDENTICAL`）；`effective-config.json` 两次 SHA-256 相同（`EFFECTIVE_SAME`）。
3. **非默认配置生效**：见第 3 节实测，`effective-config.json` 与两个 `geometry.json` 的 `bg` 尺寸均体现 `bg_rate: {w: 1, h: 1}` 等任务配置。
4. **同名输入**：构造 `/tmp/t0c-dup/same.jpg` 与 `/tmp/t0c-dup/same.png` 两个输入的任务，`yarn batch --job /tmp/t0c-dup-job.json` 退出码 1，输出 `输入文件名冲突（去扩展名后同名）: same`，且未创建输出目录、未启动 Electron。
5. **diff 核对**：本次对现有文件的唯一改动是 `electron/main/index.ts`，仅将批量分支中的 `mainApp.start()` 调整到 `prepareBatch()` 之后并在 `runBatch()` 之前，非批量分支保持原样；T0 的主进程与渲染进程插桩点均未改动。新增逻辑均在 `batchEnabled` / `YIYIN_BATCH_JOB` 条件内，不带开关时行为不变。
6. **真实用户配置目录**：运行前后对 `~/Library/Application Support/yiyin` 下全部 15 个文件记录路径与 `mtime` 并对比，结果完全一致（`USERDATA_UNCHANGED`）。

## 检查与验证命令

- `npx eslint scripts/legacy-batch/main.ts scripts/legacy-batch/cli.ts electron/main/index.ts`：退出码 0。
- `yarn build`：退出码 0。
- 上述示例任务两次运行、自定义配置任务、同名输入任务均按验收清单实测通过。
- `tsc --noEmit` 未运行（仓库基线已有大量 `moduleResolution: nodenext` 与路径别名报错，T0 报告已记录，本次未改动 tsconfig）。

## README 改动

- 概述补充「生效配置快照与耗时/内存数据」。
- 输出目录新增 `effective-config.json`，`timing.json` 说明改为含 `peakWorkingSetKb`、`processCountAtPeak`，并给出字段含义与 200 毫秒采样口径。
- 隔离与确定性部分补充：任务配置在创建窗口前应用，应用后立即写出 `effective-config.json`。
- 移除「同名输入互相覆盖」的已知限制，新增「同名输入保护」小节说明启动前拒绝并打印冲突文件名。
