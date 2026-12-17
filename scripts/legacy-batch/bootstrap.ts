/**
 * 批量模式的早期引导：在 `@src/config` 与 `@src/path` 求值之前重定向 userData，
 * 并解析任务文件，确保批量运行不读取也不写入用户真实配置目录。
 */
import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'
import { app, ipcMain } from 'electron'

export interface BatchJob {
  /** 与持久化配置同构的完整配置对象。 */
  config: Record<string, any>
  /** 输入图片绝对路径列表。 */
  inputs: string[]
  /** 输出根目录绝对路径。 */
  outDir: string
}

let batchJob: BatchJob | null = null
// Electron 24 内置 Node 18 没有 Promise.withResolvers。
let resolveReady: (() => void) | null = null
const readyPromise = new Promise<void>((resolve) => {
  resolveReady = resolve
})

const jobEnv = process.env.YIYIN_BATCH_JOB

if (jobEnv) {
  const jobPath = path.resolve(jobEnv)
  const raw = JSON.parse(fs.readFileSync(jobPath, 'utf8')) as Partial<BatchJob>

  if (!raw || typeof raw.outDir !== 'string' || !Array.isArray(raw.inputs)) {
    throw new Error(`批量任务文件格式非法: ${jobPath}`)
  }

  const outDir = path.resolve(raw.outDir)
  const userDataDir = path.join(outDir, 'userdata')

  // 每次运行使用干净的隔离用户数据目录，避免历史配置或字体映射影响基线。
  fs.rmSync(userDataDir, { recursive: true, force: true })
  fs.mkdirSync(userDataDir, { recursive: true })
  app.setPath('userData', userDataDir)
  // 批量模式关闭硬件加速，避免 GPU 光栅化带来的亚像素级文字渲染漂移。
  app.disableHardwareAcceleration()

  batchJob = {
    config: raw.config || {},
    inputs: raw.inputs.map(i => path.resolve(i)),
    outDir,
  }

  ipcMain.once('batch:ready', () => {
    resolveReady?.()
  })
}

/** 读取已解析的批量任务；非批量模式下返回 null。 */
export function getBatchJob() {
  return batchJob
}

/** 等待渲染进程完成配置加载与打包字体注册。 */
export async function waitRendererReady(timeoutMs = 60_000) {
  let timer: NodeJS.Timeout
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      reject(new Error('等待渲染进程就绪超时'))
    }, timeoutMs)
  })
  try {
    await Promise.race([readyPromise, timeout])
  }
  finally {
    clearTimeout(timer)
  }
}
