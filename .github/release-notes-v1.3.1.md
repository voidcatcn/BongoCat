# BongoCat v1.3.1

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.3.1.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.1/BongoCat.Setup.1.3.1.exe) | 推荐，Anyinstaller 单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.3.1-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.1/BongoCat-v1.3.1-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.3.1-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.1/BongoCat-v1.3.1-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.3.1-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.1/BongoCat-v1.3.1-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.1/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

### 新 Rune 运行时

- 升级 Rune 到 `ef8aafd3d218935f9fcfbe1bb697804f3c95f39a`，改用原生 DX12、Metal 与 Vulkan 渲染后端。
- 启用 `native-surface`、`desktop-shell`、`dx12-backend`、`x11` 等新特性，保持原生 surface、系统托盘、透明窗口和跨平台行为。
- 移除 wgpu、winit、naga、accesskit、parley 等旧补丁依赖，锁文件依赖数量由约 529 个减少到 309 个。
- 适配统一后的 `on_press`、builder 风格 `WindowOptions`、`ColorInfo` 与 `AppSpec` 接口。

### 稳定性与安全

- 适配 `zip 9`、`windows 0.101`、`BSTR` 和 Rust 1.101.0 的 API 变化。
- 升级 `zbus` 到 5.19.2，消除 `RUSTSEC-2026-0724`。
- 修复 Linux 严格 Clippy 下的平台条件编译问题。
- 新增 Pull Request CI，覆盖格式检查、严格 Clippy 与全量测试。
- 修复 Renovate 自动合并流程，改为等待 `Dependency audit` 与 `test` 两项检查通过后再合并。

v1.3.0 的动作 API、设置界面重设计和设计系统均继续保留。

Windows 安装器为未签名版本，Windows SmartScreen 可能显示安全提示。
