# BongoCat v1.3.0

## 下载

| 平台 | 推荐文件 | 说明 |
| --- | --- | --- |
| Windows 10/11 x64 | [BongoCat.Setup.1.3.0.exe](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.0/BongoCat.Setup.1.3.0.exe) | 推荐，Anyinstaller 单文件安装器 |
| Windows 10/11 x64 | [BongoCat-v1.3.0-windows-x86_64-portable.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.0/BongoCat-v1.3.0-windows-x86_64-portable.zip) | 便携版，配置保存在程序目录 |
| macOS Intel / Apple Silicon | [BongoCat-v1.3.0-macos-universal.zip](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.0/BongoCat-v1.3.0-macos-universal.zip) | Universal 应用 |
| Linux x86_64 | [BongoCat-v1.3.0-linux-x86_64.tar.gz](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.0/BongoCat-v1.3.0-linux-x86_64.tar.gz) | 可执行文件与桌面图标 |
| 全部资产 | [SHA256SUMS.txt](https://github.com/voidcatcn/BongoCat/releases/download/v1.3.0/SHA256SUMS.txt) | SHA-256 校验值 |

## 更新内容

### 猫咪动作 API

- 新增仅限本机回环访问的 HTTP JSON API：`http://127.0.0.1:47831`。
- 支持 `wave`、`look`、`paw`、`typing`、`reset` 动作，以及 50–60000 ms 的临时覆盖时长。
- 第三方应用首次连接必须经过 BongoCat 设置页手动授权；支持批准、拒绝、查看和撤销已授权应用。
- 授权令牌只返回一次，本地配置仅保存应用名与 BLAKE3 哈希；令牌不会以明文写入设置。
- 增加仅限回环监听、`Host` 校验、`Content-Type` 校验、请求头与请求体上限、并发上限和超时保护。
- 完整接口说明见 `docs/action-api.md` 与 `docs/action-api.zh-CN.md`。

### 设置界面与交互

- 重新梳理设置页视觉层级：品牌与页面标题分级、主次操作分离、减少重复标签和提示。
- 统一双主题控件状态：默认、悬停、按下、键盘焦点、禁用、成功、错误与危险操作。
- 修正主操作白字对比度，新增可访问的成功/错误语义色与等宽数字。
- 滑块与卡片内容等宽对齐，所有主要控件触控目标提升至至少 44px。
- 模型选择改为 3+2 布局，模型导入改为全宽按钮与整行说明，修复英文、日文截断与孤字换行。
- 消除设置页切换时的 Rune 默认叠影，页面切换即时完成，仅保留开关自身弹性动画。
- 修复更新检查期间缺少反馈、动态状态提示在多语言下回退英文等问题。

### 设计系统

- 新增 `DESIGN.md`，沉淀双主题颜色、排版、布局、尺寸、组件状态、命名规则与多语言约束。
- 新增 `.impeccable/design.json`，提供实时设计面板使用的 tonal ramp、阴影、动效与组件片段。
- 更新 `docs/settings-light.png` 与 `docs/settings-dark.png` 为当前界面真实离屏渲染结果。

Windows 安装器为未签名版本，Windows SmartScreen 可能显示安全提示。
