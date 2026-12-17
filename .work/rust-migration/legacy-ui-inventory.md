# 遗留界面与 IPC 面功能契约清单

> 来源：2026-12-16 对遗留代码的只读盘点。路径相对仓库根目录，行号为当日工作区实际行号。
> 用途：Rust 版 GUI 的验收契约。界面文案、提示串、默认值以此为准；标了「缺陷」的条目在 Rust 版里按蓝图的决定处理，不照搬。

## 1. IPC 面（22 个 invoke 通道、6 个推送通道）

响应统一包裹为 `{ code, message, data? }`，`code !== 0` 即失败（`electron/src/modules/router/index.ts:14-58`）。

### 1.1 有效 invoke 通道

| channel | 请求 | 响应 data | 副作用与备注 |
|---|---|---|---|
| `startTask` | 无 | `boolean` | 启动水印生成队列 |
| `addTask` | `{path, name}[]` | `{id, path, name}[]` | 每个文件建一个 `ImageTool` 入队，并发 2 |
| `getConfig` | 无 | 完整 `IConfig` | 启动加载 |
| `setConfig` | `{options, tempFields, customTempFields, temps}` | `IConfig` | 写 `config.json`；`options` 浅合并。缺陷：不保存 `output` |
| `resetConfig` | 无 | `IConfig` | 整体覆写为默认并写盘；用户字体记录保留 |
| `addFont` | `{name, path}` | `0/1/2/3` | 复制字体到 `userData/font/<md5(源路径)>`，写 `font.json`。码：0 缺参、1 重名、2 文件不存在、3 成功 |
| `delFont` | 字体名 | `boolean` | 删记录。缺陷：删除路径用了 `font.path`（json 文件）而非 `font.dir`，文件本体永不删除 |
| `miniSize` / `closeApp` | 无 | 无 | 最小化 / 退出 |
| `getExitInfo` | 图片绝对路径 | `Exif \| null` | 读 EXIF；拼写即如此。全部字段为空时返回 null |
| `uploadExifImg` | `{name, path}` | 路径或 false | 复制到 `userData/static/<name>.<ext>`，同名覆盖 |
| `pathInfo` | 无 | `{preload, web, public, logger, logo, exiftool}` | |
| `logoList` | 无 | `string[]` | `paths.logo` 下全部文件 |
| `pathJoin` | `string[]` | `string` | |
| `genPreview` | `{path, name}` | dataURL 或 null | 取消上一个预览任务；质量固定 70 |
| `drainQueue` | 无 | 无 | 清空未开始的任务 |
| `genTextImg` / `genMainImgShadow` | `{id, …}` | 无 | 渲染层回传文字图层与遮罩的应答通道；20 秒超时 |
| `open:selectPath` | 无 | `IConfig \| false` | 系统目录选择框；选中则设 `config.output` 并写盘 |
| `open:dir` | 目录路径 | 无 | 系统文件管理器打开目录 |

死通道（已定义、从未注册或从未使用）：`composite`、`compositeFail`、`createBgImg`、`getFontList`、`on:createMask`、`on:taskStart`、`on:composite`。Rust 版不移植。

### 1.2 推送通道

| channel | payload | 时机 |
|---|---|---|
| `on:progress` | `{id, progress}`，里程碑值 1/10/20/30/50/60/70/90/100 | 每张图的管线进度 |
| `on:faildTask` | `{id, msg}` | 管线失败。msg 典型值 `水印文字图片生成超时`、`图片阴影生成超时` |
| `on:assetsUpdate` | `{update, version, downloadLink}` | 窗口就绪时检查更新，按小时节流 |

## 2. 持久化配置

### 2.1 位置

- 主配置：`userData/config.json`（缩进 2）。
- 字体映射：`userData/font.json`，`Record<字体名, md5 文件名>`；文件本体在 `userData/font/`。
- 上传的参数底图：`userData/static/<field>_bImg|_wImg.<ext>`。
- 输出目录默认 `getPath('pictures')/watermark`；缓存默认 `getPath('temp')/yiyin`。
- 启动时补齐缺失的内置 `tempFields` 与 `temps`，再 `normalize()` 剔除未知键、补默认值。

### 2.2 `options` 默认值（以主进程 `electron/src/config.ts` 为准）

