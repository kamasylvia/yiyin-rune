# 实现方案：中间格式改 WebP lossless 内存 Buffer + 输出格式支持 WebP

## 目标
1. **中间产物改内存 Buffer（WebP lossless）**：消除主图代际损失，0 磁盘垃圾文件。
2. **输出格式支持 jpeg / webp**：用户可在 UI 选择最终输出格式，复用现有 quality 滑块。

## 关键约束（已查证）
- **ffmpeg 模糊背景必须落盘**：`genBlurImg()`（index.ts:355-389）的 ffmpeg 只能读文件路径做 boxblur，这一条线保留落盘临时文件，但可缩小其生命周期。
- **mask / text 跨进程用 base64 PNG**：canvas 在渲染进程跑，IPC 必须序列化。主进程侧 text 已是 Buffer；mask 当前落盘，改为 Buffer。
- **sharp `composite` 的 `input` 接受 `string | Buffer`**：已由 text 的 Buffer 用法（index.ts:305）实证。
- **`Select` + `Option` 来自 `@ggchivalrous/db-ui`**：`web/components/font-select/index.svelte:4,85-95` 是现成复用模板。

---

## 改动清单

### 1. 类型层：新增 `output_format` 字段

**`electron/src/modules/image-tool/interface.ts`**
- `OutputOption` 接口（:78 quality 后）新增：
  ```ts
  /** 输出格式 */
  output_format?: 'jpeg' | 'webp'
  ```
- `Material` 接口（:159）新增可选 `mask?: Buffer` 字段（用于不落盘的阴影遮罩）。
- `Img` 接口的 `path` 改为可选 `path?: string`（主图改 Buffer 后不再有路径），已是的 `buf?` 保留。

**`web/modules/image-tool/interface.ts`**
- `OutputOption` 副本同步加 `output_format?: 'jpeg' | 'webp'`（仅类型，可选）。

### 2. 默认值层：两处同步

**`electron/src/config.ts:48`**（DefaultConfig.options 里 quality 后）：
```ts
output_format: 'jpeg',
```

**`web/store/config.ts:33`**（默认 options 里 quality 后）：
```ts
output_format: 'jpeg',
```

### 3. 工具函数：格式→扩展名映射

**`electron/src/utils/common.ts`**
- 新增导出函数（紧邻 `getFileName`）：
  ```ts
  const FORMAT_EXT: Record<string, string> = { jpeg: 'jpg', webp: 'webp', png: 'png' }
  export function getFormatExt(fmt?: string) {
    return FORMAT_EXT[fmt || 'jpeg'] || 'jpg'
  }
  ```
- 改造 `getFileName(dir, fileName, ext?)`：把 :15/:19/:47 硬编码的 `.jpg` 改为用传入的 `ext`（默认 `'jpg'`，向后兼容）。

### 4. 核心改造：`electron/src/modules/image-tool/index.ts`

**(a) 构造函数（:78-85）**：`outputFileNames.composite` 的 `getFileName` 调用传入格式扩展名。由于构造时 `outputOpt` 已就绪：
```ts
composite: join(opt.outputPath, getFileName(opt.outputPath, name, getFormatExt(opt.outputOption.output_format))),
```

**(b) `genMainImg()`（:213-229）**：主图改内存 Buffer（WebP lossless 无损）。
```ts
async genMainImg() {
  if (!this.isInit) throw NotInit
  const buf = await sharp(this.path)
    .rotate()
    .withMetadata({ density: this.meta.density })
    .webp({ lossless: true })   // 替代 toFormat('jpeg', { quality: 100 })
    .toBuffer()                  // 替代 toFile(toFilePath)
  this.material.main.push({
    buf,                          // 替代 path: toFilePath
    w: this.sizeInfo.w,
    h: this.sizeInfo.h,
    top: 0,
    left: 0,
  })
}
```

**(c) `composite()`（:288-347）**：
- :293 主图 input 从 `img.path` 改为 `img.buf ?? img.path`（兼容）。
- :297 mask input 从 `this.outputFileNames.mask` 改为 `this.material.mask ?? this.outputFileNames.mask`。
- :336 最终输出 `toFormat('jpeg', ...)` 改为根据 `output_format` 动态选择：
  ```ts
  const fmt = this.outputOpt.output_format || 'jpeg'
  // webp 有损模式用 quality；可保持默认（quality 仍由用户滑块控制）
  .toFormat(fmt, fmt === 'webp' ? { quality: this.outputOpt.quality || 100 } : { quality: isPreview ? 70 : (this.outputOpt.quality || 100) })
  ```
- :340 预览 dataURL 的 mime：jpeg 预览仍用 jpeg（预览图不涉及最终格式，保持现状 `data:image/jpeg`）。

