# T4 — EXIF 读取与规范化

## 背景

遗留版解析 EXIF 走两步：先调外部 exiftool 进程拿到「标签名 : 值」文本，再由 `formatExiftoolParseInfo` 规整成 14 个字符串（`electron/src/modules/exiftool/index.ts:64-168`）；exiftool 不可用时才退到 `exif-parser`。Rust 版要去掉外部进程：用纯 Rust 库直接读 EXIF，输出与遗留**主路径**逐字段相同的 14 个字符串。

难点在于 exiftool 的输出不是原始值，而是它自己的打印串。**这部分实验评审人已经做完，结论都在下面的「输入」里，你不要重做实验，直接实现。**

遗留源码是行为依据，通读：`electron/src/modules/exiftool/index.ts` 全文、`electron/src/modules/exiftool/interface.ts`、`electron/src/utils/date.ts`、`electron/src/router/image.ts` 的 `getExitInfo`。蓝图 §1.3 的 L7、L8 两条修正要在本任务落实。

## 输入（评审人已备好）

| 路径 | 内容 |
|---|---|
| `.work/rust-migration/tasks/T4/exiftool-reference.md` | 每个目标标签一张表：exiftool 的原始值、打印串、遗留看到的、遗留应用的最终输出 |
| `.work/rust-migration/tasks/T4/matrix/` | 117 张 400×300 的 JPEG，文件名就是变体名；由 `tools/make-exif-matrix.py` 用固定内容加 exiftool 写标签生成，重复生成逐字节一致 |
| `.work/rust-migration/tasks/T4/matrix/manifest.json` | 数组，每张图一项：`file`、`tags`（写入的标签，带 `#` 的是按原始值写入）、`write_log`、`expected`（遗留应用给出的 14 个字段；全空时是 `null`）、`expected_input`（遗留管线看到的输入元数据：`width`、`height`、`orientation`、`density`、`orientedWidth`、`orientedHeight`）、`exiftool`（`legacy` 是按遗留规则解析默认输出的记录，`print` 与 `raw` 是 `-j -a -G1` 带与不带 `-n` 的输出） |
| `.work/rust-migration/runs/T4-exif/legacy-matrix/` | 遗留批量 harness 对矩阵图的转储，`dump/<图名去扩展名>/exif.json` 与 `geometry.json`；对照脚本用它 |
| `.work/rust-migration/golden/default/dump/<夹具>/exif.json` | 黄金语料 `default` 用例里 12 张夹具的遗留输出 |

矩阵覆盖：四家厂商的基础组合与另外四组厂商机型、测光模式 0 到 7（四家厂商各一遍）、曝光程序 0 到 9、白平衡 0 到 2、曝光补偿 10 档（含 `-0`）、曝光时间 7 档、焦距 3 档与 35mm 等效焦距的缺失/0/36、光圈 6 档、ISO 的缺失/100/6400、日期 5 种（正常、全零、空白、只有日期、带次秒、带时区）、镜头标签 4 种、方向 1 到 8、分辨率与单位 17 种组合、一张完全没有 EXIF 的图。

### 实测结论

**exiftool 这一侧。** 遗留执行的是 `exiftool <文件>`（默认文本输出），按第一个冒号把每行切成键和值，键去掉空格与斜杠，同名键后出现的覆盖先出现的。各标签在默认输出里的名字：`Make`、`Camera Model Name`、`Lens Make`、`Lens Model`、`F Number`、`ISO`、`Focal Length`、`Focal Length In 35mm Format`、`Exposure Time`、`Date/Time Original`、`Exposure Compensation`、`White Balance`、`Exposure Program`、`Metering Mode`。

- `Model` 取的是 Composite 的 `Camera Model Name`。在全部矩阵图上它与 `IFD0:Model` 逐张相同（合成图没有 MakerNote）。Rust 版直接取 EXIF 的 `Model`。
- 打印串的格式（原始值 → 打印串）：