| key | 类型 | 默认 | 界面控件 |
|---|---|---|---|
| `iot` 快速输出 | bool | `false` | Switch |
| `landscape` 横屏输出 | bool | `false` | Switch，`bg_rate_show` 开时禁用 |
| `solid_bg` 纯色背景 | bool | `false` | Switch。缺陷：类型写成字面量 `false` |
| `solid_color` | string | `'#fff'` | ColorPicker（纯色背景开时显示） |
| `origin_wh_output` | bool | `false` | 无界面控件 |
| `radius` 圆角 | number | `2.1` | Switch `radius_show` + 数字输入 0–50，1 位小数 |
| `radius_show` | bool | `true` | Switch |
| `shadow` 阴影 | number | `6` | Switch `shadow_show` + 数字输入 0–50，1 位小数 |
| `shadow_show` | bool | `true` | Switch |
| `bg_rate_show` 输出宽高比 | bool | `false` | Switch + 两个 40px 输入 + 交换按钮；开启时强制 `landscape=false` |
| `bg_rate` | `{w, h}` | `{0, 0}` | |
| `font` | string | `'PingFang SC'` | 标题栏字体下拉 |
| `main_img_w_rate` 主图占比 | number | `90` | 数字输入 1–100 |
| `text_margin` 文本间距 | number | `0.4` | 数字输入 0–10000，2 位小数 |
| `quality` 输出质量 | number | `100` | 数字输入 1–100 整数 |
| `output_format` | `'jpeg' \| 'webp'` | `'jpeg'` | Select |
| `mini_top_bottom_margin` 最小上下边距 | number | `0` | 数字输入 0–100，2 位小数 |
| `bg_blur` 背景模糊 | number | `100` | 滑条 0–100 + 数字输入。缺陷：帮助文案写「默认值： 15」 |
| `preview_show` 实时预览 | bool | `false` | Switch |
| `preview_pane_width_ratio` | number | `0.5` | 预览分隔条拖拽持久化 |
| `preview_pane_height_ratio` | number | `0.85` | 同上 |

渲染层另有一份默认值（`web/store/config.ts`），与上表有三处不一致：`origin_wh_output`（`true`）、`bg_rate_show`（`true`）、`font`（`''`）。Rust 版只保留一份默认值，以上表为准。

### 2.3 读写时机

- 模块加载即读取；文件损坏或缺 `version` 时回默认并打印 `重置配置信息`。
- 渲染层每次变更 config store 都触发保存（初始化完成后）。
- 重置：提示 `重置成功`；失败提示 `` `重置失败！！${res.message}` ``。持久化失败提示 `` `配置持久化失败!!${res.message}` ``。

## 3. 字段与模板

### 3.1 内置字段（15 个，`common/const/def-fields.ts`）

`PersonalSign` 个性签名、`Make` Logo、`Model` 型号、`LensMake` 镜头Logo、`LensModel` 镜头型号、`ExposureTime` 快门、`FNumber` 光圈、`ISO`、`FocalLength` 焦距、`FocalLengthIn35mmFormat` 等效焦距、`ExposureProgram` 档位、`DateTimeOriginal` 拍摄日期、`ExposureCompensation` 曝光补偿、`MeteringMode` 测光模式、`WhiteBalance` 白平衡。

字段项 `IFieldInfoItem`：`key/name/use/forceUse/show/value/wImg/bImg/type('text'|'img')/font`。字体参数 `IFontParam`：`use/bold/italic/size/font/caseType('lowcase'|'upcase'|'default')/color`。

### 3.2 自定义字段

- 入口：参数设置抽屉「自定义参数」标题旁的 `+`。
- 编辑对话框（520px）：`是否显示`、`名称`、`字体参数`、`是否生效`、`强制替换`、`类型`（文本/图片）、文本型的 `文本内容`；图片型两列 `模糊背景`（wImg，白字图）与 `纯色背景`（bImg，黑字图），各带本地上传与素材选择弹层。
- 取值：默认值来自 `ExifFormat`；`Make` 字段若存在 `<make小写>-w.svg` / `-b.svg` 则类型变图片；`use && (forceUse || 原值为空)` 时用自定义内容覆盖。
- 新字段 key = md5(时间戳 + 序号 + 名称)。

### 3.3 模板（`temps`）

- 结构：`{key, name, temp, use, type('system'|'custom'), height?, font, position?, verticalAlign('center'|'baseline')}`。
- 内置三条：`{Make} {Model}`（Logo型号模版，size 3，bold，启用）；`{FocalLengthIn35mmFormat}mm f/{FNumber} {ExposureTime}s ISO{ISO}`（参数模版 - 等效焦距，size 2.2，启用）；`{FocalLength}mm f/{FNumber} {ExposureTime}s ISO{ISO}`（参数模版 - 原始焦距，size 2.2，停用）。
- 新模板默认 `type:'custom'`、`verticalAlign:'baseline'`、`font.size:2.2`。
- 模板内容里的 `{key}` 经 `matchFields`（`/\{([A-Z0-9]+)\}/gi`）匹配；界面显示态用字段名、存储态用 key，经 `matchAnyStrFields`（`/\{[\u4E00-\u9FA5a-z0-9]+\}/gi`）互转。

