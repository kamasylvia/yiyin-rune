# T4 实施报告 — EXIF 读取与规范化

## 模块清单

本次改动全部落在 `crates/`、根 `Cargo.toml` 的一行依赖登记、任务书明确要求的 `rust/exif-format-rs/src/port.rs` 映射，以及本报告；没有修改遗留 Electron/Web 代码、对照脚本、矩阵图或豁免表。

- `crates/yiyin-core/src/exif/parse.rs`（114 行）：`ExifError` 与 `read(image: &[u8]) -> Result<Option<Exif>, ExifError>`。用 `kamadak-exif` 0.6.2 读取 JPEG 容器中的 EXIF，`Reader` 开启 `continue_on_error(true)`，`Error::NotFound` 视为没有 EXIF 并返回 `Ok(None)`，`PartialResult` 保留已解析字段，其余容器/EXIF 错误包装为 `ExifError`。内部 `extract_tags` 从标准 IFD 标签提取 `RawTags`；14 个字段全空时 `read` 也返回 `Ok(None)`。同时提供供 `image_meta` 复用的 `field`、`unsigned_value`、`rational_value` 辅助函数。
- `crates/yiyin-core/src/exif/normalize/mod.rs`（274 行）：`RawTags`、`PrintedRecord`、`print_tags`、`format_record`、`normalize`。`print_tags` 把原始值转成 exiftool 风格打印串；`format_record` 逐条复刻遗留 `formatExiftoolParseInfo` 的规整规则。
- `crates/yiyin-core/src/exif/normalize/print.rs`（278 行）：exiftool 打印串与枚举名称表。包含 `white_balance_name`、`exposure_program_name`、`metering_mode_name`、`print_f_number`、`print_focal_length`、`print_focal_length_35mm`、`print_exposure_time`、`print_exposure_compensation`、`print_date_time` 以及 `%+.3g` 格式化辅助函数。名称表为手写常量，不嵌入 exiftool 脚本或数据文件；由 `normalize` 模块重新导出，对外的调用路径仍是 `yiyin_core::exif::normalize::*`。
- `crates/yiyin-core/src/exif/date.rs`（168 行）：`DateParts`、`parse_strict`（严格的 `YYYY/MM/DD HH:MM:SS` 解析，含公历闰年与字段范围检查）与 `format_date`（移植 `yyyy`、`MM`、`dd`、`hh`、`mm`、`ss` 规则族，替换行为与遗留 `date.ts` 一致）。
- `crates/yiyin-core/src/exif/image_meta.rs`（151 行）：`ImageMeta` 与 `read(image: &[u8]) -> Result<ImageMeta, ExifError>`。从 JPEG SOF 标记扫描像素宽高（`kamadak-exif` 0.6.2 不提供尺寸 API）；方向读取 IFD0 `Orientation`（缺失或不在 1 到 8 按 1）；密度按实测规则从 IFD0 `XResolution`/`ResolutionUnit` 换算；方向 5 到 8 时宽高互换。
- `crates/yiyin-core/src/exif/model.rs`（152 行）：给 `Exif` 补 `is_empty()`（14 字段全空判断）与 `to_json_string()`（按遗留 `exif.json` 的 14 键顺序序列化为 JSON 文本）。
- `crates/yiyin-core/src/exif/value.rs`（117 行）：`FieldValue` 新增 `Bool(bool)` 变体，`is_truthy` 与 `to_js_string` 按 JavaScript 规则处理布尔（真值判断、`"true"`/`"false"`）。
- `crates/yiyin-core/src/exif/format_rules.rs`（152 行）：`raw_field`、`or_empty`、`exposure_time` 三处原本对 `RawValue::Bool` 返回 `FormatError` 的分支改为原样返回 `FieldValue::Bool(flag)`；假值字段（如 ISO 的 `false`）仍按 `|| ''` 返回空串。
- `rust/exif-format-rs/src/port.rs`：`field_value_to_json` 将 `FieldValue::Bool(flag)` 映射为 `serde_json::Value::Bool(flag)`。这是任务书「`FieldValue::Bool` 落地」明确要求修改的桥接文件；protected-files 检查中除该预期文件外无其它受保护文件差异。
- `crates/yiyin-core/src/error.rs`：给 `yiyin_core::Error` 增加 `Io` 与 `Exif(#[from] ExifError)` 变体，供 CLI 传播文件读取与 EXIF 错误。
- `crates/yiyin-cli/src/main.rs`（79 行）：新增子命令 `yiyin-cli exif <图片路径>...`，按参数顺序逐张输出一行 JSON；有 EXIF 时输出 14 键字符串对象（键顺序与遗留 `exif.json` 一致），全空或无 EXIF 时输出 `null`。
- 依赖：根 `Cargo.toml` 的 `[workspace.dependencies]` 增加 `kamadak-exif = "0.6.2"`，`crates/yiyin-core/Cargo.toml` 增加 `kamadak-exif.workspace = true`；`Cargo.lock` 随之更新。未引入其它新依赖。
- 测试：`crates/yiyin-core/tests/exif_field_value.rs` 更新并新增布尔输入用例；新增 `exif_enum_names.rs`、`exif_normalize.rs`、`exif_parse.rs`、`exif_image_meta.rs`。