**(d) `genSolidImg()`（:391-402）**：纯色背景改内存 Buffer。
```ts
private async genSolidImg(width, height, toFilePath?, color?) {
  const img = sharp({ create: { channels: 3, width, height, background: ... } })
    .webp({ lossless: true })
  // 若传了 toFilePath 则落盘（给 ffmpeg 模糊用）；否则 toBuffer
  if (toFilePath) { await img.toFile(toFilePath); return }
  return img.toBuffer()
}
```
> 注：纯色背景走 `genSolidImg` 是 `solid_bg=true` 分支，它直接作为背景，可改 Buffer。但模糊背景（`genBlurImg`）必须落盘给 ffmpeg。

**(e) `genBgImg()`（:197-211）**：背景图 `material.bg` 增加 `buf` 字段承载 Buffer（纯色背景时）；模糊背景仍用路径（ffmpeg 约束）。

**(f) `genMainImgShadow()`（:415-466）**：mask 不落盘，改 Buffer。
- :434 `fs.writeFileSync(this.outputFileNames.mask, ...)` 改为 `this.material.mask = Buffer.from(...)`
- :436-443 `rate !== 1` 时的 resize 中转：改用 `.toBuffer()` 而非临时文件：
  ```ts
  if (rate !== 1) {
    this.material.mask = await sharp(this.material.mask)
      .resize({ width: this.material.bg.w, height: this.material.bg.h, fit: 'fill' })
      .png().toBuffer()
  }
  ```
- DEV 调试写文件保留（可选）。

**(g) `delCacheFile()`（:404-413）→ 改名 `releaseBuffer()`**：清理逻辑分两半。
- 仍删除必须落盘的临时文件（`bg` 给 ffmpeg 用的）：保留对 `outputFileNames.bg` 的 `fs.rmSync`。
- 新增释放 Buffer 引用：`this.material = { bg: undefined, main: [], text: [] }`（让 GC 回收）。
- 函数名改 `releaseBuffer`，`genWatermark`（:172）和 `genPreview`（:193）的调用同步改名。

**(h) `genBlurImg()`（:355-389）**：保持落盘（ffmpeg 约束），但最后的 sharp resize（:385-388）从写回文件改为：模糊完成后 ffmpeg 输出仍在 `toFilePath`，最后由 `composite` 直接用路径，或读回 Buffer。**本轮保持现状不动**（背景模糊质量影响小，优先级低）。

### 5. UI 层：新增输出格式下拉框

**`web/main/components/actions/index.svelte`**（:333 输出质量 ActionItem 之后）：
- 顶部 import 增加 `Select, Option`（从 `@ggchivalrous/db-ui`，参考 font-select/index.svelte:4）。
- 新增 ActionItem：
  ```svelte
  <ActionItem {labelWidth} title='输出格式'>
    <svelte:fragment slot='popup'>
      选择导出的图片格式
      <br>
      JPEG：通用兼容性最好
      <br>
      WebP：同质量体积更小
    </svelte:fragment>
    <Select size='mini' bind:value={$config.options.output_format} class='no-drag grass'>
      <Option value='jpeg'>JPEG</Option>
      <Option value='webp'>WebP</Option>
    </Select>
  </ActionItem>
  ```
- config store 的 subscribe 会自动持久化（已查证 web/store/config.ts:82-96），无需额外 onChange。

---

## 不改动 / 暂不动
- `genBlurImg` 的 ffmpeg 落盘（架构约束，本轮保留）。
- 预览图 mime（保持 jpeg，预览不涉及最终格式）。
- HEIC 输出（用户已确认 HEIC 输入也不行，本轮排除）。
- `web/modules/image-tool/interface.ts` 副本仅加类型字段，不动其他历史遗留缺失字段。

## 验证方式
1. `yarn build` / `yarn start` 启动应用。
2. 选一张 JPEG 照片，默认格式 jpeg 输出 → 确认输出 `.jpg` 且功能正常（回归）。
3. 切换输出格式为 webp → 确认输出 `.webp`，打开正常，体积比 jpeg 小。
4. DEV 模式检查 cacheDir 无残留中间文件（除 ffmpeg 模糊背景的 bg 文件，处理完应被清理）。
5. 批量处理多张图，观察内存（并发 2，峰值应可控）。

## 风险点
- `material.main[0].path` 被 `genMainImgShadow` 发到渲染层（index.ts:460 `material: this.material`）——渲染层的 ImageTool（web/modules/image-tool/index.ts）若依赖 `material.main[0].path` 读文件，改成 buf 后会断。需在实现时检查 web 侧 `genMainImgShadow` 是否读 main 的 path，若读则需同步改成读 buf 或保留一个临时路径给阴影生成用。**这是实现阶段第一个要验证的点。**
- `Img.path` 改可选后，所有引用处需加 `?? buf` 兜底，避免运行时 undefined。