| 标签 | 规律 |
|---|---|
| `FNumber` | 有小数位时保留一位，如 `2.8`；整数值写成 `4.0`、`16.0` |
| `FocalLength` | `50.0 mm`；文件里还有 `FocalLengthIn35mmFormat` 时追加成 `50.0 mm (35 mm equivalent: 36.0 mm)` |
| `FocalLengthIn35mmFormat` | `50 mm`，整数不带小数位 |
| `ExposureTime` | 小于 1 秒写成分数 `1/125`（取最接近的分数，如 `0.01666666667` → `1/60`）；1 秒及以上写小数 `0.3`、`2.5`，整数写 `1`、`30` |
| `ExposureCompensation` | 零写 `0`，负数带负号 `-1.7`，正数带加号 `+0.3`、`+1` |
| `WhiteBalance` | 0 `Auto`、1 `Manual`、2 `Unknown (2)` |
| `ExposureProgram` | 0 `Not Defined`、1 `Manual`、2 `Program AE`、3 `Aperture-priority AE`、4 `Shutter speed priority AE`、5 `Creative (Slow speed)`、6 `Action (High speed)`、7 `Portrait`、8 `Landscape`、9 `Bulb` |
| `MeteringMode` | 0 `Unknown`、1 `Average`、2 `Center-weighted average`、3 `Spot`、4 `Multi-spot`、5 `Multi-segment`、6 `Partial`、7 `Unknown (7)`；四家厂商逐个相同 |
| `DateTimeOriginal` | `2024:01:02 03:04:05`；有 `SubSecTimeOriginal` 时追加 `.16`，有 `OffsetTimeOriginal` 时追加 `+08:00`；打印串会去掉首尾空白（空白日期 `    :  :     :  :  ` 打印成 `:  :     :  :`） |

**遗留应用这一侧**（对矩阵图的最终输出，全部记在 `manifest.json` 的 `expected` 里）：

- 测光模式：1 `平均测光`、3 `点测光`、5 `评价测光`、6 `局部测光`，其余空串。2（中央重点）在遗留里是空串，Rust 版按意图给 `中央重点测光`（行为规格第 10 条，登记过的有意偏离）。
- 曝光程序：取打印串首字符并大写，0 到 9 依次得 `Auto`、`M`、`P`、`A`、`S`、`C`、`A`、`P`、`L`、`B`。首字符规则照做，不按数值码自己查表。
- 曝光补偿原样透传，包括正数的加号：`+0.3`、`+1`。
- 日期：全零日期解析失败得空串；只有日期没有时间时原样透传 `2024:01:02`；空白日期原样透传 `:  :     :  :`；带次秒或时区偏移的都规整成 `2024/01/02 03:04:05`。
- 焦距：`12.5 mm` 取小数点前一段得 `12`；35mm 等效焦距是 `0 mm` 时得 `0`（字符串 `0` 是真值），缺失时回退到焦距的整数部分。
- 光圈：`4.0` 得 `4`。
- 14 个字段全空时遗留返回 `null`（`noexif.jpg`）。

**密度**（`expected_input.density`，来自 sharp 对 17 种组合的实测，Rust 版按这组规则换算成每英寸像素数）：

| EXIF 的 `ResolutionUnit` | 规则 | 例 |
|---|---|---|
| 2（英寸） | 就取 `XResolution`，四舍五入 | 72.5 → 73，300.4 → 300 |
| 3（厘米） | `round(XResolution × 2.54)` | 72 → 183，300 → 762 |
| 1（无单位） | `XResolution` 等于 1 时为空（与 `YResolution` 无关）；否则 `round(XResolution × 25.4)` | 72 → 1829，2 → 51，100 → 2540 |
| 文件里没有 EXIF 分辨率 | 72 | `noexif.jpg` |

密度只看 `XResolution`（`dens-xy` 与 `dens-yx` 两张图证明了这一点）。方向取 EXIF 的 `Orientation`，缺失按 1；方向在 5 到 8 时宽高互换。

## 开工前的两件小事（T3 的遗留）

