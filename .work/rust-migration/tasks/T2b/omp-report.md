# T2b — 补录 exif-format 与 normalize 探针报告

本任务为 `common/modules/exif-format/` 与 `common/utils/object.ts` 的 `normalize` 写了薄包装模块，并用 rust-anything 5.2.0 的 `bridge`、`record`、`map` 完成补录。只新增 `.work/rust-migration/p1/`、`.work/rust-migration/tasks/T2b/` 与 `rust/exif-format-rs/`、`rust/normalize-rs/` 下的文件，没有改任何遗留源码，没有执行 `build` / `diff` / `fuzz`，也没有执行任何 git 提交、推送、分支操作。

## 一、包装模块说明与源码

包装模块都放在 `.work/rust-migration/p1/`，通过 `@common/*` 路径别名导入遗留模块（esbuild 用 `--tsconfig=tsconfig.json` 解析 `paths`）。

### 1. `.work/rust-migration/p1/exif-format-entry.ts`

- 导出 `formatField(exif: Record<string, unknown>, key: string): unknown`：先用递归 `clone` 深拷贝 `exif`（保留 `undefined`、`NaN`、`null` 等原始值，不改变输入对象；构造函数会在入参上改写 `Make`），再构造 `new ExifFormat(copy)`，从 `._` 实例取 `key` 方法并调用，返回原始类型（字符串、数字或 `undefined`）。键不存在时可选调用返回 `undefined`。
- 导出 `formatAll(exif: Record<string, unknown>): Record<string, unknown>`：按固定顺序对 14 个键各调一次 `formatField`（`Make`、`Model`、`LensMake`、`LensModel`、`FNumber`、`ISO`、`FocalLength`、`FocalLengthIn35mmFormat`、`ExposureTime`、`DateTimeOriginal`、`ExposureCompensation`、`WhiteBalance`、`ExposureProgram`、`MeteringMode`），按键序放入对象返回。
- 导出签名只使用 `Record<string, unknown>`、`string`、`unknown`，不出现泛型与 class，因此 `bridge` 接受。

完整源码见 `.work/rust-migration/p1/exif-format-entry.ts`（63 行）。

### 2. `.work/rust-migration/p1/normalize-entry.ts`

- 从 `@common/utils/object` 导入 `normalize`，导出非泛型普通函数 `normalizeConfig(origin: unknown, model: unknown): unknown`，函数体直接 `return normalize(origin, model)`。

完整源码见 `.work/rust-migration/p1/normalize-entry.ts`（13 行）。

### 3. `normalize-model.json` 的来源与核对

`.work/rust-migration/p1/normalize-model.json` 不是手抄的结构，而是用 `.work/rust-migration/tasks/T2b/build-model.mjs` 直接对 `electron/src/config.ts` 打包求值得到的：

- 用仓库自带的 esbuild 打包 `electron/src/config.ts`；
- 插件把 `./path`（Electron 路径依赖，`electron/src/path.ts` 需要 `electron`、`import.meta.env`）替换成固定字符串 stub：`userDataPath = '/Users/kamasylvia/Library/Application Support/yiyin'`、`getPath('pictures') = '/Users/kamasylvia/Pictures'`、`getPath('temp') = '/tmp'`、其它返回 `userDataPath`；
- 把 `node:fs` 换成不读写的 stub（`existsSync` 恒 false、`mkdirSync` 空操作等），避免创建任何目录或读真实配置；
- 用 `define` 注入 `import.meta.env = { VITE_VERSION: '1.7.1', DEV: false }`（`VITE_VERSION` 取 `.env.local` 的 `1.7.1`）；
- 然后调用导出的 `getConfig(true)`（`def = true`，不读配置文件）并把返回值写入 `normalize-model.json`。

因此模型里的结构、默认值（`options` 21 个键、`tempFields` 15 项、`customTempFields` 空数组、`temps` 3 项、`versionUpdateInfo`）都来自实际 `DefaultConfig` / `getConfModel` / `getDefConf` / `getDefOptionItem` / `getDefTemp` 代码路径；只有依赖 Electron/环境的三类值由上述 stub 决定：路径字符串（`dir`、`output`、`cacheDir`、`staticDir`、`font.path`、`font.dir`）与 `version`（`1.7.1`）。复核方式：重新运行 `node .work/rust-migration/tasks/T2b/build-model.mjs` 会生成逐字节相同的 `normalize-model.json`（同一份 stub 与同一版源码）。

## 二、输入设计

生成脚本：`.work/rust-migration/tasks/T2b/gen_inputs.py`（`uv run python3 .work/rust-migration/tasks/T2b/gen_inputs.py`）。输出两份 JSONL。

### exif（`inputs-exif.jsonl`，474 条）

以 `.work/rust-migration/golden/default/dump/sony_a7m4_square/exif.json` 为底对象，每次只改一个字段；特殊值按录制文件约定编码：`{"$undefined":true}`、`{"$num":"NaN"}`。

