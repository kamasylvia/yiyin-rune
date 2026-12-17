# T3 — 配置、字段、模板、命名与 EXIF 展示格式化

## 背景

蓝图 §2 把 `yiyin-core` 定为纯逻辑库。本任务是它的第一批模块：配置模型、字段表、模板解析、输出命名、EXIF 展示格式化。这些逻辑决定水印上显示什么文字，必须与遗留版逐字符一致。

遗留源码是唯一的行为依据，下列文件要通读：

- `electron/src/config.ts`、`electron/src/interface.ts`
- `common/const/def-fields.ts`、`common/const/def-temps.ts`
- `common/utils/temp.ts`、`common/utils/object.ts`、`common/utils/translate.ts`、`common/utils/calc.ts`、`common/utils/base.ts`（只看 `arrToObj`）
- `common/modules/exif-format/index.ts`、`base.ts`、`nikon.ts`、`sony.ts`
- `web/modules/temp-field/index.ts`
- `web/util/util.ts` 的 `charToNumberChar`（`toRoman` 以 `common/utils/translate.ts` 为准，两份实现相同）
- `electron/src/utils/common.ts` 的 `getFileName`、`getFormatExt`
- `electron/src/modules/exiftool/interface.ts`（`Exif` 的 14 个字段）

T2 的探针报告在 `.work/rust-migration/tasks/T2/omp-report.md`，它说明哪些单元能用 rust-anything 对照。

## 目标

在 `crates/yiyin-core` 实现：

| 模块 | 内容 |
|---|---|
| `config` | `Config`、`Options`、`FontConfig`、`VersionUpdateInfo` 模型；默认值；合并与归一化；序列化 |
| `fields` | `FieldItem`、`FontParam`、`FieldType`、`CaseType`；15 个内置字段 |
| `template` | `Template` 模型、3 个内置模板、`match_fields`、`match_any_str_fields`、字段与模板的解析函数 |
| `exif::model` | `Exif` 结构（14 个字符串字段） |
| `exif::format` | `ExifFormat`：把 `Exif` 转成展示用的值，含尼康、索尼的机型特化与 `to_roman` |
| `naming` | `format_ext`、`output_file_name`（接收目录里已有的文件名列表，不读盘） |
| `jsnum` | JavaScript 数值语义的小工具：数值转字符串、一元加号解析、`Math.round` |

`yiyin-cli` 加一个 `yiyin-cli config default --version <版本号>` 子命令，向标准输出打印默认配置的 JSON，供对照。

## 行为规格

以下逐条对应遗留代码，行号以当前工作区为准。**照做**，包括看起来奇怪的地方；确需偏离的，写进报告的「有意偏离」一节。

### 配置

1. JSON 字段名：顶层与 `IFieldInfoItem`、`IFontParam`、`versionUpdateInfo` 用 camelCase（`tempFields`、`customTempFields`、`cacheDir`、`staticDir`、`versionUpdateInfo`、`checkDate`、`downloadLink`、`forceUse`、`bImg`、`wImg`、`caseType`、`verticalAlign`）；`options` 里的键保持下划线原样（`solid_bg`、`bg_rate` 等）。
2. 默认值以 `electron/src/config.ts` 的 `DefaultConfig` 与 `getDefConf()` 为准（`config.ts:13-101`）：`tempFields` 是 15 个内置字段各生成一个默认项（`getDefOptionItem`，`config.ts:68-89`），`temps` 是 3 个内置模板各过一遍 `getDefTemp`（`def-temps.ts:66-91`），`customTempFields` 为空数组。路径类字段（`dir`、`output`、`cacheDir`、`staticDir`、`font.path`、`font.dir`）由调用方传入，core 里不出现任何操作系统路径计算。
3. 合并逻辑照 `getConfig`（`config.ts:109-151`）：文件内容不是合法 JSON、或没有 `version` 时整体用默认值；否则 `output` 取文件值否则默认，`options` 以文件值浅覆盖，`versionUpdateInfo` 浅覆盖，三个数组取文件值否则默认；然后补齐文件里缺失的内置字段与内置模板（**追加到末尾**）；最后归一化。
4. 归一化照 `normalize`（`object.ts:3-34`）：按模型逐键处理；模型的值是非空对象则递归；模型的值是「首元素为对象」的数组则保留原数组里的对象元素、逐个按首元素归一化；原值缺失（`undefined`）取模型默认；其余原值照用。模型里没有的键一律丢弃，所以模板的 `height` 字段不会保留，不要给它建字段。
5. `font.map` 的键序按文件原样保留，用 `IndexMap`。
6. 序列化用两空格缩进，键序与模型一致，与遗留 `JSON.stringify(config, null, 2)` 逐字节相同。数值按 JavaScript 的方式打印：整数值不带小数点（`90` 不是 `90.0`），小数取最短往返表示。
7. 遗留代码对类型不做校验，界面写入的数字有可能是字符串（例如 `"3"`）。Rust 版对数值字段做宽松转换：数字直接用；内容是合法数值的字符串转换后用；其余情况取默认值并通过返回值或日志告知。这是一处有意偏离，写进报告。
8. `output_format` 只接受 `"jpeg"` 与 `"webp"`，其它值归一化为 `"jpeg"`。

