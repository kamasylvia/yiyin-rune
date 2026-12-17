"use strict";
var __create = Object.create;
var __defProp = Object.defineProperty;
var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __getProtoOf = Object.getPrototypeOf;
var __hasOwnProp = Object.prototype.hasOwnProperty;
var __esm = (fn, res) => function __init() {
  return fn && (res = (0, fn[__getOwnPropNames(fn)[0]])(fn = 0)), res;
};
var __commonJS = (cb, mod) => function __require() {
  return mod || (0, cb[__getOwnPropNames(cb)[0]])((mod = { exports: {} }).exports, mod), mod.exports;
};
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

// <define:import.meta.env>
var define_import_meta_env_default;
var init_define_import_meta_env = __esm({
  "<define:import.meta.env>"() {
    define_import_meta_env_default = { VITE_VERSION: "1.7.1", DEV: false };
  }
});

// stub:stub-fs
var require_stub_fs = __commonJS({
  "stub:stub-fs"(exports2) {
    "use strict";
    init_define_import_meta_env();
    exports2.existsSync = () => false;
    exports2.mkdirSync = () => {
    };
    exports2.readFileSync = () => Buffer.from("");
    exports2.writeFileSync = () => {
    };
  }
});

// stub:stub-path
var require_stub_path = __commonJS({
  "stub:stub-path"(exports2) {
    "use strict";
    init_define_import_meta_env();
    exports2.userDataPath = "/Users/kamasylvia/Library/Application Support/yiyin";
    exports2.getPath = (name) => name === "pictures" ? "/Users/kamasylvia/Pictures" : name === "temp" ? "/tmp" : exports2.userDataPath;
  }
});

// electron/src/config.ts
var config_exports = {};
__export(config_exports, {
  DefaultConfig: () => DefaultConfig,
  config: () => config,
  getConfig: () => getConfig,
  storeConfig: () => storeConfig
});
module.exports = __toCommonJS(config_exports);
init_define_import_meta_env();
var import_node_fs = __toESM(require_stub_fs(), 1);
var import_node_path = __toESM(require("node:path"), 1);

// common/const/index.ts
init_define_import_meta_env();

// common/const/def-fields.ts
init_define_import_meta_env();
var exifFields = [
  { key: "PersonalSign", name: "\u4E2A\u6027\u7B7E\u540D", value: "" },
  { key: "Make", name: "Logo", value: "" },
  { key: "Model", name: "\u578B\u53F7", value: "" },
  { key: "LensMake", name: "\u955C\u5934Logo", value: "" },
  { key: "LensModel", name: "\u955C\u5934\u578B\u53F7", value: "" },
  { key: "ExposureTime", name: "\u5FEB\u95E8", value: "" },
  { key: "FNumber", name: "\u5149\u5708", value: "" },
  { key: "ISO", name: "ISO", value: "" },
  { key: "FocalLength", name: "\u7126\u8DDD", value: "" },
  { key: "FocalLengthIn35mmFormat", name: "\u7B49\u6548\u7126\u8DDD", value: "" },
  { key: "ExposureProgram", name: "\u6863\u4F4D", value: "" },
  { key: "DateTimeOriginal", name: "\u62CD\u6444\u65E5\u671F", value: "" },
  { key: "ExposureCompensation", name: "\u66DD\u5149\u8865\u507F", value: "" },
  { key: "MeteringMode", name: "\u6D4B\u5149\u6A21\u5F0F", value: "" },
  { key: "WhiteBalance", name: "\u767D\u5E73\u8861", value: "" }
];

// common/const/def-temps.ts
init_define_import_meta_env();
var defTemps = [
  {
    key: "make-model",
    name: "Logo\u578B\u53F7\u6A21\u7248",
    temp: "{Make} {Model}",
    use: true,
    type: "system",
    verticalAlign: "baseline",
    font: {
      size: 3,
      font: "",
      bold: true,
      italic: false,
      color: "",
      caseType: "default"
    }
  },
  {
    key: "exif-params",
    name: "\u53C2\u6570\u6A21\u7248 - \u7B49\u6548\u7126\u8DDD",
    temp: "{FocalLengthIn35mmFormat}mm f/{FNumber} {ExposureTime}s ISO{ISO}",
    use: true,
    type: "system",
    verticalAlign: "baseline",
    font: {
      size: 2.2,
      font: "",
      bold: true,
      italic: false,
      color: "",
      caseType: "default"
    }
  },
  {
    key: "exif-params-1",
    name: "\u53C2\u6570\u6A21\u7248 - \u539F\u59CB\u7126\u8DDD",
    temp: "{FocalLength}mm f/{FNumber} {ExposureTime}s ISO{ISO}",
    use: false,
    type: "system",
    verticalAlign: "baseline",
    font: {
      size: 2.2,
      font: "",
      bold: true,
      italic: false,
      color: "",
      caseType: "default"
    }
  }
];
function getDefTemp(d) {
  return {
    key: "",
    name: "",
    temp: "",
    use: false,
    type: "custom",
    verticalAlign: "baseline",
    ...d,
    font: {
      size: 2.2,
      font: "",
      bold: false,
      italic: false,
      color: "",
      caseType: "default",
      ...d?.font
    },
    position: {
      left: null,
      right: null,
      top: null,
      bottom: null,
      ...d?.position
    }
  };
}

// common/const/help-list.ts
init_define_import_meta_env();

// common/utils/index.ts
init_define_import_meta_env();

// common/utils/base.ts
init_define_import_meta_env();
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
init_define_import_meta_env();

// common/utils/object.ts
init_define_import_meta_env();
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

// common/utils/temp.ts
init_define_import_meta_env();

