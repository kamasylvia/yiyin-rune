# T6b — 文字分段与图层几何

## 背景

T6a 做出了「量」：`measure(font, text)` 给出与 canvas `measureText` 一致的五个量。本任务做「排」：把模板、字段、EXIF 变成一张张文字图层的几何——每个图层里有哪些段（文本段与图标段）、每段的 `x`、`y`、`w`、`h`、字体串与颜色，以及图层自己的宽高和在背景上的位置。对应遗留 `TextTool.genTextImg()`（分段）与 `createTextImg()` 的前半段（量与排）。画像素是 T6c，本任务不碰。

几何要**精确**一致：图层的宽高经过取整决定整个版面，段的字体串原样进 `measure`，所以数值要逐位相同，字符串要逐字相同。

## 行为依据

遗留源码是行为依据，通读（行号对应当前文件，已含批量 harness 的插桩）：

- `web/modules/text-tool/index.ts`：`genTextImg` `:18-117`、`createTextImg` `:126-249`（`:251` 之后是转储与绘制，转储格式见下面「输出契约」，绘制不做）、`getFont` `:286-317`、`getMaxFontParam` `:319-337`、`mergeFontParam` `:339-356`。
- `web/modules/temp-field/index.ts`：`getFieldTempInfo`、`getTextTempList`。这两个函数 T3 已经移植（`yiyin_core::template::get_field_temp_info`、`get_text_temp_list`），**复用，不要重写**。
- `web/modules/text-tool/interface.ts`：类型。

评审人用同样的规则写的参考模型在全部黄金语料上逐段对上（1737 段、353 个图层），下面「行为规格」是照源码逐条核对过的，遇到歧义以源码为准，并在报告里写明。

## 对照数据

- `.work/rust-migration/golden-meta/<用例>/effective-config.json`：当次运行的生效配置。
- `.work/rust-migration/golden-meta/<用例>/dump/<夹具>/geometry.json`：`input.orientedWidth`、`input.orientedHeight` 与 `texts`。`texts[i]` 是 `{left, top, w, h, segments}`，`segments[j]` 是 `{type, value, src, x, y, w, h, font, color}`。
- `.work/rust-migration/golden-meta/<用例>/dump/<夹具>/exif.json`：14 个字符串字段的 JSON（遗留主进程经 IPC 传给渲染进程的 `exif`）。
- 品牌图标：`web/public/logo/<厂商小写>-w.svg` 与 `-b.svg`，十二个厂商。转储里 `src` 的目录部分是遗留运行时的绝对路径（`file://<仓库>/dist-electron/web/logo/sony-w.svg`），对照时只比文件名。
- 全语料 40 个用例、205 个夹具实例、353 个图层、1737 段（1568 个文本段、169 个图标段）。**全部都要对上**，不只是九个。

这些文件不得改动。

## 目标

在 `crates/yiyin-core` 加 `text::segment`、`text::layout` 两个模块，并给模板模型补一个遗留就有、Rust 模型漏掉的字段：

| 位置 | 内容 |
|---|---|
| `yiyin-core::text::segment` | `genTextImg`：模板 → 文本项列表（公共文本与槽位交替） |
| `yiyin-core::text::layout` | `createTextImg` 前半段：文本项列表 → 图层几何（段、画布宽高、基线） |
| `yiyin-core::text::layers` | 把上面两步与 `get_field_temp_info`、`get_text_temp_list`、`geom::layout` 串起来：输入配置、EXIF、图片尺寸、字体簿、图标读取回调，输出每个图层的 `left`、`top`、`w`、`h` 与段 |
| `yiyin_core::template::Template` | 加 `pub height: Option<f64>`（遗留 `ITemp.height?: number`）。JSON 键 `height` 在 `type` 之后；解析时数字取 `Some`，缺省、`null`、非数字取 `None`；序列化时只在 `Some` 时输出这个键（默认配置的逐字节输出不能变） |
| `yiyin-cli` | `text-geometry` 子命令（契约见下） |

## 实际接口对照

上面与下面几节用的是遗留 JS 的名字。T6a、T3、T5 落地后的 Rust 接口是这样（评审人 2026-12-17 按源码核对），照这些签名写，不要猜：

