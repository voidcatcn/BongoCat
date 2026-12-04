#![allow(unsafe_code)]

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rdev::Key;

use crate::shared::Shared;

const STATS_SAVE_INTERVAL: Duration = Duration::from_secs(5);
const IME_POLL_INTERVAL: Duration = Duration::from_millis(40);
const IME_ACTIVE_WINDOW_SECONDS: f32 = 3.0;

pub fn spawn(shared: Arc<Shared>) {
    spawn_saver(Arc::clone(&shared));
    #[cfg(target_os = "windows")]
    spawn_ime_counter(shared);
}

fn spawn_saver(shared: Arc<Shared>) {
    let _ = thread::Builder::new()
        .name("bongo-typing-stats-save".to_owned())
        .spawn(move || {
            while !shared.quit_requested() {
                thread::sleep(STATS_SAVE_INTERVAL);
                shared.persist_typing_stats();
            }
            shared.persist_typing_stats();
        });
}

pub fn count_key_press(key: Key, shortcut_modifier: bool) -> u64 {
    if shortcut_modifier || is_cjk_ime_active() {
        return 0;
    }
    u64::from(is_character_key(key))
}

fn is_character_key(key: Key) -> bool {
    matches!(
        key,
        Key::BackQuote
            | Key::Num1
            | Key::Num2
            | Key::Num3
            | Key::Num4
            | Key::Num5
            | Key::Num6
            | Key::Num7
            | Key::Num8
            | Key::Num9
            | Key::Num0
            | Key::Minus
            | Key::Equal
            | Key::KeyQ
            | Key::KeyW
            | Key::KeyE
            | Key::KeyR
            | Key::KeyT
            | Key::KeyY
            | Key::KeyU
            | Key::KeyI
            | Key::KeyO
            | Key::KeyP
            | Key::LeftBracket
            | Key::RightBracket
            | Key::KeyA
            | Key::KeyS
            | Key::KeyD
            | Key::KeyF
            | Key::KeyG
            | Key::KeyH
            | Key::KeyJ
            | Key::KeyK
            | Key::KeyL
            | Key::SemiColon
            | Key::Quote
            | Key::BackSlash
            | Key::IntlBackslash
            | Key::KeyZ
            | Key::KeyX
            | Key::KeyC
            | Key::KeyV
            | Key::KeyB
            | Key::KeyN
            | Key::KeyM
            | Key::Comma
            | Key::Dot
            | Key::Slash
            | Key::KpMinus
            | Key::KpPlus
            | Key::KpMultiply
            | Key::KpDivide
            | Key::Kp0
            | Key::Kp1
            | Key::Kp2
            | Key::Kp3
            | Key::Kp4
            | Key::Kp5
            | Key::Kp6
            | Key::Kp7
            | Key::Kp8
            | Key::Kp9
    )
}

fn count_committed_text(text: &str) -> u64 {
    text.chars()
        .filter(|character| !character.is_whitespace() && !character.is_control())
        .count() as u64
}

fn count_composition_text(text: &str) -> u64 {
    if !text.is_ascii() {
        count_committed_text(text)
    } else {
        0
    }
}

#[cfg(target_os = "windows")]
fn spawn_ime_counter(shared: Arc<Shared>) {
    let _ = thread::Builder::new()
        .name("bongo-ime-typing-stats".to_owned())
        .spawn(move || {
            let mut tracker = ImeTracker::default();
            while !shared.quit_requested() {
                if shared.idle_seconds() <= IME_ACTIVE_WINDOW_SECONDS {
                    shared.add_typing_characters(tracker.poll());
                } else {
                    tracker.reset();
                }
                thread::sleep(IME_POLL_INTERVAL);
            }
            shared.persist_typing_stats();
        });
}

#[cfg(target_os = "windows")]
#[derive(Default)]
struct ImeTracker {
    window: isize,
    composition: String,
    result: String,
}

#[cfg(target_os = "windows")]
impl ImeTracker {
    fn reset(&mut self) {
        self.window = 0;
        self.composition.clear();
        self.result.clear();
    }

    fn poll(&mut self) -> u64 {
        let window = windows_ffi::foreground_window();
        if window == 0 {
            self.reset();
            return 0;
        }
        if window != self.window {
            self.reset();
            self.window = window;
        }
        if !windows_ffi::is_cjk_ime_active(window) {
            self.composition.clear();
            self.result.clear();
            return 0;
        }
        let Some(context) = windows_ffi::ime_context(window) else {
            return 0;
        };
        let open = windows_ffi::ime_open(context);
        let composition = if open {
            windows_ffi::composition_string(context, windows_ffi::GCS_COMPSTR)
        } else {
            String::new()
        };
        let result = windows_ffi::composition_string(context, windows_ffi::GCS_RESULTSTR);
        windows_ffi::release_ime_context(window, context);

        let mut count = 0;
        if !result.is_empty() && result != self.result {
            count = count_committed_text(&result);
            self.result.clone_from(&result);
        } else if composition.is_empty() && !self.composition.is_empty() && result.is_empty() {
            count = count_composition_text(&self.composition);
        }
        if !composition.is_empty() && composition != self.composition {
            self.result.clear();
        }
        self.composition = composition;
        count
    }
}