// common/utils/translate.ts
init_define_import_meta_env();

// electron/src/config.ts
var import_path = __toESM(require_stub_path(), 1);
var needResetVer = ["1.5.0"];
var DefaultConfig = {
  version: define_import_meta_env_default.VITE_VERSION,
  dir: import_node_path.default.join(import_path.userDataPath, "config.json"),
  output: import_node_path.default.join((0, import_path.getPath)("pictures"), "watermark"),
  cacheDir: import_node_path.default.join((0, import_path.getPath)("temp"), "yiyin"),
  staticDir: import_node_path.default.join(import_path.userDataPath, "static"),
  font: {
    path: import_node_path.default.join(import_path.userDataPath, "font.json"),
    dir: import_node_path.default.join(import_path.userDataPath, "font"),
    map: {}
  },
  options: {
    iot: false,
    landscape: false,
    solid_bg: false,
    solid_color: "#fff",
    origin_wh_output: false,
    radius: 2.1,
    radius_show: true,
    shadow: 6,
    shadow_show: true,
    bg_rate_show: false,
    bg_rate: {
      w: 0,
      h: 0
    },
    font: "PingFang SC",
    main_img_w_rate: 90,
    text_margin: 0.4,
    quality: 100,
    output_format: "jpeg",
    mini_top_bottom_margin: 0,
    bg_blur: 100,
    preview_show: false,
    preview_pane_width_ratio: 0.5,
    preview_pane_height_ratio: 0.85
  },
  tempFields: [getDefOptionItem("")],
  customTempFields: [getDefOptionItem("")],
  temps: [getDefTemp()],
  versionUpdateInfo: {
    version: define_import_meta_env_default.VITE_VERSION,
    downloadLink: "",
    checkDate: 0
  }
};
var config = getConfig();
function getDefOptionItem(defV, key = "", name = "") {
  return {
    key,
    name,
    show: true,
    forceUse: false,
    use: false,
    value: defV,
    type: "text",
    bImg: "",
    wImg: "",
    font: {
      use: false,
      bold: false,
      italic: false,
      size: 0,
      font: "",
      caseType: "default",
      color: ""
    }
  };
}
function getConfModel() {
  return JSON.parse(JSON.stringify(DefaultConfig));
}
function getDefConf() {
  const conf = getConfModel();
  conf.tempFields = exifFields.map((i) => getDefOptionItem(i.value, i.key, i.name));
  conf.temps = defTemps.map((i) => getDefTemp(i));
  conf.customTempFields = [];
  return conf;
}
function normalizeConf(conf) {
  const confModel = getConfModel();
  const _conf = normalize(conf, confModel);
  return _conf;
}
function getConfig(def = false) {
  const _config = getDefConf();
  if (!def && import_node_fs.default.existsSync(_config.dir)) {
    const content = import_node_fs.default.readFileSync(_config.dir);
    const fileConfig = tryCatch(() => JSON.parse(content.toString()), {});
    if (!fileConfig?.version || needResetVer.includes(_config.version) && fileConfig.version < _config.version) {
      console.log("\u91CD\u7F6E\u914D\u7F6E\u4FE1\u606F");
    } else {
      Object.assign(_config, {
        output: fileConfig.output || _config.output,
        options: Object.assign(_config.options, fileConfig.options),
        versionUpdateInfo: Object.assign(_config.versionUpdateInfo, fileConfig.versionUpdateInfo),
        tempFields: fileConfig.tempFields || _config.tempFields,
        customTempFields: fileConfig.customTempFields || _config.customTempFields,
        temps: fileConfig.temps || _config.temps
      });
    }
    const tempFieldObj = arrToObj(_config.tempFields, "key");
    for (const exifField of exifFields) {
      if (!tempFieldObj[exifField.key]) {
        _config.tempFields.push(getDefOptionItem(exifField.value, exifField.key, exifField.name));
      }
    }
    const tempObj = arrToObj(_config.temps, "key");
    for (const temp of defTemps) {
      if (!tempObj[temp.key]) {
        _config.temps.push(getDefTemp(temp));
      }
    }
    Object.assign(_config, normalizeConf(_config));
  }
  if (define_import_meta_env_default.DEV) {
    _config.cacheDir = import_node_path.default.join(_config.output, ".catch");
  }
  if (!import_node_fs.default.existsSync(_config.output)) {
    tryCatch(() => import_node_fs.default.mkdirSync(_config.output, { recursive: true }), null, () => {
      _config.output = DefaultConfig.output;
      _config.cacheDir = import_node_path.default.join(_config.output, ".catch");
      import_node_fs.default.mkdirSync(_config.output, { recursive: true });
    });
  }
  if (!import_node_fs.default.existsSync(_config.cacheDir)) {
    import_node_fs.default.mkdirSync(_config.cacheDir, { recursive: true });
  }
  if (!import_node_fs.default.existsSync(_config.staticDir)) {
    import_node_fs.default.mkdirSync(_config.staticDir, { recursive: true });
  }
  if (!import_node_fs.default.existsSync(_config.font.dir)) {
    import_node_fs.default.mkdirSync(_config.font.dir, { recursive: true });
  }
  if (import_node_fs.default.existsSync(_config.font.path)) {
    const content = import_node_fs.default.readFileSync(_config.font.path);
    const fontMap = tryCatch(() => JSON.parse(content.toString()), {});
    _config.font.map = fontMap;
  }
  return _config;
}
function storeConfig(conf) {
  Object.assign(config, normalizeConf(Object.assign(config, conf)));
  import_node_fs.default.writeFileSync(config.dir, JSON.stringify(config, null, 2));
}
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  DefaultConfig,
  config,
  getConfig,
  storeConfig
});
