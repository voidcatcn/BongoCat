# BongoCat v0.1.8

这是 `v0.1.7` 的打字统计热修复版本。

## 修复

- 修复 Windows TSF/UWP/新版记事本中中文 IME 拼音被重复计数的问题。
- 中日韩键盘布局下不再直接累计字母按键，避免 `nihao` 被算成 5 个字。
- 优先使用 UI Automation 对比焦点文本框前后内容，只统计最终插入的 Unicode 字符。
- 检测 IME 活动组合文本，预编辑拼音不会提前计数。
- 文本变化稳定后再提交统计，进一步避免预编辑抖动。
- UI Automation 不支持的窗口继续回退到传统 IMM 组合串统计。
- 修复打字统计持久化与其他设置保存并发时可能互相覆盖的问题。

## 实测

- Windows 新版 Notepad 中文输入“你好”，累计统计准确增加 2。
- 测试 62 项通过，Clippy 零警告。

## Release 资产

- `BongoCat-v0.1.8-windows-x86_64.exe`
- `BongoCat-v0.1.8-windows-x86_64-portable.zip`
- `BongoCat-v0.1.8-macos-universal.zip`
- `BongoCat-v0.1.8-linux-x86_64.tar.gz`
- `BongoCat.Setup.0.1.8.exe`
- `SHA256SUMS.txt`

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
