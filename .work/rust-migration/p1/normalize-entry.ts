// T2b 探针包装：把泛型函数 `common/utils/object.ts` 的 `normalize`
// 包成非泛型的普通函数 `normalizeConfig`，供 rust-anything 的 `bridge` / `record` 对照录制。
// 只用于 parity 层录制，不是迁移产物，不改动任何遗留代码。

import { normalize } from '@common/utils/object'

/**
 * 按 `model` 的结构补全 `origin` 的默认值（直接调用遗留的 `normalize`）。
 * `origin`、`model` 可为任意 JSON 值；返回补全后的新对象。
 */
export function normalizeConfig(origin: unknown, model: unknown): unknown {
  return normalize(origin, model)
}