1. **`FieldValue` 加一个 `Bool(bool)` 变体。** 遗留的 `ExifFormat` 对布尔输入原样返回：`formatField({ Make: '', FNumber: true }, 'FNumber')` 得 `true`，`ISO: true` 得 `true`，`ExposureTime: true` 得 `true`，`DateTimeOriginal: true` 得 `true`。现在 Rust 版对这些输入返回 `Err`（错误信息「布尔返回值无法用 FieldValue 表示」），把遗留的正常返回说成了 TypeError。改法：`crates/yiyin-core/src/exif/value.rs` 加变体，`exif/format_rules.rs` 里四处返回该错误的地方改成原样返回，`rust/exif-format-rs/src/port.rs` 的 `field_value_to_json` 把它映射成 JSON 布尔，`display` 里布尔按 JS 规则转成 `"true"`/`"false"`。补单元测试；`exif-format-rs` 的 `diff` 仍须 474/474。
2. 报告按工作约定写：实现一完成就写完，验证放在后面。

## 目标

在 `crates/yiyin-core` 实现：

| 模块 | 内容 |
|---|---|
| `exif::parse` | 从 JPEG 字节读 EXIF：`read(image: &[u8]) -> Result<Option<Exif>, ExifError>`。14 个字段全空时返回 `None`（对应遗留返回 `null`）。通过 T3 的 `ExifFormat::from_exif` 接上格式化 |
| `exif::normalize` | 原始标签值 → exiftool 风格打印串 → 遗留的规整规则。枚举值的名称表放这里 |
| `exif::date` | `formatDate` 的移植（只做本任务用到的 `yyyy/MM/dd hh:mm:ss` 规则族） |
| `exif::image_meta` | 管线需要的辅助元数据：方向（1 到 8）、密度（按上面的规则，可为空）、转正后的宽高 |

`yiyin-cli` 加子命令 `yiyin-cli exif <图片路径>...`，对每张图输出一行 JSON（与遗留 harness 落盘的 `exif.json` 同形：14 个键的字符串对象；全空时输出 `null`），顺序与参数一致。

## 行为规格

行号对应 `electron/src/modules/exiftool/index.ts`。

1. **`Model` 取 `Model` 标签**（遗留取 `:87` 的 `CameraModelName`，在矩阵上两者相同）。真实照片上两者可能不同的情况写进报告。
2. `Make`、`LensMake`、`LensModel`、`ISO`、`ExposureCompensation`、`WhiteBalance`、`ExposureProgram`、`MeteringMode` 取打印串原值，缺则空串（`:86-99`）。打印串的格式照「实测结论」里的表，不要自己去猜 exiftool 会怎么写。
3. `FNumber`：打印串能转成数值则输出该数值的 JS 字符串形式（`4.0` → `4`，`2.8` → `2.8`），否则空串（`:83`）。
4. `FocalLength`：打印串按 `.` 切开取整数部分（截断，不四舍五入）；`FocalLengthIn35mmFormat` 按空格切开取第一段，缺则回退到 `FocalLength` 的整数部分（`:92-93`）。注意 35mm 等效焦距为 0 时输出 `0`，不回退。
5. `ExposureTime` 打印串含 `undef` 时置空（`:102-104`）。
6. `ExposureProgram`：`Not Defined` → `Auto`；其余取首字符转大写（`:106-113`）。
7. `DateTimeOriginal`（`:115-129`）：按空格切成日期与时间，没有空格时原样保留；时间按 `+`、`-`、`.` 切开取第一段；日期里的 `:` 换成 `/` 后按 `年/月/时:分:秒` **严格解析**，解析失败置空（这是 L8 的修正：遗留用 `new Date` 的宽松解析）。成功后按 `yyyy/MM/dd hh:mm:ss` 输出。
8. `WhiteBalance`：含 `Auto` → `Auto`；等于 `Manual` → `手动`；其余原样（`:131-138`）。
9. `MeteringMode`（`:140-165`）：转小写后匹配：`evaluative`、`multi-segment`、`multi-zone` → `评价测光`；`spot` → `点测光`；`partial` → `局部测光`；`average` → `平均测光`；`center-weighted` → `中央重点测光`；其余置空。**L7 修正**：遗留的 `highlight-weighted ` 末尾多一个空格，去掉。
10. **有意偏离，已登记豁免表**：exiftool 对中央重点测光打印的是 `Center-weighted average`，转小写后不等于 `center-weighted`，遗留版因此把这种照片的测光模式置成了空串。Rust 版按意图处理：打印串以 `center-weighted` 开头 → `中央重点测光`。矩阵里 4 张 `meter-*-2.jpg` 因此与遗留不同，是预期的。
11. `formatDate`（`electron/src/utils/date.ts`）只移植本任务用到的规则：`yyyy`、`MM`、`dd`、`hh`、`mm`、`ss`，不足两位补零。不移植 `toLocaleString` 分支与季度、毫秒规则。
12. 数值转字符串沿用 T3 的 `jsnum`。
13. 枚举名称表在 Rust 里手写成紧凑常量，不嵌入 exiftool 的脚本或数据文件。表的依据就是「实测结论」与参考表。