实现细节与取舍：像素尺寸来自 JPEG SOF 段扫描（支持 SOF0 到 SOF3、SOF5 到 SOF7、SOF9 到 SOF11、SOF13 到 SOF15，跳过无长度的独立标记，遇到截断/非法段返回 `ExifError::Jpeg`），因为 `kamadak-exif` 0.6.2 的 `Exif` 没有尺寸访问器。没有 EXIF 容器时 `image_meta` 的密度按 72 处理；有 EXIF 但缺少 `XResolution` 时也回退 72；`ResolutionUnit` 缺失按 TIFF 默认 2（英寸）。单位 1 且 `XResolution == 1` 时密度为 `None`（只由 `XResolution` 决定，不看 `YResolution`），单位 2 直接四舍五入，单位 3 乘 2.54，单位 1 其余情况乘 25.4，舍入为 `f64::round` 后转 `u32`。日期严格解析要求固定 19 字符 `YYYY/MM/DD HH:MM:SS`、年份非零、公历月份天数合法以及 `00..=23`/`00..=59`/`00..=59`。打印串阶段统一做首尾空白去除，以对应遗留文本解析器对值的 `.trim()`。

## 行为规格对应实现位置

1. **`Model` 取 `Model` 标签**：`crates/yiyin-core/src/exif/parse.rs:66` 的 `extract_tags` 读取 `Tag::Model`，`normalize::format_record` 直接取 `record.model`。`CameraModelName` 与 `Model` 在真实带 MakerNote 照片上的潜在差异见下方缺口说明。
2. **其余字符串类字段取打印串原值，缺则空串**：`normalize/print.rs` 的 `print_tags`/各 `print_*` 与名称表；`normalize/mod.rs:111` `print_tags`；`normalize/mod.rs:165` `format_record` 对各字段用 `or_empty` 原样透传。`Make`、`LensMake`、`LensModel`、`ISO` 来自 `parse::extract_tags` 的 ASCII/无符号整数标签。
3. **`FNumber`**：exiftool 打印规则在 `normalize/print.rs:75` `print_f_number`（正数 `<1` 两位小数，其余一位小数，0/负数原样数字，非有限值 `undef`/`inf`）；遗留 `Number.isNaN(+record.FNumber) ? '' : String(+record.FNumber)` 在 `normalize/mod.rs:166` 用 `jsnum::unary_plus` 与 `number_to_string` 实现，`4.0` 得 `4`、`2.8` 得 `2.8`。
4. **`FocalLength` 与 35mm 等效焦距**：`normalize/print.rs:103` `print_focal_length`（`{:.1} mm`）与 `:122` `print_focal_length_35mm`（`{n} mm`）；`normalize/mod.rs:140` `integer_part_of_focal_length` 按 `.` 切取整数部分，`:175` 附近对等效焦距按空格取第一段、为空时回退到焦距整数部分；`0 mm` 因为首段 `"0"` 非空不回退，输出 `0`。
5. **`ExposureTime` 含 `undef` 置空**：`normalize/print.rs:139` `print_exposure_time` 按 exiftool 规则生成打印串（含非有限值 `undef`/`inf`）；`normalize/mod.rs:203` 附近检查 `contains("undef")` 后清空。
6. **`ExposureProgram`**：名称表 `normalize/print.rs:29` `exposure_program_name`（0 到 9 加 `Unknown (n)`）；`normalize/mod.rs:208` 附近对 `"Not Defined"` 输出 `"Auto"`，其余取首字符转大写。
7. **`DateTimeOriginal`**：打印阶段 `normalize/print.rs:265` `print_date_time` 去空白并追加次秒/时区偏移；遗留切分与日期替换在 `normalize/mod.rs:223`；严格解析与格式化在 `date.rs:37` `parse_strict` 与 `date.rs:118` `format_date`，成功输出 `yyyy/MM/dd hh:mm:ss`，失败置空，没有空格或只有日期时间不完整的输入保持原样。
8. **`WhiteBalance`**：`normalize/print.rs:14` `white_balance_name`（0 `Auto`、1 `Manual`、其它 `Unknown (n)`）；`normalize/mod.rs:245` 附近 `contains("Auto")` 输出 `Auto`，等于 `Manual` 输出 `手动`，其余原样。
9. **`MeteringMode` 与 L7 修正**：名称表 `normalize/print.rs:53` `metering_mode_name`（0 到 6 与 `Unknown (n)`，255 `Other`）；`normalize/mod.rs:255` 附近转小写匹配 `evaluative`/`multi-segment`/`multi-zone`、`spot`、`partial`、`average`，并加入 `highlight-weighted` 分支（去掉遗留 `highlight-weighted ` 的末尾空格）输出 `斑马测光`。
10. **中央重点测光有意偏离（L10）**：`normalize/mod.rs:255` 的匹配分支在转小写后以 `center-weighted` 开头即输出 `中央重点测光`，因此 exiftool 的 `Center-weighted average` 不再落空；矩阵 4 张 `meter-*-2.jpg` 的差异已由 `parity-allowlist.json` 登记豁免。
11. **`formatDate` 部分移植**：`date.rs:118` `format_date` 仅实现 `yyyy`、`MM`、`dd`、`hh`、`mm`、`ss` 规则族，按遗留正则只替换第一处、单个字符不补零、多字符补两位、年份按末 `y` 个数截取；未移植 `toLocaleString`、季度与毫秒规则。
12. **数值转字符串沿用 T3 `jsnum`**：`normalize/mod.rs` 使用 `crate::jsnum::{number_to_string, unary_plus}`，`normalize/print.rs` 的曝光时间倒数也用 `number_to_string`。
13. **枚举名称表手写常量**：全部位于 `normalize/print.rs` 的各 `match` 分支，没有读取 exiftool 脚本或数据文件；依据为实测结论、参考表以及 `PrintExposureTime`/`PrintFNumber`/`PrintFraction` 规则（见下方不一致说明）。

