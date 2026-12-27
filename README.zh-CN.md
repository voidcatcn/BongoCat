# BongoCat

[English](README.md) | 简体中文

<p align="center">
  <img src="assets/icons/bongocat-wave-128.png" width="112" alt="BongoCat 挥手图标">
</p>

<p align="center">
  <strong>一只会在你敲键盘时打字、会盯着鼠标移动、会回应手柄操作的小桌宠。</strong>
</p>

<p align="center">
  它不是循环播放的 GIF，而是用 Rust、Inox2D 与 Rune 打造的原生桌面应用，支持 Windows、macOS 和 Linux。
</p>

<p align="center">
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><img src="https://img.shields.io/github/v/release/voidcatcn/BongoCat?style=flat-square&label=release" alt="最新版本"></a>
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><img src="https://img.shields.io/github/downloads/voidcatcn/BongoCat/total?style=flat-square&label=downloads" alt="下载量"></a>
  <a href="https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml"><img src="https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml/badge.svg" alt="Release 工作流"></a>
  <a href="https://github.com/voidcatcn/BongoCat/blob/main/LICENSE"><img src="https://img.shields.io/github/license/voidcatcn/BongoCat?style=flat-square" alt="许可证"></a>
</p>

<p align="center">
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><strong>下载 BongoCat →</strong></a>
  &nbsp;·&nbsp;
  <a href="#功能"><strong>浏览功能</strong></a>
  &nbsp;·&nbsp;
  <a href="docs/action-api.zh-CN.md"><strong>动作 API 文档</strong></a>
</p>

<p align="center">
  <img src="docs/preview.png" width="612" alt="BongoCat 在键盘旁打字的桌面预览">
</p>

<p align="center">
  <a href="#下载">下载</a> ·
  <a href="#为什么选择-bongocat">为什么选择</a> ·
  <a href="#功能">功能</a> ·
  <a href="#动作-api">动作 API</a> ·
  <a href="#便携模式">便携模式</a> ·
  <a href="#从上一代迁移">迁移</a> ·
  <a href="#运行">构建</a>
</p>

## 下载