## 4. 窗口与系统行为

- 尺寸 900×730，生产环境锁定不可缩放；`frame: false` 无边框；标题 `壹印`。
- 自定义标题栏（高 62px，整条为拖拽区，控件不拖拽）。左：星标弹层、`?` 帮助弹层。右：字体下拉（150px）→ 恢复默认图标（悬停文案 `重置回默认选项`）→ `-` 最小化 → `x` 关闭。
- 单实例锁；二次启动时恢复并聚焦。关闭窗口即退出。
- 外链一律系统浏览器打开。剪贴板：复制群号后提示 `群号已复制到粘贴板`；复制相机信息后提示 `相机信息已复制到粘贴板`。
- 更新检查：`GET https://api.github.com/repos/ggchivalrous/yiyin/releases/latest`。缺陷：版本号按字符串比较；资产名按 `yiyin-<version>-<process.platform>-x64.<ext>` 匹配，与实际产物名（`mac`/`win`、arm64）错位，下载链接恒为空。Rust 版按语义化版本比较，资产名与新版 CI 产物名对齐。

## 5. 逐屏界面

### 5.1 主窗口

- 布局：标题栏 → 主体（左参数列 320px 纵向滚动 + 右侧图片区）→ 底部四个按钮 → 页脚。左右内边距 20px，字号 14px。左上角两个装饰说明：`白嫖指南(●°u°●)​ 」` 与 `萌新指北(｡･ω･｡)`。
- 按钮：`添加图片`（打开文件选择）、`生成印框`、`参数设置`（开抽屉）、`模板设置`（开抽屉）。
- 拖拽入队；非图片提示 `` `${file.name} 文件非图片文件` ``；入队失败提示 `` `图片添加失败${res.message}` ``；`iot` 开启时入队后自动生成。

### 5.2 参数列（14 项，每项 = 标签 + 控件 + 悬停帮助）

依次：`输出目录`（齿轮选目录 + 可点击目录名，`异常目录无法识别` 为空目录时的占位）、`主图占比`、`文本间距`、`最小上下边距`、`圆角大小`、`阴影大小`、`输出质量`、`输出格式`（JPEG / WebP）、`输出宽高比`、`背景模糊`、`纯色背景`、`横屏输出`、`快速输出`、`实时预览`。帮助文案原文见 `web/main/components/actions/index.svelte:383-578`，Rust 版逐条照搬（`背景模糊` 的「默认值： 15」改为 100）。数字输入清洗：正则 `/-?\d+\.?\d{0,3}/`，越界回到 min/max。

### 5.3 图片区与预览面板

- 预览面板（可选）+ 6px 分隔条 + 图片列表（内凹拟物样式，最小宽 180px，纵向滚动）。
- 预览面板尺寸常量：最小宽 120、最大宽 720、比例 0.15–0.75、最小高 160、最大高 560、高度比例 0.35–0.92；比例持久化到两个 ratio 字段（3 位小数）。拖拽中显示 `宽 × 高`。文案 `生成预览中...`、`预览图生成失败`。预览刷新 300ms 防抖。
- 图片卡片：文件名、进度百分比或成功/失败图标、`相机信息:` 行（含复制按钮）、失败信息区。点击选中。
- 底部：`图片数量`、`完成数量`、`清空`（提示 `清空成功`；失败 `` `清空失败！${res.message || ''}` ``）。

### 5.4 抽屉与对话框

- 参数设置抽屉：右侧 500px，非模态，标题 `参数设置`。两个折叠组：`相机参数`（15 个预设行）、`自定义参数`（标题带 `+`）。每行：显示开关 + 值（文本或缩略图）+ 编辑 + 删除（预设不可删）。
- 模板设置抽屉：右侧 500px，非模态，标题 `文本模板设置`。顶部通栏 `+`。每行 35px：开关 + 名称 + 上移/下移 + 编辑 + 删除（系统模板不可删）。
- 参数编辑对话框 520px：标题 `` `${form.key ? '设置' : '添加参数'}${title}` ``，底部 `取 消` / `保 存`。
- 模板编辑对话框 520px：标题 `设置文字模板`。控件：`是否显示`、`名称`、`模板内容`（带字段下拉插入）、`图片对齐`（基线对齐 / 居中对齐）、`字体参数`。
- 字体添加对话框 400px：`字体名称`（输入过滤 `/([\u4E00-\u9FA5a-z_]+)/i`）、`字体文件`；底部 `取消` / `添加`。提示：`请填写完整`、`名称重复`、`字体文件不存在`、`添加成功`。
- 字体参数设置：`生效` 开关 + 两列：`粗体`、`斜体`、`字体大小`、`字体`（下拉）、`字体颜色`（带透明度）、`格式化`（默认 / 大写 / 小写）。