## 对照结果

以下数字均在本会话最后一次代码修改之后重新执行得到（对照命令使用 `target/debug/yiyin-cli`；`cargo build --locked -p yiyin-cli` 通过；评审脚本的 release 构建由评审复跑）：

- 12 张夹具：
  `uv run python3 .work/rust-migration/tools/compare-exif.py --golden .work/rust-migration/golden/default --images .work/rust-migration/fixtures --cli target/debug/yiyin-cli`
  结果：`合计：12/12 张图零差异，豁免 0 项，遗留侧无转储 0 张`，`RESULT: PASS`，退出码 0。
- 117 张矩阵图：
  `uv run python3 .work/rust-migration/tools/compare-exif.py --golden .work/rust-migration/runs/T4-exif/legacy-matrix --images .work/rust-migration/tasks/T4/matrix --cli target/debug/yiyin-cli`
  结果：`合计：117/117 张图零差异，豁免 4 项，遗留侧无转储 0 张`，`RESULT: PASS`，退出码 0。4 项豁免均为 `meter-{nikon,sony,canon,fuji}-2.jpg` 的 `MeteringMode`「遗留 `''` → Rust `中央重点测光`」，与 `parity-allowlist.json` 登记一致。
- `image_meta` 集成测试（`crates/yiyin-core/tests/exif_image_meta.rs`）：`cargo test -p yiyin-core --test exif_image_meta` 通过，测试读取 `matrix/manifest.json` 的 117 张图，输出 `比较了 117 张图、0 差异`；矩阵清单存在，未走「跳过：无矩阵」分支。断言了每张图的 `orientation`、`density`（含 `null`）、`orientedWidth`、`orientedHeight` 全部相等。
- `FieldValue::Bool` 落地验证：`cargo test -p yiyin-core --test exif_field_value` 通过（4 个测试，含新增 `exif_bool_values_pass_through`，覆盖 `FNumber`/`ISO`/`LensMake`/`LensModel`/`ExposureTime`/`DateTimeOriginal` 的真假布尔返回与 `display` 的 `"true"`/`""`）；`rust-anything build rust/exif-format-rs` 后 `rust-anything diff rust/exif-format-rs` 输出 `comparison: exact`、`474/474 cases match`，退出码 0。为保持受保护快照不被自动改写，`rust-anything build` 更新过的 `rust/exif-format-rs/Cargo.lock` 已恢复为快照原内容（哈希与 `T4-protected-before.txt` 一致）。
- 其它已跑检查：`cargo fmt --all -- --check` 通过（退出码 0）；`cargo clippy --all-targets --all-features -- -D warnings` 通过（退出码 0）；`cargo test -p yiyin-core --doc` 通过（55 个 doctest 全过）；`cargo build --locked -p yiyin-cli` 通过；`RUSTC_BOOTSTRAP=1 cargo llvm-cov --branch -p yiyin-core --tests --ignore-filename-regex '(tests|benches)/'` 后 `cov-summary.py` 统计 `/crates/yiyin-core/src/exif/` 分支覆盖率 **218/228 = 95.61%**（`date.rs` 48/48、`format.rs` 21/22、`format_rules.rs` 20/20、`image_meta.rs` 32/38、`model.rs` 0/0、`normalize/mod.rs` 25/26、`normalize/print.rs` 64/64、`parse.rs` 3/4、`value.rs` 5/6；workspace 分支 97.77%、行 98.15%）。`grep` 检查 `crates/*/src` 的生产代码未出现 `.unwrap()` 或 `.expect()`。
- 范围检查：`protected-files.py check` 相对派遣前快照仅有 `rust/exif-format-rs/src/port.rs` 一项内容变化（任务书明确要求的布尔 JSON 映射）；根 `Cargo.toml` 差异只有新增 `kamadak-exif = "0.6.2"` 一行；本任务未修改遗留 Electron/Web 文件、对照脚本、矩阵、豁免表。工作区里原先存在的 Electron/Web/package 修改不是本任务产生的。

