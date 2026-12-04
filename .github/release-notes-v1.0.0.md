# BongoCat v1.0.0 正式版

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.0.0.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.0.0/BongoCat.Setup.1.0.0.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.0.0-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.0.0/BongoCat-v1.0.0-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.0.0-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.0.0/BongoCat-v1.0.0-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.0.0-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.0.0/BongoCat-v1.0.0-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.0.0/SHA256SUMS.txt) | SHA-256 校验值 |

## 正式版重点

- 复刻上一代标准、键盘和手柄模型，支持自定义模型与上一代模型迁移。
- 完善键盘、鼠标和手柄输入响应，以及打字手、按键图层和眨眼动画。
- Windows 中文 IME 打字统计使用 UI Automation、活动组合检测和 IMM 回退，避免拼音重复计数。
- 设置页显示本次运行与累计输入字数，只保存数量，不保存输入内容。
- 便携模式强制关闭并注销开机自启。
- Anyinstaller 安装版通过 `.aip-install.toml` 固定使用 `%APPDATA%\BongoCat`，不会再误入便携模式。
- 自适应缓存、双线程渲染、脏帧跳过和局部缓存降低 CPU、内存与启动开销。
- 损坏配置自动备份，崩溃写入 `crash.log`，UI Automation 设置连接与事务超时。
- Release CI 固定 Rust 1.98.1，并强制执行格式检查、Clippy 和全量测试。

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。请从本页下载，并使用 `SHA256SUMS.txt` 校验文件喵。