### 字段与模板解析

9. `match_fields`（`temp.ts:1-23`）用 `/\{([A-Z0-9]+)\}/gi` 匹配：花括号内是一个或多个 ASCII 字母或数字，大小写不敏感（JS 不带 `u` 标志的 `i` 只折叠 ASCII 大小写）。返回以字段名为键、`{ temp, field }` 为值的有序映射。键的重复规则：同一个键后出现的覆盖先出现的，但键的位置保持在首次出现处。
10. 键的迭代顺序要复刻 JavaScript 对象：**形如非负整数的键按数值升序排在最前，其余键按插入顺序**。`match_fields` 的下游按迭代顺序去切分文本，顺序错了结果就错。
11. `match_any_str_fields`（`temp.ts:25-47`）用 `/\{([\u4E00-\u9FA5a-z0-9]+)\}/gi`，其余同上。
12. `get_field_temp_info`（`temp-field/index.ts:17-31` 与 `58-107`）：每个字段的 `font.size` 为真值时取 `Math.round(bgHeight * size / 100)`，否则 0。初值来自 `ExifFormat`（见下）；`Make` 字段若 `<厂商小写>-w.svg` 或 `-b.svg` 存在，则记下 `file://<logoPath>/<文件名>` 并把类型置为图片。图标是否存在由调用方通过闭包 `Fn(&str) -> bool` 提供，core 不读盘。随后：字段 `use` 为真且（`forceUse` 为真或当前值为空串）时，用字段自己配置的类型、值、两个图片与字体参数覆盖。返回的每个字段项都是独立副本。
13. `get_text_temp_list`（`temp-field/index.ts:40-50`）：只保留 `use` 为真的模板；`font.font` 为空则取默认字体，`font.color` 为空则取传入颜色，`font.size = bg_height * size / 100`（这里**不取整**）。
14. 内置模板三条的原文见 `def-temps.ts:15-64`。`getDefTemp` 的默认项见 `def-temps.ts:66-91`，其中 `position` 四个方向都是 `null`。

### EXIF 展示格式化

