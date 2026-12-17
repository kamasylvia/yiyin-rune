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

// electron/src/utils/date.ts
var date_exports = {};
__export(date_exports, {
  formatDate: () => formatDate
});
module.exports = __toCommonJS(date_exports);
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
// Annotate the CommonJS export names for ESM import in node:
0 && (module.exports = {
  formatDate
});
