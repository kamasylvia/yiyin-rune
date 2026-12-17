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

// .work/rust-migration/p1/normalize-entry.ts
var normalize_entry_exports = {};
__export(normalize_entry_exports, {
  normalizeConfig: () => normalizeConfig
});
module.exports = __toCommonJS(normalize_entry_exports);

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

// .work/rust-migration/p1/normalize-entry.ts
function normalizeConfig(origin, model) {
  return normalize(origin, model);
}
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  normalizeConfig
});
