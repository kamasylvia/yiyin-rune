# T2 — parity 层探针报告（rust-anything）

本任务只做探针：摸清 10 个候选单元在 rust-anything 5.2.0 下能否 `bridge`、能否 `record`，把能录的录下来，并完成 T1 评审留下的三处小修正。没有实现任何 Rust 移植，没有跑 `build` / `diff`，没有执行 git 提交或推送。

## 一、顺带的修正与检查

按要求改了两份根配置：

- 根 `Cargo.toml`
  - `[workspace]` 增加 `exclude = ["probes"]`。
  - `[workspace.package]` 的 `license` 由 `"MIT"` 改为 `"GPL-3.0-only"`，与仓库根 `LICENSE`（GPL-3.0 全文）一致；没有动 `LICENSE` 和 `package.json`。
  - 删除 `[workspace.lints.rust]` 上方那行模板注释 `# Copy into Cargo.toml (or [workspace.lints] in a workspace)`。
- 根 `deny.toml` 的 `[licenses] allow` 补上 `"GPL-3.0-only"`。

检查（在仓库根执行，均为最后一次编辑之后）：

- `cargo deny check` 退出码 0，摘要为 `advisories ok, bans ok, licenses ok, sources ok`；另有 `license-not-encountered` 警告，针对 `deny.toml` 里原有但当前依赖未命中的若干允许项（MIT、Apache-2.0、Apache-2.0 WITH LLVM-exception、BSD-2-Clause、BSD-3-Clause、ISC、Unicode-3.0、Zlib），不影响通过。
- `cargo clippy --all-targets --all-features --locked -- -D warnings` 退出码 0，输出 `Checking yiyin-core`、`Checking yiyin-cli`、`Finished \`dev\` profile ... in 15.22s`。

保护清单核对：改动前对 `Cargo.toml`、`Cargo.lock`、`deny.toml`、`clippy.toml`、`rust-toolchain.toml`、`package.json`、`tsconfig.json`、`svelte.config.ts`、`vite.config.ts`、`eslint.config.ts`、`.gitignore` 取了 SHA-256，全部工作完成后复核；只有我主动编辑的 `Cargo.toml` 与 `deny.toml` 发生变化，其余文件哈希不变。`bridge` 与 `record` 没有改写根目录任何受保护文件，也没有在仓库根生成 `rust-anything.json`（该文件不存在；各 crate 自己的 `rust-anything.json` 都在 `rust/<crate>/` 下）。

## 二、10 个候选单元矩阵

