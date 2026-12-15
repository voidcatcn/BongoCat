# BongoCat for Rust

[English](README.md) | 中文

[![最新版本](https://img.shields.io/github/v/release/voidcatcn/BongoCat?style=flat-square&label=release)](https://github.com/voidcatcn/BongoCat/releases/latest)
[![下载量](https://img.shields.io/github/downloads/voidcatcn/BongoCat/total?style=flat-square&label=downloads)](https://github.com/voidcatcn/BongoCat/releases/latest)
[![Release 工作流](https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml/badge.svg)](https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml)
[![许可证](https://img.shields.io/github/license/voidcatcn/BongoCat?style=flat-square)](https://github.com/voidcatcn/BongoCat/blob/main/LICENSE)

**开源、精准复刻经典 Bongo Cat 的 Rust 桌面宠物，基于 Inox2D 与 Rune 构建。**

实时响应键盘、鼠标和手柄操作，支持鼠标穿透、悬停淡出、始终置顶、自由移动、镜像、自定义模型，以及从上一代 BongoCat 一键迁移。

![BongoCat 预览](docs/preview.png)

## 下载

[**下载最新版本 →**](https://github.com/voidcatcn/BongoCat/releases/latest)

| 平台 | 安装包 |
|---|---|
| Windows x86_64 | 安装器或便携 ZIP |
| macOS universal | Apple Silicon + Intel 应用包 |
| Linux x86_64 | 便携 tar.gz |

发行版无需安装 Rust 工具链。

## 核心亮点

- **原版模型复刻**：还原 standard、keyboard、gamepad 三套场景、桌面遮挡层级和爪子动画。
- **实时输入反馈**：支持键盘、鼠标、手柄，以及兼容中文 IME 的打字统计。
- **桌面原生体验**：鼠标穿透、始终置顶、悬停淡出、待机隐藏、自由移动和镜像。
- **可扩展模型**：导入 `.inp` 或上一代 Live2D 模型，并迁移旧版设置。
- **性能优先**：事件驱动渲染、自适应缓存，以及 Fat LTO Release 优化。

## 当前功能

- 复刻上一代 BongoCat 的 standard / keyboard / gamepad 三套模型与背景。
- 猫身按真实桌沿遮挡，鼠标上的爪子和桌面设备保持正确前后层级。
- 全局监听键盘、鼠标和手柄，并自动切换对应场景。
- 按住键盘或手柄按键时显示上一代 `left-keys` / `right-keys` 爪子图层。
- 默认每只手显示最近按键，也可切换为按按下顺序叠加显示全部按键。
- 可手动锁定自动、标准、键盘、手柄或任意已导入模型。
- 键盘、鼠标、手柄可独立启停，忽略某类设备时会立即清理其按住状态。
- 猫咪大小可在 10%–300% 之间调整，渲染帧率可限制在 10–144 FPS。
- 渲染精度可在 50%–200% 之间调整；小尺寸模型默认超采样，减少锯齿。
- CPU、内存和 GPU 预算可独立调整，百分比基于当前可用资源；预算越低，自适应缓存、像素吞吐和帧时间目标越保守。
- 支持透明、无边框、始终置顶和鼠标穿透。
- 设置页和移动模式的拖动操作兼容触摸屏，并扩大滑块触控区域。
- Windows 使用后台 Raw Input 触摸监听，在全屏任意位置触摸都能驱动猫咪视线，同时不拦截触摸屏下方的应用。
- 鼠标进入猫咪区域后，可按延迟平滑淡出；离开后恢复。
- 支持无操作自动隐藏，键鼠或手柄活动会立即唤醒猫咪。
- 开启“移动模式”后可用鼠标、触控笔或手指自由拖动猫咪，位置自动保存。
- 猫咪视线按所在显示器全屏映射，不再局限于猫咪窗口内部。
- 支持水平 / 垂直翻转、鼠标 X/Y 轴反向、整体不透明度和渐隐时长。
- 支持手柄摇杆死区，并驱动按键、扳机、摇杆和高亮。
- 设置页显示本次运行与累计输入字符数，支持统计开关和一键清零，并在顶部显示应用版本。打字统计默认关闭；开启后只保存数量，不保存输入内容，临时焦点文本缓冲会尽可能清零，并跳过密码控件。Windows 优先用 UI Automation 对比焦点文本，覆盖 TSF/UWP/浏览器中的中文 IME，并以传统 IMM 组合串作为回退。
- CPU 光栅化使用多核并行、透明图层边界裁剪和空闲帧跳过。
- 只保留当前模型、背景和按键图层的渲染资源，切换场景时释放旧资源。
- 设置页采用外观、交互、输入、系统四个分区，只构建当前页面；自动跟随系统浅色 / 深色主题。
- 界面支持跟随系统、英文、简体中文、繁體中文、日本語和한국어，默认根据操作系统语言自动选择。
- 支持系统托盘菜单和开机自启动；登录启动时只显示猫咪，设置页保持隐藏。
- 支持从上一代 BongoCat 自动或手动迁移设置、位置、翻转状态和当前模型。
- 启动时自动检查更新；中国系统区域可优先使用 `gh.meali.top` 元数据镜像，失败自动回退 GitHub 直连。下载和发布链接会基于通过校验的版本号重新构造为官方 GitHub 地址。
- 应用、窗口与托盘图标由现有 Inox2D 模型渲染为挥手姿态，不使用手绘图标。
- 支持导入自定义 `.inp`、上一代 Live2D `.moc3` / `.model3.json` 模型包，以及完整的上一代 BongoCat ZIP 皮肤包。
- 导入上一代模型时，会一并复制 `resources/left-keys`、`resources/right-keys` 按键图层。
- 提供仅限本机的动作 API，允许经过用户批准的第三方应用控制挥手、视线、猫爪、打字和重置动作。每个应用都必须在设置页手动批准，配置只保存令牌的 BLAKE3 哈希；完整协议见 [动作 API 文档](docs/action-api.zh-CN.md)。

设置页布局保持简洁，颜色自动跟随系统浅色 / 深色主题：

![设置界面](docs/settings-light.png)

## 运行

```powershell
cargo run --bin bongo-cat --release
```

首次构建会拉取并编译 Rune 的固定 Git revision，耗时较长。

## 操作

| 操作 | 行为 |
|---|---|
| 键盘输入 | 自动切换到 keyboard 模式；主体键盘和修饰键由左手反馈，方向键由右手反馈 |
| 鼠标按键 | 自动切换到 standard 模式，并驱动鼠标按键参数 |
| 手柄按键 / 摇杆 | 自动切换到 gamepad 模式，驱动按键、摇杆和高亮 |
| 按住按键 | 在猫咪顶层显示对应按键爪子图层 |
| `Ctrl + Alt + B` | 显示 / 隐藏设置窗口 |
| `Ctrl + Alt + K` | 启用 / 忽略键盘响应 |
| `Ctrl + Alt + M` | 启用 / 忽略鼠标响应 |
| `Ctrl + Alt + G` | 启用 / 忽略手柄响应 |
| `Ctrl + Alt + T` | 切换始终置顶 |
| `Ctrl + Alt + H` | 显示 / 隐藏猫咪 |
| 托盘菜单 | 设置、猫咪显隐、移动模式、设备响应、置顶、镜像、自启动和退出 |
| 设置 → 外观与模型 | 模型切换、导入、大小、透明度、镜像与渲染性能 |
| 设置 → 交互行为 | 移动模式、置顶、鼠标轴向、悬停淡出与待机隐藏 |
| 设置 → 输入设备 | 键盘 / 鼠标 / 手柄开关、按键叠加和手柄死区 |
| 设置 → 系统维护 | 自启动、更新、第三方动作 API、打字统计、上一代迁移和配置文件位置 |

普通模式会把设置与位置保存到：

```text
%APPDATA%\BongoCat\settings.json
```

## 动作 API

BongoCat 在 `http://127.0.0.1:47831` 提供仅限本机回环访问的 JSON 动作 API。第三方应用必须先申请授权，由用户在 **设置 → 系统维护 → 第三方动作 API** 中手动批准；批准后应用会获得 Bearer 令牌，BongoCat 只保存令牌哈希。该 API 只控制猫咪的视觉动作，不会执行命令，也不会暴露输入内容。

完整授权流程、接口、动作参数、示例、限制与错误码见 [动作 API 文档](docs/action-api.zh-CN.md)，另提供 [英文版](docs/action-api.md)。

## 便携模式

在 `BongoCat.exe` 同目录创建一个无扩展名的空文件 `portable`，重启程序后：

```text
BongoCat.exe
portable
settings.json
models\
```

设置、窗口位置和自定义模型都会保存在程序目录。便携模式会强制关闭开机自启：启动时注销当前程序已有的自启项，设置页和托盘都不再提供启用入口。Anyinstaller 安装版通过 `.aip-install.toml` 收据强制使用 `%APPDATA%\BongoCat`，即使旧安装目录残留 `portable` 文件也不会误入便携模式。删除便携目录中的 `portable` 文件后恢复使用 `%APPDATA%\BongoCat`。程序目录需要具有写入权限。

```powershell
New-Item -ItemType File -Name portable
```

## 从上一代迁移

首次启动新版且 `%APPDATA%\BongoCat\settings.json` 尚不存在时，会自动检测并迁移上一代数据。若新版已经运行过，可在 **设置 → 系统 → 从上一代迁移** 手动执行。

上一代数据从以下目录读取：

```text
%LOCALAPPDATA%\BongoCat\config\settings.json
%LOCALAPPDATA%\BongoCat\state\session.json
%LOCALAPPDATA%\BongoCat\models\
```

会迁移：

- 窗口位置、缩放比例和整体不透明度。
- 水平 / 垂直翻转、鼠标 X/Y 轴反向和鼠标输入忽略状态。
- 悬停隐藏、悬停延迟、渐隐时长和始终置顶。
- 当前 standard / keyboard / gamepad / 自定义模型。
- 上一代当前自定义模型会转换到新版自定义模型槽位，并复制背景和按键图层。
- 手动点击迁移时，会按上一代开机自启设置同步当前程序路径。

上一代数据只会被读取，不会修改或删除。随机表情、随机动作、随机音频以及其他模型库条目暂未迁移，迁移结果会在设置页显示。

## 导入自定义模型

设置页点击 **导入模型**，支持：

- Inochi2D `.inp`
- Live2D `.moc3`
- Live2D `.model3.json`
- 完整的上一代 BongoCat `.zip` 皮肤包，自动选择 Standard 模型

`.moc3` / `.model3.json` 会在后台转换为 Inox2D 模型。请在完整模型包中选择 `.moc3` 或 `.model3.json`；纹理、`cdi3.json`、`physics3.json` 等 sidecar 文件需要保留在原目录。

每次导入会保存到独立模型目录。设置页会列出已导入模型，可切换和删除；旧的单槽 `models/custom.inp` 布局仍会兼容识别。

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

旧版游戏手柄图层名 `LeftTrigger` / `LeftTrigger2` 与新版 `LeftShoulder` / `LeftTrigger` 都能识别。

## 稳定性

- Release CI 固定 Rust 1.98.1，并强制通过格式检查、Clippy 和全量测试后才允许构建发布。
- 崩溃会在设置目录写入 `crash.log`，超过 1 MiB 后轮换为 `crash.previous.log`。
- 损坏的 `settings.json` 会先备份为 `settings.json.invalid-<timestamp>`，再使用默认设置启动，避免静默覆盖。
- Windows UI Automation 设置 1 秒连接超时和 3 秒事务超时，外部应用卡死时不会无限阻塞打字统计线程。
- 输入、游戏手柄、统计和渲染线程启动失败会输出诊断错误，避免静默失效。

## 性能优化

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
- 只在输入、弹簧动画、眨眼、悬停渐隐或窗口/设置发生变化时重新渲染；空闲时保留上一帧，并以较低频率检查延迟事件。
- Release 构建启用 Fat LTO、单代码生成单元、`panic = abort` 和符号剥离；模型与窗口尺寸保持不变。
- 本机 Release 基准：默认 2 线程下 612×354 场景约 5.6–11.4 ms/帧，随系统负载变化，仍低于 30 FPS 的 33 ms 帧预算。
- 本机交错实测：10 Hz 打字的整进程 CPU 约从 0.70–0.85 个核心降到 0.54–0.64 个核心。
- 本机空闲资源充足时缓存预算约 15 MiB、工作集约 144 MiB；可用内存紧张时会连续收缩到最低 2 MiB，不会继续占用空闲内存。
- Windows 可执行文件由约 29.96 MiB 降到 22.59 MiB（减少约 24.6%）。
- 可运行 `cargo test --release --bin bongo-cat benchmark_render_frames -- --ignored --nocapture` 复测。

## 实现说明

- `src/app.rs`：Rune 多窗口、设置页、拖动、淡出、待机隐藏、镜像和模型导入状态。
- `src/input.rs`：`rdev` 全局键鼠监听、`gilrs` 手柄轮询、设备开关、快捷键和死区。
- `src/action_api.rs`：仅限本机的 HTTP 动作 API、手动应用授权、哈希 Bearer 令牌、参数校验和请求限制。
- `src/shared.rs`：跨线程设置、按住按键集合、API 动作覆盖与待处理授权、活动时间、窗口显隐与退出请求。
- `src/tray.rs`：Rune 系统托盘菜单和渲染图标。
- `src/icon.rs`：从 Inox2D 挥手姿态生成 PNG / ICO 图标。
- `src/autostart.rs`：通过 `auto-launch` 管理登录启动。
- `src/typing_stats.rs`：全局字符统计、Windows IME 组合串提交检测和统计持久化。
- `src/stability.rs`：崩溃日志和 panic hook。
- `src/importer.rs`：自定义模型导入、Live2D → Inox2D 转换和按键图层复制。
- `src/legacy_migration.rs`：上一代设置、会话与当前模型迁移。
- `src/model.rs`：加载嵌入或自定义 Inox2D `.inp` 模型。
- `src/rig.rs`：解析原 Live2D 参数烘焙数据，恢复变形、透明度和层级动画。
- `src/render.rs`：预乘 Alpha 三角形光栅化、遮罩、层级排序、按键顶层反馈和 Rune `NativeSurface` 帧输出。
- `src/key_images.rs`：内嵌上一代三套模型的按键爪子图层。
- `assets/models/*.inp`：由上一代 `.moc3`、纹理和配置转换得到的 Inox2D 模型。
- `assets/backgrounds/*.png`：上一代三套模式背景。
- `assets/key-images/*.png`：上一代键盘和手柄按键爪子图层。
- `assets/icons/*`：由模型挥手姿态渲染的 PNG / ICO 应用图标。

图标可直接重新渲染：`cargo run --bin bongo-cat -- --render-icon assets/icons`

转换只用于生成仓库内的最终运行资产；`old_models/` 已忽略并从工作区删除，不参与构建，也不会提交。

## 参与贡献

欢迎提交 Issue 和 Pull Request。如果 BongoCat 对你有帮助，请给仓库点一个 Star，并把最新版本分享给其他桌面宠物爱好者。

- [反馈问题](https://github.com/voidcatcn/BongoCat/issues/new)
- [查看待处理 Issue](https://github.com/voidcatcn/BongoCat/issues)
- [为仓库点 Star](https://github.com/voidcatcn/BongoCat)

## 安全

安全策略和已知传递依赖例外见 [SECURITY.md](SECURITY.md)。自定义模型路径被限制在所选模型目录内，图片解码具有资源上限，模型导入采用暂存与失败回滚。

## 许可

项目代码沿用仓库的 **MPL-2.0**。第三方依赖与自定义模型转换器的许可说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

其中 Live2D 转换依赖 **MINT / mint-core**，使用 **PolyForm Noncommercial 1.0.0** 许可；商业分发前需要取得相应授权或替换转换依赖。