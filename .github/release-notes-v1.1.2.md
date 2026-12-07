# BongoCat v1.1.2

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.1.2.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.2/BongoCat.Setup.1.1.2.exe) | 推荐，单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.1.2-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.2/BongoCat-v1.1.2-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.1.2-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.2/BongoCat-v1.1.2-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.1.2-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.2/BongoCat-v1.1.2-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.1.2/SHA256SUMS.txt) | SHA-256 校验值 |

## 安全与稳定性更新

- 模型清单中的纹理和 MOC3 路径现在被限制在所选模型目录内，拒绝目录逃逸、绝对路径、盘符相对路径和 UNC 路径。
- 模型、清单、PNG、纹理与按键图层增加文件大小、数量、尺寸、像素总量和解码内存上限。
- 模型导入改为暂存提交与失败回滚；导入失败不会破坏原有自定义模型，转换期间也不能重复发起导入。
- 更新检查不再信任镜像返回的任意下载 URL；版本号会严格校验，下载地址固定重新构造为官方 GitHub Release 地址。
- 升级 `serde_json` 以修复不可信模型 JSON 可能触发栈溢出的拒绝服务问题。
- 更新 `pin-project-lite`，移除 yanked 依赖版本。
- 新增 RustSec 审计 CI、依赖例外清单、GitHub Actions 提交 SHA 固定、构建 provenance 和 Anyinstaller 组件哈希固定。
- 打字统计默认关闭；开启后临时焦点文本缓冲会尽可能清零，并跳过密码控件。

## 说明

Windows 安装器当前为未签名构建，Windows SmartScreen 可能显示安全提示。正式 Authenticode 签名、macOS Developer ID 公证需要维护者证书与 CI 密钥。

请从本页下载，并使用 `SHA256SUMS.txt` 校验文件。安全策略与已知上游传递依赖例外见仓库中的 `SECURITY.md`。
