// 探针：在 Chromium 112（Electron 24.8.8）里用一批颜色画同一段文字，录每张图层的 alpha，
// 用来定 Skia 给 A8 字形掩码选预混合查表（SkTMaskGamma）的规则——表由文字颜色的亮度选档，
// 黄金语料里只有四种颜色（亮度 0、53 落第 0 档；199、255 落第 3 档），分不清「亮度右移 6 位」
// 和「按阈值分档」这类规则，所以专门画一批灰阶与彩色来定。
//
// 每个颜色一张画布，画同样的四行字（两个字重、四个横向相位），于是各颜色共享同一份未查表的原始掩码，
// 分析脚本（analyze.py）只需用 CoreGraphics 流程算一次原始掩码，再逐颜色拟合表号。
//
// 用法（仓库根目录）：node_modules/.bin/electron .work/rust-migration/probes/lut-probe
// 输出写到本目录的 out/<颜色>.png 与 out/draws.json。画完就退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

// 三批：v1 是定规律用的 35 种，v2 是留出验证用的（清单由 make-colors.py 生成到 colors-v2.json），
// cpu 与 v1 同样的颜色，但画布用 willReadFrequently 强制 CPU 光栅化，用来对比 GPU 与软件两条路径。
// 用法（仓库根目录）：node_modules/.bin/electron .work/rust-migration/probes/lut-probe v2
// 输出目录与颜色清单都是写死的两张表，不从命令行或环境变量拼路径。
const PROBE_DIR = __dirname;
const OUT_DIRS = { v1: path.join(PROBE_DIR, 'out'), v2: path.join(PROBE_DIR, 'out2'), cpu: path.join(PROBE_DIR, 'out-cpu') };
const BATCH = process.argv[2] === 'v2' ? 'v2' : process.argv[2] === 'cpu' ? 'cpu' : 'v1';
const OUT_DIR = OUT_DIRS[BATCH];
const CONTEXT_OPTIONS = BATCH === 'cpu' ? '{ willReadFrequently: true }' : '{}';
// 字族名不加引号，与遗留应用拼出的字体串一致（黄金语料都是这种写法）。
const FONT_STACK = '100.02px PingFang SC, PingFang SC';
const TEXT = 'Wi 快捷 7ag 包 42';
const DRAWS = [
  { font: `bold ${FONT_STACK}`, x: 20, y: 80 },
  { font: FONT_STACK, x: 20.3, y: 160 },
  { font: `bold ${FONT_STACK}`, x: 20.55, y: 240 },
  { font: FONT_STACK, x: 20.8, y: 320 },
];
const DEFAULT_COLORS = [];
for (let level = 0; level <= 255; level += 17) {
  DEFAULT_COLORS.push(`#${level.toString(16).padStart(2, '0').repeat(3)}`);
}
DEFAULT_COLORS.push('#7f7f7f', '#7f807f', '#808080', '#404040', '#c0c0c0', '#606060', '#a0a0a0', '#e0e0e0',
  '#ff0000', '#00ff00', '#0000ff', '#ffff00', '#ff00ff', '#00ffff', '#ffcc00', '#ccff00', '#00ccff',
  '#333333', '#666666', '#999999', '#cccccc', '#ff4040', '#4040ff');
const COLORS = BATCH === 'v2'
  ? JSON.parse(fs.readFileSync(path.join(PROBE_DIR, 'colors-v2.json'), 'utf8'))
  : DEFAULT_COLORS;

const PAGE_SCRIPT = `
(() => {
  const colors = ${JSON.stringify(COLORS)};
  const draws = ${JSON.stringify(DRAWS)};
  const text = ${JSON.stringify(TEXT)};
  const out = {};
  for (const color of colors) {
    const canvas = document.createElement('canvas');
    canvas.width = 700;
    canvas.height = 360;
    const ctx = canvas.getContext('2d', ${CONTEXT_OPTIONS});
    for (const draw of draws) {
      ctx.font = draw.font;
      ctx.fillStyle = color;
      ctx.fillText(text, draw.x, draw.y);
    }
    out[color] = canvas.toDataURL('image/png');
  }
  return { chromium: navigator.userAgent, out };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, webPreferences: { webSecurity: false } });
  try {
    await win.loadFile(path.join(PROBE_DIR, 'index.html'));
    const result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.mkdirSync(OUT_DIR, { recursive: true });
    for (const [color, url] of Object.entries(result.out)) {
      fs.writeFileSync(path.join(OUT_DIR, `${color.slice(1)}.png`), Buffer.from(url.split(',')[1], 'base64'));
    }
    fs.writeFileSync(path.join(OUT_DIR, 'draws.json'), JSON.stringify({
      chromium: result.chromium,
      width: 700,
      height: 360,
      text: TEXT,
      draws: DRAWS.map((draw) => ({ type: 'text', value: TEXT, src: '', w: 0, h: 0, color: '', ...draw })),
    }, null, 2) + '\n');
    console.log(`lut-probe: 写入 ${Object.keys(result.out).length} 张图层到 out/`);
  } catch (error) {
    console.error('lut-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
