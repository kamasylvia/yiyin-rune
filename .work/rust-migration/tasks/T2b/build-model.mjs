// T2b：把 `electron/src/config.ts` 的 `getConfig(true)`（不读配置文件的默认模型）
// 在 Node 里求值，生成 `.work/rust-migration/p1/normalize-model.json`。
//
// 做法：用仓库自带的 esbuild 打包 config.ts，插件把 `./path`（Electron 路径依赖）
// 换成固定字符串 stub、把 `node:fs` 换成不读写的 stub，并用 define 注入
// `import.meta.env`（VITE_VERSION 取 `.env.local` 的 1.7.1，DEV=false）。
// 这样不会创建任何目录、不接触真实 Electron，再直接调用导出的 `getConfig(true)`。

import { createRequire } from 'node:module'
import { writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import esbuild from 'esbuild'

const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, '../../../..')
const require = createRequire(import.meta.url)

const plugin = {
  name: 'stub-electron-deps',
  setup(build) {
    build.onResolve({ filter: /^\.\/path$/ }, () => ({ path: 'stub-path', namespace: 'stub' }))
    build.onResolve({ filter: /^node:fs$/ }, () => ({ path: 'stub-fs', namespace: 'stub' }))
    build.onLoad({ filter: /.*/, namespace: 'stub' }, (args) => {
      if (args.path === 'stub-path') {
        return {
          contents: `
            exports.userDataPath = '/Users/kamasylvia/Library/Application Support/yiyin'
            exports.getPath = (name) => name === 'pictures'
              ? '/Users/kamasylvia/Pictures'
              : name === 'temp' ? '/tmp' : exports.userDataPath
          `,
          loader: 'js',
        }
      }
      return {
        contents: `
          exports.existsSync = () => false
          exports.mkdirSync = () => {}
          exports.readFileSync = () => Buffer.from('')
          exports.writeFileSync = () => {}
        `,
        loader: 'js',
      }
    })
  },
}

await esbuild.build({
  entryPoints: [resolve(root, 'electron/src/config.ts')],
  bundle: true,
  platform: 'node',
  format: 'cjs',
  tsconfig: resolve(root, 'tsconfig.json'),
  outfile: resolve(here, 'config-stub.cjs'),
  define: {
    'import.meta.env': JSON.stringify({ VITE_VERSION: '1.7.1', DEV: false }),
  },
  plugins: [plugin],
  logLevel: 'warning',
})

const out = resolve(here, 'config-stub.cjs')
delete require.cache[require.resolve(out)]
const mod = require(out)
const model = mod.getConfig(true)
writeFileSync(resolve(root, '.work/rust-migration/p1/normalize-model.json'), `${JSON.stringify(model, null, 2)}\n`)
console.log('wrote normalize-model.json, top-level keys:', Object.keys(model).join(','))
console.log('tempFields:', model.tempFields.length, 'temps:', model.temps.length, 'version:', model.version)
