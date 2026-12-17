# T6 — 文本测量、排版与栅格

## 背景

水印上的文字行是遗留版里最难对齐的一块。渲染进程用 canvas 2D 做三件事：按字段与模板把一行文字拆成「文本段」与「图标段」；对每段调用 `measureText` 量出前进宽度与墨迹框；把各段画到一张透明 PNG 上。主进程再按这张 PNG 的宽高决定版面。

Rust 版要把这三件事拆成「测量与排版」（纯逻辑，产出几何）和「栅格」（按几何画出像素）。几何要精确对齐，像素在蓝图 §4.3 的容差内对齐。

遗留源码是行为依据，通读：

- `web/modules/text-tool/index.ts` 全文（重点 `genTextImg`、`createTextImg`、`getFont`、`getMaxFontParam`、`mergeFontParam`）
- `web/modules/text-tool/interface.ts`、`web/util/util.ts` 的 `importFont`
- `web/components/font-select/index.svelte`（内置字体名与文件的对应）
- `.work/rust-migration/legacy-ui-inventory.md` §5.6、§5.7

对照数据在 `.work/rust-migration/golden-meta/<用例>/dump/<夹具>/`：`geometry.json` 的 `texts[].segments` 记录了每一段的类型、文本、`x`、`y`、`w`、`h`、CSS font 字符串与颜色；`text_N.png` 是对应的像素。

## 目标

在 `crates/yiyin-core` 实现：

| 模块 | 内容 |
|---|---|
| `font::book` | `FontBook`：字体名到字体数据的映射。内置 5 个（`PingFang SC` 来自系统，其余 4 个来自仓库 `web/assets/font/`），运行时可按文件路径追加用户字体 |
| `font::resolve` | 把 CSS font 字符串（如 `bold 134.16px 春风楷, PingFang SC`）解析成字重、字形、字号、字体族列表；按族列表与缺字回退选出每个字符用的字体 |
| `text::measure` | `measure(font, text) -> Metrics`，对齐 canvas `measureText` 的 `width`、`actualBoundingBoxAscent/Descent/Left/Right` |
| `text::layout` | `build_layers(...) -> Vec<TextLayer>`：把字段、模板、Exif 变成图层与分段几何（对应 `genTextImg` 加 `createTextImg` 的前半段） |
| `render::text` | `rasterize(layer, &FontBook) -> RgbaImage`：按几何画文本段与图标段 |
| `render::logo` | 用 `resvg` 把品牌 SVG 按目标尺寸栅格化 |

`yiyin-cli` 加开发用子命令 `yiyin-cli render-text --golden <用例目录> --fixture <夹具名> --out <目录>`：读该用例的 `effective-config.json` 与该夹具的 `exif.json`，重新生成文字图层，把 PNG 与自己的 `texts.json` 写到 `--out`，供对照脚本比较。

## 行为规格

行号对应 `web/modules/text-tool/index.ts`（对应当前文件，已含批量 harness 的插桩）。**照做**，包括看起来多余的地方。

### 分段（`genTextImg`，`:18-117`）

1. 只处理 `temp.trim()` 非空的模板（`:34-35`）。
2. `{FIELD}` 的替换顺序与「占位符 `{---}`」机制照 `:39-81`。字段 `show` 为假时整段删掉（`:45`），否则替换成 `{---}`。
3. 文本型字段的值是 `${value}`.trim()（`:57`）；值为空时压入一个空串占位，保持下标对齐（`:58`）。图片型字段在纯色背景时取 `bImg`，否则取 `wImg`，且要排除 `false` 与空串（`:62-70`）。
4. 两个跳过条件照 `:76-80`：切分后只有一段且是空白；或多段但没有任何有效槽位。
5. 分段数组按 `:83-101` 组装：每段公共文本按模板字体的 `caseType` 转大小写（`:87-92`）；槽位有效时压入「公共文本 + 槽位」两项，否则只压入公共文本。
6. `createTextImg` 开头过滤掉假值项（`:127`）。

### 字体串（`getFont`、`mergeFontParam`、`getMaxFontParam`，`:286-356`）

7. 字体串的拼法：`[bold ][italic ][<size>px ][<family>, ]PingFang SC`（`:296-316`）。`size`、`font` 为假值时省略。
8. `mergeFontParam`（`:339-356`）：目标字体参数 `use` 为假时返回 `{...def, use: false}`；否则以目标为准，目标上为假的字段取默认值的对应字段。
9. `getMaxFontParam`（`:319-337`）：取所有 `use` 为真的槽位字体里最大的 `size`，以及「任一为粗则粗」。
10. 槽位文本的大小写转换用的是**合并后**字体参数的 `caseType`（`:219-224`），与第 5 条模板字体的转换是两回事，两处都要做。

### 测量与几何（`createTextImg`，`:163-249`）

11. 画布高：`opts.height` 为真则用它，否则 `ceil(max(asc + desc + defTextMargin * 2, maxFontParam.size))`（`:175`）。`defTextMargin = bgHeight * (text_margin || 0) / 100`。`asc`、`desc` 取自用最大字体参数测量样例文本的结果：全是文本时测整行拼接文本，含图标时测 `'QOSyYtl709'`（`:169`）。
12. `baseline = ceil(actualBoundingBoxAscent)`（`:172`）。
13. 宽度从 30 起累加，最后再加 30（`:176`、`:249`）。首尾的纯空白文本段不计宽（`:179-180`）。
14. 文本段：`h = ceil(asc + desc)`，`w = max(ceil(left + right), width)`（`:233-234`）。`w` 因此可能是小数。
15. 图标段：`h = ceil(用合并字体测量 'QSOPNYuiyl90' 的 asc)`，`w = ceil(h * 原图宽 / 原图高)`（`:199-202`）。原图宽高指 SVG 的固有尺寸。
16. 纵向位置 `y` 保留两位小数，公式照 `:204-209` 与 `:236-241`（`verticalAlign` 为 `center` 与 `baseline` 两种）。
17. `x` 是累加的起点，`roundDecimalPlaces` 用的是「乘 10 的幂、四舍五入、再除回去」（`common/utils/calc.ts`）。

