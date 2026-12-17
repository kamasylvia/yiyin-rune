"use strict";
var __create = Object.create;
var __defProp = Object.defineProperty;
var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
var __getOwnPropNames = Object.getOwnPropertyNames;
var __getProtoOf = Object.getPrototypeOf;
var __hasOwnProp = Object.prototype.hasOwnProperty;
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

// electron/src/modules/logger/cjs/src/interface.js
var require_interface = __commonJS({
  "electron/src/modules/logger/cjs/src/interface.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.EExportModel = exports2.EOutPutMode = exports2.LOG_TYPE = void 0;
    var LOG_TYPE;
    (function(LOG_TYPE2) {
      LOG_TYPE2.DEBUG = "DEBUG";
      LOG_TYPE2.INFO = "INFO";
      LOG_TYPE2.WARN = "WARN";
      LOG_TYPE2.ERROR = "ERROR";
      LOG_TYPE2.FATAL = "FATAL";
      LOG_TYPE2.OFF = "OFF";
    })(LOG_TYPE = exports2.LOG_TYPE || (exports2.LOG_TYPE = {}));
    var EOutPutMode;
    (function(EOutPutMode2) {
      EOutPutMode2.json = "json";
      EOutPutMode2.text = "text";
    })(EOutPutMode = exports2.EOutPutMode || (exports2.EOutPutMode = {}));
    var EExportModel;
    (function(EExportModel2) {
      EExportModel2[EExportModel2.CONSOLE = 0] = "CONSOLE";
      EExportModel2[EExportModel2.FILE = 1] = "FILE";
      EExportModel2[EExportModel2.CONSOLE_FILE = 2] = "CONSOLE_FILE";
    })(EExportModel = exports2.EExportModel || (exports2.EExportModel = {}));
  }
});

// electron/src/modules/logger/cjs/src/const.js
var require_const = __commonJS({
  "electron/src/modules/logger/cjs/src/const.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.errType = exports2.logType = exports2.oneDay = void 0;
    var interface_1 = require_interface();
    exports2.oneDay = 86400;
    exports2.logType = [interface_1.LOG_TYPE.DEBUG, interface_1.LOG_TYPE.INFO, interface_1.LOG_TYPE.WARN, interface_1.LOG_TYPE.ERROR, interface_1.LOG_TYPE.FATAL, interface_1.LOG_TYPE.OFF];
    exports2.errType = [interface_1.LOG_TYPE.ERROR, interface_1.LOG_TYPE.FATAL];
  }
});

// electron/src/modules/logger/cjs/src/config.js
var require_config = __commonJS({
  "electron/src/modules/logger/cjs/src/config.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.logFileToDone = exports2.isInit = exports2.getDefConfig = exports2.setLoggerConfig = exports2.task = exports2.config = void 0;
    var base_1 = require_base();
    var const_1 = require_const();
    var interface_1 = require_interface();
    exports2.config = {};
    exports2.task = {
      id: null,
      interval: 0
    };
    var init = false;
    function setLoggerConfig(opts) {
      if (init)
        return;
      init = true;
      Object.assign(exports2.config, (0, exports2.getDefConfig)(opts));
      const minLogType = const_1.logType.findIndex((level) => level === exports2.config.level);
      exports2.config.exportType = const_1.logType.filter((v, i) => i >= minLogType);
      if (exports2.config.task.run) {
        exports2.task.interval = exports2.config.task.interval;
        exports2.task.id = setInterval(exports2.logFileToDone, exports2.config.task.interval);
      }
    }
    exports2.setLoggerConfig = setLoggerConfig;
    function getDefConfig(opts = {}) {
      const mode = (typeof opts.exportMode === "string" ? opts.exportMode : exports2.config.exportMode) || "CONSOLE";
      return {
        system: opts.system || exports2.config.system || "default",
        namespace: opts.namespace || exports2.config.namespace || "-",
        path: opts.path || exports2.config.path || "./logs",
        pattern: opts.pattern || exports2.config.pattern || "{TIME} [{LEVEL}] [{NAME}] ",
        timeFormat: opts.timeFormat || exports2.config.timeFormat || "yyyy-MM-dd hh:mm:ss",
        recordSecond: opts.recordSecond || exports2.config.recordSecond || const_1.oneDay,
        level: opts.level || exports2.config.level || const_1.logType[0],
        logDir: exports2.config.logDir || "log",
        errDir: exports2.config.errDir || "err",
        exportMode: mode,
        exportType: exports2.config.exportType || [],
        outputMode: opts.outputMode || exports2.config.outputMode || interface_1.EOutPutMode.text,
        task: {
          run: exports2.config.task?.run || opts.task?.run || false,
          interval: exports2.config.task?.interval || opts.task?.interval || 3e4
        }
      };
    }
    exports2.getDefConfig = getDefConfig;
    var isInit = () => init;
    exports2.isInit = isInit;
    function logFileToDone() {
      const now = Date.now();
      for (const [, streamInfo] of base_1.streamMap) {
        if (streamInfo.switchTs <= now) {
          if (streamInfo.errWriter)
            streamInfo.errWriter.close();
          if (streamInfo.infoWriter)
            streamInfo.infoWriter.close();
          streamInfo.errWriter = null;
          streamInfo.infoWriter = null;
        }
      }
    }
    exports2.logFileToDone = logFileToDone;
  }
});

