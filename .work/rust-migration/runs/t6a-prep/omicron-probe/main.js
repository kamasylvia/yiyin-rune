// 草稿探针：量「系统回退的单个字形」在 Chromium 112（Electron 24.8.8）里的 measureText 五个量，可选把文字画成 PNG。
//
// 是 probes/measure-probe 的副本，只给评审人定位 T6a 的回退字形用：仓库根目录经环境变量 YIYIN_REPO 传入
// （副本在仓库里的层级比正式探针深，按层数推会算错），输入输出都在本目录。
//
// 输入 inputs.json 是一个数组，每项 { "font": "<CSS font 字符串>", "text": "<文本>" }，可带：
//   "png": "<文件名>"    把这段文字按 "size" 指定的字号画到透明底上，存成这个 PNG；
//   "size": [宽, 高, 放大倍数]   画布尺寸与放大倍数（文字原点在 20, 20）。
//
// 用法（仓库根目录）：YIYIN_REPO="$PWD" node_modules/.bin/electron .work/rust-migration/runs/t6a-prep/omicron-probe

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');

const PROBE_DIR = __dirname;
const INPUT_NAME = 'inputs.json';
const OUTPUT_NAME = 'golden.json';
const FONT_DIR_NAME = 'web/assets/font';

const REPO = process.env.YIYIN_REPO;
if (!REPO || !fs.existsSync(path.join(REPO, FONT_DIR_NAME))) {
  console.error('要经环境变量 YIYIN_REPO 给出仓库根目录，且那里要有内置字体目录：', REPO);
  app.exit(2);
}

// 加载期抛了异常的话 Electron 不会自己退出，会没头没脑地挂着；这里统一改成打日志后非零退出。
process.on('uncaughtException', (error) => {
  console.error('omicron-probe 加载失败:', error);
  app.exit(1);
});

// 族名与仓库 web/components/font-select/index.svelte 里的写法一致。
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
  const out = [];
  const images = [];
  let ctx = document.createElement('canvas').getContext('2d');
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
    if (item.png) {
      const [width, height, scale] = item.size;
      const [originX, originY] = item.origin || [20, 20];
      const canvas = document.createElement('canvas');
      canvas.width = width * scale;
      canvas.height = height * scale;
      const draw = canvas.getContext('2d');
      draw.scale(scale, scale);
      draw.font = item.font;
      // 透明底上画白字（看图时透明会被显示成黑底）。
      draw.fillStyle = '#fff';
      // 画一条基线和一个原点标记，方便对着量。
      draw.strokeStyle = '#808080';
      draw.lineWidth = 0.5 / scale;
      draw.beginPath();
      draw.moveTo(0, originY + 0.5);
      draw.lineTo(width, originY + 0.5);
      draw.moveTo(originX + 0.5, 0);
      draw.lineTo(originX + 0.5, height);
      draw.stroke();
      draw.fillText(item.text, originX, originY);
      images.push({ png: item.png, data: canvas.toDataURL('image/png') });
    }
  }
  ctx = null;
  return { chromium: navigator.userAgent, out, images };
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, webPreferences: { webSecurity: false } });
  let result;
  try {
    await win.loadFile(path.join(PROBE_DIR, 'index.html'));
    result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    const { images, ...rest } = result;
    fs.writeFileSync(path.join(PROBE_DIR, OUTPUT_NAME), JSON.stringify(rest) + '\n');
    for (const image of images) {
      fs.writeFileSync(path.join(PROBE_DIR, image.png), Buffer.from(image.data.split(',')[1], 'base64'));
    }
    console.log(`omicron-probe: 写入 ${OUTPUT_NAME}（${rest.out.length} 项），图片 ${images.length} 张`);
  } catch (error) {
    console.error('omicron-probe 失败:', error);
    process.exitCode = 1;
  } finally {
    win.destroy();
    app.quit();
  }
});
