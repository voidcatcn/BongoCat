# BongoCat

[中文文档](README.zh-CN.md) | English

<p align="center">
  <img src="assets/icons/bongocat-wave-128.png" width="112" alt="BongoCat waving">
</p>

<p align="center">
  <strong>A tiny desktop cat that comes alive with every key press, mouse click, and gamepad move.</strong>
</p>

<p align="center">
  It is not a looping GIF. It is a native desktop pet for Windows, macOS, and Linux, built in Rust with Inox2D and Rune.
</p>

<p align="center">
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><img src="https://img.shields.io/github/v/release/voidcatcn/BongoCat?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><img src="https://img.shields.io/github/downloads/voidcatcn/BongoCat/total?style=flat-square&label=downloads" alt="Downloads"></a>
  <a href="https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml"><img src="https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml/badge.svg" alt="Release workflow"></a>
  <a href="https://github.com/voidcatcn/BongoCat/blob/main/LICENSE"><img src="https://img.shields.io/github/license/voidcatcn/BongoCat?style=flat-square" alt="License"></a>
</p>

<p align="center">
  <a href="https://github.com/voidcatcn/BongoCat/releases/latest"><strong>Download BongoCat →</strong></a>
  &nbsp;·&nbsp;
  <a href="#features"><strong>Explore features</strong></a>
  &nbsp;·&nbsp;
  <a href="docs/action-api.md"><strong>Action API docs</strong></a>
</p>

<p align="center">
  <img src="docs/preview.png" width="612" alt="BongoCat typing on a keyboard beside a mouse">
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#why-bongocat">Why BongoCat</a> ·
  <a href="#features">Features</a> ·
  <a href="#action-api">Action API</a> ·
  <a href="#portable-mode">Portable Mode</a> ·
  <a href="#migrating-from-the-previous-version">Migrate</a> ·
  <a href="#run">Build</a>
</p>

## Download

