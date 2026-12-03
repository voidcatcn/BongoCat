# BongoCat v0.1.4

这是 `v0.1.3` 之后的全新发布。既有 Release 与资产均保持原样，不做覆盖。

## 按键手修复

- 严格按上一代 BongoCat 的行为拆分手部状态：鼠标爪参数与键盘手参数完全独立。
- 待机时显示竖着的待机猫爪。
- 键盘按下时隐藏待机竖爪，显示全不透明的按键手并随按键动作。
- 键盘松开后立即恢复待机竖爪，不再使用自创的淡出或延迟保持逻辑。
- Auto 模式的键盘输入保持 standard 模型，不再错误切换到独立 keyboard 模型。
- 修复鼠标按键参数误触发键盘手的问题。

## Release 资产

- `BongoCat-v0.1.4-windows-x86_64.exe`：Windows 10/11 x64 标准版。
- `BongoCat-v0.1.4-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.4-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.4-linux-x86_64.tar.gz`：Linux x86_64 程序、桌面入口和图标。
- `SHA256SUMS.txt`：所有平台资产校验值。

安装器如需发布，另行构建上传。