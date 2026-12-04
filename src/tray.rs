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
        let mut items = vec![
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
        ];
        if !crate::config::portable_mode() {
            items.push(TrayItem::check("autostart", "开机自启", settings.autostart));
        }
        items.push(TrayItem::Separator);
        items.push(TrayItem::action("quit", "退出 BongoCat"));
        items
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
        if crate::config::portable_mode() {
            shared.update_settings(|settings| settings.autostart = false);
            if let Err(error) = shared.save_settings() {
                eprintln!("保存便携模式开机自启动状态失败: {error}");
            }
            return;
        }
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
        let icon = image::load_from_memory(include_bytes!("../assets/icons/bongocat-wave-64.png"))
            .expect("embedded tray icon must decode")
            .into_rgba8();
        let (width, height) = icon.dimensions();
        TrayIcon::rgba(width, height, icon.into_raw())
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
    let _ = crate::autostart::is_enabled();
    None
}