请前往 [GitHub Releases](https://github.com/voidcatcn/BongoCat/releases/latest) 获取最新版本。预编译发行版无需安装 Rust 或其他构建工具。

| 平台 | 推荐下载 | 其他版本 |
|---|---|---|
| Windows 10/11 x64 | `BongoCat.Setup.<版本>.exe`（Anyinstaller 安装版） | `BongoCat-v<版本>-windows-x86_64-portable.zip` |
| macOS 12+ | `BongoCat-v<版本>-macos-universal.zip` | Apple Silicon 与 Intel 通用应用包 |
| Linux x86_64 | `BongoCat-v<版本>-linux-x86_64.tar.gz` | 可执行文件与桌面图标 |
| 每个版本 | `SHA256SUMS.txt` | 所有发行文件的校验值 |

> Windows 与 macOS 版本暂未使用商业代码签名，SmartScreen 或 Gatekeeper 可能弹出确认提示。下载后请先与 `SHA256SUMS.txt` 核对校验值，再继续使用。

## 为什么选择 BongoCat

BongoCat 不是一张透明贴图，也不是循环动画。它会真正监听你正在使用的设备，让桌面上多一个会回应你的小家伙。

- **它是真的在回应你。** 每一次按键、点击和手柄摇杆移动都会实时传到猫咪身上，并还原上一代的标准、键盘、手柄三套场景与按键猫爪图层。
- **它会自己退到合适的距离。** 鼠标穿透、悬停淡出、待机隐藏、始终置顶和移动模式，让猫咪融进桌面，而不是挡住你的工作。
- **它可以变成你的样子。** 10%–300% 大小、水平 / 垂直翻转、导入 `.inp` 与上一代 Live2D 模型、管理模型库，还能迁移上一代 BongoCat 的设置。
- **轻量是设计出来的。** 事件驱动渲染、自适应缓存、只加载当前场景资源，以及 CPU / 内存 / GPU 预算，把后台占用压到更低。
- **它适应你的设备。** Windows、macOS、Linux、触屏操作、系统浅色 / 深色主题，以及 English、简体中文、繁體中文、日本語、한국어 界面。
- **可以自动化，但不开放你的桌面。** 仅限本机回环访问的动作 API 需要逐个应用手动授权，让可信工具控制挥手、打字、视线和重置，而不会暴露其他桌面能力。
- **数据默认留在本机。** 不需要账号，也没有统计埋点。设置和模型保存在你的电脑上，打字统计默认关闭且只记录数量。

## 安静、顺手，也不抢戏

设置窗口跟随系统浅色 / 深色主题，只保留四个清晰分区：外观与模型、交互行为、输入设备、系统维护。控件拥有完整的悬停、按下、焦点、禁用、成功和错误状态，触控目标更大，并且只构建当前打开的分区。

<p align="center">
  <img src="docs/settings-light.png" width="48%" alt="BongoCat 浅色模式设置界面">
  <img src="docs/settings-dark.png" width="48%" alt="BongoCat 深色模式设置界面">
</p>

<p align="center">
  <sub>界面会根据所选语言与系统外观自动切换。</sub>
</p>

## v1.3.0 新内容

- **动作 API** — 通过手动授权的本机工具，可以在 `http://127.0.0.1:47831` 触发 `wave`、`look`、`paw`、`typing` 和 `reset` 动作。[查看完整文档 →](docs/action-api.zh-CN.md)
- **设置界面精修** — 更清晰的层级、更可靠的可访问性对比度、等宽数字、全宽滑块、3+2 模型选择器、全宽导入按钮，以及无残影的即时页面切换。
- **设计系统** — 界面规则沉淀在 [DESIGN.md](DESIGN.md)，设计变量与组件片段可在 [.impeccable/design.json](.impeccable/design.json) 查看。

[查看 v1.3.0 发行说明 →](https://github.com/voidcatcn/BongoCat/releases/tag/v1.3.0)

## 功能

### 猫咪本体

- 还原上一代 BongoCat 的标准、键盘、手柄三套场景、原始背景与猫爪布局。
- 支持自然眨眼，并由弹簧动画平滑驱动按键、鼠标与手柄反馈。
- 猫身与桌沿保持正确遮挡关系，鼠标上的猫爪和桌面设备维持在正确的前后层级。
- 全局监听键盘、鼠标和手柄，并自动切换到对应场景。
- 按住按键时显示上一代的 `left-keys` / `right-keys` 猫爪图层；默认每只手显示最近按下的按键，也可按按下顺序叠加显示全部按键。
- 场景可锁定为自动、标准、键盘、手柄或任意已导入模型。
- 键盘、鼠标、手柄可独立启停；关闭某类输入后会立即清理其按住状态。
- 支持手柄死区、按键、扳机、摇杆与高亮反馈。

### 桌面原生体验

- 透明、无边框窗口，可选始终置顶；关闭移动模式时自动启用鼠标穿透。
- 开启移动模式后关闭鼠标穿透，可用鼠标、触控笔或手指拖动猫咪，位置自动保存。
- 支持悬停淡出、延迟与渐变时长；无操作时可自动隐藏，键鼠或手柄活动会立即唤醒。
- 猫咪视线按所在显示器全屏映射，不再局限于猫咪窗口内部。
- 支持水平 / 垂直翻转、鼠标 X/Y 轴反向、整体不透明度与渐隐时长。
- 设置控件与滑块针对触屏优化；Windows 下通过后台 Raw Input 触摸监听，在整个活动屏幕内移动触摸点都能驱动视线，同时不拦截下方应用。

### 模型与外观

- 猫咪大小 10%–300%，帧率限制 10–144 FPS，渲染质量 50%–200%；小尺寸模型默认启用超采样以减少锯齿。
- 支持导入自定义 `.inp`、上一代 Live2D `.moc3` / `.model3.json` 模型包，以及完整的上一代 BongoCat `.zip` 皮肤包。
- 每次导入都会保存到独立模型目录，并在设置页列出、切换或删除；旧的单槽 `models/custom.inp` 布局仍可识别。
- 导入上一代模型时，会自动复制 `resources/background.png`、`resources/left-keys/*.png` 和 `resources/right-keys/*.png`。
- 应用、窗口与托盘图标由 Inox2D 模型渲染为挥手姿态，不使用手绘图标。

### 打字统计

- 显示本次运行与累计输入字符数，提供统计开关和一键清零，并在设置页顶部显示应用版本。
- 打字统计默认关闭，只保存数量，不保存输入内容；临时焦点文本缓冲会尽可能清零，并跳过密码控件。
- Windows 使用 UI Automation 对比焦点文本，覆盖 TSF、UWP 和浏览器中的中文 IME，并以传统 IMM 组合串作为回退。

### 语言与设置

- 四个聚焦分区：外观与模型、交互行为、输入设备、系统维护。只构建当前分区，整个窗口跟随系统浅色 / 深色主题。
- 界面支持跟随系统、English、简体中文、繁體中文、日本語、한국어，默认根据操作系统语言自动选择。
- 默认、悬停、按下、焦点、禁用、成功和错误状态完整，避免导航文字截断和遗漏翻译。

### 系统集成

- 支持系统托盘菜单和开机自启动；登录启动时只显示猫咪，设置窗口保持隐藏。
- 支持从上一代 BongoCat 自动或手动迁移设置、位置、翻转状态和当前模型。
- 启动时检查更新；中国系统区域可优先使用 `gh.meali.top` 元数据镜像，失败后自动回退 GitHub 直连。下载与发布链接会基于校验过的版本号重新构造为官方仓库地址。
- 便携模式：在可执行文件旁创建无扩展名的 `portable` 文件后，设置、位置和自定义模型都会保存在程序目录，并强制关闭开机自启。Anyinstaller 安装版通过 `.aip-install.toml` 防止旧目录中残留的 `portable` 文件误触发便携模式。

### 资源控制

- CPU、内存和 GPU 预算均可独立设置，范围 1%–100%，百分比表示当前剩余资源中允许使用的份额。预算越低，自适应缓存、渲染分辨率和帧时间目标越保守。
- 帧率限制可在 10–144 FPS 之间调整，渲染质量可在 50%–200% 之间调整。
- 没有变化时不重复渲染，切换场景时释放旧资源，并按真实内存压力持续调整缓存。

## 动作 API

想让直播工具、快捷面板或自己写的小程序也逗逗这只猫？BongoCat 在 `http://127.0.0.1:47831` 提供仅限本机回环访问的 JSON 动作 API，已授权的本机程序可以触发 `wave`、`look`、`paw`、`typing` 和 `reset` 等视觉动作。

任何应用都必须先在 **设置 → 系统维护 → 第三方动作 API** 中获得你的手动批准。批准后应用会获得一次性返回的 Bearer 令牌，BongoCat 只保存其 BLAKE3 哈希。该 API 只能控制猫咪的视觉动作，不能执行命令、打开文件、修改设置或读取键盘输入。

- 完整协议、参数、限制和错误码：[简体中文](docs/action-api.zh-CN.md) · [English](docs/action-api.md)

## 便携模式

想把整只猫放进同步目录或 U 盘？在可执行文件旁创建一个无扩展名的 `portable` 文件，然后重新启动 BongoCat：

```text
BongoCat.exe
portable
settings.json
models\
```

设置、窗口位置和自定义模型会保存在程序目录。便携模式会强制关闭开机自启，并注销当前程序已有的自启项。Anyinstaller 安装版带有 `.aip-install.toml` 收据，即使旧安装目录中残留 `portable` 文件，也不会误入便携模式。

删除程序目录中的 `portable` 文件即可恢复使用 `%APPDATA%\BongoCat`。程序所在目录必须具有写入权限。

```powershell
New-Item -ItemType File -Name portable
```

## 从上一代迁移

首次启动且 `%APPDATA%\BongoCat\settings.json` 尚不存在时，BongoCat 会自动检测并迁移上一代数据。如果新版已经运行过，可打开 **设置 → 系统维护 → 从上一代 BongoCat 迁移** 手动执行。

上一代数据从以下位置读取：

```text
%LOCALAPPDATA%\BongoCat\config\settings.json
%LOCALAPPDATA%\BongoCat\state\session.json
%LOCALAPPDATA%\BongoCat\models\
```

会迁移：

- 窗口位置、缩放比例与整体不透明度。
- 水平 / 垂直翻转、鼠标 X/Y 轴反向和鼠标输入忽略状态。
- 悬停淡出、悬停延迟、渐隐时长与始终置顶。
- 当前的标准、键盘、手柄或自定义模型。
- 上一代当前自定义模型，包括背景与按键图层。
- 手动执行迁移时，按上一代开机自启设置同步当前程序路径。

迁移过程只读取上一代数据，不会修改或删除旧文件。随机表情、随机动作、随机音频、其他模型库条目以及旧的“非穿透交互模式”开关暂不迁移；新版由移动模式控制鼠标穿透。迁移结果会在设置页显示。

## 导入自定义模型

打开 **设置 → 外观与模型 → 导入模型**，支持以下格式：

- Inochi2D `.inp`
- Live2D `.moc3`
- Live2D `.model3.json`
- 完整的上一代 BongoCat `.zip` 皮肤包，会自动选择其中的标准模型

`.moc3` 与 `.model3.json` 会在后台转换为 Inox2D 模型。请选择完整模型包中的文件，并把纹理、`cdi3.json`、`physics3.json` 等 sidecar 文件保留在原目录中。

每次导入都会保存到独立目录。设置页会列出所有已导入模型，可随时切换或删除；旧的单槽 `models/custom.inp` 布局仍兼容识别。

```text
%APPDATA%\BongoCat\models\model-<名称>-<时间戳>\
  custom.inp
  custom-background.png
  key-images\left\*.png
  key-images\right\*.png
  model.json
```

上一代目录中的以下资源会被自动读取：

```text
resources/background.png
resources/left-keys/*.png
resources/right-keys/*.png
```

旧版手柄图层名 `LeftTrigger` / `LeftTrigger2` 与新版 `LeftShoulder` / `LeftTrigger` 都能识别。

## 运行

```powershell
cargo run --bin bongo-cat --release
```

首次构建会拉取并编译固定版本的 Rune Git revision，因此初次编译时间会更长。仓库在 `rust-toolchain.toml` 中固定了 Rust 1.98.1。

## 操作

| 操作 | 行为 |
|---|---|
| 键盘输入 | 切换到键盘模式；主体键盘和修饰键驱动左手，方向键驱动右手 |
| 鼠标按键 | 切换到标准模式，并驱动鼠标按键参数 |
| 手柄按键 / 摇杆 | 切换到手柄模式，驱动按键、摇杆和高亮 |
| 按住按键 | 在猫咪顶层显示对应按键猫爪图层 |
| `Ctrl + Alt + B` | 显示 / 隐藏设置窗口 |
| `Ctrl + Alt + K` | 启用 / 忽略键盘响应 |
| `Ctrl + Alt + M` | 启用 / 忽略鼠标响应 |
| `Ctrl + Alt + G` | 启用 / 忽略手柄响应 |
| `Ctrl + Alt + T` | 切换始终置顶 |
| `Ctrl + Alt + H` | 显示 / 隐藏猫咪 |
| 托盘菜单 | 设置、猫咪显隐、移动模式、输入设备、置顶、镜像、开机自启和退出 |
| 设置 → 外观与模型 | 模型切换、导入、大小、透明度、镜像与渲染性能 |
| 设置 → 交互行为 | 移动模式、始终置顶、鼠标轴向、悬停淡出与待机隐藏 |
| 设置 → 输入设备 | 键盘 / 鼠标 / 手柄开关、按键叠加与手柄死区 |
| 设置 → 系统维护 | 开机自启、更新、动作 API、打字统计、上一代迁移与配置位置 |

普通模式的配置与位置保存在：

```text
Windows：%APPDATA%\BongoCat\settings.json
macOS / Linux：$XDG_CONFIG_HOME/BongoCat/settings.json（或 ~/.config/BongoCat/settings.json）
```

## 稳定性

- Release CI 固定 Rust 1.98.1，并要求通过格式检查、Clippy 和全量测试后才开始构建。
- 崩溃会在设置目录写入 `crash.log`，超过 1 MiB 后轮换为 `crash.previous.log`。
- 损坏的 `settings.json` 会先备份为 `settings.json.invalid-<timestamp>`，再加载默认设置，避免静默覆盖。
- Windows UI Automation 设置 1 秒连接超时和 3 秒事务超时，外部应用卡死时不会无限阻塞打字统计线程。
- 输入、手柄、统计和渲染线程启动失败时会输出诊断日志，避免静默失效。

## 性能

BongoCat 的渲染器围绕“没事就不干活”设计。下面的优化目标只有一个：让猫咪响应足够快，同时尽量不打扰你的电脑。

<details>
<summary><strong>展开性能与基准细节</strong></summary>

- 网格按部件整行并行，避免为每个小三角形单独唤醒 Rayon 线程。
- 重心坐标与 UV 沿扫描行增量推进，热循环不再为每个像素重复计算边函数和除法。
- 原生 612×354 背景与按键图层使用 1:1 快速合成路径，跳过不必要的双线性采样。
- 按键与背景图层按 Alpha 边界裁剪；全部 71 张按键图的解码缓存由约 61.5 MiB 降到 4.4 MiB。
- 遮罩只采样 Alpha，并用遮罩网格结构签名跨帧复用快照；整画布遮罩缓冲按模型复用，避免每帧重复申请和释放。
- 静态部件与遮罩部件按局部边界缓存为 8 位预乘图像；切换模型或窗口尺寸时立即释放。
- 内存预算直接限制自适应缓存上限，CPU 预算同时影响缓存构建和帧时间目标；缓存仍连续计算，并先扣除 `max(512 MiB, 总内存/8)` 的系统保留量，再应用用户选择的百分比。
- CPU 与 GPU 预算按两者中较低值的平方根缩放像素工作量，因为光栅化和合成成本大致随像素面积增长。帧耗时 EWMA 超过允许预算时会继续降低渲染分辨率，余量恢复后再逐渐回升。
- GPU 预算通过跨平台像素吞吐控制实现，不依赖厂商驱动占用率接口，因此在 Windows、macOS 和 Linux 上行为一致。
- 缓存总量按约 2:1 连续拆分为部件与遮罩预算；内存压力增大时立即缩减，暂不紧张且缓存达到按预算缩放后的阈值时才启用静态背景层。
- 小画布默认使用 2 个渲染线程，降低并行调度和内存带宽开销；可用 `BONGO_RENDER_THREADS=1..8` 手动覆盖。
- 仅鼠标位置变化时最高 30 FPS；默认帧率 30 FPS，仍可在设置中自由调整到 10–144 FPS。
- 启动和切换模型时只解码当前需要的模型、背景和按键图层，空闲内存不再保留三套场景。
- 设置页只构建当前分区；设置窗口隐藏时轮询降到 1 秒，手柄被关闭时轮询降到 250 ms。
- 同时关闭鼠标输入和悬停淡出后，不再追踪全局鼠标移动。
- 只在输入、弹簧动画、眨眼、悬停渐隐或窗口 / 设置发生变化时重新渲染；空闲时保留上一帧，并以较低频率检查延迟事件。
- Release 构建启用 Fat LTO、单代码生成单元、`panic = abort` 和符号剥离；模型与窗口尺寸保持不变。
- 本机 Release 基准：默认 2 线程下 612×354 场景约 5.6–11.4 ms/帧，随系统负载变化，仍低于 30 FPS 的 33 ms 帧预算。
- 本机交错实测：10 Hz 打字的整进程 CPU 约从 0.70–0.85 个核心降到 0.54–0.64 个核心。
- 本机空闲资源充足时缓存预算约 15 MiB、工作集约 144 MiB；可用内存紧张时会连续收缩到最低 2 MiB，不会继续占用空闲内存。
- Windows 可执行文件由约 29.96 MiB 降到 22.59 MiB（减少约 24.6%）。
- 可运行 `cargo test --release --bin bongo-cat benchmark_render_frames -- --ignored --nocapture` 复测。

</details>

## 实现说明

<details>
<summary><strong>展开模块与资源说明</strong></summary>

- `src/main.rs`：启动流程、子系统装配与图标命令。
- `src/app.rs`：Rune 多窗口、设置页、拖动、淡出、待机隐藏、镜像和模型导入状态。
- `src/input.rs`：`rdev` 全局键鼠监听、`gilrs` 手柄轮询、设备开关、快捷键和死区。
- `src/touch_input.rs`：Windows Raw Input 全局触摸监听。
- `src/action_api.rs`：仅限本机回环的 HTTP 动作 API、手动应用授权、哈希 Bearer 令牌、参数校验和请求限制。
- `src/shared.rs`：跨线程设置、按住按键集合、API 动作覆盖与待处理授权、活动时间、窗口显隐和退出请求。
- `src/tray.rs`：Rune 系统托盘菜单和渲染图标。
- `src/icon.rs`：从 Inox2D 挥手姿态生成 PNG / ICO 图标。
- `src/autostart.rs`：通过 `auto-launch` 管理登录启动。
- `src/typing_stats.rs`：全局字符统计、Windows IME 组合串提交检测和统计持久化。
- `src/stability.rs`：崩溃日志和 panic hook。
- `src/config.rs`：设置结构、归一化、便携模式 / 用户数据路径和损坏设置备份。
- `src/safe_io.rs`：不受信任文件的大小、路径、图片、像素与解码器限制。
- `src/importer.rs`：自定义模型导入、Live2D → Inox2D 转换和按键图层复制。
- `src/model_library.rs`：多模型库、旧单槽兼容与安全删除。
- `src/legacy_migration.rs`：上一代设置、会话状态与当前模型迁移。
- `src/model.rs`：加载内嵌或自定义 Inox2D `.inp` 模型。
- `src/rig.rs`：解析原 Live2D 参数烘焙数据，恢复变形、透明度和层级动画。
- `src/render.rs`：预乘 Alpha 三角形光栅化、遮罩、层级排序、按键顶层反馈和 Rune `NativeSurface` 帧输出。
- `src/cache_policy.rs`：自适应 CPU / 内存 / GPU 预算、缓存容量与渲染缩放控制。
- `src/platform_memory.rs`：Windows、Linux 与 macOS 的可用内存快照。
- `src/key_images.rs`：内嵌上一代三套模型的按键猫爪图层。
- `src/i18n.rs`：系统语言自动选择与界面翻译。
- `src/update.rs`：版本检查、区域元数据镜像与官方地址重建。
- `assets/models/*.inp`：由上一代 `.moc3`、纹理和配置转换得到的 Inox2D 模型。
- `assets/backgrounds/*.png`：上一代三套模式背景。
- `assets/key-images/*.png`：上一代键盘和手柄按键猫爪图层。
- `assets/icons/*`：由模型挥手姿态渲染的 PNG / ICO 应用图标。

图标可直接重新渲染：`cargo run --bin bongo-cat -- --render-icon assets/icons`

转换只用于生成仓库内的最终运行资产；`old_models/` 已忽略并从工作区删除，不参与构建，也不会提交。

</details>

## 参与贡献

欢迎提交 Issue 和 Pull Request。如果 BongoCat 让你的桌面有趣了一点，请给仓库点一个 Star，并把最新版本分享给其他桌面宠物爱好者。

- [反馈问题](https://github.com/voidcatcn/BongoCat/issues/new)
- [查看待处理 Issue](https://github.com/voidcatcn/BongoCat/issues)
- [为仓库点 Star](https://github.com/voidcatcn/BongoCat)

## 安全

安全策略和已知传递依赖例外见 [SECURITY.md](SECURITY.md)。自定义模型路径被限制在所选模型目录内，图片解码具有资源上限，模型导入采用暂存与失败回滚。

## 许可

项目代码使用 **MPL-2.0** 许可。第三方依赖与自定义模型转换器的许可说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

其中 Live2D 转换依赖 **MINT / mint-core** 使用 **PolyForm Noncommercial 1.0.0** 许可；商业分发前需要取得相应授权或替换转换依赖。
