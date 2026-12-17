// 探针：Chromium 112（Electron 24.8.8）里 canvas 量出的单字形前进宽度，换算成 16.16 定点整数。
//
// 背景：Blink 在 macOS 上给 HarfBuzz 的前进宽度有两条来路（harfbuzz_face.cc 的 GetFunctions）：
//   - 字体有 trak 表、没有 sbix 表（PingFang SC）→ 用 HarfBuzz 自己的 hmtx，子字体向父字体换算时
//     按 int64 整除截断：units × scale / upem；
//   - 其余字体（四个内置字体、Menlo）→ 用 Skia 也就是 CoreText 的浮点宽度，再截断到 16.16。
// 黄金语料里黄金值总是比「四舍五入的缩放」小 1–8 个单位，正是这两条来路都截断的缘故。
// 这个探针逐字形量宽度，离线脚本拿它去核对上面两条公式的每一个细节（float32 在哪一步、怎么截）。
//
// 用法（仓库根目录）：
//     node_modules/.bin/electron .work/rust-migration/probes/advance-probe [输出文件]
// 结果以 JSON 写到输出文件（缺省是本目录下的 result.json），随后退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

const PROBE_DIR = __dirname;
const REPO = path.resolve(PROBE_DIR, '../../../..');
const OUT_FILE = process.argv[2] ? path.resolve(process.argv[2]) : path.join(PROBE_DIR, 'result.json');

const WEB_FONTS = {
  NeoProbe: 'web/assets/font/Neoneon.otf',
  FredProbe: 'web/assets/font/FrederickatheGreat.ttf',
};

// 字号都取语料里实际出现的写法（含多余的小数位），有效字号怎么截由浏览器决定。
const SIZES = ['100.02', '73.3480', '30.0299', '98.38400000000001', '22.0220', '48.906', '83.35', '29.3480',
  '125.03', '66.69', '27', '180', '50.04', '83.3500', '67', '25.0250', '40.0199', '160.04', '133.36'];
const ASCII = '0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ .-/:;';
const CJK = '你好世界壹印测试签名模型光圈快门感光度焦距·';
const TARGETS = [
  { name: 'Neoneon', family: 'NeoProbe', bold: false, chars: ASCII },
  { name: 'FrederickatheGreat', family: 'FredProbe', bold: false, chars: ASCII },
  { name: 'FrederickatheGreat', family: 'FredProbe', bold: true, chars: ASCII },
  { name: 'PingFang SC', family: '"PingFang SC"', bold: false, chars: ASCII + CJK },
  { name: 'PingFang SC', family: '"PingFang SC"', bold: true, chars: ASCII + CJK },
  { name: 'Menlo', family: 'Menlo', bold: false, chars: ASCII },
];

const PAGE_SCRIPT = `
(async () => {
  const faces = ${JSON.stringify(WEB_FONTS)};
  const b64 = ${JSON.stringify(Object.fromEntries(Object.entries(WEB_FONTS).map(([family, rel]) => [family, fs.readFileSync(path.join(REPO, rel)).toString('base64')])))};
  for (const [family, data] of Object.entries(b64)) {
    const face = new FontFace(family, 'url(data:font/otf;base64,' + data + ')');
    await face.load();
    document.fonts.add(face);
  }
  const ctx = document.createElement('canvas').getContext('2d');
  const out = [];
  for (const target of ${JSON.stringify(TARGETS)}) {
    for (const size of ${JSON.stringify(SIZES)}) {
      ctx.font = (target.bold ? 'bold ' : '') + size + 'px ' + target.family;
      ctx.fontKerning = 'auto';
      ctx.fontFeatureSettings = 'normal';
      const glyphs = {};
      for (const ch of new Set(target.chars)) {
        const width = ctx.measureText(ch).width;
        glyphs[ch] = { width, pos: Math.round(width * 65536) };
      }
      out.push({ font: target.name, bold: target.bold, size, resolvedSize: parseFloat(ctx.font), glyphs });
    }
  }
  return { chromium: navigator.userAgent, out };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false });
  let result;
  try {
    await win.loadURL('about:blank');
    result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.writeFileSync(OUT_FILE, JSON.stringify(result, null, 1) + '\n');
    console.log(`advance-probe: 写入 ${OUT_FILE}（${result.out.length} 组）`);
  } catch (error) {
    console.error('advance-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
