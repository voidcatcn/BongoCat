# BongoCat v0.1.2

这是 `v0.1.1` 之后的全新发布。`v0.1.0` 与 `v0.1.1` 的 Release 和资产均保持原样，不做覆盖。

## 本次更新

- 猫咪缩放范围由 `50%–160%` 扩大到 `25%–300%`。
- 输入改为事件驱动唤醒：键盘、鼠标、手柄、鼠标移动和设置变化会立即通知 Rune，不再等待 `50 ms` 轮询。
- 动画不再固定限制在 `30 FPS`；输入触发的帧也会遵循用户设置的帧率上限。
- 新增真实渲染节流，帧率可在 `10–144 FPS` 之间调整，默认 `60 FPS`。
- 大尺寸模型使用受限内部渲染分辨率，避免 `300%` 缩放时延迟按面积急剧增加。
- “始终置顶”移动到设置卡片顶部，并新增快捷键 `Ctrl+Alt+T`。
- Windows 已实测桌宠窗口获得 `WS_EX_TOPMOST`，`--autostart` 时设置页保持隐藏。
- 612×354 Release 基准：普通帧约 `13.46 ms`，按键图层帧约 `13.86 ms`。

## Release 资产

- `BongoCat-v0.1.2-windows-x86_64.exe`：Windows 10/11 x64 标准版。
- `BongoCat-v0.1.2-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.2-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.2-linux-x86_64.tar.gz`：Linux x86_64 程序、桌面入口和图标。
- `SHA256SUMS.txt`：所有平台资产校验值。

安装器由维护者另行上传。