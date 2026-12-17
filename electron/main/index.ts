/* eslint-disable perfectionist/sort-imports -- 批量 bootstrap 必须在 @src/path 之前求值 */
import fs from 'node:fs'
import path from 'node:path'
import process from 'node:process'

import { format } from 'node:util'
// 批量模式专用：必须在 @src/path 等模块求值前重定向 userData。
import '../../scripts/legacy-batch/bootstrap'
import { closeAllLogger, setLoggerConfig } from '@modules/logger'
import paths from '@src/path'
import { formatDate, tryCatch } from '@utils'
import { app } from 'electron'
/* eslint-enable perfectionist/sort-imports */

const isDev = import.meta.env.DEV

import('@src/config').then(async ({ config }) => {
  if (isDev) {
    paths.logger = path.join(config.cacheDir, './logs')
    console.log('Env', import.meta.env)
    console.log('Path', paths)
  }

  setLoggerConfig({
    namespace: 'main',
    exportMode: isDev ? 'CONSOLE_FILE' : 'FILE',
    path: paths.logger,
    level: isDev ? 'DEBUG' : 'INFO',
  })

  app.addListener('quit', closeAllLogger)

  const { mainApp } = await import('@src/common/app')
  await mainApp.init()

  // 批量模式专用：任务文件通过环境变量 YIYIN_BATCH_JOB 传入。
  if (process.env.YIYIN_BATCH_JOB) {
    try {
      const { prepareBatch, runBatch } = await import('../../scripts/legacy-batch/main')
      // 必须在创建窗口前应用任务配置，渲染进程首次 getConfig 读到的才是任务配置。
      prepareBatch()
      await mainApp.start()
      await runBatch(mainApp)
    }
    catch (e) {
      console.error('批量模式执行失败', e)
      app.exit(1)
    }
  }
  else {
    await mainApp.start()
  }
})

process.on('uncaughtException', (e) => {
  onError('uncaughtException', e)
})

process.on('unhandledRejection', (e) => {
  onError('unhandledRejection', e as Error)
})

process.on('uncaughtExceptionMonitor', (e) => {
  onError('uncaughtExceptionMonitor', e)
})

function onError(type: string, e: Error) {
  const appPath = app.getAppPath()
  const userDataPath = tryCatch(() => app.getPath('userData'), appPath)
  const logPath = path.join(userDataPath, 'logs')

  if (!fs.existsSync(logPath)) {
    fs.mkdirSync(logPath)
  }

  const crashPath = path.join(logPath, 'crash.log')
  fs.appendFileSync(crashPath, format('%s %s 错误: %s\n', formatDate(), type, e))
}