| 本任务里的叫法 | 实际签名与类型 |
|---|---|
| `measure(font, text)` | `yiyin_core::text::measure(book: &FontBook, font: &str, text: &str) -> Metrics`。`Metrics { width, left, right, ascent, descent }` 五个量都是 **`f32`**（T6a 照 Blink 在 float32 里累加，浏览器给出的是「float32 的结果放宽成 double」）。用 `f64::from(…)` 转成 `f64` 再往下算，转换是精确的；不要自己在 `f64` 里重新累加字形 |
| 字体簿 | `yiyin_core::font::FontBook::load(dir: &Path)`，四个内置字体文件缺哪个就跳过哪族。`yiyin-cli` 现有的 `measure_json` 就是这么用的，照抄。`select_face` 等是 crate 内部接口，本任务不直接碰 |
| `get_field_temp_info` | `yiyin_core::template::get_field_temp_info(exif: &Exif, fields: &[FieldItem], logo_path: &str, bg_height: f64, logo_exists: &dyn Fn(&str) -> bool) -> IndexMap<String, FieldItem>` |
| `get_text_temp_list` | `yiyin_core::template::get_text_temp_list(temps: &[Template], bg_height: f64, color: &str, def_font: &str) -> Vec<Template>` |
| `match_fields(text)` | `yiyin_core::template::match_fields(text: &str) -> Option<IndexMap<String, FieldMatch>>`。`FieldMatch { temp: String, field: String }`：`temp` 是原始匹配串（第 1 节第 5 条里给 `String.prototype.replace` 用的就是它），`field` 是字段名（查 `field_temps` 的键） |
| `Exif` | `yiyin_core::exif::model::Exif`，14 个 `pub String` 字段，`Default` 全是空串。**没有反序列化实现**：`yiyin-cli` 用 `serde_json::Value` 读 `exif.json` 后逐字段填。文件里的键名是 PascalCase，共 14 个：`Make`、`Model`、`LensMake`、`LensModel`、`FNumber`、`ISO`、`FocalLength`、`FocalLengthIn35mmFormat`（对应 `equivalent_focal_length`）、`ExposureTime`、`DateTimeOriginal`、`ExposureCompensation`、`WhiteBalance`、`ExposureProgram`、`MeteringMode` |
| 字段表项与字段字体 | `yiyin_core::fields::FieldItem { key, name, show, force_use, use_flag, value, type_: FieldType, b_img, w_img, font: FontParam }`；`FieldType::{Text, Img}`（第 1 节的 `field_temp.type == text` 就是 `FieldType::Text`）；`FontParam { use_flag, bold, italic, size, font, case_type, color }`——JS 里的 `slot.use`、`slot.font.use` 在 Rust 里是 `font.use_flag` |
| 模板与模板字体 | `Template { key, name, temp, use_flag, type_, vertical_align, font: TemplateFont, position, … }`（`height` 是本任务要加的）；`TemplateFont { size, font, bold, italic, color, case_type }`，**没有 `use`**。第 2 节 `merge_font_param` 里 `{...tpl, use: false}` 的那个 `use` 属于槽位字体（`FontParam`），结果类型是 `FontParam` |
| 大小写 | `yiyin_core::fields::CaseType::{Default, Lowcase, Upcase}` |
| 几何 | `yiyin_core::geom::{layout, bg_size, reset_size, TextLayer, TextPlacement, Layout, BgSize}`。`layout(image_width: u32, image_height: u32, options: &Options, texts: &[TextLayer]) -> Layout`，各层的 `left`、`top`、`w`（`u32`）与 `h`（`f64`）在 `Layout.texts: Vec<TextPlacement>` 里；`TextLayer { w: u32, h: f64 }`；`bg_size(image_width, image_height, reset: ResetSize, content_height: Option<u32>, options) -> BgSize { w, h }` |
| 配置 | `Config { options: Options, temp_fields: Vec<FieldItem>, custom_temp_fields: Vec<FieldItem>, temps: Vec<Template>, … }`。`Options` 里本任务用到的是 `solid_bg: bool`、`font: String`、`text_margin: f64` |
| JS 数值语义 | `yiyin_core::jsnum::{number_to_string(f64) -> String, math_round(f64) -> f64, round_decimal_places(n: f64, place: Option<f64>) -> f64}` |

