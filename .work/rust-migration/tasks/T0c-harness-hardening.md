# T0c — 遗留批量 harness 补强

## 背景

T0 交付的批量 harness 已通过评审（两次运行逐字节一致、用户目录不受影响、默认路径行为不变）。基线入账与后续 parity 还缺四样东西，本任务补齐。改动集中在 `scripts/legacy-batch/`，主进程与渲染进程的插桩点尽量不动。

先读：`scripts/legacy-batch/` 全部文件、`.work/rust-migration/tasks/T0/omp-report.md`、`electron/src/config.ts`、`web/store/config.ts`、`electron/src/modules/router/query.ts`。

## 要补的四件事

### 1. 峰值内存

批量运行期间（从投递第一个任务前到全部任务结束）每隔 200 毫秒采样一次 `app.getAppMetrics()`，把所有进程的 `workingSetSize` 相加得到 instantaneous 值，记录其峰值与对应的进程数。`timing.json` 变为：

```json
{
  "tasks": [1234, 5678],
  "total": 9000,
  "peakWorkingSetKb": 812345,
  "processCountAtPeak": 6
}
```

采样用 `setInterval`，结束时 `clearInterval`。采样本身不能阻塞任务。

### 2. 生效配置落盘

任务配置应用完之后，把主进程 `config` 对象按 `storeConfig` 同样的格式（两空格缩进）写到 `<outDir>/effective-config.json`。这是 T3 对照遗留默认值的黄金文件，也是排查「任务配置有没有生效」的依据。

### 3. 配置应用的时序

现状：`applyJobConfig` 在 `mainApp.start()` **之后**才改 `config.options`，而渲染进程在页面加载时就通过 `getConfig` 读走了一份配置。之后渲染层的 config store 一旦发生变化，会经 `setConfig` 把它手里那份写回主进程，可能覆盖任务配置。

要求二选一，并在报告里说明选了哪种与依据：

- **优先**：把任务配置的应用提前到窗口创建之前，让渲染进程首次读到的就是任务配置。
- 退路：若做不到，在批量模式下让渲染层不自动回写（例如跳过 `setConfig`），并用实测证明任务配置全程有效。

实测方法：用一个 `options` 与默认值明显不同的任务（例如 `bg_rate_show: true`、`bg_rate: {w: 1, h: 1}`、`solid_bg: true`），检查 `effective-config.json` 与各 `geometry.json` 的 `bg` 尺寸都体现了任务配置。

### 4. 同名输入保护

同一任务里两个输入去扩展名后同名时，转储目录会互相覆盖。改为启动前检查，遇到重名直接以非零码退出并打印冲突的文件名。

## 硬约束

1. T0 的两条硬约束继续有效：只做插桩，不带开关时行为不变；不加 npm 依赖。
2. 耗时口径不变：`tasks` 仍是每个任务从开始处理到结束的毫秒数，`total` 仍是整批墙钟时间。峰值内存采样不得改变这两个数的算法。
3. 不要执行任何 git 提交或推送。

## 验收清单

评审人实测：

1. `yarn build` 后跑 `scripts/legacy-batch/example-job.json`，退出码 0；`timing.json` 含 `peakWorkingSetKb` 与 `processCountAtPeak`；`effective-config.json` 存在且是两空格缩进的合法 JSON。
2. 连续两次运行，`output/` 与 `dump/` 下文件哈希全等；`effective-config.json` 两次相同。
3. 第 3 条的实测：非默认 `options` 的任务，`effective-config.json` 与 `geometry.json` 一致体现了任务配置。
4. 构造一个两输入同名的任务，退出码非零，输出里有冲突文件名。
5. `git diff` 逐 hunk 核对：不带开关时行为不变；主进程与渲染进程里 T0 已有的插桩点若被改动，逐处说明原因。
6. 用户真实配置目录（`~/Library/Application Support/yiyin`）文件修改时间在批量运行前后不变。

## 实施报告

`.work/rust-migration/tasks/T0c/omp-report.md`：四件事各自的实现位置；第 3 条选了哪种方案与实测证据；验收清单实测结果；对 README 的改动。
