# BongoCat v0.1.0

使用 **Rust + Inox2D + Rune** 实现的跨平台桌面猫咪。

## 主要功能

- 上一代 standard / keyboard / gamepad 三套模型、背景与按键爪子图层。
- 键盘、鼠标和手柄全局监听与自动场景切换。
- 按键按住反馈、单键/多键叠加显示。
- 鼠标穿透、悬停渐隐、无操作隐藏、拖动与自由摆放。
- 水平/垂直翻转、鼠标 X/Y 轴反向、整体透明度与手柄死区。
- 系统托盘、设备独立开关和全局快捷键。
- 自定义 `.inp`、Live2D `.moc3` / `.model3.json` 模型导入。
- 从上一代 BongoCat 自动或手动迁移设置、位置、翻转状态和当前模型。
- 跟随系统浅色/深色主题。
- 应用图标由现有 Inox2D BongoCat 模型实时渲染为挥手姿态。`n- CPU 光栅化、遮罩和透明图层处理已做多核与边界裁剪优化。`n- 支持 `portable` 无扩展名标记文件；存在时配置与模型保存在程序目录。

## Release 资产

- `BongoCat-v0.1.0-windows-x86_64.exe`：Windows 10/11 x64 标准版。`n- `BongoCat-v0.1.0-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.0-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.0-linux-x86_64.tar.gz`：Linux x86_64 程序、桌面入口和图标。
- `SHA256SUMS.txt`：所有平台资产校验值。

安装器将单独上传。

## 说明

标准版设置保存在 `%APPDATA%\BongoCat\settings.json`（Windows）。便携版把 `settings.json` 和 `models\` 放在程序目录。上一代迁移会读取 `%LOCALAPPDATA%\BongoCat`，不会修改或删除旧数据。

随机表情、随机动作、随机音频以及其他模型库条目暂未迁移。