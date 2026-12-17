// 探针：Chromium 112（Electron 24.8.8）缺字时实际用了哪个系统字体。
//
// canvas 没法直接问「这个字是哪个字体画的」，但同一字体族量出来的五个量（宽度、墨迹左右沿、上下沿）
// 是逐位确定的。做法：对一批字，先按 yiyin 的字体串量一次（字体族只有 PingFang SC，缺的字走系统回退），
// 再把每个候选系统字族单独写进字体串量一遍，看哪一个的五个量逐位相同，那就是浏览器实际用的字体与字重。
// 候选字族来自 tools/fallback-ask.py 的输出（fallback-ask.json），两边对照的结果写进任务书。
//
// 用法（仓库根目录）：
//     node_modules/.bin/electron .work/rust-migration/probes/fallback-probe [输出文件]
// 结果以 JSON 写到输出文件（缺省是本目录下的 result.json），随后退出。

const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

// 加载期抛了异常的话 Electron 不会自己退出，会没头没脑地挂着；这里统一改成打日志后非零退出。
process.on('uncaughtException', (error) => {
  console.error('fallback-probe 加载失败:', error);
  app.exit(1);
});

const PROBE_DIR = __dirname;
// tools/fallback-ask.py 的输出在上一级 probes/ 目录下；先跑它，这里只取字和候选字族。
const ASK_FILE = path.join(path.dirname(PROBE_DIR), 'fallback-ask.json');
const OUT_FILE = process.argv[2] ? path.resolve(process.argv[2]) : path.join(PROBE_DIR, 'result.json');

// 先跑 tools/fallback-ask.py 才有那份文件；这里只取字和候选字族。
const ask = JSON.parse(fs.readFileSync(ASK_FILE, 'utf8'));
const CHARS = [...new Set(ask.map((row) => row.char))];
const FAMILIES = ['PingFang SC', ...[...new Set(ask.flatMap((row) => [row.findFontLike.family, row.ctCreateForString.family]))]
  .filter((family) => family && family !== 'PingFang SC')];

// yiyin 的字体串里出现过的两个字号；回退结果不应随字号变，取一个就够，另一个留作核对。
const SIZES = ['134.16', '73.3480'];

const PAGE_SCRIPT = `
(async () => {
  const chars = ${JSON.stringify(CHARS)};
  const families = ${JSON.stringify(FAMILIES)};
  // 全程复用一个上下文，只换 font 与被测文字；每次新建画布会很慢。
  const ctx = document.createElement('canvas').getContext('2d');
  let probeText = '';
  const metrics = () => {
    const m = ctx.measureText(probeText);
    return [m.width, m.actualBoundingBoxLeft, m.actualBoundingBoxRight, m.actualBoundingBoxAscent, m.actualBoundingBoxDescent];
  };
  const measure = (font, text) => {
    ctx.font = font;
    probeText = text;
    return metrics();
  };
  const out = { chromium: navigator.userAgent, rows: [] };
  let done = 0;
  for (const size of ${JSON.stringify(SIZES)}) {
    for (const bold of [false, true]) {
      const weight = bold ? 'bold ' : '';
      for (const ch of chars) {
        // yiyin 的字体串：族列表是「某个字体, PingFang SC」，缺的字由最后一个族（PingFang SC）做基准去问系统。
        const yiyin = measure(weight + size + 'px "PingFang SC", "PingFang SC"', ch);
        const candidates = {};
        for (const family of families) {
          const css = weight + size + 'px "' + family.replace(/"/g, '') + '", "PingFang SC"';
          candidates[family] = { sameWeight: measure(css, ch), plain: measure(size + 'px "' + family.replace(/"/g, '') + '", "PingFang SC"', ch) };
        }
        out.rows.push({ size, bold, char: ch, yiyin, candidates });
        done += 1;
        if (done % 10 === 0) console.log('progress ' + done + ' size=' + size + ' bold=' + bold + ' last=' + ch);
      }
    }
  }
  return out;
})();
`;

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false });
  // 页面里的进度每 10 行打一条；某个系统字族如果卡住，最后一条进度就是线索。
  win.webContents.on('console-message', (_event, _level, message) => console.log(`[page] ${message}`));
  let result;
  try {
    await win.loadURL('about:blank');
    result = await win.webContents.executeJavaScript(PAGE_SCRIPT, true);
    fs.writeFileSync(OUT_FILE, JSON.stringify(result) + '\n');
    console.log(`fallback-probe: 写入 ${OUT_FILE}（${result.rows.length} 行）`);
  } catch (error) {
    console.error('fallback-probe 失败:', error);
    process.exitCode = 1;
    app.exit(1);
  } finally {
    win.destroy();
    app.quit();
  }
});