- `Make` / `Model` 组合 54 组：`NIKON CORPORATION` 配 9 个机型（含空串）、`SONY` 配 5 个机型（含空串）、`Canon`/`FUJIFILM`/`DJI`/`Apple`/`Panasonic`/`LEICA` 各配 6 个机型、以及 ` NIKON `、`nikon` 与重复的 `NIKON CORPORATION` 组合。每组都产出 `formatField(..., "Model")`、`formatField(..., "Make")` 与 `formatAll(...)` 各 1 条，共 162 条。
- 数值与真假值类 6 个字段（`ExposureTime`、`FNumber`、`FocalLength`、`FocalLengthIn35mmFormat`、`ISO`、`ExposureCompensation`）各取 20 个值（`"2.8"`、`2.8`、`"1/125"`、`0.008`、`"0.008"`、`0.5`、`"0.5"`、`"0.033333"`、`1`、`"1"`、`0`、`"0"`、`""`、`null`、undefined、`"abc"`、`"-1"`、`"1e3"`、`"Infinity"`、`NaN`），每个值生成 `formatField` 与 `formatAll` 各 1 条，共 240 条。
- 文案类 6 个字段（`DateTimeOriginal`、`WhiteBalance`、`ExposureProgram`、`MeteringMode`、`LensMake`、`LensModel`）各取正常值、`""`、`null`、undefined、带首尾空格的值，每个值生成 `formatField` 与 `formatAll` 各 1 条，共 60 条。
- `MeteringMode` 额外取 10 个值（`Evaluative`、`Multi-segment`、`Spot`、`Partial`、`Average`、`Center-weighted average`、`Highlight-weighted`、`Multi`、`Pattern`、`Center`），共 10 条 `formatField`。
- `formatField` 的 `key` 额外取 `NoSuch` 与 `make`，共 2 条。

### normalize（`inputs-normalize.jsonl`，90 条）

模型固定为 `normalize-model.json`；`origin` 覆盖任务书列出的六类并扩展了嵌套变体：

- `{}`；
- 只有 `options` 且只有 2~3 个键（6 条），以及逐项覆盖 `options` 各键的变体（34 条）；
- `temps` 模板带模型没有的键 `height`（含多模板、嵌套 `font` 多余键、极简模板对象，5 条）；
- `tempFields` / `customTempFields` 混入字符串、数字、`null`、布尔与非对象以及缺大半键的稀疏对象（10 余条）；
- 数值字段写成字符串（`"quality":"90"` 等）、`bg_rate` 写成数组、`versionUpdateInfo` 为 `null`；
- 顶层多余键、`options` 为字符串；另外补充了 `font`/`versionUpdateInfo`/`options` 为 `null` 等边界。

## 三、可复现命令

全部在仓库根执行。

### 1. 打包包装模块为 CJS

```bash
mkdir -p .work/rust-migration/p1/build
./node_modules/.bin/esbuild .work/rust-migration/p1/exif-format-entry.ts \
  --bundle --platform=node --format=cjs --tsconfig=tsconfig.json \
  --outfile=.work/rust-migration/p1/build/exif-format-entry.cjs
./node_modules/.bin/esbuild .work/rust-migration/p1/normalize-entry.ts \
  --bundle --platform=node --format=cjs --tsconfig=tsconfig.json \
  --outfile=.work/rust-migration/p1/build/normalize-entry.cjs
```

### 2. 生成 normalize 模型与手写输入

```bash
node .work/rust-migration/tasks/T2b/build-model.mjs
uv run python3 .work/rust-migration/tasks/T2b/gen_inputs.py
```

### 3. 桥接

`bridge` 的源码扫描会跳过以 `.` 开头的目录，直接以仓库根 + `.work/...` 传参会报 `no unit or source file`。因此把桥接根设为存放包装模块的 `.work/rust-migration/p1`，单元名为包装文件名，crate 输出到 `rust/`，并显式指定 `--kind napi` 与 T2 的 crate 保持一致（不指定时因该根目录无 `package.json`，工具自动选 `wasm-bindgen`）。

```bash
rust-anything bridge .work/rust-migration/p1 exif-format-entry.ts \
  --out rust/exif-format-rs --name exif-format-rs --kind napi
rust-anything bridge .work/rust-migration/p1 normalize-entry.ts \
  --out rust/normalize-rs --name normalize-rs --kind napi
```

### 4. 录制

`--count 0` 表示不生成随机输入，只录手写 `--inputs`（本任务用例全部来自手写输入，便于逐条审阅）。

```bash
RUST_ANYTHING_CASE_TIMEOUT=2 rust-anything record rust/exif-format-rs \
  --module .work/rust-migration/p1/build/exif-format-entry.cjs \
  --inputs .work/rust-migration/tasks/T2b/inputs-exif.jsonl --count 0
rust-anything record rust/normalize-rs \
  --module .work/rust-migration/p1/build/normalize-entry.cjs \
  --inputs .work/rust-migration/tasks/T2b/inputs-normalize.jsonl --count 0
```

