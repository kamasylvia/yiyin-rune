/**
 * 遗留批量基线 harness 的主进程执行器。
 *
 * 通过现有 ImageTool 与队列跑完与界面「生成印框」相同的管线，并写出：
 * - `<outDir>/output/` 最终输出图片（命名沿用 getFileName）
 * - `<outDir>/dump/<输入文件名去扩展名>/` 几何、Exif、文字图层与遮罩转储
 * - `<outDir>/effective-config.json` 任务配置应用后的主进程配置快照
 * - `<outDir>/timing.json` 逐任务耗时、总耗时与峰值工作集内存
 */
import type { BatchDump } from './runtime'
import fs from 'node:fs'
import path from 'node:path'
import { ImageTool } from '@modules/image-tool'
import { genMainImgShadowQueue, genTextImgQueue, imageToolQueue } from '@src/common/queue'
import { config } from '@src/config'
import { cpObj } from '@utils'
import { app } from 'electron'
import { getBatchJob, waitRendererReady } from './bootstrap'
import { batchEnabled, batchHooks } from './runtime'

interface TaskOutcome {
  index: number
  resolve: () => void
  reject: (e: Error) => void
}

interface MemoryPeak {
  /** 所有进程 workingSetSize 之和的峰值，单位 KB。 */
  workingSetKb: number
  /** 峰值时刻的进程数。 */
  processCount: number
}

/** 峰值内存采样周期（毫秒）。 */
const MEMORY_SAMPLE_INTERVAL_MS = 200

/**
 * 采样一次全部进程的工作集大小之和，并在超过历史峰值时更新记录。
 *
 * `app.getAppMetrics()` 为同步调用，单次开销远低于一个采样周期，不会阻塞任务。
 */
function sampleMemory(peak: MemoryPeak) {
  const metrics = app.getAppMetrics()
  let sum = 0
  for (const metric of metrics) {
    sum += metric.memory.workingSetSize
  }
  if (sum > peak.workingSetKb) {
    peak.workingSetKb = sum
    peak.processCount = metrics.length
  }
}

/** 写入单个输入的转储目录。 */
function writeDump(dumpDir: string, dump: BatchDump) {
  const base = path.parse(dump.name).name
  const dir = path.join(dumpDir, base)
  fs.mkdirSync(dir, { recursive: true })
  fs.writeFileSync(path.join(dir, 'geometry.json'), `${JSON.stringify(dump.geometry, null, 2)}\n`)
  fs.writeFileSync(path.join(dir, 'exif.json'), `${JSON.stringify(dump.exif, null, 2)}\n`)
  dump.textBuffers.forEach((buf, i) => {
    fs.writeFileSync(path.join(dir, `text_${i}.png`), buf)
  })
  if (dump.maskBuffer) {
    fs.writeFileSync(path.join(dir, 'mask.png'), dump.maskBuffer)
  }
}

/** 应用任务文件中的配置；批量模式固定输出与缓存目录到隔离位置。 */
function applyJobConfig(jobConfig: Record<string, any>, outDir: string) {
  const userData = app.getPath('userData')
  const options = jobConfig.options && typeof jobConfig.options === 'object' ? jobConfig.options : {}

  Object.assign(config.options, options)
  if (Array.isArray(jobConfig.tempFields)) {
    config.tempFields = jobConfig.tempFields
  }
  if (Array.isArray(jobConfig.customTempFields)) {
    config.customTempFields = jobConfig.customTempFields
  }
  if (Array.isArray(jobConfig.temps)) {
    config.temps = jobConfig.temps
  }

  const fontMap = jobConfig.fontMap ?? jobConfig.font?.map
  if (fontMap && typeof fontMap === 'object') {
    config.font.map = fontMap
  }

  // 配置、字体与素材目录都在隔离的 userData 下，输出与缓存固定到 outDir。
  config.dir = path.join(userData, 'config.json')
  config.staticDir = path.join(userData, 'static')
  config.font.path = path.join(userData, 'font.json')
  config.font.dir = path.join(userData, 'font')
  config.output = path.join(outDir, 'output')
  config.cacheDir = path.join(outDir, '.cache')

  for (const dir of [config.output, config.cacheDir, config.staticDir, config.font.dir]) {
    fs.mkdirSync(dir, { recursive: true })
  }
}

/**
 * 在创建窗口之前应用任务配置并写出 `effective-config.json`。
 *
 * 渲染进程在页面加载时就会通过 `getConfig` 读取主进程配置；只有提前应用任务配置，
 * 渲染进程首次读到的才是任务配置，后续 `setConfig` 回写也不会覆盖它。
 */