- `yiyin-cli` 只依赖 `yiyin-core`、`clap`、`serde_json`，够用，不新增依赖。`text::layers` 对外返回 `Vec`（图层列表、段列表），公共接口里不要出现 `IndexMap`：`yiyin-cli` 没有依赖 `indexmap`，`yiyin-core` 也没有重导出它；`get_field_temp_info` 与 `match_fields` 返回的 `IndexMap` 只在 `yiyin-core` 内部消费。
- `yiyin-cli/src/main.rs` 现在 252 行，`text-geometry` 的实现放到单独的模块文件里（例如 `yiyin-cli/src/text_geometry.rs`），不要让 `main.rs` 过 400 行。
- `Template.height` 加字段后，所有用 `Template { … }` 字面量构造的地方（含测试）要跟着改；优先用 `..Template::default()`，不要去动别的任务的测试断言。

## 输出契约

```
yiyin-cli text-geometry --geometry <geometry.json> --config <effective-config.json> --exif <exif.json> --font-dir <目录> --logo-dir <目录>
```

从标准输出打印一行 JSON，与 `geometry.json` 的 `texts` 同形：

```json
{"texts": [
  {"left": 1401, "top": 3271, "w": 774, "h": 120,
   "segments": [
     {"type": "img",  "value": "", "src": "sony-w.svg", "x": 30, "y": 25.69, "w": 415, "h": 73, "font": "bold 100.02px PingFang SC, PingFang SC", "color": "#fff"},
     {"type": "text", "value": " ",  "src": "",          "x": 445, "y": 62, "w": 16.6533203125, "h": 0, "font": "bold 100.02px PingFang SC, PingFang SC", "color": "#fff"}
   ]}
]}
```

- `geometry.json` 只用 `input.orientedWidth` 与 `input.orientedHeight`；`texts` 是对照目标，不读。
- `exif.json` 是 14 个字符串字段的对象，缺的字段当空串；值不是字符串时报错。
- `src` 只输出文件名（`sony-w.svg`），文本段输出空串。
- 数值按原样的双精度输出（`x`、`w` 可以是小数，`y` 是两位小数）。
- 任何一段算不出来时以非零退出码退出，把原因写到标准错误。
- `--font-dir` 与 `--logo-dir` 的用法同 T6a 的 `measure`：前者加载四个内置字体，后者拼图标地址 `<logo-dir>/<厂商小写>-w.svg`。

## 行为规格

全程 `f64`，运算顺序与取整节点照遗留。JavaScript 的语义逐条写明，照做，包括看起来多余的地方。

### 1. 入口（`genTextImg` `:18-117`）

输入：`exif`、`options`（`solid_bg`、`font`、`text_margin`）、`fields`（`config.temp_fields` 接 `config.custom_temp_fields`）、`temps`、`bg_height`（第一次估出的背景高，见第 5 节）、`logo_path`。

1. `field_temps = get_field_temp_info(exif, fields, logo_path, bg_height, logo_exists)`。
2. `temps = get_text_temp_list(temps, bg_height, solid_bg ? "#000" : "#fff", options.font)`。之后模板字体的 `font`、`color` 已填默认值，`size = bg_height × size / 100`（不取整）。
3. 对每个模板：`text = temp.trim()`（JS 的 `trim`，字符集见第 6 节）；空则跳过。
4. `fields = match_fields(text)`；没有匹配到字段时，文本项列表就是 `[text]`。
5. 匹配到字段时，按 `match_fields` 给出的顺序（首次出现的位置）逐个字段处理：
   - `field_temp = field_temps[field]`。字段表里没有这个键时遗留会抛异常；Rust 版返回错误「模板引用了未定义的字段」。
   - `text = text.replace(field 的原始匹配串, field_temp.show ? "{---}" : "")`：只替换**第一次**出现（`String.prototype.replace` 传字符串的语义）。
   - `field_temp.show` 为假：跳过这个字段（不压槽位）。
   - `field_temp.type == text`：`value = "${value}".trim()`；`value` 非空时压入 `{value, font: field_temp.font}`，否则压入空串（保持下标对齐）。
   - 图片型：纯色背景（`solid_bg`）时取 `b_img`，否则取 `w_img`；要非空且不等于 `"false"`。满足时压入 `{value: 那个地址, font}`，否则压入空串。
