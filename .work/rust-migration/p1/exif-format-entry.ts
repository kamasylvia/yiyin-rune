// T2b 探针包装：把 `common/modules/exif-format` 的 `ExifFormat` class
// 包成普通函数，供 rust-anything 的 `bridge` / `record` 对照录制。
// 只用于 parity 层录制，不是迁移产物，不改动任何遗留代码。

import { ExifFormat } from '@common/modules/exif-format'

/** 依次调用的 14 个 EXIF 键，顺序即 `formatAll` 返回对象的键序。 */
const FORMAT_KEYS = [
  'Make',
  'Model',
  'LensMake',
  'LensModel',
  'FNumber',
  'ISO',
  'FocalLength',
  'FocalLengthIn35mmFormat',
  'ExposureTime',
  'DateTimeOriginal',
  'ExposureCompensation',
  'WhiteBalance',
  'ExposureProgram',
  'MeteringMode',
] as const

/**
 * 深拷贝输入，保留 `undefined`、`NaN` 等原始值，避免 `ExifFormat`
 * 构造函数把入参的 `Make` 改写后污染调用方与后续对照。
 */
function clone<T>(value: T): T {
  if (Array.isArray(value)) {
    return value.map(item => clone(item)) as unknown as T
  }
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {}
    for (const [key, item] of Object.entries(value as Record<string, unknown>)) {
      out[key] = clone(item)
    }
    return out as T
  }
  return value
}

/**
 * 对一份 EXIF 对象取单个格式化字段。
 * `exif` 先深拷贝再构造 `ExifFormat`，因此不会改写入参。
 * 返回 `ExifFormat` 实例对应键方法的原始返回值；键不存在时为 `undefined`。
 */
export function formatField(exif: Record<string, unknown>, key: string): unknown {
  const copy = clone(exif)
  const exifIns = new ExifFormat(copy)._
  return (exifIns as unknown as Record<string, () => unknown>)[key]?.()
}

/**
 * 对一份 EXIF 对象依次取 14 个格式化字段，按固定顺序组装成对象返回。
 */
export function formatAll(exif: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const key of FORMAT_KEYS) {
    out[key] = formatField(exif, key)
  }
  return out
}
