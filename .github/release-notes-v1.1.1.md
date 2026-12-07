# BongoCat v1.1.1

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.1.1.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.1/BongoCat.Setup.1.1.1.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.1.1-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.1/BongoCat-v1.1.1-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.1.1-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.1/BongoCat-v1.1.1-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.1.1-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.1/BongoCat-v1.1.1-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.1/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

- 修复升级或移动程序目录后，开机自启动仍指向旧路径的问题。
- 当设置中自启动为开启状态时，应用会在启动阶段自动重新注册当前可执行文件路径。
- 自启动路径检测现在兼容 Windows 正反斜杠和大小写差异。
- 启用或关闭自启动时，会安全退役旧版启动文件夹中的 `BongoCat.lnk`，避免旧版本继续抢先启动。
- 旧快捷方式会改名为 `BongoCat.lnk.disabled-<timestamp>`，不会直接删除。

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
