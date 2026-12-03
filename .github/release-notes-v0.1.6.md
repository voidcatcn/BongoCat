# BongoCat v0.1.6

本次 Release 主要改善资源占用与适应性，并重新整理 Windows 安装包链路。

## 资源与性能

- 缓存预算改为连续自适应计算，不再使用固定挡位。
- 先从可用内存扣除 `max(512 MiB, 总内存/8)` 的系统保留量，再按剩余空间连续分配。
- 渲染帧耗时 EWMA 会连续调整缓存预算，最高额外增加 50%。
- 缓存总量硬限制为 2–18 MiB，部件与遮罩按约 2:1 拆分。
- 整画布遮罩缓冲按模型复用，避免每帧申请和释放。
- 小画布默认使用 2 个渲染线程，降低 Rayon 调度和内存带宽开销。
- 本次 Windows 发布资产复用之前通过 MSVC `link.exe` 构建的已验证产物；仓库后续构建永久改用 `rust-lld`。

## 验证

- Debug / Release 测试通过。
- Clippy 零警告。
- Windows 安装器由 Anyinstaller `voidclient + voidbackend + voidstub` 构建。

## Release 资产

- `BongoCat-v0.1.6-windows-x86_64.exe`：Windows 10/11 x64 标准版。
- `BongoCat-v0.1.6-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.6-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.6-linux-x86_64.tar.gz`：Linux x86_64 可执行文件和桌面图标。
- `BongoCat.Setup.0.1.6.exe`：Windows 单文件安装器。
- `SHA256SUMS.txt`：全部 Release 资产校验值。

Windows 安装器为未签名构建，Windows SmartScreen 可能显示安全提示。