Grab the latest build from [GitHub Releases](https://github.com/voidcatcn/BongoCat/releases/latest). Prebuilt releases do not require Rust or any build tools.

| Platform | Recommended download | Also available |
|---|---|---|
| Windows 10/11 x64 | `BongoCat.Setup.<version>.exe` — Anyinstaller | `BongoCat-v<version>-windows-x86_64-portable.zip` |
| macOS 12+ | `BongoCat-v<version>-macos-universal.zip` | One universal app for Apple Silicon and Intel |
| Linux x86_64 | `BongoCat-v<version>-linux-x86_64.tar.gz` | Executable and desktop icons |
| Every release | `SHA256SUMS.txt` | Checksums for every asset |

> Releases are not Authenticode or Developer ID signed yet, so Windows SmartScreen or macOS Gatekeeper may ask for confirmation. Verify the download against `SHA256SUMS.txt` before proceeding.

## Why BongoCat

BongoCat is not a static overlay or a looping animation. It listens to the devices you already use and gives your desktop a small companion that actually notices what you are doing.

- **It reacts for real.** Every key, click, and gamepad stick movement reaches the cat in real time, using the original Standard, Keyboard, and Gamepad scenes and key-paw layers.
- **It stays out of your way.** Click-through, hover fade, idle hiding, always-on-top, and Movement Mode let the cat fit around your workflow instead of sitting on top of it.
- **It becomes yours.** Scale it from 10% to 300%, mirror or flip it, import `.inp` and legacy Live2D models, manage your model library, and migrate your previous BongoCat setup.
- **It stays light on purpose.** Event-driven rendering, adaptive caches, active-scene-only resources, and CPU/RAM/GPU budgets keep background usage under control.
- **It fits your setup.** Windows, macOS, and Linux; touch-friendly controls; system light/dark themes; and English, 简体中文, 繁體中文, 日本語, and 한국어 interfaces.
- **It can be automated safely.** A loopback-only Action API with manual per-app approval lets trusted local tools make the cat wave, type, look, or reset without exposing your desktop.
- **It keeps your data local.** No account and no analytics. Settings and models stay on your machine, and typing statistics are off by default and store counts only.

## Settings that stay out of the way

The settings window follows your system light or dark theme and is split into four focused sections: Appearance & Models, Behavior, Input Devices, and System. Controls have clear hover, pressed, focus, disabled, success, and error states; targets are touch-friendly; and only the active section is built at runtime.

<p align="center">
  <img src="docs/settings-light.png" width="48%" alt="BongoCat settings in light mode">
  <img src="docs/settings-dark.png" width="48%" alt="BongoCat settings in dark mode">
</p>

<p align="center">
  <sub>Shown in Simplified Chinese. The interface follows your selected language and system appearance.</sub>
</p>

## What's new in v1.3.0

- **Action API** — approved local tools can trigger `wave`, `look`, `paw`, `typing`, and `reset` over `http://127.0.0.1:47831`. [Read the full guide →](docs/action-api.md)
- **Settings refinement** — sharper hierarchy, accessible contrast, tabular numerals, full-width sliders, a 3+2 model selector, a full-width import action, and instant page switches with no ghosting.
- **Design system** — the interface rules now live in [DESIGN.md](DESIGN.md), with machine-readable tokens and live component snippets in [.impeccable/design.json](.impeccable/design.json).

[Read the v1.3.0 release notes →](https://github.com/voidcatcn/BongoCat/releases/tag/v1.3.0)

## Features

### The cat

- Recreates the legacy Standard, Keyboard, and Gamepad scenes, including their original backgrounds and paw layouts.
- Blinks naturally and keeps spring-driven key, mouse, and gamepad motion smooth.
- The cat body stays properly occluded by the desk edge, keeping the cursor paw and desktop devices in the correct stacking order.
- Global keyboard, mouse, and gamepad input switches scenes automatically.
- Held keys show the legacy `left-keys` / `right-keys` paw layers; each hand shows the latest key by default, with an option to stack every held key in press order.
- Scene lock supports Auto, Standard, Keyboard, Gamepad, or any imported model.
- Keyboard, mouse, and gamepad input can be toggled independently; disabling a source immediately clears its held state.
- Gamepad dead zone, button, trigger, stick, and highlight reactions.

### Desktop-native behavior

- Transparent, borderless window with optional always-on-top; click-through is enabled while Movement Mode is off.
- Movement Mode disables click-through so you can drag the cat with a mouse, pen, or finger; the position is saved automatically.
- Hover fade with configurable delay and duration; idle hiding wakes instantly on keyboard, mouse, or gamepad activity.
- Gaze direction maps across the whole display instead of stopping at the cat window.
- Horizontal and vertical flipping, X/Y pointer inversion, overall opacity, and fade duration controls.
- Touch-friendly settings controls and enlarged slider hit targets; on Windows, a background Raw Input touch listener follows touches anywhere on the active screen without blocking the app underneath.

### Models and appearance

- Cat size from 10% to 300%, frame-rate limit from 10 to 144 FPS, and render quality from 50% to 200%; small models use supersampling by default.
- Import custom `.inp` models, legacy Live2D `.moc3` / `.model3.json` packages, and complete legacy BongoCat ZIP skin packages.
- Imported models are stored in their own directories, listed in the settings page, and can be switched or deleted. The legacy single-slot `models/custom.inp` layout is still recognized.
- Importing a legacy model copies `resources/background.png`, `resources/left-keys/*.png`, and `resources/right-keys/*.png` automatically.
- App, window, and tray icons are rendered from the Inox2D model in a waving pose rather than hand-drawn artwork.

### Typing statistics

- Shows current-session and cumulative character counts, with a statistics switch and one-click reset; the app version is shown in the settings header.
- Typing statistics are off by default. Only counts are stored, never input content; temporary focused-text buffers are zeroized where possible and password controls are skipped.
- On Windows, UI Automation compares focused text and covers Chinese IME in TSF, UWP, and browser apps, with traditional IMM composition text as a fallback.

### Languages and settings

- Four focused sections: Appearance & Models, Behavior, Input Devices, and System. Only the active section is built, and the whole window follows the system light/dark theme.
- Interface options: Follow System, English, Simplified Chinese, Traditional Chinese, Japanese, and Korean, following the operating-system locale by default.
- Explicit default, hover, pressed, focus, disabled, success, and error states; no clipped navigation labels or orphaned translations.

### System integration

- Tray menu and launch-at-login support; login launches show only the cat and keep settings hidden.
- Automatic or manual migration of settings, position, flip state, and the active model from the previous BongoCat.
- Update checks on startup; systems in China can use the `gh.meali.top` metadata mirror first and fall back directly to GitHub. Release and download links are reconstructed from the validated version tag against the official repository.
- Portable Mode: an extensionless `portable` file next to the executable stores settings, position, and custom models beside the app and disables launch at login. Anyinstaller installations use `.aip-install.toml`, so a stray `portable` file in an old install directory cannot accidentally enable Portable Mode.

### Resource control

- Independent CPU, RAM, and GPU budgets from 1% to 100%, expressed as shares of currently available resources. Lower budgets make adaptive caches, render resolution, and frame-time targets more conservative.
- Configurable frame-rate limit from 10 to 144 FPS and render quality from 50% to 200%.
- The renderer stays idle when nothing changes, releases resources for inactive scenes, and adapts cache size to real memory pressure.

## Action API

Give your stream deck, macro tool, or own desktop app a little personality. BongoCat exposes a loopback-only JSON API at `http://127.0.0.1:47831` so authorized local programs can trigger visual actions: `wave`, `look`, `paw`, `typing`, and `reset`.

An application cannot do anything until **you** approve it in **Settings → System → Third-Party Action API**. Each approved app gets a one-time Bearer token, and BongoCat stores only its BLAKE3 hash. The API controls visual cat actions only; it cannot execute shell commands, open files, change settings, or read keyboard input.

- Full protocol, payloads, limits, and error codes: [English](docs/action-api.md) · [简体中文](docs/action-api.zh-CN.md)

## Portable Mode

Want the whole cat in a synced folder or on a USB drive? Create an extensionless file named `portable` next to the executable and relaunch BongoCat:

```text
BongoCat.exe
portable
settings.json
models\
```

Settings, window position, and custom models are then stored beside the executable. Portable Mode always turns launch-at-login off and removes the existing entry for the current executable. Anyinstaller installations use `.aip-install.toml`, so a leftover `portable` file in an old installation directory will not accidentally enable Portable Mode.

Delete the `portable` file to return to the normal `%APPDATA%\BongoCat` location. The application directory must be writable.

```powershell
New-Item -ItemType File -Name portable
```

## Migrating from the Previous Version

On first launch, when `%APPDATA%\BongoCat\settings.json` does not exist yet, BongoCat automatically detects and migrates data from the previous version. If the new version has already been run, open **Settings → System → Migrate from Legacy BongoCat**.

The previous version is read from:

```text
%LOCALAPPDATA%\BongoCat\config\settings.json
%LOCALAPPDATA%\BongoCat\state\session.json
%LOCALAPPDATA%\BongoCat\models\
```

The migration transfers:

- Window position, scale, and overall opacity.
- Horizontal and vertical flipping, X/Y pointer inversion, and the mouse-input ignore state.
- Hover fade, hover delay, fade duration, and always-on-top.
- The active Standard, Keyboard, Gamepad, or custom model.
- The previous custom model, converted into the new model library with its background and key layers.
- When you run migration manually, the previous launch-at-login choice is applied to the current executable path.

The previous installation is read-only during migration and is never modified or deleted. Random expressions, random actions, random audio, additional model-library entries, and the old non-click-through interaction toggle are not migrated; Movement Mode controls click-through in this version. Migration results are shown in Settings.

## Importing Custom Models

Open **Settings → Appearance & Models → Import Model**. Supported inputs:

- Inochi2D `.inp`
- Live2D `.moc3`
- Live2D `.model3.json`
- A complete legacy BongoCat `.zip` skin package; the Standard model is selected automatically

`.moc3` and `.model3.json` files are converted to an Inox2D model in the background. Select the file inside the full model package and keep its texture, `cdi3.json`, `physics3.json`, and other sidecar files in the same original directory.

Each import is stored in its own directory. The settings page lists imported models and lets you switch or delete them; the legacy single-slot `models/custom.inp` layout is still recognized.

```text
%APPDATA%\BongoCat\models\model-<name>-<timestamp>\
  custom.inp
  custom-background.png
  key-images\left\*.png
  key-images\right\*.png
  model.json
```

These legacy resources are detected automatically:

```text
resources/background.png
resources/left-keys/*.png
resources/right-keys/*.png
```

Both the old `LeftTrigger` / `LeftTrigger2` gamepad layer names and the newer `LeftShoulder` / `LeftTrigger` names are supported.

## Run

```powershell
cargo run --bin bongo-cat --release
```

The first build fetches and compiles the pinned Rune Git revision, so the initial compile takes longer. Rust 1.98.1 is pinned in `rust-toolchain.toml`.

## Controls

| Action | What it does |
|---|---|
| Keyboard input | Switches to Keyboard mode; the main keyboard and modifiers drive the left paw, while arrow keys drive the right paw |
| Mouse buttons | Switches to Standard mode and drives the mouse-button parameters |
| Gamepad buttons / stick | Switches to Gamepad mode and drives buttons, stick, and highlights |
| Hold a key | Shows the matching key-paw layer above the cat |
| `Ctrl + Alt + B` | Show or hide Settings |
| `Ctrl + Alt + K` | Enable or ignore keyboard input |
| `Ctrl + Alt + M` | Enable or ignore mouse input |
| `Ctrl + Alt + G` | Enable or ignore gamepad input |
| `Ctrl + Alt + T` | Toggle always-on-top |
| `Ctrl + Alt + H` | Show or hide the cat |
| Tray menu | Settings, cat visibility, Movement Mode, input sources, always-on-top, mirroring, launch at login, and quit |
| Settings → Appearance & Models | Models, import, size, opacity, mirroring, and render performance |
| Settings → Behavior | Movement Mode, always-on-top, pointer axes, hover fade, and idle hiding |
| Settings → Input Devices | Keyboard / mouse / gamepad toggles, key stacking, and gamepad dead zone |
| Settings → System | Launch at login, updates, Action API, typing statistics, legacy migration, and config location |

Normal mode stores settings and position at:

```text
Windows: %APPDATA%\BongoCat\settings.json
macOS / Linux: $XDG_CONFIG_HOME/BongoCat/settings.json (or ~/.config/BongoCat/settings.json)
```

## Stability

- Release CI pins Rust 1.98.1 and requires formatting checks, Clippy, and the full test suite to pass before building.
- Crashes write `crash.log` beside the settings file; files over 1 MiB rotate to `crash.previous.log`.
- A corrupted `settings.json` is backed up as `settings.json.invalid-<timestamp>` before defaults are loaded, so it is never silently overwritten.
- Windows UI Automation uses a 1-second connection timeout and a 3-second transaction timeout, so a stalled external app cannot block the typing-statistics thread forever.
- Input, gamepad, statistics, and render thread startup failures print diagnostic errors instead of failing silently.

## Performance

BongoCat's renderer is built around doing nothing when nothing is happening. Most of the work below is about keeping the cat instant while leaving your machine alone.

<details>
<summary><strong>Show performance and benchmark details</strong></summary>

- Meshes are parallelized by whole component rows instead of waking Rayon for every tiny triangle.
- Barycentric coordinates and UVs advance incrementally along each scanline, removing repeated edge functions and divisions from the pixel hot loop.
- Native 612×354 backgrounds and key layers use a 1:1 fast composition path that skips unnecessary bilinear sampling.
- Key and background layers are clipped to their alpha bounds; decode cache for all 71 key images dropped from about 61.5 MiB to 4.4 MiB.
- Masks sample only alpha and reuse mask mesh signatures across frames; the full-canvas mask buffer is reused per model instead of allocated every frame.
- Static and masked components are cached by local bounds as 8-bit premultiplied images and released immediately when the model or window size changes.
- The memory budget directly caps the adaptive cache. The CPU budget affects both cache construction and frame-time targets. The cache is computed continuously after reserving `max(512 MiB, total memory / 8)`, then applying the user's percentage.
- CPU and GPU budgets scale pixel work by the square root of the lower of the two budgets, since rasterization and composition cost roughly track pixel area. When frame-time EWMA exceeds the allowed budget, render resolution drops further and gradually recovers when headroom returns.
- GPU budgeting is implemented as cross-platform pixel-throughput control rather than vendor driver utilization APIs, so behavior is consistent on Windows, macOS, and Linux.
- Cache capacity is split continuously at roughly 2:1 between components and masks. It shrinks immediately under memory pressure and enables the static background layer only when pressure is low and the cache passes its budget-scaled threshold.
- Small canvases use two render threads by default to reduce scheduling and memory-bandwidth overhead; override with `BONGO_RENDER_THREADS=1..8`.
- When only the mouse position changes, rendering is capped at 30 FPS. The default frame rate is 30 FPS and remains configurable from 10 to 144 FPS.
- Startup and model switching decode only the active model, background, and key layers; idle memory no longer retains all three scenes.
- The settings page builds only the active section; polling drops to once per second while the settings window is hidden and to 250 ms when the gamepad is disabled.
- Global mouse movement is not tracked when both mouse input and hover fade are disabled.
- Frames are rendered only for input, spring animation, blinking, hover fade, or window/settings changes; while idle, the previous frame is retained and delayed events are checked at a lower frequency.
- Release builds enable Fat LTO, a single code-generation unit, `panic = abort`, and symbol stripping without changing model or window dimensions.
- Local release benchmark: the default two-thread 612×354 scene takes about 5.6–11.4 ms per frame depending on system load, still below the 33 ms budget for 30 FPS.
- Local interleaved measurement: whole-process CPU usage for 10 Hz typing dropped from about 0.70–0.85 cores to 0.54–0.64 cores.
- With abundant idle resources, the local cache budget is about 15 MiB and the working set is about 144 MiB; under memory pressure the cache shrinks continuously to a 2 MiB minimum instead of retaining idle memory.
- The Windows executable shrank from about 29.96 MiB to 22.59 MiB, a reduction of about 24.6%.
- Re-run the benchmark with `cargo test --release --bin bongo-cat benchmark_render_frames -- --ignored --nocapture`.

</details>

## Implementation Notes

<details>
<summary><strong>Architecture at a glance</strong></summary>

- `src/main.rs`: startup, subsystem wiring, and icon command.
- `src/app.rs`: Rune multi-window handling, settings page, dragging, fading, idle hiding, mirroring, and model-import state.
- `src/input.rs`: `rdev` global keyboard/mouse hooks, `gilrs` gamepad polling, device toggles, shortcuts, and dead zones.
- `src/touch_input.rs`: Windows Raw Input global touch listener.
- `src/action_api.rs`: loopback-only HTTP Action API, manual app authorization, hashed Bearer tokens, action validation, and request limits.
- `src/shared.rs`: cross-thread settings, held-key sets, API action overrides and pending authorizations, activity timestamps, window visibility, and quit requests.
- `src/tray.rs`: Rune system tray menu and rendered icon.
- `src/icon.rs`: PNG / ICO icon generation from the Inox2D waving pose.
- `src/autostart.rs`: launch-at-login management through `auto-launch`.
- `src/typing_stats.rs`: global character statistics, Windows IME composition-commit detection, and persistence.
- `src/stability.rs`: crash log and panic hook.
- `src/config.rs`: settings schema, normalization, portable/user-data paths, and invalid-settings backup.
- `src/safe_io.rs`: size, path, image, pixel, and decoder limits for untrusted files.
- `src/importer.rs`: custom model import, Live2D → Inox2D conversion, and key-layer copying.
- `src/model_library.rs`: multi-model library, legacy single-slot compatibility, and safe deletion.
- `src/legacy_migration.rs`: migration of legacy settings, session state, and the active model.
- `src/model.rs`: loading embedded or custom Inox2D `.inp` models.
- `src/rig.rs`: parsing baked original Live2D parameter data and restoring deformation, opacity, and layer animation.
- `src/render.rs`: premultiplied-alpha triangle rasterization, masks, layer sorting, topmost key feedback, and Rune `NativeSurface` frame output.
- `src/cache_policy.rs`: adaptive CPU/RAM/GPU budgets, cache sizing, and render-scale control.
- `src/platform_memory.rs`: available-memory snapshots on Windows, Linux, and macOS.
- `src/key_images.rs`: embedded key-paw layers for the three legacy models.
- `src/i18n.rs`: automatic locale selection and interface translations.
- `src/update.rs`: release checks, regional metadata mirroring, and official URL reconstruction.
- `assets/models/*.inp`: Inox2D models converted from legacy `.moc3`, textures, and configuration.
- `assets/backgrounds/*.png`: backgrounds for the three legacy scenes.
- `assets/key-images/*.png`: legacy keyboard and gamepad key-paw layers.
- `assets/icons/*`: PNG / ICO application icons rendered from the model's waving pose.

Icons can be rendered directly with `cargo run --bin bongo-cat -- --render-icon assets/icons`.

Conversion is used only to produce the final runtime assets committed to the repository. `old_models/` is ignored, has been removed from the workspace, is not part of the build, and is never committed.

</details>

## Contributing

Issues and pull requests are welcome. If BongoCat makes your desktop a little livelier, please star the repository and share the latest release with other desktop-pet fans.

- [Report a bug](https://github.com/voidcatcn/BongoCat/issues/new)
- [Browse open issues](https://github.com/voidcatcn/BongoCat/issues)
- [Star the repository](https://github.com/voidcatcn/BongoCat)

## Security

The security policy and known transitive dependency exceptions are documented in [SECURITY.md](SECURITY.md). Custom model paths are confined to the selected model directory, image decoding is resource-limited, and model imports are staged with rollback.

## License

The project code is licensed under **MPL-2.0**. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for dependency and custom-model converter licenses.

The Live2D conversion dependency **MINT / mint-core** uses the **PolyForm Noncommercial 1.0.0** license; commercial distribution requires appropriate authorization or replacement of that conversion dependency.