// electron/src/modules/logger/cjs/src/utils.js
var require_utils = __commonJS({
  "electron/src/modules/logger/cjs/src/utils.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.formatDate = void 0;
    function formatDate2(rule, date = Date.now()) {
      const _date = new Date(date);
      if (!rule) {
        return _date.toLocaleString();
      }
      const rules = {
        "M+": _date.getMonth() + 1,
        "d+": _date.getDate(),
        "h+": _date.getHours(),
        "m+": _date.getMinutes(),
        "s+": _date.getSeconds(),
        "q+": Math.floor((_date.getMonth() + 3) / 3),
        "S": _date.getMilliseconds()
        // 毫秒
      };
      const regexpList = /(y+)/.exec(rule);
      if (regexpList) {
        rule = rule.replace(regexpList[0], `${_date.getFullYear()}`.substring(4 - regexpList[0].length));
      }
      for (const key in rules) {
        if (Object.hasOwn(rules, key)) {
          const _regexpList = new RegExp(`(${key})`).exec(rule);
          if (_regexpList) {
            rule = rule.replace(_regexpList[0], _regexpList[0].length === 1 ? `${rules[key]}` : `00${rules[key]}`.substring(`${rules[key]}`.length));
          }
        }
      }
      return rule;
    }
    exports2.formatDate = formatDate2;
  }
});