6. `_arr = text.trim().split("{---}")`。两个跳过条件：`_arr` 只有一项且去掉首尾空白后为空；或多于一项但槽位列表里没有任何有效槽位（全是空串）。命中则跳过这个模板。
7. 对 `j` 从 0 到 `_arr.len() - 1`：`common = _arr[j]`，按**模板字体**的 `case_type` 转大小写（`lowcase` → 小写，`upcase` → 大写）。第 `j` 个槽位存在（是对象且 `value` 为真）时依次压入 `common` 与这个槽位，否则只压入 `common`。下标越界（没有第 `j` 个槽位）同样只压入 `common`。
8. 每个模板的文本项列表交给第 3 节排成图层；返回空（`None`）的图层丢弃。

### 2. 字体参数三件事

JS 的真值判断：`0`、`NaN`、空串、`false`、`null`、`undefined` 为假。字段字体的 `size` 经 `get_field_temp_info` 已经是 `round(bg_height × size / 100)`，未配置时是 0。

- **`get_font(tpl, extra)`**：`_opts` 先取模板字体的 `bold`、`italic`、`size`、`font`。`extra.use` 为真时用 `extra` 的同名属性覆盖，然后若模板的 `size` 为假，把 `size` 改回模板的假值（字段字号不能顶替没配置的模板字号）。拼串：`[bold ][italic ][<size>px ][<font>, ]PingFang SC`，假值省略。`<size>` 按 JavaScript 的数值转字符串输出（`yiyin_core::jsnum::number_to_string`），例：`134.16`、`125.03999999999999`、`120`。
- **`merge_font_param(tpl, slot)`**：`slot` 不存在或 `slot.use` 为假 → `{...tpl, use: false}`。否则结果以 `slot` 为底，对模板字体的每个键（`size`、`font`、`bold`、`italic`、`color`、`case_type`）：`slot` 上这个键为真就用 `slot` 的，否则用模板的。注意 `bold: false` 是假值，所以字段关不掉模板的粗体；`use` 保留 `slot` 的真值。
- **`get_max_font_param(slot_fonts, tpl)`**：从 `{...tpl}` 起，对每个 `use` 为真的槽位字体：结果不粗而它粗则置粗；它的 `size` 比结果大就取它的。

大小写转换用 Rust 的 `to_lowercase` / `to_uppercase`（与 T3、T4 的做法一致）。

### 3. 图层几何（`createTextImg` `:126-249`）

1. 文本项列表先去掉假值项（空串）。列表空了返回 `None`。
2. 扫一遍列表：字符串项与「值是字符串的槽位」把文本接到 `total_text` 上（槽位文本先按 `slot.font.use` 为真时的 `case_type` 转大小写）；槽位字体收进 `slot_fonts`；值是图片的槽位把 `all_text` 置假。
3. `def_font = get_font(tpl.font)`；`max_font = get_max_font_param(slot_fonts, tpl.font)`。
4. `info = measure(get_font(tpl.font, max_font), all_text ? total_text : "QOSyYtl709")`。`baseline = ceil(info.ascent)`。
5. `margin = bg_height × ((options.text_margin || 0) / 100)`（`|| 0`：`0` 与 `NaN` 取 0）。
6. 画布高：模板的 `height` 为真就取它，否则 `ceil(max(info.ascent + info.descent + 2 × margin, max_font.size))`。**画布的宽高是整数属性**：赋进去的小数向零截断（`can.height = 71.5` 读出来是 71），之后一律读截断后的整数。负数或 `NaN` 当 0。
7. 画布宽与各段：`n` 从 30 起，对去掉假值后的列表逐项（下标 `j`）：
   - 首尾（`j == 0` 或 `j == 最后一项`）的字符串项去掉首尾空白后为空 → 不成段，`n` 不动。
   - 段的初值：`color = tpl.font.color`、`font = def_font`、`x = n`、`type = img`。
   - **图标段**（槽位的值是图片）：`merged = merge_font_param(tpl.font, slot.font)`；`font = get_font(tpl.font, merged)`；`info = measure(font, "QSOPNYuiyl90")`；`h = ceil(info.ascent)`；`w = ceil(h × natural_w / natural_h)`（自然尺寸见第 4 节）。
     - `vertical_align == "center"`：`y = round2((canvas_h - h) / 2)`；
     - 否则：`y = round2(baseline - h + h × 0.03 + (canvas_h - baseline) / 2)`。
   - **文本段**：`type = text`。槽位项：`merged = merge_font_param(tpl.font, slot.font)`；`color = slot.font.color` 为空则 `tpl.font.color`（看的是槽位**原始**字体的颜色）；`font = get_font(tpl.font, merged)`；`value = slot.value` 按 `merged.case_type` 转大小写。字符串项：`value` 就是它自己。
     `info = measure(font, value)`；`h = ceil(info.ascent + info.descent)`；`w = max(ceil(info.left + info.right), info.width)`——`w` 因此常是小数，这是对的。
     - `center`：`y = round2(h + (canvas_h - h) / 2)`；
     - 否则：`y = round2(baseline + (canvas_h - baseline) / 2)`。
   - 记下这一段，`n += w`。
   - `round2` 是 `yiyin_core::jsnum::round_decimal_places(v, Some(2.0))`（乘 100、向正无穷取整、除回去）。