export function prepareBatch() {
  if (!batchEnabled) {
    throw new Error('批量模式未启用')
  }
  const job = getBatchJob()
  if (!job) {
    throw new Error('未找到批量任务')
  }

  const outDir = job.outDir
  const outputDir = path.join(outDir, 'output')
  const dumpDir = path.join(outDir, 'dump')
  const cacheDir = path.join(outDir, '.cache')

  // 清空上次批量产物，确保同一任务重复运行命名与内容一致。
  fs.rmSync(outputDir, { recursive: true, force: true })
  fs.rmSync(dumpDir, { recursive: true, force: true })
  fs.rmSync(cacheDir, { recursive: true, force: true })
  fs.mkdirSync(outDir, { recursive: true })

  applyJobConfig(job.config, outDir)

  // 与 storeConfig 相同的序列化格式，作为 T3 对照遗留默认值的黄金文件。
  fs.writeFileSync(
    path.join(outDir, 'effective-config.json'),
    `${JSON.stringify(config, null, 2)}\n`,
  )
}

/**
 * 执行批量任务并在结束时清理缓存、退出应用。
 *
 * 前置条件：`prepareBatch()` 已在窗口创建前执行。
 */
export async function runBatch(mainApp: { win?: { destroy: () => void } }) {
  if (!batchEnabled) {
    throw new Error('批量模式未启用')
  }
  const job = getBatchJob()
  if (!job) {
    throw new Error('未找到批量任务')
  }

  const outDir = job.outDir
  const dumpDir = path.join(outDir, 'dump')
  const cacheDir = path.join(outDir, '.cache')

  const totalStart = performance.now()
  // 从投递第一个任务前开始采样，全部任务结束后停止。
  const peak: MemoryPeak = { workingSetKb: 0, processCount: 0 }
  sampleMemory(peak)
  const memoryTimer = setInterval(sampleMemory, MEMORY_SAMPLE_INTERVAL_MS, peak)
  const startedAt = new Map<string, number>()
  const durations = Array.from<number>({ length: job.inputs.length }).fill(0)
  const outcomes = new Map<string, TaskOutcome>()
  let failure: Error | null = null

  batchHooks.onDump = (_id, dump) => writeDump(dumpDir, dump)
  batchHooks.onTaskStart = (id) => {
    startedAt.set(id, performance.now())
  }
  batchHooks.onTaskDone = (id, error) => {
    const outcome = outcomes.get(id)
    if (!outcome) return
    if (error) {
      failure ||= error
      outcome.reject(error)
      return
    }
    const start = startedAt.get(id) ?? performance.now()
    durations[outcome.index] = Math.round(performance.now() - start)
    outcome.resolve()
  }

  try {
    await waitRendererReady()

    const tasks = job.inputs.map((inputPath, index) => {
      const name = path.basename(inputPath)
      const tool = new ImageTool(inputPath, name, {
        cachePath: cacheDir,
        outputOption: cpObj(config.options),
        outputPath: cpObj(config.output),
      })
      // Electron 24 内置 Node 18 没有 Promise.withResolvers。
      let resolve: () => void = () => {}
      let reject: (e: Error) => void = () => {}
      const promise = new Promise<void>((res, rej) => {
        resolve = res
        reject = rej
      })
      outcomes.set(tool.id, { index, resolve, reject })
      imageToolQueue.add(tool)
      return promise
    })

    // 与界面「生成印框」一致：任务加入队列后手动触发运行。
    imageToolQueue.run()

    await Promise.allSettled(tasks)
  }
  finally {
    clearInterval(memoryTimer)
  }
  const total = Math.round(performance.now() - totalStart)

  // 收尾：关闭队列、清空缓存目录、写计时并退出。
  await imageToolQueue.close()
  await genTextImgQueue.close()
  await genMainImgShadowQueue.close()

  fs.rmSync(cacheDir, { recursive: true, force: true })
  fs.mkdirSync(cacheDir, { recursive: true })

  fs.writeFileSync(
    path.join(outDir, 'timing.json'),
    `${JSON.stringify({
      tasks: durations,
      total,
      peakWorkingSetKb: peak.workingSetKb,
      processCountAtPeak: peak.processCount,
    }, null, 2)}\n`,
  )

  batchHooks.onDump = undefined
  batchHooks.onTaskStart = undefined
  batchHooks.onTaskDone = undefined

  mainApp.win?.destroy()
  if (failure) {
    throw failure
  }
  app.quit()
}