// electron/src/modules/logger/cjs/src/base.js
var require_base = __commonJS({
  "electron/src/modules/logger/cjs/src/base.js"(exports2) {
    "use strict";
    var __importDefault = exports2 && exports2.__importDefault || function(mod) {
      return mod && mod.__esModule ? mod : { default: mod };
    };
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.Base = exports2.streamMap = void 0;
    var fs_1 = __importDefault(require("node:fs"));
    var path_1 = require("node:path");
    var util_1 = __importDefault(require("node:util"));
    var config_1 = require_config();
    var const_1 = require_const();
    var interface_1 = require_interface();
    var utils_1 = require_utils();
    exports2.streamMap = /* @__PURE__ */ new Map();
    var Base = class {
      namespace = "";
      config;
      closing = false;
      constructor(namespace, opts) {
        this.config = (0, config_1.getDefConfig)({ ...opts || {}, namespace });
        this.namespace = this.config.namespace;
        if (opts?.pathName) {
          this.config.pathName = opts.pathName;
        }
      }
      log(type, msg, opts) {
        if (!(0, config_1.isInit)()) {
          throw new Error("\u65E5\u5FD7\u672A\u521D\u59CB\u5316\uFF0C\u8BF7\u5148\u4F7F\u7528 setLoggerConfig \u521D\u59CB\u5316\u65E5\u5FD7\u914D\u7F6E");
        }
        if (this.config.exportType.includes(type)) {
          const isErrType = const_1.errType.includes(type);
          let log2;
          let stream;
          if (this.closing || interface_1.EExportModel[this.config.exportMode] !== interface_1.EExportModel.FILE) {
            log2 = isErrType ? console.error : console.log;
          }
          if (!this.closing && interface_1.EExportModel[this.config.exportMode] > interface_1.EExportModel.CONSOLE) {
            const _stream = this.getStream(isErrType);
            if (_stream) {
              stream = _stream;
            }
          }
          let writeHandle;
          switch (this.config.outputMode) {
            case "json":
              writeHandle = this.json.bind(this);
              break;
            default:
              writeHandle = this.text.bind(this);
          }
          if (log2) {
            log2(writeHandle(type, true, msg, opts));
          }
          if (stream) {
            stream.write(`${writeHandle(type, false, msg, opts)}
`);
          }
        }
        return this;
      }
      getStream(isErrType) {
        const streamInfo = exports2.streamMap.get(this.config.pathName || "default") || {};
        let stream = isErrType ? streamInfo.errWriter : streamInfo.infoWriter;
        if (!streamInfo.switchTs || streamInfo.switchTs <= Date.now()) {
          streamInfo.switchTs = Date.now() + this.config.recordSecond * 1e3;
          if (stream) {
            stream.end();
            stream.close();
          }
          stream = null;
        }
        if (!stream) {
          const _streamInfo = this.createStream(isErrType);
          if (!_streamInfo)
            return false;
          if (isErrType) {
            streamInfo.errWriter = _streamInfo.stream;
            streamInfo.errCloseing = _streamInfo.closeing;
          } else {
            streamInfo.infoWriter = _streamInfo.stream;
            streamInfo.logCloseing = _streamInfo.closeing;
          }
          stream = _streamInfo.stream;
          exports2.streamMap.set(this.config.pathName || "default", streamInfo);
        }
        return stream;
      }
      createStream(isErrType) {
        const path = (0, path_1.join)(this.config.path, this.config.pathName || "", isErrType ? this.config.errDir : this.config.logDir);
        const stream = this.createLogStream(path);
        if (!stream) {
          return false;
        }
        const closeing = new Promise((resolve) => {
          stream.once("close", () => {
            this.tmpToLog(stream);
            resolve();
          });
        });
        return { stream, closeing };
      }
      createLogStream(path) {
        try {
          if (!path) {
            return false;
          }
          const file = (0, path_1.join)(path, `${(0, utils_1.formatDate)("yyyy-MM-dd_hh_mm_ss")}.tmp`);
          fs_1.default.mkdirSync(path, { recursive: true });
          const stream = fs_1.default.createWriteStream(file, { flags: "a" });
          stream.on("error", (e) => {
            console.log(`${this.namespace} \u65E5\u5FD7\u6587\u4EF6\u6D41\u51FA\u9519: `, e);
          });
          return stream;
        } catch (e) {
          console.log(`${this.namespace} \u521B\u5EFA\u65E5\u5FD7\u6587\u4EF6\u6D41\u5931\u8D25\uFF01`, e);
        }
        return false;
      }
      json(level, useColor = true, msg, opts) {
        return JSON.stringify({
          system: this.config.system,
          namespace: this.namespace,
          time: (0, utils_1.formatDate)(this.config.timeFormat),
          level: useColor ? this.formatColor(level, level) : level,
          content: util_1.default.format(msg, ...opts)
        });
      }
      text(level, useColor = true, msg, opts) {
        return this.config.pattern.replace("{TIME}", (0, utils_1.formatDate)(this.config.timeFormat)).replace("{LEVEL}", useColor ? this.formatColor(level, level) : level).replace("{NAME}", this.namespace).replace(/\s\[\]/g, "") + util_1.default.format(msg, ...opts);
      }
      formatColor(type, str) {
        let color;
        switch (type) {
          case interface_1.LOG_TYPE.DEBUG:
            return str;
          case interface_1.LOG_TYPE.INFO:
            color = 32;
            break;
          case interface_1.LOG_TYPE.ERROR:
          case interface_1.LOG_TYPE.FATAL:
            color = 31;
            break;
          case interface_1.LOG_TYPE.WARN:
            color = 33;
            break;
          default:
        }
        return `\x1B[${color}m${str}\x1B[39m`;
      }
      tmpToLog(stream) {
        try {
          const path = stream.path.toString();
          const parseInfo = (0, path_1.parse)(path);
          if (fs_1.default.existsSync(path)) {
            fs_1.default.renameSync(path, (0, path_1.join)(parseInfo.dir, `${parseInfo.name}.log`));
          }
        } catch (e) {
        }
      }
    };
    exports2.Base = Base;
  }
});

