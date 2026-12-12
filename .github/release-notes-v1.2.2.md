# BongoCat v1.2.2

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.2.2.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.2/BongoCat.Setup.1.2.2.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.2.2-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.2/BongoCat-v1.2.2-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.2.2-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.2/BongoCat-v1.2.2-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.2.2-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.2/BongoCat-v1.2.2-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.2.2/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

- 新增导入模型管理：每次导入保存到独立模型库目录，设置页可查看、切换和删除。
- 删除模型需要二次确认；删除当前模型时自动回退到自动模式。
- 兼容旧的单槽 `models/custom.inp` 模型布局。
- 模型名称使用独立元数据保存，并限制元数据大小、拒绝符号链接条目。
- 启用 Rune 中日文分词字典，修复 Windows 缺少 `icu.dll` 数据时持续刷屏的 `ICU4X data error`。
- 补充模型库生命周期、切换和删除回归测试。

Windows 安装器为未签名版本，Windows SmartScreen 可能显示安全提示。
