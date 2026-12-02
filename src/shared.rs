use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rune::WindowHandle;

use crate::config::Settings;

const OVERLAY_FULL: Duration = Duration::from_millis(120);
const OVERLAY_FADE: Duration = Duration::from_millis(160);
const OVERLAY_TTL: Duration = Duration::from_millis(280);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum InputKind {
    Keyboard = 0,
    Pointer = 1,
    Gamepad = 2,
    #[default]
    Idle = 3,
}

impl InputKind {
    pub fn from_byte(value: u8) -> Self {
        match value {
            0 => Self::Keyboard,
            1 => Self::Pointer,
            2 => Self::Gamepad,
            _ => Self::Idle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Keyboard => "键盘",
            Self::Pointer => "鼠标",
            Self::Gamepad => "手柄",
            Self::Idle => "待机",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeySide {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyOverlay {
    pub asset: &'static str,
    pub side: KeySide,
    pub opacity: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldKey {
    asset: &'static str,
    side: KeySide,
    kind: InputKind,
    order: u64,
}

#[derive(Clone, Debug)]
struct RecentKey {
    asset: &'static str,
    side: KeySide,
    kind: InputKind,
    order: u64,
    at: Instant,
}

#[derive(Clone, Copy)]
struct OverlayCandidate {
    asset: &'static str,
    side: KeySide,
    order: u64,
    opacity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ControlId {
    Keyboard(&'static str),
    Gamepad(&'static str),
}

pub struct Shared {
    settings: Mutex<Settings>,
    settings_version: AtomicU64,
    keyboard_enabled: AtomicBool,
    pointer_enabled: AtomicBool,
    gamepad_enabled: AtomicBool,
    left_hits: AtomicU32,
    right_hits: AtomicU32,
    mouse_x: AtomicI32,
    mouse_y: AtomicI32,
    mouse_seen: AtomicBool,
    last_input: AtomicU8,
    gamepad_left_x: AtomicI32,
    gamepad_left_y: AtomicI32,
    gamepad_right_x: AtomicI32,
    gamepad_right_y: AtomicI32,
    edit_mode: AtomicBool,
    toggle_settings: AtomicBool,
    pet_window: Mutex<Option<WindowHandle>>,
    pet_waker: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    settings_window: Mutex<Option<WindowHandle>>,
    settings_visible: AtomicBool,
    pet_visible: AtomicBool,
    quit_requested: AtomicBool,
    pressed: Mutex<HashMap<ControlId, HeldKey>>,
    recent: Mutex<Vec<RecentKey>>,
    press_sequence: AtomicU64,
    started: Instant,
    last_activity_ms: AtomicU64,
}

impl Shared {
    pub fn new(settings: Settings) -> Arc<Self> {
        let keyboard_enabled = !settings.ignore_keyboard;
        let pointer_enabled = !settings.ignore_pointer;
        let gamepad_enabled = !settings.ignore_gamepad;
        Arc::new(Self {
            settings: Mutex::new(settings),
            settings_version: AtomicU64::new(1),
            keyboard_enabled: AtomicBool::new(keyboard_enabled),
            pointer_enabled: AtomicBool::new(pointer_enabled),
            gamepad_enabled: AtomicBool::new(gamepad_enabled),
            left_hits: AtomicU32::new(0),
            right_hits: AtomicU32::new(0),
            mouse_x: AtomicI32::new(0),
            mouse_y: AtomicI32::new(0),
            mouse_seen: AtomicBool::new(false),
            last_input: AtomicU8::new(InputKind::Idle as u8),
            gamepad_left_x: AtomicI32::new(0),
            gamepad_left_y: AtomicI32::new(0),
            gamepad_right_x: AtomicI32::new(0),
            gamepad_right_y: AtomicI32::new(0),
            edit_mode: AtomicBool::new(false),
            toggle_settings: AtomicBool::new(false),
            pet_window: Mutex::new(None),
            pet_waker: Mutex::new(None),
            settings_window: Mutex::new(None),
            settings_visible: AtomicBool::new(true),
            pet_visible: AtomicBool::new(true),
            quit_requested: AtomicBool::new(false),
            pressed: Mutex::new(HashMap::new()),
            recent: Mutex::new(Vec::new()),
            press_sequence: AtomicU64::new(0),
            started: Instant::now(),
            last_activity_ms: AtomicU64::new(0),
        })
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn settings_version(&self) -> u64 {
        self.settings_version.load(Ordering::Acquire)
    }

    pub fn set_pet_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        *lock(&self.pet_waker) = Some(waker);
    }

    pub fn wake_pet(&self) {
        let waker = lock(&self.pet_waker).clone();
        if let Some(waker) = waker {
            waker();
        }
    }

    pub fn update_settings(&self, update: impl FnOnce(&mut Settings)) -> Settings {
        let (settings, keyboard_disabled, pointer_disabled, gamepad_disabled) = {
            let mut guard = lock(&self.settings);
            let keyboard_disabled = !guard.ignore_keyboard;
            let pointer_disabled = !guard.ignore_pointer;
            let gamepad_disabled = !guard.ignore_gamepad;
            update(&mut guard);
            guard.clamp();
            (
                guard.clone(),
                keyboard_disabled && guard.ignore_keyboard,
                pointer_disabled && guard.ignore_pointer,
                gamepad_disabled && guard.ignore_gamepad,
            )
        };

        self.keyboard_enabled
            .store(!settings.ignore_keyboard, Ordering::Release);
        self.pointer_enabled
            .store(!settings.ignore_pointer, Ordering::Release);
        self.gamepad_enabled
            .store(!settings.ignore_gamepad, Ordering::Release);

        if keyboard_disabled {
            self.clear_held(InputKind::Keyboard);
            self.clear_last_input(InputKind::Keyboard);
        }
        if pointer_disabled {
            self.clear_last_input(InputKind::Pointer);
        }
        if gamepad_disabled {
            self.clear_held(InputKind::Gamepad);
            self.set_gamepad_sticks((0.0, 0.0), (0.0, 0.0));
            self.clear_last_input(InputKind::Gamepad);
        }

        self.settings_version.fetch_add(1, Ordering::Release);
        settings
    }

    pub fn replace_settings(&self, settings: Settings) -> Settings {
        self.update_settings(|current| *current = settings)
    }

    pub fn save_settings(&self) -> std::io::Result<()> {
        self.settings().save()
    }

    pub fn input_allowed(&self, kind: InputKind) -> bool {
        match kind {
            InputKind::Keyboard => self.keyboard_enabled.load(Ordering::Acquire),
            InputKind::Pointer => self.pointer_enabled.load(Ordering::Acquire),
            InputKind::Gamepad => self.gamepad_enabled.load(Ordering::Acquire),
            InputKind::Idle => false,
        }
    }

    pub fn press_keyboard(&self, id: &'static str, asset: &'static str, side: KeySide) {
        if self.input_allowed(InputKind::Keyboard) {
            self.press_held(ControlId::Keyboard(id), asset, side, InputKind::Keyboard);
        }
    }

    pub fn release_keyboard(&self, id: &'static str) {
        if lock(&self.pressed)
            .remove(&ControlId::Keyboard(id))
            .is_some()
        {
            self.wake_pet();
        }
    }

    pub fn press_gamepad(&self, id: &'static str, asset: &'static str, side: KeySide) {
        if self.input_allowed(InputKind::Gamepad) {
            self.press_held(ControlId::Gamepad(id), asset, side, InputKind::Gamepad);
        }
    }

    pub fn release_gamepad(&self, id: &'static str) {
        if lock(&self.pressed)
            .remove(&ControlId::Gamepad(id))
            .is_some()
        {
            self.wake_pet();
        }
    }

    pub fn clear_gamepad(&self) {
        self.clear_held(InputKind::Gamepad);
        self.wake_pet();
    }

    fn press_held(&self, id: ControlId, asset: &'static str, side: KeySide, kind: InputKind) {
        let mut pressed = lock(&self.pressed);
        if !self.input_allowed(kind) || pressed.contains_key(&id) {
            return;
        }
        let order = self.press_sequence.fetch_add(1, Ordering::Relaxed) + 1;
        pressed.insert(
            id,
            HeldKey {
                asset,
                side,
                kind,
                order,
            },
        );
        drop(pressed);
        {
            let mut recent = lock(&self.recent);
            let now = Instant::now();
            recent.retain(|key| now.duration_since(key.at) < OVERLAY_TTL);
            recent.push(RecentKey {
                asset,
                side,
                kind,
                order,
                at: now,
            });
            if recent.len() > 64 {
                let overflow = recent.len() - 64;
                recent.drain(..overflow);
            }
        }

        self.pulse(side);
        self.set_last_input(kind);
    }

    pub fn held_sides(&self) -> (bool, bool) {
        let pressed = lock(&self.pressed);
        (
            pressed.values().any(|key| key.side == KeySide::Left),
            pressed.values().any(|key| key.side == KeySide::Right),
        )
    }

    pub fn pressed_overlays(&self, show_all: bool) -> Vec<KeyOverlay> {
        let now = Instant::now();
        let pressed = lock(&self.pressed);
        let mut recent = lock(&self.recent);
        recent.retain(|key| now.saturating_duration_since(key.at) < OVERLAY_TTL);

        let mut candidates = Vec::new();
        for key in pressed.values() {
            push_candidate(&mut candidates, key.asset, key.side, key.order, u8::MAX);
        }
        for key in recent.iter() {
            let opacity = overlay_opacity(now.saturating_duration_since(key.at));
            if opacity > 0 {
                push_candidate(&mut candidates, key.asset, key.side, key.order, opacity);
            }
        }

        if show_all {
            candidates.sort_by_key(|key| key.order);
            let overflow = candidates.len().saturating_sub(64);
            return candidates
                .into_iter()
                .skip(overflow)
                .map(KeyOverlay::from)
                .collect();
        }

        let latest_left = candidates
            .iter()
            .filter(|key| key.side == KeySide::Left)
            .max_by_key(|key| key.order);
        let latest_right = candidates
            .iter()
            .filter(|key| key.side == KeySide::Right)
            .max_by_key(|key| key.order);
        [latest_left, latest_right]
            .into_iter()
            .flatten()
            .copied()
            .map(KeyOverlay::from)
            .collect()
    }

    fn clear_held(&self, kind: InputKind) {
        lock(&self.pressed).retain(|_, key| key.kind != kind);
        lock(&self.recent).retain(|key| key.kind != kind);
    }

    fn clear_last_input(&self, kind: InputKind) {
        if self.last_input() == kind {
            self.last_input
                .store(InputKind::Idle as u8, Ordering::Release);
        }
    }

    pub fn pulse_left(&self, amount: u32) {
        self.left_hits.fetch_add(amount, Ordering::Relaxed);
        self.wake_pet();
    }

    pub fn pulse_right(&self, amount: u32) {
        self.right_hits.fetch_add(amount, Ordering::Relaxed);
        self.wake_pet();
    }

    fn pulse(&self, side: KeySide) {
        match side {
            KeySide::Left => self.pulse_left(1),
            KeySide::Right => self.pulse_right(1),
        }
    }

    pub fn pulses(&self) -> (u32, u32) {
        (
            self.left_hits.load(Ordering::Relaxed),
            self.right_hits.load(Ordering::Relaxed),
        )
    }

    pub fn set_mouse_position(&self, x: i32, y: i32) {
        let changed = !self.mouse_seen.load(Ordering::Acquire)
            || self.mouse_x.load(Ordering::Relaxed) != x
            || self.mouse_y.load(Ordering::Relaxed) != y;
        if !changed {
            return;
        }
        self.mouse_x.store(x, Ordering::Relaxed);
        self.mouse_y.store(y, Ordering::Relaxed);
        self.mouse_seen.store(true, Ordering::Release);
        self.touch_activity();
        self.wake_pet();
    }

    pub fn mouse_position(&self) -> Option<(i32, i32)> {
        self.mouse_seen.load(Ordering::Acquire).then(|| {
            (
                self.mouse_x.load(Ordering::Relaxed),
                self.mouse_y.load(Ordering::Relaxed),
            )
        })
    }

    pub fn set_last_input(&self, kind: InputKind) {
        if kind == InputKind::Idle || self.input_allowed(kind) {
            self.last_input.store(kind as u8, Ordering::Release);
            self.touch_activity();
            self.wake_pet();
        }
    }

    pub fn last_input(&self) -> InputKind {
        InputKind::from_byte(self.last_input.load(Ordering::Acquire))
    }

    pub fn touch_activity(&self) {
        let elapsed = self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        self.last_activity_ms.store(elapsed, Ordering::Relaxed);
    }

    pub fn idle_seconds(&self) -> f32 {
        let now = self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        let last = self.last_activity_ms.load(Ordering::Relaxed);
        now.wrapping_sub(last) as f32 / 1_000.0
    }

    pub fn set_gamepad_sticks(&self, left: (f32, f32), right: (f32, f32)) {
        let scale = |value: f32| (value.clamp(-1.0, 1.0) * 1_000_000.0).round() as i32;
        let values = [scale(left.0), scale(left.1), scale(right.0), scale(right.1)];
        let previous = [
            self.gamepad_left_x.load(Ordering::Relaxed),
            self.gamepad_left_y.load(Ordering::Relaxed),
            self.gamepad_right_x.load(Ordering::Relaxed),
            self.gamepad_right_y.load(Ordering::Relaxed),
        ];
        if values == previous {
            return;
        }
        self.gamepad_left_x.store(values[0], Ordering::Relaxed);
        self.gamepad_left_y.store(values[1], Ordering::Relaxed);
        self.gamepad_right_x.store(values[2], Ordering::Relaxed);
        self.gamepad_right_y.store(values[3], Ordering::Relaxed);
        self.wake_pet();
    }

    pub fn gamepad_sticks(&self) -> ((f32, f32), (f32, f32)) {
        let value = |axis: &AtomicI32| axis.load(Ordering::Relaxed) as f32 / 1_000_000.0;
        (
            (value(&self.gamepad_left_x), value(&self.gamepad_left_y)),
            (value(&self.gamepad_right_x), value(&self.gamepad_right_y)),
        )
    }

    pub fn edit_mode(&self) -> bool {
        self.edit_mode.load(Ordering::Acquire)
    }

    pub fn set_edit_mode(&self, enabled: bool) {
        self.edit_mode.store(enabled, Ordering::Release);
        self.wake_pet();
    }

    pub fn request_settings_toggle(&self) {
        self.toggle_settings.store(true, Ordering::Release);
        self.wake_pet();
    }

    pub fn take_settings_toggle(&self) -> bool {
        self.toggle_settings.swap(false, Ordering::AcqRel)
    }

    pub fn attach_pet_window(&self, window: WindowHandle) {
        *lock(&self.pet_window) = Some(window);
        self.pet_visible.store(true, Ordering::Release);
    }

    pub fn attach_settings_window(&self, window: WindowHandle) {
        *lock(&self.settings_window) = Some(window);
        self.settings_visible.store(true, Ordering::Release);
    }

    pub fn pet_window(&self) -> Option<WindowHandle> {
        lock(&self.pet_window).clone()
    }

    pub fn settings_window(&self) -> Option<WindowHandle> {
        lock(&self.settings_window).clone()
    }

    pub fn settings_visible(&self) -> bool {
        self.settings_visible.load(Ordering::Acquire)
    }

    pub fn pet_visible(&self) -> bool {
        self.pet_visible.load(Ordering::Acquire)
    }

    pub fn show_settings(&self) {
        if let Some(window) = self.settings_window() {
            window.show();
            window.focus();
            self.settings_visible.store(true, Ordering::Release);
        }
    }

    pub fn hide_settings(&self) {
        if let Some(window) = self.settings_window() {
            window.hide();
            self.settings_visible.store(false, Ordering::Release);
        }
    }

    pub fn toggle_settings(&self) {
        if self.settings_visible() {
            self.hide_settings();
        } else {
            self.show_settings();
        }
    }

    pub fn show_pet(&self) {
        if let Some(window) = self.pet_window() {
            window.show();
            self.pet_visible.store(true, Ordering::Release);
        }
    }

    pub fn hide_pet(&self) {
        if let Some(window) = self.pet_window() {
            window.hide();
            self.pet_visible.store(false, Ordering::Release);
        }
    }

    pub fn toggle_pet(&self) {
        if self.pet_visible() {
            self.hide_pet();
        } else {
            self.show_pet();
        }
    }

    pub fn quit_app(&self) {
        self.quit_requested.store(true, Ordering::Release);
        if let Some(window) = self.settings_window() {
            window.close();
        }
        if let Some(window) = self.pet_window() {
            window.close();
        }
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested.load(Ordering::Acquire)
    }
}

fn overlay_opacity(age: Duration) -> u8 {
    if age <= OVERLAY_FULL {
        u8::MAX
    } else if age >= OVERLAY_TTL {
        0
    } else {
        let fade_age = age.saturating_sub(OVERLAY_FULL).as_secs_f32();
        let fade = OVERLAY_FADE.as_secs_f32().max(f32::EPSILON);
        ((1.0 - fade_age / fade).clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8
    }
}

fn push_candidate(
    candidates: &mut Vec<OverlayCandidate>,
    asset: &'static str,
    side: KeySide,
    order: u64,
    opacity: u8,
) {
    if let Some(existing) = candidates
        .iter_mut()
        .find(|key| key.side == side && key.asset == asset)
    {
        if opacity > existing.opacity {
            existing.opacity = opacity;
        }
        existing.order = existing.order.max(order);
    } else {
        candidates.push(OverlayCandidate {
            asset,
            side,
            order,
            opacity,
        });
    }
}

impl From<OverlayCandidate> for KeyOverlay {
    fn from(value: OverlayCandidate) -> Self {
        Self {
            asset: value.asset,
            side: value.side,
            opacity: value.opacity,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_changes_wake_the_pet_but_unchanged_sticks_do_not() {
        let shared = Shared::new(Settings::default());
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        shared.set_pet_waker(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));

        shared.set_last_input(InputKind::Keyboard);
        shared.set_mouse_position(120, 80);
        let after_input = wakes.load(Ordering::Relaxed);
        assert!(after_input >= 2);

        shared.set_gamepad_sticks((0.0, 0.0), (0.0, 0.0));
        assert_eq!(wakes.load(Ordering::Relaxed), after_input);
    }

    #[test]
    fn held_sides_tracks_keyboard_press_and_release() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        assert_eq!(shared.held_sides(), (true, false));
        shared.release_keyboard("KeyA");
        assert_eq!(shared.held_sides(), (false, false));
    }

    #[test]
    fn fast_key_tap_keeps_an_overlay_before_fading() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        shared.release_keyboard("KeyA");
        let overlays = shared.pressed_overlays(false);
        assert_eq!(overlays.len(), 1);
        assert_eq!(overlays[0].asset, "KeyA");
        assert_eq!(overlays[0].opacity, u8::MAX);
        assert_eq!(overlay_opacity(Duration::ZERO), u8::MAX);
        assert_eq!(overlay_opacity(OVERLAY_FULL), u8::MAX);
        let mid_fade = overlay_opacity(OVERLAY_FULL + OVERLAY_FADE / 2);
        assert!(mid_fade > 0 && mid_fade < u8::MAX);
        assert_eq!(overlay_opacity(OVERLAY_TTL), 0);
    }

    #[test]
    fn compatibility_mode_keeps_one_key_per_hand() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        shared.press_keyboard("KeyB", "KeyB", KeySide::Left);
        shared.press_keyboard("LeftArrow", "LeftArrow", KeySide::Right);
        let overlays = shared.pressed_overlays(false);
        assert_eq!(
            overlays,
            vec![
                KeyOverlay {
                    asset: "KeyB",
                    side: KeySide::Left,
                    opacity: u8::MAX
                },
                KeyOverlay {
                    asset: "LeftArrow",
                    side: KeySide::Right,
                    opacity: u8::MAX
                }
            ]
        );
    }

    #[test]
    fn layered_mode_keeps_press_order() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        shared.press_gamepad("East", "East", KeySide::Right);
        let overlays = shared.pressed_overlays(true);
        assert_eq!(overlays[0].asset, "KeyA");
        assert_eq!(overlays[1].asset, "East");
    }

    #[test]
    fn disabling_an_input_family_releases_its_held_state() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        shared.update_settings(|settings| settings.ignore_keyboard = true);
        assert!(shared.pressed_overlays(true).is_empty());
        assert!(!shared.input_allowed(InputKind::Keyboard));
    }
}