## 有意偏离

- **中央重点测光（行为规格第 10 条，已登记豁免表）**：exiftool 对 `MeteringMode=2` 打印 `Center-weighted average`，遗留 switch 因只匹配 `center-weighted` 把测光模式置为空串；Rust 版按意图在转小写后以 `center-weighted` 开头即输出 `中央重点测光`。矩阵 4 张 `meter-*-2.jpg` 是预期差异，其余图表没有此差异。
- **L7 修正（行为规格第 9 条）**：遗留 `highlight-weighted ` 分支末尾多一个空格，真实值 `Highlight-weighted` 转小写后永远匹配不上，会落到默认空串；Rust 版去掉末尾空格后匹配并输出 `斑马测光`。矩阵没有该测光模式样本，差异只会在带该值的真实照片上出现，属已登记蓝图修正。
- **L8 修正（行为规格第 7 条）**：遗留用 `new Date(字符串)` 宽松解析日期，可能把不标准/越界日期规范化成另一个日期；Rust 版按 `YYYY/MM/DD HH:MM:SS` 严格解析（固定宽度数字、合法公历日期与时间范围），解析失败输出空串。矩阵里的全零日期、空白日期、只有日期、次秒、时区样本与遗留最终输出一致。

## MakerNote 缺口

矩阵与 12 张夹具都没有 MakerNote（由 `make-exif-matrix.py` 用固定内容加 exiftool 写标准标签生成，删除/不包含厂商私有段）。真实相机照片带 MakerNote 时，遗留版读的是 exiftool 完整标签表（含 MakerNote 与 Composite 合成标签），而 Rust 版只通过 `kamadak-exif` 读取标准 TIFF/EXIF 标签，已知缺口如下：

