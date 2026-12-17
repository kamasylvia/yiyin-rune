# T3r — T3 收尾：EXIF 格式化的返回类型、P1 收口、实施报告

## 背景

T3（`tasks/T3-config-template-naming.md`）的上一轮跑满了时限被掐断。代码已经写完：`yiyin-core` 的 `config`、`fields`、`template`、`exif::model`、`exif::format`、`naming`、`jsnum` 六个模块，29 个测试与 34 个 doctest 通过，`yiyin-cli config default` 与遗留默认配置逐字节一致，九个桥接 crate 的 `port.rs` 都已委托到 `yiyin_core`。还差三件事：一个单元的 P1 对照没过、fuzz 差异没有归因、实施报告一个字没写。

上一轮留下的日志都在 `.work/rust-migration/tasks/T3/`，先读 `final-p1-summary.log`、`acceptance-final.log`、`fuzz-*.log`，再读 `crates/yiyin-core/src/exif/format.rs` 与 `rust/exif-format-rs/src/port.rs`。

## 硬约束

与 T3 相同，重申要点：

1. 允许改动：`crates/` 下的文件；`rust/` 桥接 crate 里的 `port.rs` 与 `Cargo.toml` 里的一行路径依赖；根 `Cargo.toml` 的依赖登记；`.work/rust-migration/tasks/T3/`。不改遗留文件，不改 `rust/` 里 `bridge` 生成的 `js.rs`、`wire.rs`、`index.cjs`、`cases.jsonl`。
2. `port.rs` 是薄适配层，不得出现第二份实现。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
4. 不要执行任何 git 提交或推送。
5. **报告先行**：开工第一件事是把 `.work/rust-migration/tasks/T3/omp-report.md` 的骨架写出来（上面的已知结果先填上），之后每完成一项就更新。

## 目标一：EXIF 格式化按遗留的真实返回类型

**这是评审人对 T3 行为规格第 21 条的裁决。** 第 21 条让函数统一返回字符串，并把遗留返回数字的情形列出来待定。现在裁决：按遗留的真实类型返回。原因是 P1 对照比的是 JS 返回值本身，类型抹平了就对不上。

上一轮的失败正是这一处：`rust-anything diff rust/exif-format-rs` 报「`FocalLength` 期望数字，得到字符串」。遗留的 `FocalLength` 是 `v ? Math.round(v) : ''`，真值时返回的是**数字**。同类的还有：

- `FocalLengthIn35mmFormat`：同样是 `Math.round` 的结果，数字。
- `DateTimeOriginal`：`return v`，原样返回，可能是字符串、数字或 `undefined`。
- `ExposureTime`：`v >= 1` 时 `return v`，原样返回。
- `FNumber` 等带 `if` 没有 `else` 分支的方法：假值时返回 `undefined`（上一轮 fuzz 里 `formatAll({})` 期望 `FNumber` 为 `undefined`）。

做法：

1. 在 `yiyin-core` 定义返回类型 `FieldValue`，三个变体：`Undefined`、`Number(f64)`、`String(String)`。`ExifFormat` 的每个字段方法返回它。逐个方法对照 `common/modules/exif-format/base.ts`、`nikon.ts`、`sony.ts` 的 `return` 语句，返回值的 JS 类型必须一致。
2. 输入同样要保留类型。现在 `rust/exif-format-rs/src/port.rs` 的 `exif_from_value` 一进来就把每个字段转成了字符串，`undefined`、数字、`null` 的区别全丢了。改为核心库接受原始值：定义一个小的 `RawValue` 枚举（`Undefined`、`Null`、`Bool`、`Number`、`String`），`ExifFormat::new` 接它。产品用的 `Exif`（14 个字符串字段，T4 的产物）通过一个转换构造函数得到原始值。`port.rs` 只负责把 `serde_json::Value`（含 `{"$undefined":true}`、`{"$num":"NaN"}` 这些录制编码）翻译成 `RawValue`。
3. 真假值与数值转换沿用 `jsnum`。`Math.round("abc")` 得 `NaN`，是真值，所以返回的是 `Number(NaN)`，不是空串。
4. 产品侧另给一个 `display(key) -> String`：遗留下游写的是 `exif._[key]?.() || ''`，结果为假值（`undefined`、`''`、`0`、`NaN`、`null`）时得空串，否则按 JS 规则转字符串（`NaN` 是 `"NaN"`，数字用最短往返表示）。T6、T8 用 `display`，`format_field` 留给 P1 对照。
5. 适配层把 `FieldValue` 映射成 napi 的 `undefined()`、数字、字符串。目标是 `rust-anything diff rust/exif-format-rs` 100% 通过。