| # | 候选单元 | 能否 `bridge` | 能否 `record` | 用例数 | 说明 / 失败原因（命令输出关键行） |
|---:|---|---|---|---:|---|
| 1 | `common/utils/temp.ts` | 能，`matchFields`、`matchAnyStrFields` | 能 | 468（233 + 235） | `Recorded 468 cases (0 threw)`；有 `Regex traps ... added for: matchFields, matchAnyStrFields` 提示 |
| 2 | `common/modules/exif-format/` | 不能 | 不适用 | 0 | `error: every export of \`common/modules/exif-format/\` must stay in TypeScript/JavaScript: ExifBase (class: public field \`exif\`), ExifFormat (class: accessor \`_\`, accessor \`oriExif\`), NikonExif (class: extends another class), SonyExif (class: extends another class)` |
| 3 | `common/utils/translate.ts` | 能，`toRoman` | 能 | 36 | `Recorded 36 cases (0 threw)`；`Left out 4 inputs the original ran too long on`（`9007199254740992`、`Infinity`、`1e+21`、`1.7976931348623157e+308`，JS 原函数在这些输入上死循环） |
| 4 | `common/utils/object.ts` | 部分能：仅 `cpObj`；`normalize` 保留在 TS | 仅 `cpObj` | 18 | bridge 输出：`\`normalize\` stays in TypeScript/JavaScript: generic over \`T\`...`；`Recorded 18 cases (0 threw)`；`cpObj` 内部先 JSON 编解码，record 提示生成字符串可能覆盖不到真实载荷，已用 `--inputs` 补 |
| 5 | `common/utils/calc.ts` | 能，`roundDecimalPlaces` | 能 | 226 | `Recorded 226 cases (0 threw)`；带 `--float-tolerance 1e-9` |
| 6 | `web/util/util.ts` | 能，但只保留纯函数 `toRoman`、`charToNumberChar`；其余用 `--keep` 留在 TS | 能（仅纯函数） | 261（235 + 26） | 首轮默认 bridge 把 `loadImage`、`importFont`、`createCanvas` 也纳入，record 得到 881 例但其中 695 例因 Node 无 DOM 抛错（`Image is not defined`、`FontFace is not defined`、`document.createElement is not a function`），信息量低；遂用 `--keep` 重建，把 `loadImage`（browser Image/DOM）、`importFont`（FontFace/document.fonts）、`createCanvas`（document.createElement）与原本就被保留的 `calcAverageBrightness`、`waitBatchFonts`、`smoothIncrement` 一起留在 TS。重建后 `Recorded 261 cases (73 threw)`，抛错均为生成输入落在 `charToNumberChar` 的 `String.fromCodePoint` 非法码点范围；另 `Left out 4 inputs ... ran too long` 即 `toRoman` 的 4 个超大数 |
| 7 | `web/util/model-map.ts` | 不能 | 不适用 | 0 | `error: unit \`web/util/model-map.ts\` exports no functions; bridge a unit with an exported function API`（只导出默认对象） |
| 8 | `electron/src/utils/date.ts` | 能，`formatDate` | 能 | 224 | `Recorded 224 cases (0 threw)`；带 `--pin-clock`，输出 `Clock pinned at 1700000000000 ms (UTC), random numbers from seed 1 (pinned.json)`，同时生成 `src/port/pinned.rs` |
| 9 | `electron/src/utils/common.ts` | 能，`getFormatExt`、`getFileName`；`hasNewVersion` 保留 | 能 | 472（217 + 252 抛错） | `Recorded 472 cases (252 threw)`；`getFileName` 读目录，随机生成的目录名全部 ENOENT，另用 `--inputs` 指到 `.work/rust-migration/tasks/T2/fixtures/getfilename` 录到真实返回（如 `getFileName([.../getfilename, "photo.jpg"]) -> "photo-3.jpg"`）；`hasNewVersion` 因 `INewVersionRes` 类型被保留在 TS |
| 10 | `electron/src/modules/exiftool/index.ts` | 能（class `ExifTool`） | 不能 | 0 | 直接跑 record 的失败：`error: node failed (exit status: 1): Error [ERR_MODULE_NOT_FOUND]: Cannot find package '@modules/logger' imported from .../electron/src/modules/exiftool/index.ts`。改用 esbuild 打包后再试，模块加载阶段就失败：`TypeError: Cannot read properties of undefined (reading 'DEV')`（`import.meta.env` 依赖 Vite/Electron 运行环境）。该类还依赖 Electron 路径（`@src/path`）与外部 exiftool 进程，属预期录不了 |

成功录制的单元共 7 个（1、3、4（部分）、5、6、8、9），满足“至少 3 个”的要求。所有用例文件都在磁盘上：`rust/*/cases.jsonl`，合计 1705 行；另 `rust/*/recorded-from.json` 记录指纹与用例数。可抽查示例：`rust/temp-rs/cases.jsonl` 468 行，`rust/common-rs/cases.jsonl` 472 行，`rust/date-rs/cases.jsonl` 224 行。

## 三、可复现命令

全部在仓库根执行。`D=.work/rust-migration/tasks/T2`。

### 1. 分析与计划

```bash
rust-anything analyze . --lang ts -o .work/rust-migration/tasks/T2/analyze-units.md
```

### 2. 桥接