- **`LensMake` / `LensModel`**：部分老机型或厂商只在 MakerNote 私有标签里记录镜头信息（如 Nikon 的 LensData/LensType、Canon 的 LensModel/LensID、Sony/Minolta 的 LensType/镜头信息等）。exiftool 能从 MakerNote 解析并打印 `Lens Make`/`Lens Model`，Rust 版找不到标准 `ExifIFD:LensMake`/`ExifIFD:LensModel` 标签时只能给空串；或者只读到通用标准值而与 exiftool 从 MakerNote 精确解析出的镜头型号不同。矩阵的 `lens-absent.jpg`、`lens-make-only.jpg`、`lens-model-only.jpg` 只覆盖标准标签存在/缺失的组合。
- **厂商专属测光模式**：exiftool 对各厂商 MakerNote 中的测光模式标签有优先级规则（如 Canon/Nikon/Sony/Pentax 的 MakerNote MeteringMode 可能覆盖标准 `ExifIFD:MeteringMode`，并打印厂商特有名称如 `Evaluative`、`Multi-segment`、`Spot`、`Center-weighted average`、`Average`、`Partial`、`Highlight-weighted` 或未识别值）。Rust 版只读标准 `MeteringMode` 标签，若真实照片的标准标签缺失、值不同或被 exiftool 用 MakerNote 覆盖，Rust 版的 14 字段输出会与遗留不同（包括本任务 L7/L10 修正所依赖的打印串也可能根本不同）。
- **其它被 MakerNote/Composite 覆盖或补全的字段**：exiftool 的标签优先级可能让 MakerNote 的 `WhiteBalance`、`ExposureProgram`、`ISO`（例如部分相机标准 ISO 标签为空而 MakerNote 中记录 ISO）、`FocalLength`、`FocalLengthIn35mmFormat`、`ExposureCompensation` 等优先于标准标签；exiftool 还会合成 Composite 标签。Rust 版这些字段都直接读标准 IFD 标签，真实照片上可能出现遗留能读到而 Rust 为空或数值不同的情况。`Model` 一项按任务书固定取标准 `Tag::Model`（遗留取 exiftool 默认输出的 `Camera Model Name` Composite），在真实照片中若 exiftool Composite 与 IFD0 `Model` 不同（如 MakerNote 影响或打印转换），两者也会有差异。
- 这些均登记为已知风险，按任务书要求不修；建议后续若真实照片对照出现差异，再按厂商评估 MakerNote 解析或补齐标准标签回退。

## 与「实测结论」不一致之处

