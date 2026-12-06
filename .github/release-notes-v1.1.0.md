# BongoCat v1.1.0

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.1.0.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.0/BongoCat.Setup.1.1.0.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.1.0-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.0/BongoCat-v1.1.0-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.1.0-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.0/BongoCat-v1.1.0-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.1.0-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.0/BongoCat-v1.1.0-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.0/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

- 新增 CPU、内存和 GPU 资源预算，分别以 1%–100% 控制当前可用资源使用上限。
- 内存预算直接限制自适应缓存；CPU 与 GPU 预算共同缩放像素吞吐并参与帧时间目标。
- 帧耗时 EWMA 会在超出预算时动态降低渲染分辨率，并在资源余量恢复后逐步回升。
- 猫咪最小尺寸从 25% 降至 10%，与上一代最低值对齐。
- 大小滑块改为对数映射，小尺寸区间可以更精细地调整。
- 小尺寸渲染将超采样限制为自然尺寸的 4 倍，避免窗口缩小后仍消耗完整画布像素。
- 默认预算为 100%，旧配置自动补齐默认值并保持原有策略。

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
