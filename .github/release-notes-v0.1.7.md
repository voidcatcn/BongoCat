# BongoCat v0.1.7

本次 Release 增加打字统计，并进一步收紧便携模式行为。

## 打字统计

- 设置页“系统”分区新增本次运行与累计输入字数。
- 普通输入按字符键计数，不按字节计数。
- Windows 下检测中文、日文、韩文 IME，开启 IME 时不再把拼音按键逐个计数。
- IME 组合串和最终提交串用于统计中文等字符。
- 仅保存字符数量，不保存任何输入内容。
- 统计每 5 秒持久化，退出时强制保存。

## 便携模式

- 便携模式启动时强制关闭并注销开机自启。
- 便携模式下设置页禁用自启开关，托盘隐藏自启入口。
- 旧配置或上一代迁移数据也无法绕过该限制。

## CI 与安装器

- Windows Release 继续使用 `rust-lld` 构建。
- Anyinstaller 组件改为固定下载官方 Release，并校验官方 SHA-256。
- Windows job 自动生成 `BongoCat.Setup.0.1.7.exe`，随 Release 自动上传。

## Release 资产

- `BongoCat-v0.1.7-windows-x86_64.exe`
- `BongoCat-v0.1.7-windows-x86_64-portable.zip`
- `BongoCat-v0.1.7-macos-universal.zip`
- `BongoCat-v0.1.7-linux-x86_64.tar.gz`
- `BongoCat.Setup.0.1.7.exe`
- `SHA256SUMS.txt`

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
