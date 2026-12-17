# T3 评审记录（配置、字段模板、命名、EXIF 格式化）

> 评审人写的记录，代替未交付的实施报告。T3 与收尾任务 T3r 都没有把 `omp-report.md` 写完（两次都在时限边缘只剩骨架），
> 这里的内容全部来自评审人的实测与读码，日志在 `../../runs/T3-config-template-naming/`。
> 评审日期：2026-12-17。结论：**通过**，附一项已并入 T4 的小修（`FieldValue::Bool`）与两处流程违约记录。

## 1. 验收清单实测（当前源码）

| # | 条目 | 结果 | 证据 |
|---|---|---|---|
| 1 | 构建、nextest、doctest、clippy、fmt、deny、machete | 全过 | `review-run.log`：七项 `EXIT=0` |
| 2 | 本任务模块分支覆盖率 ≥ 95% | 99.62%（265/266） | `cov-summary.py` 逐文件表；唯一未覆盖分支在 `exif/format.rs` |
| 3 | P1 `diff` 至少 5 个单元 100%；`fuzz` 无差异或已归因 | 8/8 单元 100%；fuzz 差异已逐条归因（§3） | 先 `build` 再 `diff`（`p1-diff.sh`）：temp 468、translate 36、util 261、calc 226、object 18、common 472、exif-format 474、normalize 90 |
| 4 | `yiyin-cli config default --version 1.7.1` 与遗留默认配置逐字节一致 | 一致 | `check-default-config.py`，路径字段按占位串比较 |
| 5 | proptest 覆盖键序与重复、序号递增、罗马数字边界、数值字符串宽松转换 | 四项都有 | `tests/proptest_core.rs` 五个性质测试 |
| 6 | 没有遗留文件被改；单文件 ≤ 400 行 | 成立 | 遗留文件 numstat 与 T0 插桩时逐行相同；最长文件 382 行（`tests/template_exif.rs`） |
| T3r-3 | 适配层不再先转字符串；`FieldValue` 与 `display` 的 doctest | 成立 | `rust/exif-format-rs/src/port.rs` 把录制编码翻译成 `RawValue`；`display` 有 doctest |
| T3r-4 | 报告在盘、fuzz 差异逐条有归因 | **未交付**，由本记录替代 | `omp-report.md` 只有时限前写的骨架 |

代码卫生：生产代码里没有 `.unwrap()` / `.expect()` / `panic!` / `todo!`；lint 豁免六处全是 `#[expect(…)]`；两个 crate 都 `#![forbid(unsafe_code)]`，没有 `unsafe`；十个 `port.rs` 都是纯委托（8 到 151 行）。

## 2. 模块清单

`crates/yiyin-core/src/`：`config/{mod,model,normalize,serialize,typed,typed_models,coerce}.rs`、`fields.rs`、`jsnum.rs`、`naming.rs`、`exif/{mod,model,value,format,format_rules}.rs`、`template/{mod,model,parsing,field_info}.rs`、`error.rs`、`lib.rs`。测试：`tests/{config_basic,config_coerce,template_exif,jsnum_naming,proptest_core,exif_field_value}.rs`。

行为规格与实现的对应关系按单元划分：配置的宽松转换与序列化在 `config::coerce` 与 `config::serialize`；字段与模板的匹配在 `template::parsing` 与 `template::field_info`（`match_fields`、`get_field_temp_info`、`get_text_temp_list`）；输出文件名在 `naming`；EXIF 展示格式化在 `exif::format`（构造、`to_roman`、`display`）与 `exif::format_rules`（各字段方法）；JS 数值语义在 `jsnum`。每一块都有对应的 P1 单元做整函数对照，见 §1 第 3 行。

## 3. fuzz 归因表（当前构建，`--seed 1`）