- **`FocalLength` 打印串**：任务「实测结论」表写的是 `50.0 mm`，但遗留默认文本输出实际会把 Composite 的 35mm 等效信息合并到 `Focal Length` 行，遗留 `record.FocalLength` 实际是 `50.0 mm (35 mm equivalent: 50.0 mm)`（没有 35mm 值时是 `50.0 mm`）。因为遗留最终用 `split('.')[0]`，两种形式都得到 `50`；Rust 版按任务行为规格打印 `50.0 mm`，最终字段与遗留一致。这一点已在实现中验证不影响对照结果。
- **`ExposureTime` 阈值**：实测结论概括为「小于 1 秒写成分数」，但 exiftool 12.79 的 `PrintExposureTime` 实际条件是 `0 < secs < 0.25001` 才写 `1/整数`，其余（包括 0.3 秒这种小于 1 秒的值）写一位小数并去掉 `.0`。表里 `et-0_3.jpg` 的 `0.3` 正符合实际阈值；Rust 版按实际 exiftool 规则实现，矩阵（含 `et-1_8000`、`et-1_60`、`et-0_3`、`et-1`、`et-2_5`、`et-30`）全部一致。
- **`ExposureCompensation` 不止小数**：实测表列出整数与小数形式，但 exiftool `PrintFraction` 对 half/third 倍数会打印分数（如 `+1/2`、`+37/3`），且先乘 `1.00001`、最后用 `%+.3g` 三位有效数字。矩阵数值的输出与表一致；Rust 版复刻了 `PrintFraction` 的完整分支（包括半整数、三分之一、`%+.3g` 的定点/指数分支）。
- **空白日期的去空白位置**：exiftool `-j` 打印串保留首尾空白（如 `    :  :     :  :  `），默认文本输出的值带前导空格；遗留是在把文本行按冒号切分后对值 `.trim()`，才看到 `:  :     :  :`。Rust 版在 `print_date_time` 直接做首尾去空白，输出与遗留看到的打印串及最终字段一致。
- **任务书写「`exif/format_rules.rs` 里四处返回该错误的地方」**：当前 `format_rules.rs` 中实际只有三处针对布尔输入返回 `FormatError` 的位置（`raw_field`、`or_empty`、`exposure_time`），均已改为原样返回 `FieldValue::Bool`；不存在第四处错误分支。`Make`/`Model` 的布尔输入仍按遗留语义走原有的类型错误路径（不属于这 3 处「原样返回」字段）。
- **测光模式 255**：参考表只列了 0 到 7，exiftool 源表中 `255 => Other`；`metering_mode_name` 补上 255 → `Other` 以贴合 exiftool 打印行为，但遗留规范化后仍是空串，对最终 14 字段无影响。

## 没做的事

- 没有移植遗留 `exif-parser` 回退路径：任务只要求对齐 exiftool 主路径；Rust 版在容器/EXIF 损坏时返回 `ExifError`，不会尝试第二个解析器。
- 没有解析 MakerNote 或实现厂商专属测光/镜头/白平衡补偿（按任务书只登记缺口，不修；矩阵与夹具均无 MakerNote，未做真实相机 MakerNote 照片的实测对照）。
- 没有运行 `rust-anything record`、没有运行任何带 `--keep` 的命令，未改写任何录制数据（`rust/exif-format-rs/cases.jsonl` 未动，diff 474/474 直接通过）。
- 没有提供 `date-rs` 的整单元对照：按任务书只移植 `formatDate` 的 `yyyy/MM/dd hh:mm:ss` 规则族，未修改 `rust/date-rs`。
- 没有在收尾时重复运行完整评审门槛：按工作约定，`deny`、`machete`、全量 `nextest`、release 构建与完整评审脚本由评审人复跑；本会话实际运行并记录的是 `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、目标测试与 `exif_image_meta`/`exif_parse`/`exif_field_value`/`exif_normalize`/`exif_enum_names`、`cargo test -p yiyin-core --doc`、锁定 debug 构建、两组 EXIF 对照、分支覆盖率测量以及 `rust-anything build/diff`（474/474）。`rust-anything build` 自动改写的 `rust/exif-format-rs/Cargo.lock` 已恢复，未提交或推送任何 git 变更。