```bash
rust-anything bridge . common/utils/temp.ts
rust-anything bridge . common/utils/translate.ts
rust-anything bridge . common/utils/object.ts
rust-anything bridge . common/utils/calc.ts
rust-anything bridge . web/util/util.ts \
  --keep "loadImage: uses browser Image and DOM" \
  --keep "importFont: uses browser FontFace and document.fonts" \
  --keep "createCanvas: uses document.createElement"
rust-anything bridge . electron/src/utils/date.ts
rust-anything bridge . electron/src/utils/common.ts
rust-anything bridge . electron/src/modules/exiftool/index.ts
# 失败的两项，记录原因用：
rust-anything bridge . common/modules/exif-format/
rust-anything bridge . web/util/model-map.ts
```

### 3. 用 esbuild 打包可加载的模块

仓库 `node_modules` 自带 esbuild 0.21.5。TS 源用路径别名（`@/common/utils` 等），直接给 `record --module` 原始 TS 会因 Node 不认别名/TS 失败，因此先用 esbuild 打成 CJS：

```bash
D=.work/rust-migration/tasks/T2
mkdir -p "$D/modules"
for f in common/utils/temp.ts common/utils/translate.ts common/utils/calc.ts common/utils/object.ts electron/src/utils/date.ts; do
  ./node_modules/.bin/esbuild "$f" --bundle --platform=node --format=cjs \
    --outfile="$D/modules/$(basename "$f" .ts).cjs"
done
./node_modules/.bin/esbuild electron/src/utils/common.ts --bundle --platform=node \
  --format=cjs --external:axios --outfile="$D/modules/common.bundle.cjs"
./node_modules/.bin/esbuild web/util/util.ts --bundle --platform=node \
  --format=cjs --outfile="$D/modules/util.bundle.cjs"
```

`web/util/util.ts` 模块顶层读取 `document.fonts`，在 Node 里需要先放一个最小 stub 再 require bundle；入口包装文件 `$D/modules/util-entry.cjs`：

```js
globalThis.document = globalThis.document || { fonts: new Map() }
const m = require('./util.bundle.cjs')
module.exports = { toRoman: m.toRoman, charToNumberChar: m.charToNumberChar }
```

### 4. 录制

手写输入放在 `$D/inputs-*.jsonl`，覆盖中文、空串、边界数字、厂商/机型字符串（`NIKON CORPORATION`、`NIKON Z 6_2`、`SONY`、`ILCE-7M4`、`Canon`、`Fujifilm` 等，同时喂给了 `temp` 的两个匹配函数与 `web/util` 的 `charToNumberChar`）。需要说明的是：`matchFields` 的正则只认 `[A-Z0-9]`，`matchAnyStrFields` 才认中文；`exif-format` 未能桥接，因此厂商/机型串只落在 `temp` 与 `web/util` 的输入里，没有用它们构造 exif 对象。

```bash
D=.work/rust-migration/tasks/T2
rust-anything record rust/temp-rs --module "$D/modules/temp.cjs" \
  --inputs "$D/inputs-temp.jsonl"
rust-anything record rust/translate-rs --module "$D/modules/translate.cjs" \
  --inputs "$D/inputs-translate.jsonl" --allow-dropped 4
rust-anything record rust/calc-rs --module "$D/modules/calc.cjs" \
  --inputs "$D/inputs-calc.jsonl" --float-tolerance 1e-9
rust-anything record rust/object-rs --module "$D/modules/object.cjs" \
  --inputs "$D/inputs-object.jsonl"
rust-anything record rust/date-rs --module "$D/modules/date.cjs" \
  --inputs "$D/inputs-date.jsonl" --pin-clock
rust-anything record rust/common-rs --module "$D/modules/common.bundle.cjs" \
  --inputs "$D/inputs-common.jsonl"
rust-anything record rust/util-rs --module "$D/modules/util-entry.cjs" \
  --inputs "$D/inputs-util.jsonl" --allow-dropped 8
```

实际跑时还在环境里设了 `RUST_ANYTHING_CASE_TIMEOUT=2`，让 `toRoman` 在超大数上死循环的生成用例尽快超时丢弃；不加该变量则按默认 10 秒超时，结果相同。`translate` 与 `util` 的 `--allow-dropped` 即为此服务：`toRoman(9007199254740992)`、`toRoman(Infinity)`、`toRoman(1e21)`、`toRoman(1.7976931348623157e308)` 在原实现上永远不会返回，被记录为“原函数自身超时”。