15. `ExifFormat` 构造时把 `Make` 里的 `CORPORATION` 去掉并去首尾空白（`exif-format/index.ts:34`）。`Make` 精确等于 `NIKON` 或 `SONY` 时用各自的特化，其余用通用。
16. 通用规则（`base.ts`）：`Make` 是首字符原样、其余转小写；`Model` 转小写；`ExposureTime` 能被当作小于 1 的数值时输出 `1/<Math.round(1/v)>`，否则原样；`FocalLength` 与 `FocalLengthIn35mmFormat` 为真值时取 `Math.round`，否则空串；其余字段为假值时空串，否则原样。注意 JS 的真假判断与数值转换：空串、`0`、`NaN` 为假。
17. 尼康（`nikon.ts:6-20`），逐步照做：
    1. 取 `Model`，把其中**第一处**出现的「厂商名大写」（`Make` 经过第 15 条处理后转大写，即 `NIKON`）替换成空串。注意这只删第一处，且删除后留下的空格不去掉：`NIKON Z 6_2` 变成 ` Z 6_2`，**带前导空格**。
    2. 把剩下字符串里**所有**的 `Z` 与 `z`（全局、不分大小写）换成 `ℤ`（U+2124），得到 ` ℤ 6_2`。
    3. 按 `_` 切分。多于一段时弹出末段：末段非空且能被 JS 一元加号解析成数值（不是 `NaN`），输出「前面各段用空格连接 + 一个空格 + 末段的罗马数字」；否则输出「前面各段用空格连接 + 一个空格 + 末段」。只有一段时原样输出第 2 步的结果。
    4. 例：`NIKON Z 6_2` → `" ℤ 6 II"`；`NIKON Z 8` → `" ℤ 8"`；`NIKON Zf` → `" ℤf"`；`COOLPIX P1000`（不含 `NIKON`）→ 原样。
    T2b 录下的真实输出在 `rust/exif-format-rs/cases.jsonl`，`NIKON` 开头的 `Make` 配各个机型都有。
18. 索尼（`sony.ts:5`）：把 `ILCE-` 换成 `α`（U+03B1，后面**没有空格**），再转小写。
19. `to_roman`（`translate.ts`）对非负整数正常工作；对负数、`NaN`、0 返回空串；不取整，例如 3.9 得到 `III`；4000 得到 `MMMM`。
20. `char_to_number_char`（`web/util/util.ts:32-54`，默认起点 `0x1D63C`）：ASCII 小写字母映到起点加 `26 + 偏移`，大写字母映到起点加偏移，其余字符不变。
21. 函数返回值统一是字符串。遗留代码里 `Math.round` 可能返回数字或 `NaN`，拼进模板时按 JS 规则转成字符串（`NaN` 就是 `"NaN"`）。这种情况要在报告里列出来，由评审人决定是否保留。

### 命名

22. `format_ext`（`common.ts:12-25`）：`jpeg`→`jpg`，`webp`→`webp`，`png`→`png`，空或未知→`jpg`。
23. `output_file_name`（`common.ts:27-63`）照原逻辑：去掉最后一个扩展名接上新扩展名；目录里没有同名就直接用；有则筛出以主文件名开头的文件，按 JS 默认排序（逐个 UTF-16 码元比较），把每个名字也按 `-` 切开，段数恰比原名多一段且末段能被 JS 一元加号解析成数值时记下序号，取最大序号加一。JS 一元加号的规则要复刻：去首尾空白，空串得 0，支持 `0x`、`0o`、`0b` 前缀、小数与指数，其余为 `NaN`。

## 硬约束

1. 允许改动：`crates/` 下的文件；`rust/` 桥接 crate 里的 `port.rs`，以及为引用核心库而在这些 crate 的 `Cargo.toml` 里加的一行路径依赖（`yiyin-core = { path = "../../crates/yiyin-core" }`）；根 `Cargo.toml` 里 `[workspace.dependencies]` 的新依赖登记与 `exclude` 的 `"rust"` 一项；根 `Cargo.lock`（随依赖变化）。其余一律不动：不改任何遗留文件，不改 `rust/` 里 `bridge` 生成的 `js.rs`、`wire.rs`、`index.cjs`、`cases.jsonl`。
2. `rust/` 下的 crate 在根 workspace 目录里但不是成员，编译前要确认它们能独立解析：根 `Cargo.toml` 的 `exclude` 写成 `["probes", "rust"]`，在 `rust/temp-rs` 里跑 `cargo metadata --no-deps` 不报「believes it's in a workspace」。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 且带可运行的 doctest、单文件目标 400 行以内。
4. 正则手写扫描，不引入 `regex` 或 `fancy-regex`：模式很简单，手写才能精确复刻 JS 的 ASCII 大小写折叠。
5. 不新增依赖，除了 `indexmap` 与 `serde`、`serde_json`（若 T1 没带）。`thiserror` 应已在 T1 引入。
6. 不要执行任何 git 提交或推送。

## P1 对照（rust-anything）

### 接线方式

