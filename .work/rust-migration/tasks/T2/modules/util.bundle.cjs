"use strict";
var __defProp = Object.defineProperty;
var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __hasOwnProp = Object.prototype.hasOwnProperty;
var __export = (target, all) => {
  for (var name in all)
    __defProp(target, name, { get: all[name], enumerable: true });
};
var __copyProps = (to, from, except, desc) => {
  if (from && typeof from === "object" || typeof from === "function") {
    for (let key of __getOwnPropNames(from))
      if (!__hasOwnProp.call(to, key) && key !== except)
        __defProp(to, key, { get: () => from[key], enumerable: !(desc = __getOwnPropDesc(from, key)) || desc.enumerable });
  }
  return to;
};
var __toCommonJS = (mod) => __copyProps(__defProp({}, "__esModule", { value: true }), mod);

// web/util/util.ts
var util_exports = {};
__export(util_exports, {
  calcAverageBrightness: () => calcAverageBrightness,
  charToNumberChar: () => charToNumberChar,
  createCanvas: () => createCanvas,
  importFont: () => importFont,
  loadImage: () => loadImage,
  smoothIncrement: () => smoothIncrement,
  toRoman: () => toRoman,
  waitBatchFonts: () => waitBatchFonts
});
module.exports = __toCommonJS(util_exports);

// common/utils/base.ts
function tryAsyncCatch(p, defV, errCb) {
  return p.then((e) => e, (e) => {
    if (typeof errCb === "function") {
      errCb(e);
    }
    return defV;
  });
}
function usePromise() {
  let res;
  let rej;
  const pro = new Promise((resolve, reject) => {
    res = resolve;
    rej = reject;
  });
  return [pro, res, rej];
}
function arrToObj(arr, field, cb) {
  const _obj = {};
  if (typeof cb !== "function") {
    cb = (item) => item;
  }
  for (let i = 0; i < arr.length; i++) {
    const item = arr[i];
    if (field === void 0 || field === null) {
      _obj[i] = cb(item, _obj[i], i);
    } else {
      _obj[item[field]] = cb(item, _obj[item[field]], i);
    }
  }
  return _obj;
}

// web/util/util.ts
function toRoman(num) {
  const romanNumerals = [
    { value: 1e3, numeral: "M" },
    { value: 900, numeral: "CM" },
    { value: 500, numeral: "D" },
    { value: 400, numeral: "CD" },
    { value: 100, numeral: "C" },
    { value: 90, numeral: "XC" },
    { value: 50, numeral: "L" },
    { value: 40, numeral: "XL" },
    { value: 10, numeral: "X" },
    { value: 9, numeral: "IX" },
    { value: 5, numeral: "V" },
    { value: 4, numeral: "IV" },
    { value: 1, numeral: "I" }
  ];
  let roman = "";
  for (let i = 0; i < romanNumerals.length; i++) {
    while (num >= romanNumerals[i].value) {
      roman += romanNumerals[i].numeral;
      num -= romanNumerals[i].value;
    }
  }
  return roman;
}
function charToNumberChar(originStr, mathematicalFontStart = 120380) {
  let str = "";
  for (let i = 0; i < originStr.length; i++) {
    const originalChar = originStr[i];
    const lowercaseOffset = originalChar.charCodeAt(0) - "a".charCodeAt(0);
    const uppercaseOffset = originalChar.charCodeAt(0) - "A".charCodeAt(0);
    if (lowercaseOffset >= 0 && lowercaseOffset <= 25) {
      const mathematicalCharCode = mathematicalFontStart + 26 + lowercaseOffset;
      str += String.fromCodePoint(mathematicalCharCode);
    } else if (uppercaseOffset >= 0 && uppercaseOffset <= 25) {
      const mathematicalCharCode = mathematicalFontStart + uppercaseOffset;
      str += String.fromCodePoint(mathematicalCharCode);
    } else {
      str += originalChar;
    }
  }
  return str;
}
async function loadImage(url) {
  const img = new Image();
  img.src = url;
  const [promise, r, j] = usePromise();
  img.onload = () => r(img);
  img.onerror = j;
  const d = await tryAsyncCatch(promise);
  if (d) {
    return d;
  }
  img.src = `file://${url}`;
  const [promise1, r1, j1] = usePromise();
  img.onload = () => r1(img);
  img.onerror = j1;
  return promise1;
}
function calcAverageBrightness(ctx, width, height) {
  const imageData = ctx.getImageData(0, 0, width, height);
  const { data } = imageData;
  let totalBrightness = 0;
  for (let i = 0; i < data.length; i += 4) {
    const brightness = (data[i] + data[i + 1] + data[i + 2]) / 3;
    totalBrightness += brightness;
  }
  return totalBrightness / (width * height);
}
var loadFonts = [...document.fonts.keys()];
var batchFontPromises = [];
async function importFont(arr) {
  const fontPromise = [];
  for (const i of arr) {
    if (!i.path) continue;
    const fontRecord = arrToObj(loadFonts, "family");
    if (fontRecord[i.name]) continue;
    console.log("%s \u5B57\u4F53\u52A0\u8F7D....", i.name);
    const font = new FontFace(i.name, `url('${i.path}')`);
    const _font = font.load().catch((e) => console.log("%s \u5B57\u4F53\u52A0\u8F7D\u5931\u8D25", i.name, e));
    fontPromise.push(_font);
    if (typeof window !== "undefined" && window.batchApi) {
      batchFontPromises.push(_font);
    }
    loadFonts.push(font);
  }
  for (const font of fontPromise) {
    const _font = await font;
    if (_font) {
      document.fonts.add(_font);
    }
  }
}
async function waitBatchFonts() {
  await Promise.all(batchFontPromises);
  await document.fonts.ready;
}
function createCanvas(w, h) {
  const _canvas = document.createElement("canvas");
  _canvas.width = w;
  _canvas.height = h;
  return _canvas;
}
function smoothIncrement(start, end, duration, callback) {
  const increment = (end - start) / duration;
  let current = start;
  let flag = false;
  function calcNextInc() {
    current += increment;
    callback(Math.min(end, Math.round(current)));
    if (current < end && !flag) {
      requestAnimationFrame(calcNextInc);
    }
  }
  calcNextInc();
  return () => {
    flag = true;
  };
}
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  calcAverageBrightness,
  charToNumberChar,
  createCanvas,
  importFont,
  loadImage,
  smoothIncrement,
  toRoman,
  waitBatchFonts
});