// electron/src/modules/logger/cjs/src/logger.js
var require_logger = __commonJS({
  "electron/src/modules/logger/cjs/src/logger.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.Logger = exports2.instances = void 0;
    var base_1 = require_base();
    var interface_1 = require_interface();
    exports2.instances = /* @__PURE__ */ new Map();
    var Logger2 = class extends base_1.Base {
      constructor(namespace, opts) {
        super(namespace, opts);
        const logger = exports2.instances.get(this.namespace);
        if (logger) {
          return logger;
        }
        exports2.instances.set(this.namespace, this);
      }
      debug(message, ...opts) {
        return this.log(interface_1.LOG_TYPE.DEBUG, message, opts);
      }
      error(message, ...opts) {
        return this.log(interface_1.LOG_TYPE.ERROR, message, opts);
      }
      info(message, ...opts) {
        return this.log(interface_1.LOG_TYPE.INFO, message, opts);
      }
      warn(message, ...opts) {
        return this.log(interface_1.LOG_TYPE.WARN, message, opts);
      }
      fatal(message, ...opts) {
        return this.log(interface_1.LOG_TYPE.FATAL, message, opts);
      }
    };
    exports2.Logger = Logger2;
  }
});

// electron/src/modules/logger/cjs/index.js
var require_cjs = __commonJS({
  "electron/src/modules/logger/cjs/index.js"(exports2) {
    "use strict";
    Object.defineProperty(exports2, "__esModule", { value: true });
    exports2.closeAllLogger = exports2.Logger = exports2.setLoggerConfig = void 0;
    var base_1 = require_base();
    var config_1 = require_config();
    var config_2 = require_config();
    Object.defineProperty(exports2, "setLoggerConfig", { enumerable: true, get() {
      return config_2.setLoggerConfig;
    } });
    var logger_1 = require_logger();
    Object.defineProperty(exports2, "Logger", { enumerable: true, get() {
      return logger_1.Logger;
    } });
    async function closeAllLogger() {
      if (config_1.task.id)
        clearInterval(config_1.task.id);
      for (const [, ins] of base_1.streamMap) {
        try {
          if (ins.errWriter) {
            ins.errWriter.end();
            ins.errWriter.close();
            await ins.errCloseing;
          }
          if (ins.infoWriter) {
            ins.infoWriter.end();
            ins.infoWriter.close();
            await ins.logCloseing;
          }
        } catch {
        }
      }
    }
    exports2.closeAllLogger = closeAllLogger;
  }
});

// electron/src/modules/exiftool/index.ts
var exiftool_exports = {};
__export(exiftool_exports, {
  ExifTool: () => ExifTool
});
module.exports = __toCommonJS(exiftool_exports);
var import_node_buffer = require("node:buffer");
var import_node_child_process = require("node:child_process");
var import_node_fs = __toESM(require("node:fs"), 1);
var import_logger = __toESM(require_cjs(), 1);

// electron/src/path.ts
var import_node_os = __toESM(require("node:os"), 1);
var import_node_path = require("node:path");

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

// electron/src/utils/date.ts
function formatDate(rule, date = Date.now()) {
  const _date = new Date(date);
  if (!rule) {
    return _date.toLocaleString();
  }
  const rules = {
    "M+": _date.getMonth() + 1,
    // 月份
    "d+": _date.getDate(),
    // 日
    "h+": _date.getHours(),
    // 小时
    "m+": _date.getMinutes(),
    // 分
    "s+": _date.getSeconds(),
    // 秒
    "q+": Math.floor((_date.getMonth() + 3) / 3),
    // 季度
    "S": _date.getMilliseconds()
    // 毫秒
  };
  const regexpList = /(y+)/.exec(rule);
  if (regexpList) {
    rule = rule.replace(regexpList[0], `${_date.getFullYear()}`.substring(4 - regexpList[0].length));
  }
  for (const key in rules) {
    if (Object.hasOwn(rules, key)) {
      const _regexpList = new RegExp(`(${key})`).exec(rule);
      if (_regexpList) {
        rule = rule.replace(
          _regexpList[0],
          _regexpList[0].length === 1 ? `${rules[key]}` : `00${rules[key]}`.substring(`${rules[key]}`.length)
        );
      }
    }
  }
  return rule;
}

