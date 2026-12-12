# BongoCat v1.2.1

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.2.1.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.1/BongoCat.Setup.1.2.1.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.2.1-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.1/BongoCat-v1.2.1-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.2.1-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.1/BongoCat-v1.2.1-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.2.1-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.1/BongoCat-v1.2.1-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.1/SHA256SUMS.txt) | SHA-256 校验值 |

## 安全与稳定性修复

- 修复 ZIP 条目声明大小与实际解压大小不一致可绕过总解压预算的问题。
- 增加 ZIP 源包大小限制，拒绝路径穿越、绝对路径、Windows 保留设备名、ADS 和尾部点/空格路径。
- 在 INP 外部解析器分配内存前校验节点、网格、参数、绑定、纹理段和扩展段上限。
- 增加 MOC3 计数表预检，阻止恶意 Live2D 模型触发超大预分配。
- 原始 INP 导入先验证模型结构，损坏模型不会覆盖旧模型。
- 增加 PNG、INP、MOC3、ZIP 和渲染器畸形输入回归测试。
- 佩丽卡和陈千语旧版 ZIP 包导入及实际渲染回归通过。

Windows 安装器为未签名版本，Windows SmartScreen 可能显示安全提示。
