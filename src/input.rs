use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gilrs::{Axis, Button as PadButton, Gilrs};
use rdev::{Button, EventType, Key};

use crate::shared::{InputKind, KeySide, Shared};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyBinding {
    id: &'static str,
    asset: &'static str,
    side: KeySide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HotkeyAction {
    Settings,
    Keyboard,
    Pointer,
    Gamepad,
    AlwaysOnTop,
    Cat,
}

const PAD_BUTTONS: [(PadButton, KeyBinding); 16] = [
    (
        PadButton::South,
        KeyBinding {
            id: "South",
            asset: "South",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::East,
        KeyBinding {
            id: "East",
            asset: "East",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::North,
        KeyBinding {
            id: "North",
            asset: "North",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::West,
        KeyBinding {
            id: "West",
            asset: "West",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::DPadUp,
        KeyBinding {
            id: "DPadUp",
            asset: "DPadUp",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::DPadDown,
        KeyBinding {
            id: "DPadDown",
            asset: "DPadDown",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::DPadLeft,
        KeyBinding {
            id: "DPadLeft",
            asset: "DPadLeft",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::DPadRight,
        KeyBinding {
            id: "DPadRight",
            asset: "DPadRight",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::LeftTrigger,
        KeyBinding {
            id: "LeftShoulder",
            asset: "LeftTrigger",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::LeftTrigger2,
        KeyBinding {
            id: "LeftTrigger",
            asset: "LeftTrigger2",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::RightTrigger,
        KeyBinding {
            id: "RightShoulder",
            asset: "RightTrigger",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::RightTrigger2,
        KeyBinding {
            id: "RightTrigger",
            asset: "RightTrigger2",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::Start,
        KeyBinding {
            id: "Start",
            asset: "Start",
            side: KeySide::Right,
        },
    ),
    (
        PadButton::Select,
        KeyBinding {
            id: "Select",
            asset: "Select",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::LeftThumb,
        KeyBinding {
            id: "LeftStick",
            asset: "LeftStick",
            side: KeySide::Left,
        },
    ),
    (
        PadButton::RightThumb,
        KeyBinding {
            id: "RightStick",
            asset: "RightStick",
            side: KeySide::Right,
        },
    ),
];

pub fn spawn(shared: Arc<Shared>) {
    let keyboard_and_mouse = Arc::clone(&shared);
    if let Err(error) = thread::Builder::new()
        .name("bongo-global-input".to_owned())
        .spawn(move || listen_keyboard_and_mouse(keyboard_and_mouse))
    {
        eprintln!("启动全局键鼠监听失败: {error}");
    }

    crate::touch_input::spawn(Arc::clone(&shared));
    crate::typing_stats::spawn(Arc::clone(&shared));

    let gamepad = Arc::clone(&shared);
    if let Err(error) = thread::Builder::new()
        .name("bongo-gamepad".to_owned())
        .spawn(move || poll_gamepad(gamepad))
    {
        eprintln!("启动手柄监听失败: {error}");
    }
}

fn listen_keyboard_and_mouse(shared: Arc<Shared>) {
    let mut control_left = false;
    let mut control_right = false;
    let mut alt_down = false;
    let mut meta_left = false;
    let mut meta_right = false;
    let mut hotkey_down = [false; 6];

    let result = rdev::listen(move |event| match event.event_type {
        EventType::KeyPress(key) => {
            match key {
                Key::ControlLeft => control_left = true,
                Key::ControlRight => control_right = true,
                Key::Alt => alt_down = true,
                Key::MetaLeft => meta_left = true,
                Key::MetaRight => meta_right = true,
                _ => {}
            }

            if (control_left || control_right)
                && alt_down
                && let Some(action) = hotkey_action(key)
            {
                let index = action as usize;
                if !hotkey_down[index] {
                    hotkey_down[index] = true;
                    perform_hotkey(&shared, action);
                }
                return;
            }

            if shared.typing_stats_enabled() {
                let shortcut_modifier =
                    control_left || control_right || alt_down || meta_left || meta_right;
                shared.add_typing_characters(crate::typing_stats::count_key_press(
                    key,
                    shortcut_modifier,
                ));
            }
            if let Some(binding) = keyboard_binding(key) {
                shared.press_keyboard(binding.id, binding.asset, binding.side);
            }
        }
        EventType::KeyRelease(key) => {
            match key {
                Key::ControlLeft => control_left = false,
                Key::ControlRight => control_right = false,
                Key::Alt => alt_down = false,
                Key::MetaLeft => meta_left = false,
                Key::MetaRight => meta_right = false,
                _ => {}
            }
            if let Some(action) = hotkey_action(key) {
                hotkey_down[action as usize] = false;
            }
            if let Some(binding) = keyboard_binding(key) {
                shared.release_keyboard(binding.id);
            }
        }
        EventType::ButtonPress(button) => {
            if !shared.input_allowed(InputKind::Pointer) {
                return;
            }
            match button {
                Button::Left => shared.pulse_left(1),
                Button::Right => shared.pulse_right(1),
                Button::Middle | Button::Unknown(_) => {
                    shared.pulse_left(1);
                    shared.pulse_right(1);
                }
            }
            shared.set_last_input(InputKind::Pointer);
        }
        EventType::ButtonRelease(_) => {
            if shared.input_allowed(InputKind::Pointer) {
                shared.set_last_input(InputKind::Pointer);
            }
        }
        EventType::Wheel { delta_x, delta_y } if delta_x != 0 || delta_y != 0 => {
            if !shared.input_allowed(InputKind::Pointer) {
                return;
            }
            shared.pulse_left(1);
            shared.pulse_right(1);
            shared.set_last_input(InputKind::Pointer);
        }
        EventType::MouseMove { x, y } if shared.mouse_tracking_enabled() || shared.edit_mode() => {
            shared.set_mouse_position(x as i32, y as i32);
        }
        _ => {}
    });

    if let Err(error) = result {
        eprintln!("全局键鼠监听启动失败: {error:?}");
    }
}

fn perform_hotkey(shared: &Shared, action: HotkeyAction) {
    match action {
        HotkeyAction::Settings => shared.request_settings_toggle(),
        HotkeyAction::Keyboard => toggle_input(shared, InputKind::Keyboard),
        HotkeyAction::Pointer => toggle_input(shared, InputKind::Pointer),
        HotkeyAction::Gamepad => toggle_input(shared, InputKind::Gamepad),
        HotkeyAction::AlwaysOnTop => {
            let settings = shared.update_settings(|settings| {
                settings.always_on_top = !settings.always_on_top;
            });
            if let Some(window) = shared.pet_window() {
                window.set_always_on_top(settings.always_on_top);
            }
            if let Err(error) = shared.save_settings() {
                eprintln!("保存置顶设置失败: {error}");
            }
        }
        HotkeyAction::Cat => shared.toggle_pet(),
    }
}

fn toggle_input(shared: &Shared, kind: InputKind) {
    shared.update_settings(|settings| match kind {
        InputKind::Keyboard => settings.ignore_keyboard = !settings.ignore_keyboard,
        InputKind::Pointer => settings.ignore_pointer = !settings.ignore_pointer,
        InputKind::Gamepad => settings.ignore_gamepad = !settings.ignore_gamepad,
        InputKind::Idle => {}
    });
    if let Err(error) = shared.save_settings() {
        eprintln!("保存输入开关失败: {error}");
    }
}

fn hotkey_action(key: Key) -> Option<HotkeyAction> {
    match key {
        Key::KeyB => Some(HotkeyAction::Settings),
        Key::KeyK => Some(HotkeyAction::Keyboard),
        Key::KeyM => Some(HotkeyAction::Pointer),
        Key::KeyG => Some(HotkeyAction::Gamepad),
        Key::KeyT => Some(HotkeyAction::AlwaysOnTop),
        Key::KeyH => Some(HotkeyAction::Cat),
        _ => None,
    }
}

fn keyboard_binding(key: Key) -> Option<KeyBinding> {
    let (id, asset) = match key {
        Key::Alt => ("Alt", "Alt"),
        Key::AltGr => ("AltGr", "AltGr"),
        Key::Backspace => ("Backspace", "Backspace"),
        Key::CapsLock => ("CapsLock", "CapsLock"),
        Key::ControlLeft => ("ControlLeft", "ControlLeft"),
        Key::ControlRight => ("ControlRight", "ControlRight"),
        Key::Delete => ("Delete", "Delete"),
        Key::End => ("End", "End"),
        Key::Escape => ("Escape", "Escape"),
        Key::F1 => ("F1", "Fn"),
        Key::F2 => ("F2", "Fn"),
        Key::F3 => ("F3", "Fn"),
        Key::F4 => ("F4", "Fn"),
        Key::F5 => ("F5", "Fn"),
        Key::F6 => ("F6", "Fn"),
        Key::F7 => ("F7", "Fn"),
        Key::F8 => ("F8", "Fn"),
        Key::F9 => ("F9", "Fn"),
        Key::F10 => ("F10", "Fn"),
        Key::F11 => ("F11", "Fn"),
        Key::F12 => ("F12", "Fn"),
        Key::Function => ("Function", "Fn"),
        Key::Home => ("Home", "Home"),
        Key::MetaLeft => ("MetaLeft", "Meta"),
        Key::MetaRight => ("MetaRight", "Meta"),
        Key::PageDown => ("PageDown", "PageDown"),
        Key::PageUp => ("PageUp", "PageUp"),
        Key::Return => ("Return", "Return"),
        Key::ShiftLeft => ("ShiftLeft", "ShiftLeft"),
        Key::ShiftRight => ("ShiftRight", "ShiftRight"),
        Key::Space => ("Space", "Space"),
        Key::Tab => ("Tab", "Tab"),
        Key::PrintScreen => ("PrintScreen", "PrintScreen"),
        Key::ScrollLock => ("ScrollLock", "ScrollLock"),
        Key::Pause => ("Pause", "Pause"),
        Key::NumLock => ("NumLock", "NumLock"),
        Key::BackQuote => ("BackQuote", "BackQuote"),
        Key::Num1 => ("Num1", "Num1"),
        Key::Num2 => ("Num2", "Num2"),
        Key::Num3 => ("Num3", "Num3"),
        Key::Num4 => ("Num4", "Num4"),
        Key::Num5 => ("Num5", "Num5"),
        Key::Num6 => ("Num6", "Num6"),
        Key::Num7 => ("Num7", "Num7"),
        Key::Num8 => ("Num8", "Num8"),
        Key::Num9 => ("Num9", "Num9"),
        Key::Num0 => ("Num0", "Num0"),
        Key::Minus => ("Minus", "Minus"),
        Key::Equal => ("Equal", "Equal"),
        Key::KeyQ => ("KeyQ", "KeyQ"),
        Key::KeyW => ("KeyW", "KeyW"),
        Key::KeyE => ("KeyE", "KeyE"),
        Key::KeyR => ("KeyR", "KeyR"),
        Key::KeyT => ("KeyT", "KeyT"),
        Key::KeyY => ("KeyY", "KeyY"),
        Key::KeyU => ("KeyU", "KeyU"),
        Key::KeyI => ("KeyI", "KeyI"),
        Key::KeyO => ("KeyO", "KeyO"),
        Key::KeyP => ("KeyP", "KeyP"),
        Key::LeftBracket => ("LeftBracket", "LeftBracket"),
        Key::RightBracket => ("RightBracket", "RightBracket"),
        Key::KeyA => ("KeyA", "KeyA"),
        Key::KeyS => ("KeyS", "KeyS"),
        Key::KeyD => ("KeyD", "KeyD"),
        Key::KeyF => ("KeyF", "KeyF"),
        Key::KeyG => ("KeyG", "KeyG"),
        Key::KeyH => ("KeyH", "KeyH"),
        Key::KeyJ => ("KeyJ", "KeyJ"),
        Key::KeyK => ("KeyK", "KeyK"),
        Key::KeyL => ("KeyL", "KeyL"),
        Key::SemiColon => ("SemiColon", "SemiColon"),
        Key::Quote => ("Quote", "Quote"),
        Key::BackSlash => ("BackSlash", "BackSlash"),
        Key::IntlBackslash => ("IntlBackslash", "IntlBackslash"),
        Key::KeyZ => ("KeyZ", "KeyZ"),
        Key::KeyX => ("KeyX", "KeyX"),
        Key::KeyC => ("KeyC", "KeyC"),
        Key::KeyV => ("KeyV", "KeyV"),
        Key::KeyB => ("KeyB", "KeyB"),
        Key::KeyN => ("KeyN", "KeyN"),
        Key::KeyM => ("KeyM", "KeyM"),
        Key::Comma => ("Comma", "Comma"),
        Key::Dot => ("Dot", "Dot"),
        Key::Slash => ("Slash", "Slash"),
        Key::Insert => ("Insert", "Insert"),
        Key::KpReturn => ("KpReturn", "KpReturn"),
        Key::KpMinus => ("KpMinus", "KpMinus"),
        Key::KpPlus => ("KpPlus", "KpPlus"),
        Key::KpMultiply => ("KpMultiply", "KpMultiply"),
        Key::KpDivide => ("KpDivide", "KpDivide"),
        Key::Kp0 => ("Kp0", "Kp0"),
        Key::Kp1 => ("Kp1", "Kp1"),
        Key::Kp2 => ("Kp2", "Kp2"),
        Key::Kp3 => ("Kp3", "Kp3"),
        Key::Kp4 => ("Kp4", "Kp4"),
        Key::Kp5 => ("Kp5", "Kp5"),
        Key::Kp6 => ("Kp6", "Kp6"),
        Key::Kp7 => ("Kp7", "Kp7"),
        Key::Kp8 => ("Kp8", "Kp8"),
        Key::Kp9 => ("Kp9", "Kp9"),
        Key::KpDelete => ("KpDelete", "KpDelete"),
        Key::UpArrow => ("UpArrow", "UpArrow"),
        Key::DownArrow => ("DownArrow", "DownArrow"),
        Key::LeftArrow => ("LeftArrow", "LeftArrow"),
        Key::RightArrow => ("RightArrow", "RightArrow"),
        Key::Unknown(_) => return None,
    };
    let side = if matches!(
        key,
        Key::UpArrow | Key::DownArrow | Key::LeftArrow | Key::RightArrow
    ) {
        KeySide::Right
    } else {
        KeySide::Left
    };
    Some(KeyBinding { id, asset, side })
}

fn poll_gamepad(shared: Arc<Shared>) {
    let mut gilrs = match Gilrs::new() {
        Ok(gilrs) => gilrs,
        Err(error) => {
            eprintln!("手柄监听启动失败: {error}");
            return;
        }
    };

    let mut previous = [false; PAD_BUTTONS.len()];
    let mut previous_gamepad = None;

    loop {
        while gilrs.next_event().is_some() {}

        let Some((id, _)) = gilrs.gamepads().next() else {
            if previous.iter().any(|pressed| *pressed) {
                shared.clear_gamepad();
            }
            previous.fill(false);
            previous_gamepad = None;
            shared.set_gamepad_sticks((0.0, 0.0), (0.0, 0.0));
            thread::sleep(Duration::from_millis(250));
            continue;
        };

        let enabled = shared.input_allowed(InputKind::Gamepad);
        if previous_gamepad != Some(id) {
            previous_gamepad = Some(id);
            if enabled {
                shared.clear_gamepad();
            }
            previous.fill(false);
        }

        if !enabled {
            previous.fill(false);
            shared.set_gamepad_sticks((0.0, 0.0), (0.0, 0.0));
            thread::sleep(Duration::from_millis(250));
            continue;
        }

        let gamepad = gilrs.gamepad(id);
        for (index, (button, binding)) in PAD_BUTTONS.iter().copied().enumerate() {
            let pressed = gamepad.is_pressed(button);
            if pressed != previous[index] {
                previous[index] = pressed;
                if pressed {
                    shared.press_gamepad(binding.id, binding.asset, binding.side);
                } else {
                    shared.release_gamepad(binding.id);
                }
            }
        }

        let dead_zone = shared.gamepad_dead_zone();
        let left = apply_dead_zone(
            gamepad.value(Axis::LeftStickX),
            gamepad.value(Axis::LeftStickY),
            dead_zone,
        );
        let right = apply_dead_zone(
            gamepad.value(Axis::RightStickX),
            gamepad.value(Axis::RightStickY),
            dead_zone,
        );
        shared.set_gamepad_sticks(left, right);

        let stick_now = left.0 != 0.0 || left.1 != 0.0 || right.0 != 0.0 || right.1 != 0.0;
        if stick_now {
            shared.set_last_input(InputKind::Gamepad);
        }

        thread::sleep(Duration::from_millis(16));
    }
}

fn apply_dead_zone(x: f32, y: f32, dead_zone: f32) -> (f32, f32) {
    let x = x.clamp(-1.0, 1.0);
    let y = y.clamp(-1.0, 1.0);
    let magnitude = (x * x + y * y).sqrt();
    if magnitude <= dead_zone {
        return (0.0, 0.0);
    }
    let scale = ((magnitude - dead_zone) / (1.0 - dead_zone)).min(1.0) / magnitude;
    (x * scale, y * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topmost_hotkey_is_registered() {
        assert_eq!(hotkey_action(Key::KeyT), Some(HotkeyAction::AlwaysOnTop));
    }
    #[test]
    fn keyboard_block_uses_the_left_paw_and_arrows_use_the_right() {
        assert_eq!(
            keyboard_binding(Key::KeyA),
            Some(KeyBinding {
                id: "KeyA",
                asset: "KeyA",
                side: KeySide::Left,
            })
        );
        assert_eq!(keyboard_binding(Key::KeyY).unwrap().side, KeySide::Left);
        assert_eq!(keyboard_binding(Key::KeyY).unwrap().asset, "KeyY");
        assert_eq!(
            keyboard_binding(Key::LeftArrow).unwrap().side,
            KeySide::Right
        );
    }

    #[test]
    fn function_keys_fall_back_to_the_shared_fn_artwork() {
        assert_eq!(keyboard_binding(Key::F5).unwrap().asset, "Fn");
        assert_eq!(keyboard_binding(Key::Function).unwrap().asset, "Fn");
    }

    #[test]
    fn gamepad_legacy_trigger_names_keep_distinct_controls() {
        let shoulder = PAD_BUTTONS
            .iter()
            .find(|(button, _)| *button == PadButton::LeftTrigger)
            .unwrap()
            .1;
        let trigger = PAD_BUTTONS
            .iter()
            .find(|(button, _)| *button == PadButton::LeftTrigger2)
            .unwrap()
            .1;
        assert_eq!(shoulder.asset, "LeftTrigger");
        assert_eq!(trigger.asset, "LeftTrigger2");
        assert_ne!(shoulder.id, trigger.id);
    }

    #[test]
    fn stick_dead_zone_rescales_without_a_jump() {
        assert_eq!(apply_dead_zone(0.1, 0.0, 0.2), (0.0, 0.0));
        let (x, y) = apply_dead_zone(0.6, 0.0, 0.2);
        assert!((x - 0.5).abs() < 1e-5);
        assert_eq!(y, 0.0);
    }
}