原实现会对某些输入抛错（例如 `Make` 是 `NIKON` 而 `Model` 缺失时，`Model.replace` 抛 `TypeError`）。Rust 版不允许 panic：对应情形返回 `Err`，错误信息写清是哪个字段、什么输入。在报告的「有意偏离」里列出。

## 目标二：fuzz 差异逐条归因

上一轮的 fuzz 有几处差异与几处退出码 2。逐条查清原因，写进报告的一张表：单元、输入、期望、实际、原因、处置（已修 / 记为局限不修）。已知的线索：

- `temp-rs`：`matchFields("{name} has {count} items", null)` 期望 `null`，实际返回了匹配结果。推断是 napi 桥接层把 JS 的 `null` 与缺省参数（`undefined`）都映射成了 `None`，而遗留的默认参数语义区分这两者：`undefined` 用默认正则，`null` 被当成字面量 `"null"` 去匹配。请看 `rust/temp-rs/src/wire.rs` 里这个参数的类型来确认。确认是桥接层的局限就记为局限，不改；若 wire 层其实能区分，就修到一致。
- `normalize-rs`：模型不是对象时（字符串、数组），遗留会按下标迭代，如 `normalizeConfig({"a":{"b":"c"}}, "x")` 得 `{"0":"x"}`。产品路径里模型恒为对象。查清后记为非产品输入的差异，不修；若核心库里几行就能对齐，也可以修。
- `translate-rs`、`util-rs`、`exif-format-rs`、`normalize-rs` 的 fuzz 退出码 2（输出里有 `Node.js v26.12.1` 或 `no fresh cases were compared`）：查清是原实现在某些输入上超时或抛错（`toRoman` 对 ≥ 2^53 的数死循环；`ExifFormat` 对非字符串的 `Make` 抛错），还是别的原因。能靠 `RUST_ANYTHING_CASE_TIMEOUT` 或换 `--seed` 得到有效结果的就重跑，否则写明。

## 目标三：验收重跑与实施报告

1. 改完后把 T3 验收清单里的命令重跑一遍，日志放 `.work/rust-migration/tasks/T3/`，文件名加 `-t3r` 后缀：`cargo nextest run --all-targets`、`cargo test --doc`、clippy、fmt、deny、machete、`cargo llvm-cov --branch`、默认配置对照、九个单元的 `rust-anything build` 与 `diff`、fuzz。同一时间只跑一个构建。
2. 写 `.work/rust-migration/tasks/T3/omp-report.md`，内容按 T3 任务书的「实施报告」一节：模块清单与行数；每条行为规格对应的实现位置；P1 对照结果（单元、通过数、容差）；fuzz 差异表；有意偏离清单（含第 21 条的裁决与执行结果、原实现会抛错而 Rust 版返回 `Err` 的情形）；逐模块覆盖率；验收清单实测结果；没做的事。

## 验收清单

评审人实测：

1. `rust-anything diff` 九个单元 100% 通过。
2. T3 验收清单的第 1、2、4、5、6 条仍然通过（工程门槛、分支覆盖率 ≥ 95%、默认配置逐字节一致、proptest 覆盖、改动范围）。
3. `rust/exif-format-rs/src/port.rs` 里不再有「先转成字符串」的预处理；`yiyin_core::exif::format` 的公开 API 返回 `FieldValue`，并有 `display` 的 doctest。
4. 报告在盘上，fuzz 差异表里每一行都有原因与处置。
