# BongoCat v1.1.4

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.1.4.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.4/BongoCat.Setup.1.1.4.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.1.4-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.4/BongoCat-v1.1.4-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.1.4-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.4/BongoCat-v1.1.4-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.1.4-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.4/BongoCat-v1.1.4-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.4/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

- Windows 通过后台 Raw Input 触摸 HID 监听，全屏任意位置触摸都能驱动猫咪视线。
- 触摸监听不会拦截触摸屏下方应用的操作。
- 使用独立归一化触摸视线通道，不再经过鼠标窗口坐标换算。
- 修复第一触点 ID 为 0 时被误判为无效的问题。
- 修复误选空触点槽位 `4095,4095` 导致猫咪视线固定不动的问题。
- 设置页、滑块、按钮和移动模式拖动继续支持触摸。
- 鼠标真实移动后自动恢复鼠标视线控制。
- 修复非 Windows 平台触摸模块占位代码导致的 Linux/macOS 编译失败。

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