8. 图层宽：`canvas_w = trunc(30 + Σw) + 30`。**先截断再加末尾的 30**：`can.width` 赋入小数时被截断，随后 `can.width += 30`。评审人在全部 353 个图层上核过这条规则，无一例外。段的 `x` 不截断（黄金里 1207 个段的 `x` 带小数）。
9. 段的转储值：`type`；`value`（文本段是文本，图标段是空串）；`src`（图标段是地址的文件名，文本段空串）；`x`、`y`、`w`、`h`；`font`；`color`：文本段取「段颜色，为空取模板颜色，再为空取 `#000`」，图标段取「段颜色，为空取空串」。
10. 图层的测量高度是第 6 节的画布高（整数），宽度是第 8 节的 `canvas_w`。

只有空白的文本段 `h = 0`（`ceil(0 + 0)`），`w` 是空格的前进宽度，照常成段（黄金里有 352 个这样的段，都在图层中间）。

### 4. 图标的自然尺寸

遗留用 `<img>` 的自然宽高：SVG 根元素的 `width`、`height` 属性按 CSS 换算成像素后**取整**（`Math.round`，向正无穷），得到两个整数；`natural_w / natural_h` 是这两个整数的商。

- 读文件开头（前 4 KB 足够）找第一个 `<svg …>` 标签，取 `width`、`height` 属性。
- 长度换算：无单位与 `px` 乘 1，`pt` 乘 96/72，`pc` 乘 16，`in` 乘 96，`cm` 乘 96/2.54，`mm` 乘 96/25.4，`q` 乘 96/101.6。
- 两个属性都在且都能换算（不是百分比）：`natural_w = round(px(width))`，`natural_h = round(px(height))`。例：Fujifilm 的 `1341.000000pt × 224.000000pt` 是 1788 × 299。
- 否则看 `viewBox`：取它第三个、第四个数当自然宽高（不取整）。十二个品牌的图标都带 `width`/`height`，这一条只是兜底。
- 都没有：返回错误「图标没有固有尺寸」。

### 5. 串起来（`text::layers`）

1. `bg_height` 是第一次估出的背景高，也就是 T5 `geom::layout` 里的 `first_bg`：`bg_size(image_w, image_h, reset_size(image_w, image_h, &options), Some(image_h), &options).h`。模板字号与字段字号都按它缩放。
2. 按第 1 到 4 节得到每个图层的 `w`（`canvas_w`）、`h`（画布高）与段。
3. 把各层的 `TextLayer { w, h: 画布高 as f64 }` 按顺序交给 T5 的 `geom::layout(image_w, image_h, &options, &layers)`，得到每层的 `left`、`top`，以及最后一层加过底部间距后的 `h`。**转储里的 `h` 是加过间距的**（例：`default` 的 `sony_a7m4_square` 第二层是 185.018），所以直接比 `layout` 的输出。
4. 没有图层的夹具（没有 EXIF 时）输出 `{"texts": []}`。

图标文件的访问经两个回调，核心模块不读盘：`logo_exists(&dyn Fn(&str) -> bool)`（T3 已有的签名，参数是完整的 `file://` 地址）与 `read_logo(&dyn Fn(&str) -> Option<String>)`。`yiyin-cli` 里 `--logo-dir web/public/logo` 对应地址 `file://<logo-dir>/sony-w.svg`。

### 6. JS 的 `trim`

去掉首尾的这些字符：U+0009–U+000D、U+0020、U+00A0、U+1680、U+2000–U+200A、U+2028、U+2029、U+202F、U+205F、U+3000、U+FEFF。与 Rust 的 `str::trim()` 差两个字符（U+FEFF 要算、U+0085 不算），所以写一个 `js_trim`，本任务里所有 `trim()` 都用它。