### 5.5 弹层

- 帮助弹层（`?` 触发，300×400）：标题 `一些常见问题解答`，手风琴 7 条，内容为 HTML 字符串（`common/const/help-list.ts`）。
- 星标弹层（360px）：`QQ交流群:718615618`（点击复制）、`反馈 - 建议(B站私信)`、`反馈 - 建议(Github Issues)`、`๑乛◡乛๑你不会想白嫖吧` + 微信/支付宝赞赏码（170px 宽）。
- 素材选择弹层（悬停触发）：`web/public/logo` 下 13 个品牌 × 明/暗两色共 26 个 SVG 的网格，行高 32px，图标高 20px，最大高 200px 滚动。

### 5.6 页脚

三行灰字 `#8f9094`：版本链接（有新版时显示 `当前版本 -> v新版本` 加 `*`）、`B站 - 不长肉的小伙吒`、`© 2023 Github - GGChivalrous.`。

### 5.7 字体

- 内置 5 项：`PingFang SC`（系统默认）、`春风楷`、`千图小兔`（文件 `千图小兔体.ttf`）、`FrederickatheGreat`、`Neoneon`。文件在 `web/assets/font/`。
- 字体下拉首行有 `+` 添加按钮，每项有 `x` 删除；提示 `删除成功`、`记录不存在`。字体名以自身字体渲染。

## 6. 调色与质感（`web/app.scss`）

| 变量 | 值 | 用途 |
|---|---|---|
| `--bg-color` | `#e7eaf3` | 底色，浅灰蓝 |
| `--text-color` | `#081e3d` | 正文 |
| `--text-color-1` | `rgba(16, 33, 55, .75)` | 次级文字 |
| `--active-color` | `#13325eba` | 激活态 |
| `--active-border-color` | `#13325eca` | 激活边框 |
| `--success-color` | `#529e4e` | 成功态 |
| `--error-color` | `#ba4848` | 失败态 |
| `--black-shadow-color` | `rgba(191, 202, 219, .8)` | 拟物外凸的暗影 |
| `--white-shadow-color` | `rgba(255, 255, 255, .8)` | 拟物外凸的亮影 |

`grass` 类是拟物风格：外凸 = `-3px -3px 6px 亮影` 加 `3px 3px 6px 暗影`；`grass-inset` 为内凹版。字体栈 `ui-sans-serif, system-ui, sans-serif, …`。圆角：按钮 8px、输入框与图片卡 4px、滑条 6px。输入框高 28px、宽 92px、文字居中；按钮内边距 10px 20px。页脚灰 `#8f9094`。

## 7. 任务流

1. 入队：`addTask` → 每图一个 `ImageTool`，进入并发 2 的队列。
2. 生成：`startTask`。单图管线：init → 背景初算 → 文字图层 → 主图 → 内容高度 → 背景 → 阴影遮罩 → 合成。
3. 输出命名：`原名.<jpg|webp>`；冲突时追加 `-N`（已有最大序号 + 1），永不覆盖。
4. 取消：`drainQueue` 只清未开始的任务；预览有独立的取消。
5. 失败：`on:faildTask` → 卡片红叉加错误文字。

## 8. 打包事实

- `appId: 'com.ggchivalrous.yiyin'`、`productName: '壹印'`、`copyright: 'Copyright © 2023 ggchivalrous'`。
- 图标 `icon/icon.icns`、`icon/icon.ico`。
- 现行 CI：tag 触发，`macos-latest`（arm64）与 `windows-latest`，产物 `.dmg` 与 `.exe`/`.msi`，未签名。

## 9. 盘点发现的缺陷与死代码

1. `delFont` 删除路径错误，字体文件永不删除。
2. 更新资产名与版本比较两处错误，下载链接恒为空。
3. 更新节流按小时而非按天（变量名却叫 `dayTs`）。
4. 背景模糊帮助文案的默认值与代码不符。
5. 死通道 7 个；`web/util/model-map.ts` 整文件无引用；`processing` 恒 false。
6. 重复实现：`toRoman` 两份、MD5 两套、`OutputOption` 三份、字体参数类型两份、默认值两份。
7. 输出目录持久化不对称（只有目录选择框会落盘）。
8. `OutputOption.solid_bg` 字面量类型。
9. `iot` 开启时 `startTask` 双触发（队列幂等，无实际危害）。
10. `webSecurity: false` 加 `nodeIntegration: true`，未签名安装包。
11. 帮助条目「Ps修图为什么导出没有相机信息(V2)？」内容未完成。