## 对照

对照脚本由评审人提供：`.work/rust-migration/tools/compare-exif.py`。两组都要跑到零差异（第 10 条的豁免项除外）：

```
# 12 张夹具
uv run python3 .work/rust-migration/tools/compare-exif.py \
  --golden .work/rust-migration/golden/default --images .work/rust-migration/fixtures
# 117 张矩阵图（遗留输出是评审人用遗留 harness 跑出来的）
uv run python3 .work/rust-migration/tools/compare-exif.py \
  --golden .work/rust-migration/runs/T4-exif/legacy-matrix --images .work/rust-migration/tasks/T4/matrix
```

- 字段级的豁免只有一条：`MeteringMode` 的「遗留空串、Rust `中央重点测光`」，登记在 `.work/rust-migration/parity-allowlist.json`。豁免对不上的差异照常报错。
- `image_meta` 的对照写成一个集成测试：读 `matrix/manifest.json` 里每张图的 `expected_input`，断言方向、密度、转正后的宽高三项；清单不存在时打印「跳过：无矩阵」并通过，全部相等时打印「比较了 N 张图、0 差异」。
- `rust-anything` 的 `date-rs` 不做整单元对照：你只移植 `formatDate` 的一部分规则，整单元对照会按设计失败。
- 对照不过时最多自愈 5 轮，每轮记原因与修法；仍不过就停下如实报告。

## 硬约束

1. 只改 `crates/` 下的文件与 `.work/rust-migration/tasks/T4/`。不改遗留文件，不改对照脚本与矩阵（脚本或数据有问题写进报告，由评审人修）。根 `Cargo.toml` 的 `[workspace.dependencies]` 可以为 `kamadak-exif` 加一行登记，`Cargo.lock` 随之变化。
2. 新增依赖只允许 `kamadak-exif`。
3. 不运行 `rust-anything record`，不运行任何带 `--keep` 的命令。
4. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
5. 不要执行任何 git 提交或推送。

## 验收清单

1. 12 张夹具的对照零差异（豁免项除外）。
2. 117 张矩阵图的对照零差异（4 张 `meter-*-2` 走豁免）。
3. `image_meta` 集成测试对 117 张图全部相等，且没有走跳过分支。
4. 工程门槛由评审脚本复跑；本任务模块的分支覆盖率 ≥ 95%。
5. `FieldValue::Bool` 落地：布尔输入原样返回，有单元测试；`exif-format-rs` 的 `diff` 仍是 474/474。
6. 报告写明缺口：哪些情况下遗留版能读到的 `LensMake`/`LensModel`/厂商专属的测光模式，在 Rust 版读不到或不同（真实照片带 MakerNote，矩阵与夹具都没有）。这是已知风险的登记，不要求修。
7. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T4/omp-report.md`：模块清单；每条行为规格对应的实现位置；两组对照的数字；有意偏离；MakerNote 缺口；实现过程中发现的与「实测结论」不一致之处；没做的事。
