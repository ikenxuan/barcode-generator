# Changelog

## [2.1.0](https://github.com/ikenxuan/barcode-generator/compare/v2.0.0...v2.1.0) (2026-12-31)

### 本次更新

- 桌面界面改用 Rust 和 GPUI 原生绘制，不再依赖 WebView。新版设置独立保存，首次使用时请重新确认列、样式和导出偏好。
- 在同一窗口编辑表格、调整码制和检查条码。窄窗口可在表格与设置之间切换，行内预览与导出使用同一个渲染器。
- 修复大字号下错误提示、码制按钮和颜色值被截断的问题。长编号和文件名保留首尾，悬停可看原值，双击列头边界可按可见内容调整列宽。
- 优化 CSV 读取和 PNG 导出，修正 EAN-13、EAN-8 与 UPC-A 自动补位时条码下方的校验数字。
- Windows 仅发布 Inno Setup EXE 安装程序。向导启动时跟随系统深浅色，可选仅为当前用户或为所有用户安装，并可自定义安装位置和桌面快捷方式。
- 修复 Windows 卸载时主程序仍在运行导致 `bargen.exe` 残留的问题。确认卸载后会先关闭该安装目录的实例；文件仍被占用时可重试或取消，不会提前删除卸载入口。
- 修复部分 Wayland 桌面缺少标题栏的问题，支持拖动、最小化、最大化、还原和关闭窗口。
- 修复 `sudo apt remove bargen` 后窗口仍在运行的问题。卸载会先正常关闭安装版窗口并保存偏好，超时则中止并提示重试，不影响 AppImage。
- Linux 新增 AppImage，保留 deb。发行附件附带 SHA-256 校验和。

### ♻️ 代码重构

- 用 Rust 和 GPUI 重写条码生成器，改用原生安装包 ([fd0bce7](https://github.com/ikenxuan/barcode-generator/commit/fd0bce71876de3774e30bff424d2de14075d6e85))

## [2.0.0](https://github.com/ikenxuan/barcode-generator/compare/v1.1.0...v2.0.0) (2026-10-07)

### ✨ 新功能

- 将批量条码生成迁移至桌面应用，支持表格编辑、工作表切换、实时预览和多种码制。([bb2a716](https://github.com/ikenxuan/barcode-generator/commit/bb2a716))

### ♻️ 代码重构

- 按工作流重排工具栏、状态栏和样式设置面板。([0792ff9](https://github.com/ikenxuan/barcode-generator/commit/0792ff91dc03941bfe7fad3b38f807c8dcf820af))

### 🐛 错误修复

- 修复 Linux deb 打包时文件映射的方向。([94b1e1a](https://github.com/ikenxuan/barcode-generator/commit/94b1e1a))

### 📦 构建

- 为 Linux deb 添加 AppStream 中文元数据。([1fe5efc](https://github.com/ikenxuan/barcode-generator/commit/1fe5efc))

## [1.1.0](https://github.com/ikenxuan/barcode-generator/compare/v1.0.2...v1.1.0) (2024-08-30)


### Features

* 支持自定义输入和输出列 ([a17c96a](https://github.com/ikenxuan/barcode-generator/commit/a17c96a7f4a01f5e7ab54c86e3c4d6cdcd4d84b6))


### Bug Fixes

* workflows ([8305bad](https://github.com/ikenxuan/barcode-generator/commit/8305bad9af7cfb4c0f25e537e0a56c8ef63119aa))

## [1.0.2](https://github.com/ikenxuan/barcode-generator/compare/v1.0.1...v1.0.2) (2024-08-21)


### Bug Fixes

* workflows ([8305bad](https://github.com/ikenxuan/barcode-generator/commit/8305bad9af7cfb4c0f25e537e0a56c8ef63119aa))
* workflows ([88189b9](https://github.com/ikenxuan/barcode-generator/commit/88189b9defdc6f5da807056ae658ca1689653a24))

## [1.0.1](https://github.com/ikenxuan/barcode-generator/compare/v1.0.0...v1.0.1) (2024-08-21)


### Bug Fixes

* workflows ([88189b9](https://github.com/ikenxuan/barcode-generator/commit/88189b9defdc6f5da807056ae658ca1689653a24))

## 1.0.0 (2024-08-21)


### Features

* Create LICENSE ([c603388](https://github.com/ikenxuan/barcode-generator/commit/c603388e03c6794d7c038b3041b36705c5ea3965))
