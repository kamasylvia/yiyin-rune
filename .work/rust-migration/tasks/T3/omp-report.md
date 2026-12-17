# T3 实施报告（T3r 收尾版）

## 模块清单与行数

（待补：`crates/yiyin-core/src/` 各模块行数）

## 行为规格对应实现位置

（待补：T3 行为规格 1–23 逐条对应文件与函数）

## P1 对照结果

上一轮已知：
- `temp-rs` diff 468/468 exact，fuzz 270/271（`matchFields(..., null)` 1 处差异）
- `translate-rs` diff 36/36 exact，fuzz 退出码 2（无 fresh cases）
- `util-rs` diff 261/261（错误信息按类别），fuzz 退出码 2（`Node.js v26.12.1`）
- `calc-rs` diff 226/226（float 容差 1e-9），fuzz 84/84
- `object-rs` diff 18/18 exact，fuzz 无新用例
- `common-rs` diff 472/472（错误信息按类别），fuzz 332/332
- `exif-format-rs` diff 失败（`FocalLength` 期望数字、得到字符串），fuzz 退出码 2
- `normalize-rs` diff 90/90 exact，fuzz 退出码 2

本轮结果：（待补）

## fuzz 差异表

| 单元 | 输入 | 期望 | 实际 | 原因 | 处置 |
|---|---|---|---|---|---|
| （待补） | | | | | |

## 有意偏离

（待补）

## 逐模块覆盖率

（待补）

## 验收清单实测结果

（待补）

## 没做的事

（待补）