产品实现只有一份，在 `yiyin-core` 里。`rust/<单元>-rs/src/port.rs` 是薄适配层：把 `bridge` 生成的类型转成核心库的类型，调用核心库，再把结果转回去。**禁止在 `port.rs` 里写第二份实现**，评审人逐文件核对。

各单元对应的接线：

| 桥接 crate | 函数 | 委托到 |
|---|---|---|
| `rust/temp-rs` | `matchFields`、`matchAnyStrFields` | `yiyin_core::template` |
| `rust/translate-rs` | `toRoman` | `yiyin_core::exif::format::to_roman` |
| `rust/util-rs` | `toRoman`、`charToNumberChar` | 同上，以及 `yiyin_core::template::char_to_number_char` |
| `rust/calc-rs` | `roundDecimalPlaces` | `yiyin_core::jsnum` |
| `rust/object-rs` | `cpObj` | `yiyin_core::config` 的深拷贝 |
| `rust/common-rs` | `getFormatExt`、`getFileName` | `yiyin_core::naming` |
| `rust/exif-format-rs` | `formatField`、`formatAll` | `yiyin_core::exif::format` |
| `rust/normalize-rs` | `normalizeConfig` | `yiyin_core::config` 的归一化 |

后两个 crate 由 T2b 补录（`.work/rust-migration/tasks/T2b/omp-report.md`）；该报告不存在或 crate 没有 `cases.jsonl` 时，跳过这两个单元并在报告里写明。`rust/date-rs`（`formatDate`）不在对照之列：T4 只移植它的一部分规则，整单元对照会按设计失败，别为它写 `port.rs`。

### 步骤

对每个单元依次跑 `rust-anything build`、`rust-anything diff`、`rust-anything fuzz`。只允许这三个加 T2、T2b 已用的子命令；**禁止** `setup`、`enable`、`disable`、`go`、`app`、`shadow`、`lift`。把每次 `diff` 与 `fuzz` 的输出存到 `.work/rust-migration/tasks/T3/` 下，文件名带单元名。

对照不过时先怀疑 Rust 实现，修到过为止；最多 5 轮，每轮把差异原因与修法记进报告。5 轮后仍有差异就停下，把差异原样写进报告。

`getFileName` 的录制用例里有读真实目录的（目录在 `.work/rust-migration/tasks/T2/fixtures/getfilename`），重放前确认它还在。

## 验收清单

评审人在仓库根目录逐条实测：

1. `cargo nextest run --all-targets`、`cargo test --doc` 全过；`cargo clippy --all-targets --all-features --locked -- -D warnings` 零警告；`cargo fmt --all -- --check` 无差异；`cargo deny check`、`cargo machete` 通过。
2. `cargo llvm-cov --branch --ignore-filename-regex '(tests|benches)/'` 对本任务模块的分支覆盖率 ≥ 95%，报告里给出逐模块数字。
3. rust-anything `diff` 至少 5 个单元 100% 通过；`fuzz` 无差异，或差异已逐条列入报告。
4. `target/release/yiyin-cli config default --version 1.7.1` 的输出与遗留默认配置逐字节一致。对照方法：评审人用 `.work/rust-migration/tools/check-default-config.py`，它把黄金语料 `default` 用例的 `effective-config.json` 里的六个路径字段（`dir`、`output`、`cacheDir`、`staticDir`、`font.path`、`font.dir`）替换成占位串后，与 CLI 输出逐字节比较。所以 CLI 对这六个字段输出占位串：`"<dir>"`、`"<output>"`、`"<cacheDir>"`、`"<staticDir>"`、`"<font.path>"`、`"<font.dir>"`。两空格缩进，末尾一个换行。
5. `proptest` 至少覆盖：`match_fields` 的键序与重复、`output_file_name` 的序号递增、`to_roman` 的边界、数值字符串的宽松转换。
6. `git status --short` 中没有遗留文件被本任务修改；每个新源文件不超过 400 行。

## 实施报告

`.work/rust-migration/tasks/T3/omp-report.md`：模块清单与行数；每条行为规格对应的实现位置；P1 对照结果（单元、通过数、容差）；有意偏离清单；逐模块覆盖率；验收清单实测结果；没做的事。
