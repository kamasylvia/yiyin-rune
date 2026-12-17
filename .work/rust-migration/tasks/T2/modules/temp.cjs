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

// common/utils/temp.ts
var temp_exports = {};
__export(temp_exports, {
  matchAnyStrFields: () => matchAnyStrFields,
  matchFields: () => matchFields
});
module.exports = __toCommonJS(temp_exports);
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
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  matchAnyStrFields,
  matchFields
});
