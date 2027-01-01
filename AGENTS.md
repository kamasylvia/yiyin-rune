# AGENTS.md — yiyin-rune

仓库级补充。全局 `~/.dsh/AGENTS.md` 优先；本文件只放本仓发布/维护规则。

## 发布（Rune 桌面版）

- 版本源：`crates/yiyin-app/Cargo.toml`（`version`）；tag 用 `v<version>`。
- 发布前：更新 `README.md`、`CHANGELOG.md`、相关 GitHub issues；确认 `git status` 只有本次发布相关改动。
- 产物命名：`Yiyin-Rune-v<version>-macos-arm64.dmg`、`Yiyin-Rune-v<version>-windows-x64.exe`。
- 平台规则：macOS 只发布 `.dmg`；Windows 只发布 `.exe`（不发 msi/zip 除非明确要求）。
- 打包资源：字体在 `assets/fonts/`、品牌 Logo 在 `assets/logos/`、应用图标在 `assets/icons/`；应用打包后需放在资源根的 `assets/fonts/`、`assets/logos/` 下。
- 发布渠道：同一版本同时发布到 GitHub Release（`kamasylvia/yiyin-rune`）和夸克网盘。夸克上传只走本机 `quarkclouddrive` CLI（禁止 GitHub Actions）；上传前确认目标为本仓专用目录 FID（`~1O2zy2ZhLQIwfyK3lSRGARo0r3zuV9aX3QVeGIYRlYLBVbRBnSZQsIH15SjB8Cx0XblbrReRoKkih9_NVOQ2DqI|LlRTNBa2ToQ`，`GitHub Release/yiyin-rune`），不要用根目录/他仓目录。
- 发布后：`gh release view` 核对资产；`quarkclouddrive browse --parent-fid <FID>` 核对文件名/大小；回写 issue/ledger。

## 代码/验证

- 仓库为纯 Rust 项目：生产代码在 `crates/`（`yiyin-app` 为独立 workspace），运行时资源在 `assets/`；不要重新引入 Electron/Node 前端代码。
- 构建：`CARGO_TARGET_DIR=/Users/kamasylvia/Library/Caches/yiyin-app-target /Volumes/UNITEK/.cargo/bin/cargo ... --manifest-path crates/yiyin-app/Cargo.toml`。
- 禁止 `unwrap/expect/panic` 与 `allow_attributes_without_reason`。