`common-rs` 的 `--inputs` 里工作区路径已按当前仓库绝对路径写入 `.work/rust-migration/tasks/T2/inputs-common.jsonl`，换机器重放改这处路径即可。

### 5. 地图

```bash
rust-anything map . > .work/rust-migration/tasks/T2/map.txt
```

输出 81 行，摘要显示 `8 of 46 units have a Rust port`（7 个已录制 + 1 个未录制 class `index-rs`）。

## 四、浮点容差与时钟设置

- `calc-rs`：`roundDecimalPlaces` 的返回值是浮点（如 `1.2345 -> 1.23`），设置 `--float-tolerance 1e-9`（相对误差）。取值理由：函数本身是 `Math.round(n * 10**place) / 10**place`，Rust 侧若用 `f64` 乘除会有末位舍入差；`1e-9` 足以容忍 `1e-16` 量级浮点误差，又不会放过实质不同的舍入结果（`1e-6` 以下的差异仍可区分小数点后 6 位以上行为）。
- `date-rs`：`formatDate` 默认参数读取 `Date.now()`，且 `toLocaleString` / `getHours` 依赖本地时区，因此录制时加 `--pin-clock`，钉在 `1700000000000 ms`（UTC）与随机种子 1；不加则不同时区/时刻重放结果不同。`pinned.json` 与 `src/port/pinned.rs` 已随 crate 落盘。
- 其他 crate 的返回值只有字符串、对象、null 或错误，不涉及浮点比较，没有设置容差。

## 五、`bridge`/`record` 生成的仓库文件清单

全部位于 `rust/` 下，均为本次工具生成，未手改遗留源码：

