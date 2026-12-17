// 探针：Chromium 112（Electron 24.8.8）对 Neoneon.otf 老式 kern 表的处理。
//
// 背景：黄金语料里 Neoneon 的 5 段文字宽度等于「不做字距调整」的前进宽度之和，
// 而本机新版 HarfBuzz（hb-shape 14.4.0）默认会应用它那张 AAT 格式的 kern 表。
// 这个探针在真实运行时里量：字体开关（fontKerning、fontFeatureSettings）在什么组合下
// 才会改变宽度，从而判断 Chromium 到底是「从不应用这张表」还是「默认不请求字距」。
//
// 用法（仓库根目录）：
//     node_modules/.bin/electron .work/rust-migration/probes/kern-probe [输出文件]
// 不开可见窗口；结果以 JSON 写到输出文件（缺省是本目录下的 result.json），随后退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

const PROBE_DIR = __dirname;
const REPO = path.resolve(PROBE_DIR, '../../../..');
const OUT_FILE = process.argv[2] ? path.resolve(process.argv[2]) : path.join(PROBE_DIR, 'result.json');

// Neoneon 只有 60 KB，直接以 base64 数据地址注入页面；其余内置字体没有 kern 表，不需要加载。
const NEO_B64 = fs.readFileSync(path.join(REPO, 'web/assets/font/Neoneon.otf')).toString('base64');

// 页面里执行的测量代码。对每个字体 × 字距设置，量整段宽度、逐字宽度之和、墨迹左右沿，
// 以及若干字符对的字距（整段宽度减去两个字单独的宽度）。
const PAGE_SCRIPT = `
(async () => {
  const face = new FontFace('NeoProbe', 'url(data:font/otf;base64,${NEO_B64})');
  await face.load();
  document.fonts.add(face);

  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  const texts = ['canon eos r5', 's ISO', 'AVAWA', 'ToTA', 'r5', 'ca'];
  const targets = [
    { name: 'Neoneon', css: '100.02px NeoProbe' },
    { name: 'PingFang SC', css: '100px "PingFang SC"' },
    { name: 'Menlo', css: '100px Menlo' },
  ];
  const settings = [
    { label: 'auto', fontKerning: 'auto', features: 'normal' },
    { label: 'normal', fontKerning: 'normal', features: 'normal' },
    { label: 'none', fontKerning: 'none', features: 'normal' },
    { label: 'auto+kern0', fontKerning: 'auto', features: '"kern" 0' },
    { label: 'none+kern1', fontKerning: 'none', features: '"kern" 1' },
  ];
  // 对照组：这两个系统字体的 GPOS 里有 Latin 字距。如果它们的宽度会随设置变化，
  // 说明探针确实能测出字距，Neoneon 的「各设置相同」就不是探针失灵。
  const controls = [
    { name: 'Helvetica', css: '100px Helvetica' },
    { name: 'Georgia', css: '100px Georgia' },
  ];
  const rows = [];
  for (const target of controls.concat(targets)) {
    for (const setting of settings) {
      ctx.font = target.css;
      ctx.fontKerning = setting.fontKerning;
      ctx.fontFeatureSettings = setting.features;
      for (const text of texts) {
        const whole = ctx.measureText(text);
        let charSum = 0;
        for (const ch of text) charSum += ctx.measureText(ch).width;
        const pairs = {};
        for (let i = 0; i + 1 < text.length; i += 1) {
          const a = text[i];
          const b = text[i + 1];
          if (a === ' ' || b === ' ') continue;
          const ab = ctx.measureText(a + b).width;
          const pairKern = ab - ctx.measureText(a).width - ctx.measureText(b).width;
          if (Math.abs(pairKern) > 1e-6) pairs[a + b] = pairKern;
        }
        rows.push({
          font: target.name,
          setting: setting.label,
          text,
          width: whole.width,
          charSum,
          left: whole.actualBoundingBoxLeft,
          right: whole.actualBoundingBoxRight,
          pairs,
        });
      }
    }
  }
  // 全对扫描：两个没有 GPOS 的内置字体，量全部可打印 ASCII 两两相邻的字距。
  // 黄金语料只覆盖了其中几十对；这里扫完才能说「这个字体在 Chromium 里完全不做字距」。
  const sweep = {};
  for (const target of targets.filter((t) => t.name === 'Neoneon')) {
    ctx.font = target.css;
    ctx.fontKerning = 'normal';
    ctx.fontFeatureSettings = 'normal';
    const chars = [];
    for (let code = 0x21; code <= 0x7e; code += 1) chars.push(String.fromCharCode(code));
    const single = new Map(chars.map((ch) => [ch, ctx.measureText(ch).width]));
    const kerned = [];
    for (const a of chars) {
      for (const b of chars) {
        const kern = ctx.measureText(a + b).width - single.get(a) - single.get(b);
        if (Math.abs(kern) > 1e-6) kerned.push([a, b, kern]);
      }
    }
    sweep[target.name] = { pairsChecked: chars.length * chars.length, pairsWithKern: kerned };
  }
  return {
    chromium: navigator.userAgent,
    defaultFontKerning: (() => { const c = document.createElement('canvas').getContext('2d'); return c.fontKerning; })(),
    neoneonLoaded: document.fonts.check('100.02px NeoProbe'),
    rows,
    sweep,
  };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false });
  let result;
  try {
    await win.loadURL('about:blank');
    result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.writeFileSync(OUT_FILE, JSON.stringify(result, null, 2) + '\n');
    console.log(`kern-probe: 写入 ${OUT_FILE}`);
  } catch (error) {
    console.error('kern-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
