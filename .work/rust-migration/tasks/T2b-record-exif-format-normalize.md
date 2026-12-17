# T2b — 补录 exif-format 与 normalize（parity 层探针续）

## 背景

T2 的探针报告（`.work/rust-migration/tasks/T2/omp-report.md`）结论：`common/modules/exif-format/` 与 `common/utils/object.ts` 的 `normalize` 录不了。原因是 rust-anything 的 `bridge` 要求单元的每个导出都是普通函数，而前者是带继承与访问器的 class，后者是泛型函数。

这两处恰恰是最需要对照的逻辑：`ExifFormat` 决定水印上显示的厂商与机型文案，分支多、特化多；`normalize` 决定配置加载时怎么补默认值。只靠 12 张夹具做端到端对照，覆盖不到那些特化分支。

解决办法是写一层薄包装，把 class 和泛型函数包成普通函数，对包装模块做 `bridge` 与 `record`。包装模块不是遗留代码，也不改遗留代码，放在 `.work/rust-migration/p1/` 下。

## 硬约束

1. rust-anything 只允许 `bridge`、`record`、`map`、`doctor`。`build`、`diff`、`fuzz` 留给 T3，本任务不跑。**禁止** `setup`、`enable`、`disable`、`go`、`app`、`shadow`、`lift`。
2. 不改任何遗留源文件。新增文件只允许出现在 `.work/rust-migration/p1/`、`rust/`、`.work/rust-migration/tasks/T2b/`。
3. 保护根配置文件：根 `Cargo.toml`、`Cargo.lock`、`deny.toml`、`clippy.toml`、`rust-toolchain.toml`、`package.json`、`tsconfig.json`、`svelte.config.ts`、`vite.config.ts`、`eslint.config.ts`、`.gitignore`，以及 T2 已录好的 `rust/*-rs/cases.jsonl`，一律不动。工具若改写了，用 `git diff` 看清后恢复，并记进报告。
4. 不要执行任何 git 提交或推送。
5. Python 一律 `uv run python3`。

## 目标

### 1. exif-format 的包装

`.work/rust-migration/p1/exif-format-entry.ts`，从仓库的 `common/modules/exif-format` 导入 `ExifFormat`，导出两个普通函数：

- `formatField(exif: Record<string, unknown>, key: string): unknown`。先把 `exif` 深拷贝一份（构造函数会改写入参的 `Make`），再返回 `new ExifFormat(copy)._[key]?.()` 的结果。返回值保留原始类型：字符串、数字或 `undefined`。
- `formatAll(exif: Record<string, unknown>): Record<string, unknown>`。对下面 14 个键各调一次 `formatField`，按键的顺序放进一个对象。

14 个键：`Make`、`Model`、`LensMake`、`LensModel`、`FNumber`、`ISO`、`FocalLength`、`FocalLengthIn35mmFormat`、`ExposureTime`、`DateTimeOriginal`、`ExposureCompensation`、`WhiteBalance`、`ExposureProgram`、`MeteringMode`。

签名里的类型用 `Record<string, unknown>` 与 `unknown` 这类具体类型，不要用泛型，也不要让 class 出现在导出签名里，否则 `bridge` 还会拒绝。

### 2. normalize 的包装

`.work/rust-migration/p1/normalize-entry.ts`，从仓库的 `common/utils/object.ts` 导入 `normalize`，导出一个非泛型的普通函数 `normalizeConfig(origin: unknown, model: unknown): unknown`，内部直接调用它。

### 3. 桥接与录制

对两个包装模块分别 `bridge` 与 `record`，crate 放在 `rust/exif-format-rs/` 与 `rust/normalize-rs/`。加载办法照 T2 报告第三节：用仓库自带的 esbuild 打成 CJS，再 `record --module` 指向打包产物。路径别名（`@common/...`）在 esbuild 里用 `--alias` 或 tsconfig 的 `paths` 解析。

### 4. 手写输入（`--inputs`）

**exif**：以一份真实的 EXIF 对象为底（取 `.work/rust-migration/golden/default/dump/sony_a7m4_square/exif.json`），每次只改一个字段，遍历下面的取值，生成 `formatField` 与 `formatAll` 两组输入。

