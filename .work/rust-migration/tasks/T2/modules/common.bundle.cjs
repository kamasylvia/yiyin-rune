"use strict";
var __create = Object.create;
var __defProp = Object.defineProperty;
var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __getProtoOf = Object.getPrototypeOf;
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
var __toESM = (mod, isNodeMode, target) => (target = mod != null ? __create(__getProtoOf(mod)) : {}, __copyProps(
  // If the importer is in node compatibility mode or this is not an ESM
  // file that has been converted to a CommonJS file using a Babel-
  // compatible transform (i.e. "__esModule" has not been set), then set
  // "default" to the CommonJS "module.exports" for node compatibility.
  isNodeMode || !mod || !mod.__esModule ? __defProp(target, "default", { value: mod, enumerable: true }) : target,
  mod
));
var __toCommonJS = (mod) => __copyProps(__defProp({}, "__esModule", { value: true }), mod);

// electron/src/utils/common.ts
var common_exports = {};
__export(common_exports, {
  arrToObj: () => arrToObj,
  cpObj: () => cpObj,
  getFileName: () => getFileName,
  getFormatExt: () => getFormatExt,
  hasNewVersion: () => hasNewVersion,
  matchAnyStrFields: () => matchAnyStrFields,
  matchFields: () => matchFields,
  normalize: () => normalize,
  pollSleep: () => pollSleep,
  roundDecimalPlaces: () => roundDecimalPlaces,
  sleep: () => sleep,
  toRoman: () => toRoman,
  tryAsyncCatch: () => tryAsyncCatch,
  tryCatch: () => tryCatch,
  usePromise: () => usePromise
});
module.exports = __toCommonJS(common_exports);
var import_node_fs = __toESM(require("node:fs"), 1);
var import_node_path = __toESM(require("node:path"), 1);
var import_node_process = __toESM(require("node:process"), 1);
var import_axios = __toESM(require("axios"), 1);

// common/utils/base.ts
function tryCatch(p, defV, errCb) {
  try {
    return p();
  } catch (e) {
    if (typeof errCb === "function") {
      errCb(e);
    }
    return defV;
  }
}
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
function sleep(ms) {
  return new Promise((e) => {
    setTimeout(e, ms);
  });
}
async function pollSleep(fn, ms = 500, timeout = 6e4) {
  let totalMs = 0;
  while (!fn() && totalMs < timeout) {
    await sleep(ms);
    totalMs += ms;
  }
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

// common/utils/calc.ts
function roundDecimalPlaces(n, place = 0) {
  const multiplier = 10 ** place;
  const adjustedNumber = n * multiplier;
  const roundedNumber = Math.round(adjustedNumber) / multiplier;
  return roundedNumber;
}

// common/utils/object.ts
var isObj = (obj) => Object.prototype.toString.call(obj) === "[object Object]";
function normalize(origin, model) {
  const newObj = {};
  origin = JSON.parse(JSON.stringify(origin || {}));
  for (const k in model) {
    if (Object.hasOwn(model, k)) {
      if (isObj(model[k]) && Object.keys(model[k]).length) {
        newObj[k] = normalize(origin[k], model[k]);
      } else if (Array.isArray(model[k]) && isObj(model[k][0])) {
        if (!Array.isArray(origin[k])) {
          origin[k] = [];
        }
        newObj[k] = [];
        for (const i of origin[k]) {
          if (isObj(i)) {
            newObj[k].push(normalize(i, model[k][0]));
          }
        }
      } else if (origin[k] === void 0) {
        newObj[k] = model[k];
      } else {
        newObj[k] = origin[k];
      }
    }
  }
  return newObj;
}
var cpObj = (obj) => JSON.parse(JSON.stringify(obj));

// common/utils/temp.ts
function matchFields(str, matcher = /\{([A-Z0-9]+)\}/gi) {
  if (!str) return null;
  const matchList = str.match(matcher);
  if (!matchList) return null;
  const fields = {};
  for (const match of matchList) {
    const field = match.substring(1, match.length - 1);
    if (field) {
      fields[field] = {
        temp: match,
        field
      };
    }
  }
  return fields;
}
function matchAnyStrFields(str) {
  if (!str) return null;
  const matchList = str.match(/\{([\u4E00-\u9FA5a-z0-9]+)\}/gi);
  if (!matchList) return null;
  const fields = {};
  for (const match of matchList) {
    const field = match.substring(1, match.length - 1);
    if (field) {
      fields[field] = {
        temp: match,
        field
      };
    }
  }
  return fields;
}

// common/utils/translate.ts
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

// electron/src/utils/common.ts
var import_meta = {};
var FORMAT_EXT = {
  jpeg: "jpg",
  webp: "webp",
  png: "png"
};
function getFormatExt(fmt) {
  return FORMAT_EXT[fmt || "jpeg"] || "jpg";
}
function getFileName(dir, fileName, ext = "jpg") {
  const fileNameList = import_node_fs.default.readdirSync(dir);
  const fileNameParse = import_node_path.default.parse(fileName);
  fileName = `${fileNameParse.name}.${ext}`;
  const isExist = fileNameList.find((i) => i === fileName);
  if (!isExist) {
    return `${fileNameParse.name}.${ext}`;
  }
  const fileNameSplitArr = fileNameParse.name.split("-");
  const parseList = fileNameList.filter((i) => i.startsWith(fileNameParse.name)).sort().map((i) => {
    const parse = import_node_path.default.parse(i);
    const arr = parse.name.split("-");
    const info = {
      ...parse,
      baseName: "",
      index: 0
    };
    if (arr.length === fileNameSplitArr.length + 1) {
      const index = +arr.pop();
      if (!Number.isNaN(index)) {
        info.index = index;
      }
    }
    info.baseName = arr.join("-");
    return info;
  }).sort((a, b) => b.index - a.index);
  return `${fileNameParse.name}-${parseList[0].index + 1}.${ext}`;
}
async function hasNewVersion() {
  const updateInfo = {
    update: false,
    version: `v${import_meta.env.VITE_VERSION}`
  };
  const res = await tryAsyncCatch(import_axios.default.get("https://api.github.com/repos/ggchivalrous/yiyin/releases/latest"));
  if (!res || !res.data) {
    return updateInfo;
  }
  const data = res.data;
  const latestVersion = data.tag_name;
  if (latestVersion <= updateInfo.version) {
    return updateInfo;
  }
  updateInfo.version = data.tag_name.replace("v", "");
  updateInfo.update = true;
  let ext = "";
  switch (import_node_process.default.platform) {
    case "win32":
      ext = "exe";
      break;
    case "darwin":
      ext = "dmg";
      break;
    default:
      ext = "exe";
  }
  const assetsName = `yiyin-${updateInfo.version}-${import_node_process.default.platform}-x64.${ext}`;
  const assets = data.assets.find((i) => i.name === assetsName);
  if (assets) {
    updateInfo.downloadLink = assets.browser_download_url;
  }
  return updateInfo;
}
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  arrToObj,
  cpObj,
  getFileName,
  getFormatExt,
  hasNewVersion,
  matchAnyStrFields,
  matchFields,
  normalize,
  pollSleep,
  roundDecimalPlaces,
  sleep,
  toRoman,
  tryAsyncCatch,
  tryCatch,
  usePromise
});
