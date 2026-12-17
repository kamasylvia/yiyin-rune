import process from 'node:process'
import routerConfig from '@root/router-config'
import { contextBridge, ipcRenderer } from 'electron'

function generateRouter(config: any): string[] {
  const list = []
  for (const key in config) {
    if (Object.hasOwn(config, key)) {
      const path = config[key]
      if (typeof path === 'object') {
        list.push(...generateRouter(path))
      }
      else {
        list.push(path)
      }
    }
  }
  return list
}

if (import.meta.env.DEV) {
  console.log('页面挂载路由: ', generateRouter(routerConfig).reduce((o, i) => {
    if (i.startsWith('on:')) {
      o[i] = (cb: any) => ipcRenderer.on(i, cb)
    }
    else {
      o[i] = () => ipcRenderer.invoke(i)
    }
    return o
  }, {} as any))
}

contextBridge.exposeInMainWorld('api', generateRouter(routerConfig).reduce((o, i) => {
  if (i.startsWith('on:')) {
    o[i] = (cb: any) => ipcRenderer.on(i, (e, d) => cb(d, e))
  }
  else {
    o[i] = (data: any) => ipcRenderer.invoke(i, data)
  }
  return o
}, {} as any))

// 批量模式专用：仅在批量模式暴露就绪通知接口，默认窗口形状不变。
if (process.env.YIYIN_BATCH_JOB) {
  contextBridge.exposeInMainWorld('batchApi', {
    ready: () => ipcRenderer.send('batch:ready'),
  })
}