- `Make` 与 `Model` 的组合，覆盖三家特化与通用分支：

  | Make | Model |
  |---|---|
  | `NIKON CORPORATION` | `NIKON Z 6_2`、`NIKON Z 6_3`、`NIKON Z fc`、`NIKON Zf`、`NIKON Z 8`、`COOLPIX P1000`、`Z 30`、`Z`、``（空串） |
  | `SONY` | `ILCE-7M4`、`ILCE-7RM5`、`DSC-RX100M7`、`ILCE-1`、`` |
  | `Canon`、`FUJIFILM`、`DJI`、`Apple`、`Panasonic`、`LEICA` | `Canon EOS R5`、`X-T5`、`FC3582`、`iPhone 15 Pro`、`DC-S5`、`M11` |
  | `NIKON`（前后带空格）、`nikon`、`NIKON CORPORATION`（重复出现） | `NIKON Z 6_2` |

- 数值与真假值类字段（`ExposureTime`、`FNumber`、`FocalLength`、`FocalLengthIn35mmFormat`、`ISO`、`ExposureCompensation`）各取：`"2.8"`、`2.8`、`"1/125"`、`0.008`、`"0.008"`、`0.5`、`"0.5"`、`"0.033333"`、`1`、`"1"`、`0`、`"0"`、`""`、`null`、`undefined`（输入里用 `{"$undefined":true}`，照 T2 录制文件里的写法）、`"abc"`、`"-1"`、`"1e3"`、`"Infinity"`、`NaN`。
- 文案类字段（`DateTimeOriginal`、`WhiteBalance`、`ExposureProgram`、`MeteringMode`、`LensMake`、`LensModel`）各取：正常值、`""`、`null`、`undefined`、带首尾空格的值。`MeteringMode` 额外取 `Evaluative`、`Multi-segment`、`Spot`、`Partial`、`Average`、`Center-weighted average`、`Highlight-weighted`、`Multi`、`Pattern`、`Center`。
- `formatField` 的 `key` 另外取一个不存在的键（如 `NoSuch`）与一个小写键（`make`），记录真实返回。

**normalize**：模型用 `electron/src/config.ts` 里 `getConfig()` 在不读文件时得到的那份默认配置的结构（在包装模块里用 esbuild 打包时无法直接调用带 Electron 依赖的模块，就把 `DefaultConfig`、`getDefConf` 的结构抄成一份字面量放进 `.work/rust-migration/p1/normalize-model.json`，并在报告里说明抄自哪里、如何核对一致）。`origin` 取这些：

- `{}`；
- 只有 `options` 且只有两三个键；
- `temps` 里的模板带一个模型里没有的键（如 `height`）；
- `tempFields` 数组里混入非对象元素（字符串、数字）与缺少大半键的对象；
- 数值字段写成字符串（`"quality": "90"`）、`bg_rate` 写成数组、`versionUpdateInfo` 为 `null`；
- 顶层带多余键、`options` 为字符串。

## 验收清单

评审人实测：

1. `rust/exif-format-rs/cases.jsonl` 至少 300 行，`rust/normalize-rs/cases.jsonl` 至少 40 行。两份文件里没有因为模块加载失败而抛错的用例；`ExifFormat` 内部真实抛错的用例可以保留，但要在报告里列出数量与原因。
2. 抽查用例内容：能找到 `NIKON CORPORATION` + `NIKON Z 6_2` 的输出、`SONY` + `ILCE-7M4` 的输出（应为 `α7m4`）、`ExposureTime` 为 `0.008` 时的输出（形如 `1/125`）。
3. 报告里有可复现的打包、桥接、录制命令，以及两个包装模块的完整源码或路径。
4. `git status --short` 中没有遗留文件被修改；硬约束第 3 条列出的文件内容不变。
5. `rust-anything map .` 的输出更新到 `.work/rust-migration/tasks/T2b/map.txt`。

## 实施报告

`.work/rust-migration/tasks/T2b/omp-report.md`：包装模块说明；输入设计；命令；用例数与抽查样例；真实抛错的用例清单；没做的事。