- `rust/temp-rs/`：`Cargo.toml`、`build.rs`、`index.cjs`、`rust-anything.json`、`README.md`、`.gitignore`、`src/lib.rs`、`src/port.rs`、`src/utf16.rs`、`src/js.rs`、`src/wire.rs`；record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`（缓存/临时记录目录）。
- `rust/translate-rs/`：同上 bridge 文件集（含 `src/utf16.rs`），record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`。
- `rust/calc-rs/`：同上 bridge 文件集，record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`。
- `rust/object-rs/`：同上 bridge 文件集，record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`。
- `rust/date-rs/`：同上 bridge 文件集，record 追加 `cases.jsonl`、`recorded-from.json`、`pinned.json`、`src/port/pinned.rs`、`.rust-anything/`。
- `rust/common-rs/`：同上 bridge 文件集，record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`。
- `rust/util-rs/`：同上 bridge 文件集，record 追加 `cases.jsonl`、`recorded-from.json`、`.rust-anything/`（首轮无 `--keep` 生成的旧 crate 已删除重建，现存为 `--keep` 版本）。
- `rust/index-rs/`：bridge 文件集为 `Cargo.toml`、`build.rs`、`index.cjs`、`rust-anything.json`、`README.md`、`.gitignore`、`src/lib.rs`、`src/port.rs`、`src/js.rs`、`src/wire.rs`（该单元是 class，无 `src/utf16.rs`）；两次失败的 record 留下了 `.rust-anything/` 临时目录，没有 `cases.jsonl`。

`.work/rust-migration/tasks/T2/` 下新增：`analyze-units.md`、`map.txt`、`omp-report.md`、`inputs-*.jsonl`、`modules/`（打包产物与 wrapper）、`fixtures/getfilename/`。

`git status --short` 核对：除任务开始前就已存在的用户改动（`.gitignore`、`package.json`、若干 `electron/`、`web/` 文件）外，本任务只新增了 `rust/`、`.work/`（其下还有其它任务目录）以及根 `Cargo.toml`/`deny.toml` 的改动；没有修改任何遗留源文件。

## 六、建议：P1 与 P2 分层

建议进入 P1（rust-anything 录制的对照层）：

- `common/utils/temp.ts`：纯函数，无外部状态，468 例覆盖空串/中文/厂商机型/正则边界，适合直接进 P1。
- `common/utils/translate.ts` 的 `toRoman`：纯函数，输入输出简单；注意生成用例在超大数上会死循环，重放时需保持超时/排除那些输入。
- `common/utils/calc.ts` 的 `roundDecimalPlaces`：纯数值函数，配 `1e-9` 容差可稳定对照。
- `common/utils/object.ts` 的 `cpObj`：纯 JSON 往返，已覆盖嵌套对象、中文、浮点与 null；`normalize` 因泛型保留 TS，只能入 P2 或在 JS 侧断言。
- `electron/src/utils/date.ts` 的 `formatDate`：纯字符串格式化，已钉时钟/UTC，适合进 P1（跨时区行为已固定为录制时设置）。
- `web/util/util.ts` 的 `toRoman`、`charToNumberChar`：纯函数，已与 DOM 函数拆开，可进 P1；其余 DOM 函数只能 P2。
- `electron/src/utils/common.ts` 的 `getFormatExt`：纯映射，可进 P1；`getFileName` 依赖文件系统目录内容，建议 P2 用夹具目录级对照，而不是作为纯 P1 单元。

只能落到 P2（夹具级对照）：

- `common/modules/exif-format/`：`bridge` 拒绝 class 继承与 accessor，无法录制；需用 fixture 图片/EXIF 数据做端到端或 JSON 夹具对照。
- `web/util/model-map.ts`：只导出默认对象、没有可录制函数；只能在夹具层验证映射结果。
- `electron/src/utils/common.ts` 的 `getFileName`：真实行为依赖目录文件列表与排序，P2 用夹具目录跑同一组输入比对。
- `electron/src/modules/exiftool/index.ts`：依赖 Electron/Vite 路径与外部进程，bridge 出的 `ExifTool` 无法在 Node 里加载；P2 用夹具 EXIF + 外部工具输出做对照，或拆出纯解析函数后再考虑 P1。

## 七、建议：`rust/` 下的 crate 是否纳入根 workspace

- 纳入（把 `"rust/*"` 加进根 `Cargo.toml` 的 `members`）：好处是 `cargo clippy`/`cargo deny`/`cargo check` 一次覆盖这些探针 crate，依赖与 lint 配置统一；代价是 `rust/*` 目前只是 `bridge` 生成的含 `unimplemented!()` 桩与空 `port.rs`，一旦纳入，根 `cargo clippy -- -D warnings` 会因 `unimplemented!`/未使用参数等立刻失败，且每个 crate 有自己的 `build.rs`/napi 依赖，根构建时间和锁文件体积都会明显增加。
- 不纳入：好处是根 workspace 保持当前两个正式 crate 的干净通过状态，探针 crate 可独立演进、随时删除；代价是 `rust/*` 需要单独运行检查，依赖版本与根 `Cargo.lock` 不同步。
- 我的建议：**暂不纳入**根 workspace，等正式移植决定选择哪个 crate 作为产品代码、并移除未实现的探针桩后再按需加入；如果要把探针纳入 CI，可单独为 `rust/` 建一个 workspace 或独立 job，而不是混入现有 `members`。

## 八、没做的事

- 没有实现任何 `src/port.rs` 里的移植代码，没有运行 `rust-anything build` / `diff` / `bench` / `fuzz`，因此 `map.txt` 里各 crate 的 `Last diff` 都是 `not run`。
- 没有运行 `rust-anything setup`、`enable`、`disable`、`go`、`app`、`shadow`、`lift`，没有修改 MCP/skill 配置。
- 没有改 `LICENSE`、`package.json` 或任何遗留源码；`web/util/util.ts` 在任务开始前已是 modified 状态，本次没有碰它。
- 没有执行任何 git 提交、推送或分支操作。
- `exif-format` 的单个文件（`base.ts`/`nikon.ts`/`sony.ts`）未再单独 `bridge`，因为候选单元在目录级已被工具明确拒绝，单独拆文件属于另一轮设计决策。