// electron/src/path.ts
var import_electron = require("electron");
var import_meta = {};
var env = import_meta.env;
var isDev = env.DEV;
var appPath = import_electron.app.getAppPath();
var userDataPath = tryCatch(() => import_electron.app.getPath("userData"), appPath);
var desktopPath = tryCatch(() => import_electron.app.getPath("desktop"), userDataPath);
var paths = {
  preload: (0, import_node_path.join)(isDev ? env.VITE_DIST_ELECTRON : import_electron.app.getAppPath(), "preload/index.js"),
  web: (0, import_node_path.join)(isDev ? env.VITE_WEB : import_electron.app.getAppPath(), "web"),
  public: env.VITE_PUBLIC,
  logger: (0, import_node_path.join)(userDataPath, "logs"),
  logo: "",
  exiftool: (0, import_node_path.join)(isDev ? env.VITE_DIST_ELECTRON : import_electron.app.getAppPath(), "exiftool", import_node_os.default.platform() === "win32" ? "exiftool.exe" : "exiftool")
};
paths.public = isDev ? env.VITE_PUBLIC : paths.web;
paths.logo = (0, import_node_path.join)(paths.public, "logo");
var path_default = paths;

// electron/src/modules/exiftool/index.ts
var import_exif_parser = __toESM(require("exif-parser"), 1);
var log = new import_logger.Logger("ExifTool");
var ExifTool = class {
  hasExiftool = false;
  exifBuf;
  path;
  constructor(path) {
    this.path = path;
    this.hasExiftool = import_node_fs.default.existsSync(path_default.exiftool);
    this.init();
  }
  init() {
    const buffer = import_node_buffer.Buffer.alloc(1024 * 1024);
    const openImg = import_node_fs.default.openSync(this.path, "r");
    import_node_fs.default.readSync(openImg, buffer, 0, buffer.length, 0);
    import_node_fs.default.closeSync(openImg);
    this.exifBuf = buffer;
  }
  parse() {
    let parseRes;
    if (this.hasExiftool) {
      parseRes = tryCatch(
        this.exiftoolParse.bind(this),
        null,
        (e) => log.error("\u4F7F\u7528ExifTool\u83B7\u53D6\u56FE\u7247 %s \u76F8\u673A\u53C2\u6570\u5931\u8D25", this.path, e)
      );
    }
    if (!parseRes) {
      parseRes = tryCatch(
        this.exifparserParse.bind(this),
        null,
        (e) => log.error("\u4F7F\u7528ExifParser\u83B7\u53D6\u56FE\u7247 %s \u76F8\u673A\u53C2\u6570\u5931\u8D25", this.path, e)
      );
    }
    if (parseRes && Object.values(parseRes).every((i) => i === "" || i === 0)) {
      return null;
    }
    return parseRes;
  }
  exiftoolParse() {
    const res = (0, import_node_child_process.execSync)(`"${path_default.exiftool}" "${this.path}"`);
    const text = res.toString();
    const strList = text.split("\n");
    const kvList = strList.map((i) => {
      const arr = i.split(":");
      return [arr.shift().trim(), arr.join(":").trim()];
    });
    const record = kvList.reduce((o, [k, v]) => {
      const key = k.replace(/[\s/]/g, "");
      if (key) o[key] = v;
      return o;
    }, {});
    return this.formatExiftoolParseInfo(record);
  }
  formatExiftoolParseInfo(record) {
    const FNumber = Number.isNaN(+record.FNumber) ? "" : `${+record.FNumber}`;
    const exif = {
      Make: record.Make || "",
      Model: record.CameraModelName || "",
      LensMake: record.LensMake || "",
      LensModel: record.LensModel || "",
      FNumber: FNumber || "",
      ISO: record.ISO || "",
      FocalLength: record.FocalLength?.split(".")[0] || "",
      FocalLengthIn35mmFormat: record.FocalLengthIn35mmFormat?.split(" ")[0] || record.FocalLength?.split(".")[0] || "",
      ExposureTime: record.ExposureTime || "",
      DateTimeOriginal: record.DateTimeOriginal || "",
      ExposureCompensation: record.ExposureCompensation || "",
      WhiteBalance: record.WhiteBalance || "",
      ExposureProgram: record.ExposureProgram || "",
      MeteringMode: record.MeteringMode || ""
    };
    if (exif.ExposureTime.includes("undef")) {
      exif.ExposureTime = "";
    }
    if (exif.ExposureProgram) {
      if (exif.ExposureProgram === "Not Defined") {
        exif.ExposureProgram = "Auto";
      } else {
        exif.ExposureProgram = exif.ExposureProgram[0].toUpperCase();
      }
    }
    if (exif.DateTimeOriginal) {
      const [date, hour] = exif.DateTimeOriginal.split(" ");
      if (date && hour) {
        const [time] = hour.split(/[+-.]/);
        const d = /* @__PURE__ */ new Date(`${date.replaceAll(":", "/")} ${time}`);
        if (Number.isNaN(d.getTime())) {
          exif.DateTimeOriginal = "";
        } else {
          exif.DateTimeOriginal = formatDate("yyyy/MM/dd hh:mm:ss", d);
        }
      }
    }
    if (exif.WhiteBalance) {
      if (exif.WhiteBalance.includes("Auto")) {
        exif.WhiteBalance = "Auto";
      } else if (exif.WhiteBalance === "Manual") {
        exif.WhiteBalance = "\u624B\u52A8";
      }
    }
    if (exif.MeteringMode) {
      switch (exif.MeteringMode.toLowerCase()) {
        case "evaluative":
        case "multi-segment":
        case "multi-zone":
          exif.MeteringMode = "\u8BC4\u4EF7\u6D4B\u5149";
          break;
        case "spot":
          exif.MeteringMode = "\u70B9\u6D4B\u5149";
          break;
        case "partial":
          exif.MeteringMode = "\u5C40\u90E8\u6D4B\u5149";
          break;
        case "average":
          exif.MeteringMode = "\u5E73\u5747\u6D4B\u5149";
          break;
        case "center-weighted":
          exif.MeteringMode = "\u4E2D\u592E\u91CD\u70B9\u6D4B\u5149";
          break;
        case "highlight-weighted ":
          exif.MeteringMode = "\u6591\u9A6C\u6D4B\u5149";
          break;
        default:
          exif.MeteringMode = "";
          break;
      }
    }
    return exif;
  }
  exifparserParse() {
    const info = import_exif_parser.default.create(this.exifBuf).parse();
    const record = info?.tags;
    return this.formatExifParserInfo(record);
  }
  formatExifParserInfo(record) {
    const exif = {
      Make: record.Make || "",
      Model: record.Model || "",
      LensMake: record.LensMake || "",
      LensModel: record.LensModel || "",
      FNumber: `${record.FNumber || ""}`,
      ISO: `${record.ISO || ""}`,
      FocalLength: `${record.FocalLength || ""}`,
      FocalLengthIn35mmFormat: `${record.FocalLengthIn35mmFormat || record.FocalLength || ""}`,
      ExposureTime: record.ExposureTime || "",
      DateTimeOriginal: record.DateTimeOriginal || "",
      ExposureCompensation: `${record.ExposureCompensation || ""}`,
      WhiteBalance: record.WhiteBalance || "",
      ExposureProgram: record.ExposureProgram || "",
      MeteringMode: ""
    };
    if (exif.ExposureTime && !Number.isNaN(+exif.ExposureTime) && +exif.ExposureTime < 1) {
      exif.ExposureTime = `1/${Math.round(1 / +exif.ExposureTime)}`;
    }
    if (exif.ExposureProgram) {
      switch (+exif.ExposureProgram) {
        case 0:
          exif.ExposureProgram = "Auto";
          break;
        case 1:
          exif.ExposureProgram = "M";
          break;
        case 2:
          exif.ExposureProgram = "P";
          break;
        case 3:
          exif.ExposureProgram = "A";
          break;
        case 4:
          exif.ExposureProgram = "S";
          break;
        default:
          break;
      }
    }
    if (exif.DateTimeOriginal) {
      let time = +exif.DateTimeOriginal;
      if (record.undefined) {
        const [hour] = record.undefined.split(":");
        time += -hour * 3600;
      }
      exif.DateTimeOriginal = formatDate("yyyy/MM/dd hh:mm:ss", time * 1e3);
    }
    if (exif.WhiteBalance) {
      switch (+exif.WhiteBalance) {
        case 0:
          exif.WhiteBalance = "Auto";
          break;
        case 1:
          exif.WhiteBalance = "\u624B\u52A8";
          break;
        default:
          break;
      }
    }
    return exif;
  }
};
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  ExifTool
});
