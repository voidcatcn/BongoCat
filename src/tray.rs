#[cfg(not(target_os = "windows"))]
use std::sync::Arc;

#[cfg(not(target_os = "windows"))]
use crate::shared::Shared;

#[cfg(target_os = "windows")]
mod platform {
    use std::sync::{Arc, Mutex, MutexGuard, Weak};

    use rune::{Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

    use crate::autostart;
    use crate::shared::Shared;

    pub struct AppTray {
        _slot: Arc<Mutex<Option<Arc<Tray>>>>,
    }

    pub fn create(shared: Arc<Shared>) -> Option<AppTray> {
        let slot = Arc::new(Mutex::new(None));
        let weak = Arc::downgrade(&slot);
        let callback_shared = Arc::clone(&shared);
        let spec = TraySpec::new("dev.bongocat.desktop", "BongoCat", tray_icon())
            .tooltip("BongoCat - 桌宠")
            .menu(menu(&shared));
        let tray = match Tray::new(spec, move |event| {
            let mut refresh = true;
            match event {
                TrayEvent::Activate { .. } => callback_shared.show_settings(),
                TrayEvent::Menu(id) => match id.as_str() {
                    "settings" => callback_shared.toggle_settings(),
                    "pet" => callback_shared.toggle_pet(),
                    "edit" => toggle_edit_mode(&callback_shared),
                    "keyboard" => toggle_setting(&callback_shared, Setting::Keyboard),
                    "pointer" => toggle_setting(&callback_shared, Setting::Pointer),
                    "gamepad" => toggle_setting(&callback_shared, Setting::Gamepad),
                    "top" => toggle_setting(&callback_shared, Setting::AlwaysOnTop),
                    "mirror" => toggle_setting(&callback_shared, Setting::Mirror),
                    "autostart" => toggle_autostart(&callback_shared),
                    "quit" => {
                        refresh = false;
                        callback_shared.quit_app();
                    }
                    _ => {}
                },
                _ => {}
            }
            if refresh {
                refresh_menu(&weak, &callback_shared);
            }
        }) {
            Ok(tray) => Arc::new(tray),
            Err(error) => {
                eprintln!("系统托盘不可用: {error}");
                return None;
            }
        };
        *lock(&slot) = Some(Arc::clone(&tray));
        let monitor = Arc::downgrade(&slot);
        let monitor_shared = Arc::clone(&shared);
        let _ = std::thread::Builder::new()
            .name("bongo-tray-monitor".to_owned())
            .spawn(move || {
                let mut previous = None;
                while monitor.strong_count() > 0 {
                    let state = (
                        monitor_shared.settings_version(),
                        monitor_shared.edit_mode(),
                        monitor_shared.pet_visible(),
                    );
                    if previous != Some(state) {
                        refresh_menu(&monitor, &monitor_shared);
                        previous = Some(state);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            });
        Some(AppTray { _slot: slot })
    }

    #[derive(Clone, Copy)]
    enum Setting {
        Keyboard,
        Pointer,
        Gamepad,
        AlwaysOnTop,
        Mirror,
    }

    fn menu(shared: &Shared) -> Vec<TrayItem> {
        let settings = shared.settings();
        vec![
            TrayItem::action("settings", "打开设置"),
            TrayItem::action(
                "pet",
                if shared.pet_visible() {
                    "隐藏猫咪"
                } else {
                    "显示猫咪"
                },
            ),
            TrayItem::Separator,
            TrayItem::check("edit", "移动模式", shared.edit_mode()),
            TrayItem::check("keyboard", "键盘响应", !settings.ignore_keyboard),
            TrayItem::check("pointer", "鼠标响应", !settings.ignore_pointer),
            TrayItem::check("gamepad", "手柄响应", !settings.ignore_gamepad),
            TrayItem::Separator,
            TrayItem::check("top", "始终置顶", settings.always_on_top),
            TrayItem::check("mirror", "水平镜像", settings.mirror),
            TrayItem::check("autostart", "开机自启", settings.autostart),
            TrayItem::Separator,
            TrayItem::action("quit", "退出 BongoCat"),
        ]
    }

    fn refresh_menu(slot: &Weak<Mutex<Option<Arc<Tray>>>>, shared: &Shared) {
        let Some(slot) = slot.upgrade() else {
            return;
        };
        if let Some(tray) = lock(&slot).as_ref() {
            tray.set_menu(menu(shared));
        }
    }

    fn toggle_edit_mode(shared: &Shared) {
        let enabled = !shared.edit_mode();
        shared.set_edit_mode(enabled);
        if let Some(window) = shared.pet_window()
            && let Err(error) = window.set_click_through(!enabled)
        {
            eprintln!("系统托盘切换鼠标穿透失败: {error}");
        }
    }

    fn toggle_setting(shared: &Shared, setting: Setting) {
        let settings = shared.update_settings(|settings| match setting {
            Setting::Keyboard => settings.ignore_keyboard = !settings.ignore_keyboard,
            Setting::Pointer => settings.ignore_pointer = !settings.ignore_pointer,
            Setting::Gamepad => settings.ignore_gamepad = !settings.ignore_gamepad,
            Setting::AlwaysOnTop => settings.always_on_top = !settings.always_on_top,
            Setting::Mirror => settings.mirror = !settings.mirror,
        });
        if matches!(setting, Setting::AlwaysOnTop)
            && let Some(window) = shared.pet_window()
        {
            window.set_always_on_top(settings.always_on_top);
        }
        if let Err(error) = shared.save_settings() {
            eprintln!("保存托盘设置失败: {error}");
        }
    }

    fn toggle_autostart(shared: &Shared) {
        let enabled = !shared.settings().autostart;
        match autostart::set_enabled(enabled) {
            Ok(()) => {
                shared.update_settings(|settings| settings.autostart = enabled);
                if let Err(error) = shared.save_settings() {
                    eprintln!("保存开机自启状态失败: {error}");
                }
            }
            Err(error) => eprintln!("切换开机自启失败: {error:#}"),
        }
    }

    fn tray_icon() -> TrayIcon {
        const SIZE: u32 = 32;
        let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
        for y in 0..SIZE {
            for x in 0..SIZE {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                let head = (fx - 16.0).powi(2) + (fy - 18.5).powi(2) <= 10.5f32.powi(2);
                let left_ear = point_in_triangle(fx, fy, (7.0, 8.0), (13.5, 16.0), (8.0, 19.0));
                let right_ear = point_in_triangle(fx, fy, (25.0, 8.0), (24.0, 19.0), (18.5, 16.0));
                if !head && !left_ear && !right_ear {
                    continue;
                }
                let index = ((y * SIZE + x) * 4) as usize;
                let eye = ((fx - 12.0).powi(2) + (fy - 18.0).powi(2) <= 1.4f32.powi(2))
                    || ((fx - 20.0).powi(2) + (fy - 18.0).powi(2) <= 1.4f32.powi(2));
                let nose = (fx - 16.0).abs() + (fy - 21.5).abs() * 1.4 <= 1.2;
                if eye || nose {
                    pixels[index..index + 4].copy_from_slice(&[48, 39, 46, 255]);
                } else {
                    pixels[index..index + 4].copy_from_slice(&[232, 145, 73, 255]);
                }
            }
        }
        TrayIcon::rgba(SIZE, SIZE, pixels)
    }

    fn point_in_triangle(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
        let sign = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
            (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
        };
        let d1 = sign((x, y), a, b);
        let d2 = sign((x, y), b, c);
        let d3 = sign((x, y), c, a);
        let has_negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let has_positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(has_negative && has_positive)
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(target_os = "windows")]
pub use platform::{AppTray, create};

#[cfg(not(target_os = "windows"))]
pub struct AppTray;

#[cfg(not(target_os = "windows"))]
pub fn create(_shared: Arc<Shared>) -> Option<AppTray> {
    let _ = autostart::is_enabled();
    None
}
