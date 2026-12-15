# BongoCat for Rust

[中文文档](README.zh-CN.md) | English

[![Latest release](https://img.shields.io/github/v/release/voidcatcn/BongoCat?style=flat-square&label=release)](https://github.com/voidcatcn/BongoCat/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/voidcatcn/BongoCat/total?style=flat-square&label=downloads)](https://github.com/voidcatcn/BongoCat/releases/latest)
[![Release workflow](https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml/badge.svg)](https://github.com/voidcatcn/BongoCat/actions/workflows/release.yml)
[![License](https://img.shields.io/github/license/voidcatcn/BongoCat?style=flat-square)](https://github.com/voidcatcn/BongoCat/blob/main/LICENSE)

**An open-source, frame-accurate Bongo Cat desktop pet built with Rust, Inox2D, and Rune.**

BongoCat reacts to keyboard, mouse, and gamepad input in real time. It supports click-through, hover fading, always-on-top, free positioning, mirroring, custom models, and migration from the classic BongoCat version.

![BongoCat preview](docs/preview.png)

## Download

[**Download the latest release →**](https://github.com/voidcatcn/BongoCat/releases/latest)

| Platform | Package |
|---|---|
| Windows x86_64 | Installer or portable ZIP |
| macOS universal | Apple Silicon + Intel app bundle |
| Linux x86_64 | Portable tarball |

No Rust toolchain is required for prebuilt releases.

## Highlights

- **Authentic legacy models**: Standard, Keyboard, and Gamepad scenes with the original desktop layering and paw animations.
- **Real-time input reactions**: keyboard, mouse, and gamepad support with IME-aware typing statistics.
- **Desktop-native control**: click-through, always-on-top, hover fade, idle hiding, free movement, and mirroring.
- **Customizable**: import `.inp` or legacy Live2D models and migrate settings from the previous BongoCat.
- **Efficient by design**: event-driven rendering, adaptive caches, and release builds optimized with Fat LTO.

## Features

- Recreates the legacy BongoCat standard, keyboard, and gamepad scenes, including their backgrounds.
- The cat body is occluded by the real desktop edge, keeping the cursor paw and desktop devices in the correct stacking order.
- Listens globally for keyboard, mouse, and gamepad input and switches to the matching scene automatically.
- Shows the legacy `left-keys` / `right-keys` paw layers while keyboard or gamepad buttons are held.
- Displays the most recent key on each hand by default, with an optional mode that stacks every pressed key in press order.
- Supports manually locking the scene to Auto, Standard, Keyboard, Gamepad, or any imported model.
- Keyboard, mouse, and gamepad input can be enabled or disabled independently; disabling an input source immediately clears its held-key state.
- Adjustable cat size from 10% to 300% and a render frame-rate limit from 10 to 144 FPS.
- Adjustable render quality from 50% to 200%; small models use supersampling by default to reduce aliasing.
- Independent CPU, RAM, and GPU budgets expressed as percentages of currently available resources. Lower budgets produce more conservative adaptive caches, pixel throughput, and frame-time targets.
- Transparent, borderless, always-on-top window with optional mouse click-through.
- Touch-screen friendly settings controls and pointer dragging, with enlarged slider hit targets.
- On Windows, a background Raw Input touch listener follows touches anywhere on the active screen without blocking the app underneath.
- Hover fade with a configurable delay and smooth transition, restoring opacity after the pointer leaves the cat.
- Auto-hide after inactivity; keyboard, mouse, or gamepad activity wakes the cat immediately.
- Movement Mode allows free dragging with the active mouse, pen, or touch pointer, and its position is saved automatically.
- Gaze direction is mapped across the entire display instead of being limited to the cat window.
- Horizontal and vertical flipping, X/Y mouse-axis inversion, overall opacity, and fade duration controls.
- Gamepad stick dead zone support, driving button, trigger, stick, and highlight animations.
- The settings page shows current-session and cumulative input character counts, provides a statistics toggle and one-click reset, and displays the app version at the top. Typing statistics are off by default. When enabled, only counts are stored, never input content; temporary focused-text buffers are zeroized when possible and password controls are skipped. On Windows, UI Automation compares focused text and covers Chinese IME in TSF, UWP, and browser apps, with traditional IMM composition text as a fallback.
- CPU rasterization uses multicore parallelism, transparent-layer bounds clipping, and idle-frame skipping.
- Only the active model, background, and key-layer render resources are retained; old resources are released when switching scenes.
- The settings page is organized into Appearance, Interaction, Input, and System sections, builds only the active section, and follows the system light/dark theme automatically.
- The interface supports System, English, Simplified Chinese, Traditional Chinese, Japanese, and Korean, following the operating-system locale by default.
- System tray menu and launch-at-login support; login launches show only the cat and keep the settings window hidden.
- Automatic or manual migration of settings, position, flip state, and the active model from the previous BongoCat version.
- Update checks on startup; systems in China may use the `gh.meali.top` metadata mirror first and fall back to GitHub directly on failure. Release and download URLs are reconstructed from the validated version tag against the official GitHub repository.
- App, window, and tray icons are rendered from the existing Inox2D model in a waving pose rather than hand-drawn artwork.
- Imports custom `.inp` models, legacy Live2D `.moc3` / `.model3.json` packages, and complete legacy BongoCat ZIP skin packages.
- Importing a legacy model also copies its `resources/left-keys` and `resources/right-keys` key layers.
- A loopback-only Action API lets approved third-party apps trigger wave, look, paw, typing, and reset actions. Every app must be approved in Settings, tokens are stored only as BLAKE3 hashes, and the full contract is documented in the [Action API guide](docs/action-api.md).

The settings layout stays minimal and follows the system light/dark theme automatically:

![Settings window](docs/settings-light.png)

## Run

```powershell
cargo run --bin bongo-cat --release
```

The first build fetches and compiles Rune at a pinned Git revision, so it takes longer than incremental builds.

## Controls

| Action | Behavior |
|---|---|
| Keyboard input | Switches to Keyboard mode automatically; main keyboard keys and modifiers are reflected by the left hand, while arrow keys are reflected by the right hand |
| Mouse buttons | Switches to Standard mode automatically and drives the mouse-button parameters |
| Gamepad buttons / stick | Switches to Gamepad mode automatically and drives buttons, sticks, and highlights |
| Hold a key | Shows the matching key-paw layer above the cat |
| `Ctrl + Alt + B` | Show / hide the settings window |
| `Ctrl + Alt + K` | Enable / ignore keyboard input |
| `Ctrl + Alt + M` | Enable / ignore mouse input |
| `Ctrl + Alt + G` | Enable / ignore gamepad input |
| `Ctrl + Alt + T` | Toggle always-on-top |
| `Ctrl + Alt + H` | Show / hide the cat |
| Tray menu | Settings, cat visibility, Movement Mode, device input, always-on-top, mirroring, launch at login, and quit |
| Settings → Appearance & Model | Model switching, import, size, opacity, mirroring, and render performance |
| Settings → Interaction | Movement Mode, always-on-top, mouse axes, hover fade, and idle hiding |
| Settings → Input Devices | Keyboard / mouse / gamepad toggles, key stacking, and gamepad dead zone |
| Settings → System | Launch at login, updates, third-party Action API, typing statistics, legacy migration, and config file location |

In normal mode, settings and position are saved to:

```text
%APPDATA%\BongoCat\settings.json
```

## Action API

BongoCat exposes a loopback-only JSON API at `http://127.0.0.1:47831`. Third-party apps must request authorization; approval happens manually in **Settings → System → Third-Party Action API**, and each approved app receives a Bearer token whose hash is stored locally. The API only triggers visual cat actions and never executes commands or exposes input content.

See [Action API documentation](docs/action-api.md) for the full authorization flow, endpoints, action parameters, examples, limits, and error codes. A [Chinese version](docs/action-api.zh-CN.md) is also available.

## Portable Mode

Create an extensionless empty file named `portable` next to `BongoCat.exe` and restart the app:

```text
BongoCat.exe
portable
settings.json
models\
```

Settings, window position, and custom models are then stored in the application directory. Portable Mode forcibly disables launch at login: existing autostart entries for the app are removed at startup, and neither the settings page nor the tray menu exposes an enable option. Anyinstaller installations use the `.aip-install.toml` receipt to force `%APPDATA%\BongoCat`, so a leftover `portable` file in an old installation directory cannot accidentally enable Portable Mode. Delete the `portable` file to return to `%APPDATA%\BongoCat`. The application directory must be writable.

```powershell
New-Item -ItemType File -Name portable
```

## Migrating from the Previous Version

On first launch, if `%APPDATA%\BongoCat\settings.json` does not exist yet, the app automatically detects and migrates data from the previous version. If the new version has already run, use **Settings → System → Migrate from Previous Version**.

Legacy data is read from:

```text
%LOCALAPPDATA%\BongoCat\config\settings.json
%LOCALAPPDATA%\BongoCat\state\session.json
%LOCALAPPDATA%\BongoCat\models\
```

The migration includes:

- Window position, scale, and overall opacity.
- Horizontal / vertical flipping, X/Y mouse-axis inversion, and the mouse-input ignored state.
- Hover hiding, hover delay, fade duration, and always-on-top.
- The active Standard / Keyboard / Gamepad / custom model.
- The active legacy custom model is converted into the new custom model slot, including its background and key layers.
- When migration is triggered manually, the current executable path is synchronized with the legacy launch-at-login setting.

Legacy data is read-only and is never modified or deleted. Random expressions, random motions, random audio, and other model-library entries are not migrated yet; the result is shown in the settings page.

## Importing Custom Models

Click **Import Model** in the settings page. Supported formats:

- Inochi2D `.inp`
- Live2D `.moc3`
- Live2D `.model3.json`
- Complete legacy BongoCat `.zip` skin packages; the Standard model is selected automatically

`.moc3` / `.model3.json` files are converted to Inox2D models in the background. Select the `.moc3` or `.model3.json` file from a complete model package; textures, `cdi3.json`, `physics3.json`, and other sidecar files must remain in their original directory.

Each import is stored in its own directory. Imported models are listed in the settings page and can be switched or deleted; the old single-slot `models/custom.inp` layout is still recognized.

```text
%APPDATA%\BongoCat\models\model-<name>-<timestamp>\
  custom.inp
  custom-background.png
  key-images\left\*.png
  key-images\right\*.png
  model.json
```

The following resources are read automatically from the legacy directory:

```text
resources/background.png
resources/left-keys/*.png
resources/right-keys/*.png
```

Both the legacy gamepad layer names `LeftTrigger` / `LeftTrigger2` and the current names `LeftShoulder` / `LeftTrigger` are recognized.

## Stability

- Release CI pins Rust 1.98.1 and requires formatting checks, Clippy, and the full test suite to pass before a release build is allowed.
- Crashes write `crash.log` to the settings directory and rotate it to `crash.previous.log` after it exceeds 1 MiB.
- Corrupt `settings.json` files are backed up as `settings.json.invalid-<timestamp>` before the app starts with defaults, preventing silent data loss.
- Windows UI Automation uses a 1-second connection timeout and a 3-second transaction timeout so an unresponsive external app cannot block the typing-statistics thread indefinitely.
- Failures to start the input, gamepad, statistics, or render threads emit diagnostic errors instead of failing silently.

## Performance

- Meshes are parallelized by whole rows per part, avoiding a separate Rayon wake-up for every small triangle.
- Barycentric coordinates and UVs advance incrementally along scanlines, removing repeated edge-function and division work from the hot loop.
- Native 612×354 backgrounds and key layers use a 1:1 fast compositing path that skips unnecessary bilinear sampling.
- Key and background layers are clipped to their alpha bounds; decoded cache for all 71 key images dropped from about 61.5 MiB to 4.4 MiB.
- Masks sample only alpha, reuse snapshots across frames using a mask-mesh structural signature, and reuse the full-canvas mask buffer per model instead of allocating and freeing it every frame.
- Static parts and mask parts are cached as 8-bit premultiplied images by local bounds and released immediately when the model or window size changes.
- The RAM budget directly caps the adaptive cache while the CPU budget also scales cache construction and the frame-time target. Cache size remains continuous and still reserves `max(512 MiB, total RAM / 8)` before applying the selected percentage.
- CPU and GPU budgets scale pixel work by the square root of the lowest selected budget, because raster and composite cost grow roughly with pixel area. Frame-time EWMA can reduce render resolution further when the measured frame exceeds the allowed budget, then gradually recover when headroom returns.
- The GPU budget controls portable pixel throughput instead of relying on vendor-specific driver utilization APIs, so it behaves consistently across Windows, macOS, and Linux.
- The total cache is split continuously between parts and masks at roughly 2:1; it shrinks immediately under memory pressure and enables the static background layer only after reaching the budget-scaled threshold without pressure.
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

## Implementation Notes

- `src/app.rs`: Rune multi-window handling, settings page, dragging, fading, idle hiding, mirroring, and model-import state.
- `src/input.rs`: `rdev` global keyboard/mouse hooks, `gilrs` gamepad polling, device toggles, shortcuts, and dead zones.
- `src/action_api.rs`: loopback-only HTTP Action API, manual app authorization, hashed Bearer tokens, action validation, and request limits.
- `src/shared.rs`: cross-thread settings, held-key sets, API action overrides and pending authorizations, activity timestamps, window visibility, and quit requests.
- `src/tray.rs`: Rune system tray menu and rendered icon.
- `src/icon.rs`: PNG / ICO icon generation from the Inox2D waving pose.
- `src/autostart.rs`: launch-at-login management through `auto-launch`.
- `src/typing_stats.rs`: global character statistics, Windows IME composition-commit detection, and persistence.
- `src/stability.rs`: crash log and panic hook.
- `src/importer.rs`: custom model import, Live2D → Inox2D conversion, and key-layer copying.
- `src/legacy_migration.rs`: migration of legacy settings, session state, and the active model.
- `src/model.rs`: loading embedded or custom Inox2D `.inp` models.
- `src/rig.rs`: parsing baked original Live2D parameter data and restoring deformation, opacity, and layer animation.
- `src/render.rs`: premultiplied-alpha triangle rasterization, masks, layer sorting, topmost key feedback, and Rune `NativeSurface` frame output.
- `src/key_images.rs`: embedded key-paw layers for the three legacy models.
- `assets/models/*.inp`: Inox2D models converted from legacy `.moc3`, textures, and configuration.
- `assets/backgrounds/*.png`: backgrounds for the three legacy scenes.
- `assets/key-images/*.png`: legacy keyboard and gamepad key-paw layers.
- `assets/icons/*`: PNG / ICO application icons rendered from the model's waving pose.

Icons can be rendered directly with: `cargo run --bin bongo-cat -- --render-icon assets/icons`

Conversion is used only to produce the final runtime assets committed to the repository. `old_models/` is ignored, has been removed from the workspace, is not part of the build, and is never committed.

## Contributing

Issues and pull requests are welcome. If BongoCat is useful to you, please star the repository and share the latest release with other desktop-pet fans.

- [Report a bug](https://github.com/voidcatcn/BongoCat/issues/new)
- [Browse open issues](https://github.com/voidcatcn/BongoCat/issues)
- [Star the repository](https://github.com/voidcatcn/BongoCat)

## Security

Security policy and known transitive dependency exceptions are documented in [SECURITY.md](SECURITY.md). Custom model paths are confined to the selected model directory, image decoding is resource-limited, and model imports are staged with rollback.

## License

The project code is licensed under the repository's **MPL-2.0**. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for dependency and custom-model converter licenses.

The Live2D conversion dependency **MINT / mint-core** uses the **PolyForm Noncommercial 1.0.0** license; commercial distribution requires appropriate authorization or replacement of that conversion dependency.
