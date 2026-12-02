# BongoCat v0.1.3

这是 `v0.1.2` 之后的全新发布。`v0.1.0`、`v0.1.1` 和 `v0.1.2` 的 Release 与资产均保持原样，不做覆盖。

## Issue 修复

- 移动模式改为跟随全局物理鼠标位置，拖拽不再依赖滞后的窗口拖拽增量。
- 猫咪视线按所在显示器完整范围映射，修复屏幕上半区提前触顶的问题。
- 新增 `50%–200%` 渲染精度设置；小尺寸模型默认超采样，降低锯齿。
- 猫爪动画改由实际按住侧状态驱动，连续输入时另一只手会正常回落。
- 标准模型的键盘爪参数只由左手状态控制，避免鼠标右键误触发键盘姿态。
- 新增自动更新检查：启动时检查新版本，设置页可手动检查并下载更新。
- 中国系统区域优先使用 `gh.meali.top` 镜像，失败自动回退 GitHub 直连。

## 依赖与构建

- 升级 Rune 到 `5bcecda`。
- 升级 `rfd 0.18`、`windows-registry 0.101`。
- 升级 `actions/checkout v7`、`ubuntu-26.04`、`macos-26`。

## Release 资产

- `BongoCat-v0.1.3-windows-x86_64.exe`：Windows 10/11 x64 标准版。
- `BongoCat-v0.1.3-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.3-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.3-linux-x86_64.tar.gz`：Linux x86_64 程序、桌面入口和图标。
- `SHA256SUMS.txt`：所有平台资产校验值。

安装器由维护者另行上传。