### 5. 地图

```bash
rust-anything map . > .work/rust-migration/tasks/T2b/map.txt
```

## 四、用例数与抽查样例

- `rust/exif-format-rs/cases.jsonl`：474 行（`formatField` 270、`formatAll` 204），`Recorded 474 cases (0 threw)`。
- `rust/normalize-rs/cases.jsonl`：90 行（`normalizeConfig` 90），`Recorded 90 cases (0 threw)`。
- 两份文件每行字段均为 `args, fn, ok, post`，没有抛错记录，也没有模块加载失败用例。

抽查（直接取自 `cases.jsonl`）：

1. `NIKON CORPORATION` + `NIKON Z 6_2`，`formatField(..., "Model")` 的 `ok` 为 `" ℤ 6 II"`（前导空格是原实现 `replace('NIKON','')` 后切分保留的真实行为）。
2. `SONY` + `ILCE-7M4`，`formatField(..., "Model")` 的 `ok` 为 `"α7m4"`。
3. `ExposureTime: 0.008`，`formatField(..., "ExposureTime")` 的 `ok` 为 `"1/125"`。
4. `formatField(base, "NoSuch")` 与 `formatField(base, "make")` 的 `ok` 均为 `{"$undefined":true}`（即 `undefined`）。
5. `normalizeConfig({}, model)` 的 `ok` 含 `version: "1.7.1"`、`options` 全部 21 个默认键，而 `tempFields` 与 `temps` 为 `[]`（原实现对模型数组只遍历 `origin` 已有元素，不自动补数组模板，这是录制下来的真实行为）。

## 五、真实抛错的用例清单

- `rust/exif-format-rs/cases.jsonl`：0 条抛错。
- `rust/normalize-rs/cases.jsonl`：0 条抛错。

手写输入没有触发 `ExifFormat` 内部异常（如 `Make` 为非字符串触发 `.replace` 报错、非函数键被调用等）；`--count 0` 未引入随机输入，因此没有抛错用例可列。

## 六、受保护文件与工作区核对

- 任务开始前对 18 个受保护文件（根 `Cargo.toml`、`Cargo.lock`、`deny.toml`、`clippy.toml`、`rust-toolchain.toml`、`package.json`、`tsconfig.json`、`svelte.config.ts`、`vite.config.ts`、`eslint.config.ts`、`.gitignore` 与 T2 的 7 个 `rust/*-rs/cases.jsonl`）计算了 SHA-256；全部工作完成后 `sha256sum -c` 18 项全部 `OK`，工具没有改写这些文件。
- `git status --short` 与开工时一致：仅任务前已存在的用户改动（`.gitignore`、`package.json`、若干 `electron/`、`web/` 文件）以及未跟踪的 `.work/`、`rust/`、`crates/`、`probes/` 等目录；没有遗留源码被本次修改。桥接/录制新增仅位于 `rust/exif-format-rs/`、`rust/normalize-rs/`、`.work/rust-migration/p1/`、`.work/rust-migration/tasks/T2b/`。
- 过程中的一处临时误建文件（仓库根下名为 `:` 的空文件，来自一次 shell 重定向笔误）已删除，不在最终工作区。
- 说明：仓库根配置文件本身处于未跟踪状态（`?? Cargo.toml` 等），这是任务开始前的状态，未改动其内容。

## 七、地图与已知限制

`rust-anything map .` 输出 81 行到 `.work/rust-migration/tasks/T2b/map.txt`，摘要仍为 `8 of 46 units have a Rust port`。新增的 `rust/exif-format-rs` 与 `rust/normalize-rs` 不出现在 map 的 46 个单元表中：它们的 `rust-anything.json` 的 `root` 指向 `.work/rust-migration/p1`（绝对路径）、`unit` 为 `exif-format-entry.ts` / `normalize-entry.ts`，而 map 是按仓库根的 analyze 单元列表枚举 crate 的，`.work` 下的包装文件不属于任何单元。这是包装层方案的预期结果，不影响 `record` 与后续 `build`/`diff` 按各自 crate 目录执行。

## 八、没做的事

- 没有运行 `rust-anything build` / `diff` / `fuzz` / `bench` / `gate`（按任务书留给 T3）。
- 没有运行 `setup`、`enable`、`disable`、`go`、`app`、`shadow`、`lift`，没有改 MCP 或 skill 配置。
- 没有实现任何 Rust 移植代码；两个 crate 的 `src/port.rs` 仍是 `bridge` 生成的 `unimplemented!` 桩。
- 没有执行任何 git 提交、推送、分支或历史操作。
- 没有修改任何遗留源文件、受保护根配置文件或 T2 已录好的 `cases.jsonl`。
