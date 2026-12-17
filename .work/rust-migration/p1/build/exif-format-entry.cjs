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

// .work/rust-migration/p1/exif-format-entry.ts
var exif_format_entry_exports = {};
__export(exif_format_entry_exports, {
  formatAll: () => formatAll,
  formatField: () => formatField
});
module.exports = __toCommonJS(exif_format_entry_exports);

// common/modules/exif-format/base.ts
var ExifBase = class {
  exif;
  constructor(exif) {
    this.exif = exif || {};
  }
  /**
   * 相机厂商
   */
  Make(v = this.exif.Make) {
    return v ? v[0] + v.slice(1).toLowerCase() : "";
  }
  /**
   * 机型 Nikon Z 30
   */
  Model(v = this.exif.Model) {
    return v ? v.toLowerCase() : "";
  }
  /**
   * 照片拍摄时间
   */
  DateTimeOriginal(v = this.exif.DateTimeOriginal) {
    return v;
  }
  /**
   * 快门速度
   */
  ExposureTime(v = this.exif.ExposureTime) {
    if (!v) {
      return "";
    }
    if (v < 1) {
      return `1/${Math.round(1 / v)}`;
    }
    return v;
  }
  /**
   * 光圈大小
   */
  FNumber(v = this.exif.FNumber) {
    return v;
  }
  /**
   * 焦距
   */
  FocalLength(v = this.exif.FocalLength) {
    return v ? Math.round(v) : "";
  }
  /**
   * 等效焦距
   */
  FocalLengthIn35mmFormat(v = this.exif.FocalLengthIn35mmFormat) {
    return v ? Math.round(v) : "";
  }
  ISO(v = this.exif.ISO) {
    return v || "";
  }
  /**
   * 档位
   */
  ExposureProgram(v = this.exif.ExposureProgram) {
    return v;
  }
  /**
   * 镜头型号
   */
  LensModel() {
    return this.exif.LensModel || "";
  }
  /**
   * 镜头厂商
   */
  LensMake() {
    return this.exif.LensMake || "";
  }
  /**
   * 曝光补偿
   */
  ExposureCompensation() {
    return this.exif.ExposureCompensation;
  }
  /**
   * 测光模式
   */
  MeteringMode() {
    return this.exif.MeteringMode;
  }
  /**
   * 闪光灯
   */
  Flash() {
    return this.exif.Flash;
  }
  /**
   * 曝光模式
   */
  ExposureMode() {
    return this.exif.ExposureMode;
  }
  /**
   * 白平衡
   */
  WhiteBalance() {
    return this.exif.WhiteBalance;
  }
};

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

// common/modules/exif-format/nikon.ts
var NikonExif = class extends ExifBase {
  Model() {
    const v = this.exif.Model.replace(this.exif.Make.toUpperCase(), "").replace(/Z/gi, "\u2124");
    const arr = v.split("_");
    if (arr.length > 1) {
      const i = arr.pop();
      if (i && !Number.isNaN(+i)) {
        return `${arr.join(" ")} ${toRoman(+i)}`;
      }
      return `${arr.join(" ")} ${i}`;
    }
    return v;
  }
};

// common/modules/exif-format/sony.ts
var SonyExif = class extends ExifBase {
  Model() {
    return this.exif.Model.replace("ILCE-", "\u03B1").toLowerCase();
  }
};

// common/modules/exif-format/index.ts
var ExifFormat = class {
  exif;
  exifIns;
  exifClassRecord = {
    NIKON: NikonExif,
    SONY: SonyExif
  };
  get _() {
    return this.exifIns;
  }
  get oriExif() {
    return this.exif;
  }
  constructor(exif) {
    this.exif = exif || {};
    this.init();
    this.insExif();
  }
  init() {
    this.exif.Make = this.exif.Make ? this.exif.Make.replace("CORPORATION", "").trim() : "";
  }
  insExif() {
    const Classes = this.exifClassRecord[this.exif.Make];
    if (Classes) {
      this.exifIns = new Classes(this.exif);
    } else {
      this.exifIns = new ExifBase(this.exif);
    }
  }
};

// .work/rust-migration/p1/exif-format-entry.ts
var FORMAT_KEYS = [
  "Make",
  "Model",
  "LensMake",
  "LensModel",
  "FNumber",
  "ISO",
  "FocalLength",
  "FocalLengthIn35mmFormat",
  "ExposureTime",
  "DateTimeOriginal",
  "ExposureCompensation",
  "WhiteBalance",
  "ExposureProgram",
  "MeteringMode"
];
function clone(value) {
  if (Array.isArray(value)) {
    return value.map((item) => clone(item));
  }
  if (value && typeof value === "object") {
    const out = {};
    for (const [key, item] of Object.entries(value)) {
      out[key] = clone(item);
    }
    return out;
  }
  return value;
}
function formatField(exif, key) {
  const copy = clone(exif);
  const exifIns = new ExifFormat(copy)._;
  return exifIns[key]?.();
}
function formatAll(exif) {
  const out = {};
  for (const key of FORMAT_KEYS) {
    out[key] = formatField(exif, key);
  }
  return out;
}
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  formatAll,
  formatField
});
