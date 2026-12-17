// 探针：带透明度的文字颜色（rgba 与 globalAlpha）在 Chromium 112（Electron 24.8.8）里选哪张预混合查表、
// 图层的 alpha 怎么合成。黄金语料里的文字颜色都不透明，lut-probe 的两批颜色也都不透明，
// 而遗留应用的颜色选择器带 showAlpha，配置里可能出现 rgba，所以单独量。
//
// 用法（仓库根目录）：node_modules/.bin/electron .work/rust-migration/probes/lut-alpha-probe
// 输出写到本目录的 out/c<序号>.png 与 out/draws.json（清单含每个序号的颜色串与 globalAlpha）。画完就退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

const PROBE_DIR = __dirname;
const OUT_DIR = path.join(PROBE_DIR, 'out');
// 字族名不加引号，与遗留应用拼出的字体串一致。
const FONT_STACK = '100.02px PingFang SC, PingFang SC';
const TEXT = 'Wi 快捷 7ag 包 42';
const DRAWS = [
  { font: `bold ${FONT_STACK}`, x: 20, y: 80 },
  { font: FONT_STACK, x: 20.3, y: 160 },
  { font: `bold ${FONT_STACK}`, x: 20.55, y: 240 },
  { font: FONT_STACK, x: 20.8, y: 320 },
];
// 每项是「填充色 + globalAlpha」。
const CASES = [
  ['rgba(255,255,255,0.25)', 1], ['rgba(255,255,255,0.5)', 1], ['rgba(255,255,255,0.75)', 1], ['rgba(255,255,255,1)', 1],
  ['rgba(0,0,0,0.5)', 1], ['rgba(255,204,0,0.5)', 1], ['rgba(0,255,0,0.5)', 1], ['rgba(0,255,255,0.5)', 1],
  ['rgba(255,0,255,0.5)', 1], ['rgba(128,128,128,0.5)', 1], ['rgba(0,128,0,0.5)', 1], ['rgba(255,255,0,0.5)', 1],
  ['#ffffff', 0.25], ['#ffffff', 0.5], ['#ffffff', 0.75], ['#000000', 0.5], ['#ffcc00', 0.5], ['#00ff00', 0.5],
  ['#00ffff', 0.5], ['#ff00ff', 0.5],
];

const PAGE_SCRIPT = `
(() => {
  const cases = ${JSON.stringify(CASES)};
  const draws = ${JSON.stringify(DRAWS)};
  const text = ${JSON.stringify(TEXT)};
  const out = {};
  cases.forEach(([color, alpha], index) => {
    const canvas = document.createElement('canvas');
    canvas.width = 700;
    canvas.height = 360;
    const ctx = canvas.getContext('2d');
    ctx.globalAlpha = alpha;
    for (const draw of draws) {
      ctx.font = draw.font;
      ctx.fillStyle = color;
      ctx.fillText(text, draw.x, draw.y);
    }
    out['c' + index] = canvas.toDataURL('image/png');
  });
  return { chromium: navigator.userAgent, out };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, webPreferences: { webSecurity: false } });
  try {
    await win.loadFile(path.join(PROBE_DIR, 'index.html'));
    const result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.mkdirSync(OUT_DIR, { recursive: true });
    for (const [name, url] of Object.entries(result.out)) {
      fs.writeFileSync(path.join(OUT_DIR, `${name}.png`), Buffer.from(url.split(',')[1], 'base64'));
    }
    fs.writeFileSync(path.join(OUT_DIR, 'draws.json'), JSON.stringify({
      chromium: result.chromium,
      width: 700,
      height: 360,
      text: TEXT,
      cases: CASES.map(([color, alpha], index) => ({ index, color, alpha })),
      draws: DRAWS.map((draw) => ({ type: 'text', value: TEXT, src: '', w: 0, h: 0, color: '', ...draw })),
    }, null, 2) + '\n');
    console.log(`lut-alpha-probe: 写入 ${Object.keys(result.out).length} 张图层到 out/`);
  } catch (error) {
    console.error('lut-alpha-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
