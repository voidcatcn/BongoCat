# BongoCat v0.1.1

这是 `v0.1.0` 之后的全新发布。`v0.1.0` 的 Release 与资产保持原样，不做覆盖。

## 本次更新

- 新增 Windows 便携版：程序目录存在无扩展名 `portable` 文件时，设置和自定义模型保存在程序目录。
- CPU 光栅化改为多核逐行处理，限制 Rayon 工作线程数，减少调度抖动。
- 透明按键与图标图层按 Alpha 边界裁剪，不再扫描整个画布。
- 遮罩快照共享，避免每个部件复制整张遮罩。
- 增加脏帧检测：只有输入、动画、眨眼、渐隐或设置变化时才重绘，空闲时保留上一帧。
- 本机 Release 基准：612×354 场景约从 82 ms/帧降至 29–31 ms/帧。

## Release 资产

- `BongoCat-v0.1.1-windows-x86_64.exe`：Windows 10/11 x64 标准版。
- `BongoCat-v0.1.1-windows-x86_64-portable.zip`：Windows x64 便携版，内含 `portable` 标记。
- `BongoCat-v0.1.1-macos-universal.zip`：macOS Intel + Apple Silicon 通用应用。
- `BongoCat-v0.1.1-linux-x86_64.tar.gz`：Linux x86_64 程序、桌面入口和图标。
- `SHA256SUMS.txt`：所有平台资产校验值。

安装器由维护者另行上传。

## 便携模式

将压缩包解压到有写入权限的目录并运行 `BongoCat.exe`。配置会保存为：

```text
BongoCat.exe
portable
settings.json
models\
```

删除 `portable` 文件后，程序会恢复使用系统配置目录，不会自动删除程序目录中已有的便携配置。