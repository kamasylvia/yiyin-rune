/**
 * 批量基线 harness 的命令行入口。
 *
 * 用法：
 *   yarn batch --job /abs/job.json
 *   yarn batch --make-fixtures /abs/fixtures-dir
 */
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const projectRoot = path.resolve(__dirname, '../..')
const require = createRequire(import.meta.url)

function usage() {
  console.error('用法: yarn batch --job <job.json> | --make-fixtures <dir>')
}

async function runJob(jobArg: string) {
  const jobPath = path.resolve(jobArg)
  if (!fs.existsSync(jobPath)) {
    throw new Error(`任务文件不存在: ${jobPath}`)
  }
  // 两个输入去扩展名后同名时，dump/ 子目录会互相覆盖；启动前直接拒绝。
  const raw = JSON.parse(fs.readFileSync(jobPath, 'utf8')) as { inputs?: unknown }
  const inputs = Array.isArray(raw.inputs) ? raw.inputs.filter((i): i is string => typeof i === 'string') : []
  const seen = new Set<string>()
  const conflicts = new Set<string>()
  for (const input of inputs) {
    const base = path.parse(path.basename(input)).name
    if (seen.has(base)) {
      conflicts.add(base)
    }
    else {
      seen.add(base)
    }
  }
  if (conflicts.size > 0) {
    console.error(`输入文件名冲突（去扩展名后同名）: ${[...conflicts].join(', ')}`)
    process.exitCode = 1
    return
  }
  const distElectron = path.join(projectRoot, 'dist-electron')
  const mainEntry = path.join(distElectron, 'main', 'index.js')
  if (!fs.existsSync(mainEntry)) {
    throw new Error(`未找到构建产物 ${mainEntry}，请先运行 yarn build`)
  }

  const electronPath = require('electron') as string
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    YIYIN_BATCH_JOB: jobPath,
  }
  delete env.ELECTRON_RUN_AS_NODE

  // 以 dist-electron 作为应用根目录，生产路径下的 web/preload/exiftool 才能正确定位。
  const child = spawn(electronPath, [distElectron], {
    cwd: projectRoot,
    env,
    stdio: 'inherit',
  })

  const code = await new Promise<number | null>((resolve) => {
    child.on('exit', code => resolve(code))
  })
  process.exitCode = code ?? 1
}

async function main() {
  const args = process.argv.slice(2)
  if (args.length < 2) {
    usage()
    process.exitCode = 2
    return
  }

  const [flag, value] = args
  if (flag === '--job') {
    await runJob(value)
    return
  }
  if (flag === '--make-fixtures') {
    // 使用动态导入以保留 .ts 扩展名给 Node 原生类型剥离。
    const mod = await import(new URL('./fixtures.ts', import.meta.url).href) as {
      makeFixtures: (dir: string) => Promise<string>
    }
    const manifestPath = await mod.makeFixtures(value)
    console.log(`fixtures 已生成: ${manifestPath}`)
    return
  }

  usage()
  process.exitCode = 2
}

main().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