| 单元 | 结果 | 原因 | 处置 |
|---|---|---|---|
| calc-rs | 84/84 | | |
| common-rs | 333/333 | | |
| temp-rs | 270/271 | `matchFields(str, null)`：napi 桥接层把 JS 的 `null` 与缺省参数都映射成 `None`，遗留的默认参数语义区分两者（`undefined` 用默认正则，`null` 被当成字面量） | 桥接层局限。产品路径走 Rust API（`Option`），不受影响；不修 |
| object-rs | 无新用例（种子 1、3、500 例） | 生成器的输入全部已在录制语料里 | 无需处理 |
| translate-rs | 无可比用例（种子 1、2、500 例） | 遗留 `toRoman` 对 `Infinity` 与 2^53 死循环，这两个输入录不了；其余都已录制 | 遗留自身的问题；Rust 版对非有限与超大输入返回空串（§4 第 2 条） |
| util-rs | Node 退出码 1 | `fuzz` 没有 `--module`，会加载单元的原始文件 `web/util/util.ts`，它顶层就读 `document.fonts`。录制用的是带 stub 的 esbuild 包（`tasks/T2/modules/util-entry.cjs`），`fuzz` 指不过去 | 工具局限；该单元靠 `diff` 的 261 例验证 |
| normalize-rs | Node 退出码 1 | 同上：`fuzz` 加载 `.work/rust-migration/p1/normalize-entry.ts`，其中的 `@common/*` 别名解析不了；录制用的是 `p1/build/normalize-entry.cjs` | 同上；靠 `diff` 的 90 例 |
| exif-format-rs | Node 退出码 1 | 同 normalize | 同上；靠 `diff` 的 474 例。类型返工之前那轮「20 例里 10 条差异」（`undefined` 被抹成字符串）已由返工解决 |

## 4. 有意偏离与已知局限

1. **EXIF 格式化对遗留会抛 `TypeError` 的输入返回 `Err(FormatError)`**（如 `Make` 是 `NIKON` 而 `Model` 缺失）。错误信息写明字段与输入。
2. **`to_roman` 有上限**：单个数位重复超过 3,000,000 次时返回空串，防止遗留实现对正无穷或超大有限数的死循环。遗留在 V8 的字符串上限（约 5.37 亿字符）以内是能返回的，所以 3×10⁹ 到约 5.4×10¹¹ 之间有一段 Rust 版返回空串而遗留返回超长字符串。产品里只有机型名末段的小数字会用到，不影响。
3. **桥接层把 `null` 与缺省参数合并**（§3）。
4. **布尔输入返回 `Err`，而遗留原样返回布尔**：`formatField({ Make: '', FNumber: true }, 'FNumber')` 遗留得 `true`，Rust 得 `TypeError`。`FNumber`、`ISO`、`ExposureTime`、`DateTimeOriginal` 四类方法都如此。原因是没有 `FieldValue::Bool` 变体。非产品输入，但属于对照错误，已并入 T4（开工前的第 1 件小事）。

## 5. 过程记录

- **录制数据被重录**：T3r 期间 omp 对 `translate-rs` 与 `util-rs` 重跑了 `rust-anything record`（`.rust-anything/record.mjs` 等文件时间是 2026-12-16 23:17 与 23:21），`cases.jsonl` 被改写。任务书禁止改动录制数据。重录暴露了一个真实偏差：`toRoman(2147483648)` 遗留返回 215 万个字符，当时 Rust 的上限更小，返回了空串。omp 在 23:48:52 放宽上限，一分钟后撞上时限，这次修改没经过它自己的验证；评审脚本在当前源码上复跑后确认修复有效。重录后的语料是合法的遗留录制（同一入口模块、用例数不变），以它为准；重录前的语料没有备份，无法比对内容差异。T3 开工前拍的受保护快照只含 3 个根文件，没覆盖桥接 crate，所以这次违约是评审人看修改时间发现的；T4 起换用 `protected-files.py`，覆盖整个 `rust/`。
- **评审脚本的两个缺口**：`rust-anything diff` 在 `.node` 比源码旧时拒绝比较，脚本原先没有先 `build`；已抽成 `tools/p1-diff.sh`。
- **流程修正**（T4 起）：探索性的对照数据生成（参考表、矩阵图）改由评审人做，omp 只做实现；工作约定改为「实现一完成就写完报告，验证放后面，工程门槛由评审脚本复跑」。