## 对照与验证

- crate 内的对照测试 `crates/yiyin-core/tests/text_geometry_parity.rs`：语料路径是 `env!("CARGO_MANIFEST_DIR")` 下的 `../../.work/rust-migration/golden-meta`，字体目录 `../../web/assets/font`，图标目录 `../../web/public/logo`。语料不存在时打印「跳过：无黄金语料」并返回。存在时对 205 个夹具实例逐个比，打印「比较了 N 个夹具、M 个图层、K 段：段全等 …，图层全等 …」并按通过标准断言。
- 评审脚本会另外用 `yiyin-cli text-geometry` 走一遍独立对照（`tools/compare-text-geometry.py`）。

## 通过标准

对全部 205 个夹具实例：

- **段**（1737 个）：`type`、`value`、`src`（文件名）、`font`、`color` 逐字相同；`x`、`y`、`w`、`h` 的双精度值**精确相等**。
- **图层**（353 个）：`left`、`top`、`w`、`h` 精确相等；图层与段的顺序、数量一致。

做不到精确相等、只差最后一位时，差值不超过 1e-9 也算过，但要在报告里列出是哪些字段、差多少。达不到时先怀疑测量（T6a 的结果）与字体串的拼法，再怀疑真值判断与累加顺序，最后怀疑切分。最多 5 轮，每轮把定位结论与改动写进报告；5 轮后仍有差距就停下如实报告，附上差最大的五个夹具。

**一条已知的误差来源**：T6a 的合成粗体墨迹框与 Chromium 最多差 0.19 像素（四个内置字族的 `bold` 文本；PingFang SC 有现成的粗字面，不受影响）。本任务的 `baseline`、段的 `h`、画布高都要过 `ceil`，真值离整数边界不到 0.19 时会跳一格。如果对不上的图层全部是内置字族的粗体、而且差的恰好是这几个取整值，就在报告里单列一节：每个这样的图层给出 Rust 的 `info.ascent`、`info.descent` 与黄金值反推的区间，说明是不是这个原因。**不要为此改测量模块**（硬约束第 1 条），也不要把容差放宽——怎么处理由评审人定。不属于这种情况的差异照常查。

## 硬约束

1. 只改 `crates/` 下的文件、`Cargo.lock`，以及 `.work/rust-migration/tasks/T6b/` 下的报告。T6a 刚加的模块（`font/`、`text/measure`、`yiyin-platform`）可以读、可以调用，行为不要改；发现它有问题写进报告，不要顺手改。不改遗留文件，不改 `.work/` 下的其它任何文件。
2. 不新增依赖。根 `Cargo.toml` 不动。
3. `yiyin-core` 保持 `#![forbid(unsafe_code)]`。无生产 `.unwrap()` / `.expect()`，lint 豁免带 reason，公开项有 rustdoc 与 doctest，单文件目标 400 行以内。
4. 不要执行任何 git 提交或推送。
5. 一次只跑一个 `cargo` 构建。

## 验收清单

1. `text_geometry_parity` 达到通过标准（1737 段、353 个图层全部精确相等）。
2. `yiyin-cli text-geometry` 的输出经 `compare-text-geometry.py` 比较达到同一标准。
3. T3 的默认配置逐字节输出测试、T5 的几何对照测试照旧通过（加 `Template.height` 不能动它们）。
4. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
5. `proptest` 覆盖：`get_font` 的拼法（各属性真假的组合，字号用 JS 的数值转字符串）；`merge_font_param` 的真值表；`get_max_font_param`；段的 `x` 链（首段 30，每段 `x` 等于前一段 `x + w`）与 `canvas_w = trunc(30 + Σw) + 30`；`js_trim` 与 `str::trim()` 只在 U+FEFF、U+0085 上不同；SVG 自然尺寸的解析（带单位、不带单位、只有 `viewBox`、都没有）；`Template.height` 的解析与序列化（`None` 时不输出键）。
6. 本任务新增模块（`text/segment`、`text/layout`、`text/layers`）的分支覆盖率 ≥ 95%。
7. 报告里有：实现位置对照表、对照数字、`Template.height` 的改动说明、遗留代码里可疑但照搬的地方、没做的事。
8. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T6b/omp-report.md`。**实现一完成就先写完报告**（模块清单、每条规格的实现位置、可疑但照搬的地方、没做的事），然后才跑对照，把数字补进去。
