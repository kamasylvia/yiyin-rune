import type { ImageTool } from '@modules/image-tool'
import type { IImgFileInfo } from '@web/modules/text-tool/interface'
import type { BatchMaskMeta } from '@/scripts/legacy-batch/runtime'
import { Queue } from '@modules/queue'

export const genTextImgQueue = new Queue<{
  id: string
  textImgList: IImgFileInfo[]
}>({ concurrency: 2 })

export const genMainImgShadowQueue = new Queue<{
  id: string
  data: string
  /** 批量模式专用：渲染进程计算遮罩时使用的几何参数。 */
  maskMeta?: BatchMaskMeta
}>({ concurrency: 2 })

export const imageToolQueue = new Queue<ImageTool>({ concurrency: 2, autoRun: false })