### 栅格（`:266-284`）

18. 文本段在 `(x, y)` 以 `fillText` 画出，基线对齐、左对齐、灰度抗锯齿。颜色是段颜色，否则模板字体颜色，否则 `#000`（`:269-270`）。
19. 图标段按 `(x, y, w, h)` 用 `drawImage` 画出，SVG 直接按目标尺寸矢量栅格化。
20. 输出是**非预乘的 RGBA**透明图，尺寸为 `(can.width, can.height)`。

### 字体匹配（需要校准，结论写进报告）

21. 字体族按列表顺序尝试，缺字回退到下一族，最后到系统回退。系统字体用 `fontdb` 加载，按字重与字形选最接近的字面（`PingFang SC` 在 macOS 上是 `.ttc`，粗体对应其中的 Semibold 字面）。
22. 合成粗体：字体只有常规字重时，浏览器用描边加粗，**前进宽度不变**。Rust 版用轮廓描边模拟，描边宽度用黄金语料校准（`default` 与 `font-chunfeng` 等用例的模板都是粗体）。
23. 合成斜体：字体没有斜体字面时，浏览器用错切模拟，前进宽度不变。Rust 版用错切变换模拟，错切系数用 `temp-italic-color` 用例校准。
24. 测量只依赖字体单位与字号，不依赖像素；浏览器在此环境下给出的是未经 hinting 的分数前进宽度（例如 `春风楷` 的空格在 134.16px 下宽度恰为 134.16）。用 `rustybuzz` 整形、`swash` 取轮廓，按 `字号 / unitsPerEm` 缩放即可对齐。若实测发现某些字体的前进宽度被取整，写进报告，不要自行加 hinting。

## 校准与对照

对照脚本由评审人提供，已自检过：

```
uv run --with pillow --with numpy python3 .work/rust-migration/tools/compare-text-layers.py <黄金夹具转储目录> <Rust 输出目录> [--json 输出路径]
```

- 黄金夹具转储目录形如 `.work/rust-migration/golden/default/dump/sony_a7m4_square`，里面有 `geometry.json` 与 `text_N.png`。
- Rust 输出目录是 `yiyin-cli render-text --out` 写出的目录，里面的 `texts.json` 必须是一个数组，与 `geometry.json` 的 `texts` 同形：每项含 `left`、`top`、`w`、`h` 与 `segments`，`segments` 每项含 `type`、`value`、`src`、`x`、`y`、`w`、`h`、`font`、`color`。图层顺序、分段顺序与黄金一致。`text_N.png` 的序号与数组下标对应。
- 分段逻辑复用 T3 的 `template` 模块（`match_fields`、`get_field_temp_info`、`get_text_temp_list`），不要在这里重写一遍。

对下面九个用例，每个用例跑全部夹具：`default`（12 张，默认字体是系统字体 `PingFang SC`）、`font-chunfeng`、`font-qiantu`、`font-fredericka`、`font-neoneon`、`temp-italic-color`、`temp-center`、`field-sign-custom`、`field-iso-red-big`。没有 EXIF 的夹具（`noexif_small_normal`）默认没有文字图层，`field-sign-custom` 里它只有签名一层，这两个是边界。

通过标准（蓝图 §4.3）：

- 分段的 `x`、`y` 误差 ≤ 0.01；`w`、`h` 差 ≤ 1 px，且 ≥ 95% 的段全等。
- 图层 `w`、`h` 差 ≤ 1 px，≥ 95% 的图层全等。
- 图层 alpha：阈值 128 后的交并比 ≥ 0.95，平均绝对差 ≤ 6。

达不到时先怀疑测量，再怀疑字体选择，最后才是栅格。最多 5 轮，每轮把差异定位结论与改动写进报告；5 轮后仍有差距就停下如实报告，附上差距最大的三个用例。

## 硬约束

1. 只改 `crates/` 下的文件与 `.work/rust-migration/tasks/T6/`。不改遗留文件。
2. 新增依赖限：`rustybuzz`、`swash`、`fontdb`、`ttf-parser`、`tiny-skia`、`resvg`（`image` 与 `thiserror` 已有）。不引入 `cosmic-text`。
3. `#![forbid(unsafe_code)]`、无生产 `.unwrap()` / `.expect()`、lint 豁免带 reason、公开项有 rustdoc 与 doctest、单文件 400 行以内。
4. 字体文件不嵌进 crate，`FontBook` 按路径加载；内置字体名到文件名的对应写成一张常量表。
5. 不要执行任何 git 提交或推送。

## 验收清单

1. 上面九个用例的对照达到通过标准，或差距已如实报告并定位到具体环节。
2. `cargo nextest run --all-targets`、`cargo test --doc` 通过；clippy、fmt、deny、machete 干净。
3. `proptest` 覆盖：CSS font 串解析；任意文本测量结果满足 `ascent + descent >= 0`、`width >= 0`；分段累加宽度等于各段宽之和加 60。
4. 本任务模块的分支覆盖率 ≥ 95%。
5. 报告里有校准结论：合成粗体的描边宽度、合成斜体的错切系数、各内置字体的回退链。
6. `git status --short` 中没有遗留文件被修改。

## 实施报告

`.work/rust-migration/tasks/T6/omp-report.md`：模块清单；每条行为规格的实现位置；九个用例的对照数字表；校准结论；遗留代码里可疑但照搬的地方；没做的事。
