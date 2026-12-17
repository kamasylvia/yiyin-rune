/**
 * 遗留批量基线 harness 的运行时开关与回调注册表。
 *
 * 仅在主进程环境中使用；当 `YIYIN_BATCH_JOB` 未设置时 `batchEnabled` 为 false，
 * 所有插桩点据此跳过批量专用逻辑，保持默认行为不变。
 */
import type { Buffer } from 'node:buffer'
import process from 'node:process'

export interface BatchSegment {
  type: 'text' | 'img'
  value: string
  src?: string
  x: number
  y: number
  w: number
  h: number
  font: string
  color: string
}

export interface BatchTextGeometry {
  left: number
  top: number
  w: number
  h: number
  segments: BatchSegment[]
}

export interface BatchMaskMeta {
  canvasWidth: number
  canvasHeight: number
  rate: number
  rectX: number
  rectY: number
  rectWidth: number
  rectHeight: number
  cornerRadius: number
  blur: number
  overlayColor: string | null
  averageBrightness: number | null
}

export interface BatchGeometry {
  input: {
    width: number
    height: number
    orientation: number
    density: number | null
    orientedWidth: number
    orientedHeight: number
  }
  reset: {
    resetW: number
    resetH: number
  }
  bg: {
    w: number
    h: number
  }
  contentHeight: number
  main: {
    left: number
    top: number
    w: number
    h: number
  }
  texts: BatchTextGeometry[]
  mask: BatchMaskMeta | null
  exif: unknown
  composite: {
    width: number
    height: number
    format: string
    quality: number
  }
}

export interface BatchDump {
  name: string
  geometry: BatchGeometry
  exif: unknown
  textBuffers: Buffer[]
  maskBuffer: Buffer | null
}

export interface BatchHooks {
  /** 主进程 ImageTool 在清理缓存前交出本任务的完整转储数据。 */
  onDump?: (id: string, dump: BatchDump) => void
  /** 任务进入实际处理阶段。 */
  onTaskStart?: (id: string) => void
  /** 任务处理结束（成功或失败）。 */
  onTaskDone?: (id: string, error?: Error) => void
}

/** 批量模式开关，由启动脚本通过环境变量注入。 */
export const batchEnabled = Boolean(process.env.YIYIN_BATCH_JOB)

/** 主进程插桩点向 harness 汇报的钩子。 */
export const batchHooks: BatchHooks = {}
