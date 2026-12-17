// 探针：在 Chromium 112（Electron 24.8.8）里给一批 (字体串, 文本) 对录 canvas measureText 的五个量。
//
// 这是 Rust 侧「文字测量」模块的黄金表：宽度、墨迹左右沿、墨迹上下沿，都是从真实运行时量出来的原始浮点数，
// 不经过排版层。输入是本目录下的 inputs.json（tools/text-reference.py --dump-inputs 导出，再补一批专门覆盖
// 切词、空格归一、连字、系统回退的文本），输出 golden.json 与输入逐项对齐。
//
// 用法（仓库根目录）：node_modules/.bin/electron .work/rust-migration/probes/measure-probe
// 页面从本目录读 inputs.json；内置字体按仓库的 web/assets/font/ 取。量完就退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');

const PROBE_DIR = __dirname;
const INPUT_NAME = 'inputs.json';
const OUTPUT_NAME = 'golden.json';
const FONT_DIR_NAME = 'web/assets/font';

// 仓库根目录是本目录往上四层；先确认那里确实有内置字体目录，没有就说明不是从仓库里启动的。
const REPO = path.dirname(path.dirname(path.dirname(path.dirname(PROBE_DIR))));
if (!fs.existsSync(path.join(REPO, FONT_DIR_NAME))) {
  console.error('仓库根目录下找不到内置字体目录：', path.join(REPO, FONT_DIR_NAME));
  app.exit(2);
}

// 族名与仓库 web/components/font-select/index.svelte 里的写法一致，字体文件与遗留加载的是同一批。
const FONT_FILES = ['春风楷.ttf', '千图小兔体.ttf', 'FrederickatheGreat.ttf', 'Neoneon.otf'];
const FONT_URLS = FONT_FILES.map((file) => pathToFileURL(path.join(REPO, FONT_DIR_NAME, file)).href);

const PAGE_SCRIPT = `
(async () => {
  const families = ['春风楷', '千图小兔', 'FrederickatheGreat', 'Neoneon'];
  const urls = ${JSON.stringify(FONT_URLS)};
  for (let i = 0; i < urls.length; i += 1) {
    // 页面是 file:// 的，这个窗口关了同源检查，所以能直接取本地字体文件。
    const data = await (await fetch(urls[i])).arrayBuffer();
    const face = new FontFace(families[i], data);
    await face.load();
    document.fonts.add(face);
  }
  const inputs = await (await fetch(${JSON.stringify(INPUT_NAME)})).json();
  const ctx = document.createElement('canvas').getContext('2d');
  const out = [];
  for (const item of inputs) {
    ctx.font = item.font;
    const m = ctx.measureText(item.text);
    out.push({
      width: m.width,
      left: m.actualBoundingBoxLeft,
      right: m.actualBoundingBoxRight,
      ascent: m.actualBoundingBoxAscent,
      descent: m.actualBoundingBoxDescent,
    });
  }
  return { chromium: navigator.userAgent, out };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, webPreferences: { webSecurity: false } });
  let result;
  try {
    await win.loadFile(path.join(PROBE_DIR, 'index.html'));
    result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.writeFileSync(path.join(PROBE_DIR, OUTPUT_NAME), JSON.stringify(result) + '\n');
    console.log(`measure-probe: 写入 ${OUTPUT_NAME}（${result.out.length} 项）`);
  } catch (error) {
    console.error('measure-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
