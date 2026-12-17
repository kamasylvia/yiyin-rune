// 探针：在 Chromium 112（Electron 24.8.8）里量「合成粗体 + 合成斜体」的字形墨迹框。
//
// 黄金语料里没有这个组合，T6c 任务书里「描边与错切的先后」是从 Skia 源码推出来的，推反了。这里让真实运行时
// 对四个内置字体（都只有常规字面，粗体与斜体都是合成的）在若干字号下量单个字符的 measureText 墨迹框，
// 四种字体串各量一遍：normal、bold、italic、italic bold。拿「italic bold」减「italic」的扩张量，与两种顺序的预测比。
//
// 用法（仓库根目录）：node_modules/.bin/electron .work/rust-migration/probes/bold-italic-probe
// 结果写到本目录 result.json。量完就退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');

const PROBE_DIR = __dirname;
const OUTPUT_NAME = 'result.json';
const FONT_DIR_NAME = 'web/assets/font';

// 仓库根目录是本目录往上四层；先确认那里确实有内置字体目录，没有就说明不是从仓库里启动的。
const REPO = path.dirname(path.dirname(path.dirname(path.dirname(PROBE_DIR))));
if (!fs.existsSync(path.join(REPO, FONT_DIR_NAME))) {
  console.error('仓库根目录下找不到内置字体目录：', path.join(REPO, FONT_DIR_NAME));
  app.exit(2);
}

// 族名与仓库 web/components/font-select/index.svelte 里的写法一致。
const FONT_FILES = ['春风楷.ttf', '千图小兔体.ttf', 'FrederickatheGreat.ttf', 'Neoneon.otf'];
const FONT_URLS = FONT_FILES.map((file) => pathToFileURL(path.join(REPO, FONT_DIR_NAME, file)).href);

const PAGE_SCRIPT = `
(async () => {
  const families = ['春风楷', '千图小兔', 'FrederickatheGreat', 'Neoneon'];
  const urls = ${JSON.stringify(FONT_URLS)};
  for (let i = 0; i < urls.length; i += 1) {
    const data = await (await fetch(urls[i])).arrayBuffer();
    const face = new FontFace(families[i], data);
    await face.load();
    document.fonts.add(face);
  }
  const styles = ['normal', 'bold', 'italic', 'italic bold'];
  const sizes = [12, 20, 40, 73.35, 148];
  const chars = ['H', 'I', '1', 'A', 'O', 'h', 'y', 'e', 'N', 'M'];
  const ctx = document.createElement('canvas').getContext('2d');
  const out = [];
  for (const family of families) {
    for (const size of sizes) {
      for (const style of styles) {
        ctx.font = style + ' ' + size + 'px "' + family + '"';
        for (const ch of chars) {
          const m = ctx.measureText(ch);
          out.push({
            family, size, style, ch,
            width: m.width,
            left: m.actualBoundingBoxLeft,
            right: m.actualBoundingBoxRight,
            ascent: m.actualBoundingBoxAscent,
            descent: m.actualBoundingBoxDescent,
          });
        }
      }
    }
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
    console.log(`bold-italic-probe: 写入 ${OUTPUT_NAME}（${result.out.length} 项）`);
  } catch (error) {
    console.error('bold-italic-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