#[cfg(target_os = "windows")]
fn is_cjk_ime_active() -> bool {
    let window = windows_ffi::foreground_window();
    window != 0 && windows_ffi::is_cjk_ime_active(window)
}

#[cfg(not(target_os = "windows"))]
fn is_cjk_ime_active() -> bool {
    false
}

#[cfg(target_os = "windows")]
mod windows_ffi {
    use std::ffi::c_void;
    use std::ptr;

    pub const GCS_COMPSTR: u32 = 0x0008;
    pub const GCS_RESULTSTR: u32 = 0x0800;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(window: isize, process_id: *mut u32) -> u32;
        fn GetKeyboardLayout(thread_id: u32) -> isize;
    }

    #[link(name = "imm32")]
    unsafe extern "system" {
        fn ImmGetContext(window: isize) -> isize;
        fn ImmReleaseContext(window: isize, context: isize) -> i32;
        fn ImmGetOpenStatus(context: isize) -> i32;
        fn ImmGetCompositionStringW(
            context: isize,
            index: u32,
            buffer: *mut c_void,
            length: u32,
        ) -> i32;
    }

    pub fn foreground_window() -> isize {
        // SAFETY: GetForegroundWindow has no pointer preconditions.
        unsafe { GetForegroundWindow() }
    }

    pub fn is_cjk_ime_active(window: isize) -> bool {
        // SAFETY: window is an HWND returned by GetForegroundWindow.
        let thread_id = unsafe { GetWindowThreadProcessId(window, ptr::null_mut()) };
        if thread_id == 0 {
            return false;
        }
        // SAFETY: GetKeyboardLayout accepts any thread id and returns an HKL.
        let layout = unsafe { GetKeyboardLayout(thread_id) } as usize;
        let language = (layout & 0xffff) as u16;
        matches!(
            language,
            0x0404 | 0x0804 | 0x0c04 | 0x1004 | 0x0411 | 0x0412
        ) && ime_context(window).is_some_and(|context| {
            // SAFETY: context is an HIMC returned by ImmGetContext.
            let open = unsafe { ImmGetOpenStatus(context) } != 0;
            release_ime_context(window, context);
            open
        })
    }

    pub fn ime_context(window: isize) -> Option<isize> {
        // SAFETY: window is an HWND; the returned HIMC is released by the caller.
        let context = unsafe { ImmGetContext(window) };
        (context != 0).then_some(context)
    }

    pub fn ime_open(context: isize) -> bool {
        // SAFETY: context is a live HIMC.
        unsafe { ImmGetOpenStatus(context) != 0 }
    }

    pub fn composition_string(context: isize, index: u32) -> String {
        // SAFETY: a null buffer with zero length asks ImmGetCompositionStringW for
        // the required UTF-16 byte count.
        let byte_count = unsafe { ImmGetCompositionStringW(context, index, ptr::null_mut(), 0) };
        if byte_count <= 0 {
            return String::new();
        }
        let mut units = vec![0u16; (byte_count as usize).div_ceil(2)];
        // SAFETY: the buffer is sized from the byte count returned by the API.
        let copied = unsafe {
            ImmGetCompositionStringW(
                context,
                index,
                units.as_mut_ptr().cast::<c_void>(),
                (units.len() * 2) as u32,
            )
        };
        if copied <= 0 {
            return String::new();
        }
        units.truncate(copied as usize / 2);
        String::from_utf16_lossy(&units)
    }

    pub fn release_ime_context(window: isize, context: isize) {
        // SAFETY: context came from ImmGetContext for this window and is released once.
        unsafe {
            ImmReleaseContext(window, context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committed_text_counts_unicode_characters_not_bytes() {
        assert_eq!(count_committed_text("你好，BongoCat!"), 12);
        assert_eq!(count_committed_text("hello world"), 10);
        assert_eq!(count_committed_text("\n\t"), 0);
    }

    #[test]
    fn ascii_composition_is_not_counted_as_committed_text() {
        assert_eq!(count_composition_text("nihao"), 0);
        assert_eq!(count_composition_text("你好"), 2);
    }
}
