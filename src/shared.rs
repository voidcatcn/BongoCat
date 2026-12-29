use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rune::WindowHandle;

use crate::config::Settings;
use crate::i18n::{Lang, tr};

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

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Keyboard => tr(lang, "键盘", "Keyboard"),
            Self::Pointer => tr(lang, "鼠标", "Mouse"),
            Self::Gamepad => tr(lang, "手柄", "Gamepad"),
            Self::Idle => tr(lang, "待机", "Idle"),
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ApiAction {
    Wave,
    Look { x: f32, y: f32 },
    Paw(KeySide),
    Typing(KeySide),
}

#[derive(Clone, Copy, Debug)]
struct ApiActionState {
    action: ApiAction,
    expires: Instant,
}

#[derive(Debug)]
pub enum ApiAuthDecision {
    Approved { token: String },
    Denied,
}

pub struct PendingApiAuth {
    pub id: u64,
    pub app: String,
    pub decision: SyncSender<ApiAuthDecision>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldKey {
    asset: &'static str,
    side: KeySide,
    kind: InputKind,
    order: u64,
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
    mouse_tracking_enabled: AtomicBool,
    touch_x_bits: AtomicU32,
    touch_y_bits: AtomicU32,
    touch_seen: AtomicBool,
    last_input: AtomicU8,
    gamepad_left_x: AtomicI32,
    gamepad_left_y: AtomicI32,
    gamepad_right_x: AtomicI32,
    gamepad_right_y: AtomicI32,
    gamepad_dead_zone: AtomicU32,
    edit_mode: AtomicBool,
    toggle_settings: AtomicBool,
    pet_window: Mutex<Option<WindowHandle>>,
    pet_waker: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    settings_window: Mutex<Option<WindowHandle>>,
    settings_visible: AtomicBool,
    pet_visible: AtomicBool,
    quit_requested: AtomicBool,
    pressed: Mutex<HashMap<ControlId, HeldKey>>,
    api_action: Mutex<Option<ApiActionState>>,
    api_auth_counter: AtomicU64,
    pending_api_auth: Mutex<Option<PendingApiAuth>>,

    press_sequence: AtomicU64,
    typing_characters_total: AtomicU64,
    typing_characters_session: AtomicU64,
    typing_stats_dirty: AtomicBool,
    typing_stats_enabled: AtomicBool,
    started: Instant,
    last_activity_ms: AtomicU64,
}

impl Shared {
    pub fn new(settings: Settings) -> Arc<Self> {
        let typing_characters = settings.typing_characters;
        let typing_stats_enabled = settings.typing_stats_enabled;
        let keyboard_enabled = !settings.ignore_keyboard;
        let pointer_enabled = !settings.ignore_pointer;
        let gamepad_enabled = !settings.ignore_gamepad;
        let mouse_tracking_enabled = !settings.ignore_pointer || settings.fade_on_hover;
        let gamepad_dead_zone = settings.gamepad_dead_zone.to_bits();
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
            mouse_tracking_enabled: AtomicBool::new(mouse_tracking_enabled),
            touch_x_bits: AtomicU32::new(0.0f32.to_bits()),
            touch_y_bits: AtomicU32::new(0.0f32.to_bits()),
            touch_seen: AtomicBool::new(false),
            last_input: AtomicU8::new(InputKind::Idle as u8),
            gamepad_left_x: AtomicI32::new(0),
            gamepad_left_y: AtomicI32::new(0),
            gamepad_right_x: AtomicI32::new(0),
            gamepad_right_y: AtomicI32::new(0),
            gamepad_dead_zone: AtomicU32::new(gamepad_dead_zone),
            edit_mode: AtomicBool::new(false),
            toggle_settings: AtomicBool::new(false),
            pet_window: Mutex::new(None),
            pet_waker: Mutex::new(None),
            settings_window: Mutex::new(None),
            settings_visible: AtomicBool::new(true),
            pet_visible: AtomicBool::new(true),
            quit_requested: AtomicBool::new(false),
            pressed: Mutex::new(HashMap::new()),
            api_action: Mutex::new(None),
            api_auth_counter: AtomicU64::new(0),
            pending_api_auth: Mutex::new(None),

            press_sequence: AtomicU64::new(0),
            typing_characters_total: AtomicU64::new(typing_characters),
            typing_characters_session: AtomicU64::new(0),
            typing_stats_dirty: AtomicBool::new(false),
            typing_stats_enabled: AtomicBool::new(typing_stats_enabled),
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
            guard.typing_characters = self.typing_characters_total.load(Ordering::Relaxed);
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
        self.mouse_tracking_enabled.store(
            !settings.ignore_pointer || settings.fade_on_hover,
            Ordering::Release,
        );
        self.typing_stats_enabled
            .store(settings.typing_stats_enabled, Ordering::Release);
        self.gamepad_enabled
            .store(!settings.ignore_gamepad, Ordering::Release);
        self.gamepad_dead_zone
            .store(settings.gamepad_dead_zone.to_bits(), Ordering::Relaxed);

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

        if !settings.action_api_enabled {
            let had_action = lock(&self.api_action).take().is_some();
            let pending = lock(&self.pending_api_auth).take();
            if let Some(pending) = pending {
                let _ = pending.decision.send(ApiAuthDecision::Denied);
            }
            if had_action {
                self.wake_pet();
            }
        }

        self.settings_version.fetch_add(1, Ordering::Release);
        settings
    }

    pub fn replace_settings(&self, settings: Settings) -> Settings {
        let settings = self.update_settings(|current| *current = settings);
        self.typing_characters_total
            .store(settings.typing_characters, Ordering::Relaxed);
        settings
    }

    pub fn save_settings(&self) -> std::io::Result<()> {
        lock(&self.settings).save()
    }

    pub fn add_typing_characters(&self, count: u64) {
        if count == 0 || !self.typing_stats_enabled() {
            return;
        }
        self.typing_characters_total
            .fetch_add(count, Ordering::Relaxed);
        self.typing_characters_session
            .fetch_add(count, Ordering::Relaxed);
        self.typing_stats_dirty.store(true, Ordering::Release);
    }

    pub fn typing_stats_enabled(&self) -> bool {
        self.typing_stats_enabled.load(Ordering::Acquire)
    }

    pub fn clear_typing_stats(&self) {
        self.reset_typing_stats_counters();
        self.persist_typing_stats();
    }

    fn reset_typing_stats_counters(&self) {
        self.typing_characters_total.store(0, Ordering::Relaxed);
        self.typing_characters_session.store(0, Ordering::Relaxed);
        self.typing_stats_dirty.store(true, Ordering::Release);
    }

    pub fn typing_stats(&self) -> (u64, u64) {
        (
            self.typing_characters_session.load(Ordering::Relaxed),
            self.typing_characters_total.load(Ordering::Relaxed),
        )
    }

    pub fn persist_typing_stats(&self) {
        if !self.typing_stats_dirty.swap(false, Ordering::AcqRel) {
            return;
        }
        let total = self.typing_characters_total.load(Ordering::Relaxed);
        let mut settings = lock(&self.settings);
        settings.typing_characters = total;
        if let Err(error) = settings.save() {
            self.typing_stats_dirty.store(true, Ordering::Release);
            eprintln!("保存打字统计失败: {error}");
        }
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
        if kind != InputKind::Keyboard {
            self.pulse(side);
        }
        self.set_last_input(kind);
    }

    pub fn held_sides(&self) -> (bool, bool) {
        let pressed = lock(&self.pressed);
        (
            pressed
                .values()
                .any(|key| key.kind != InputKind::Keyboard && key.side == KeySide::Left),
            pressed
                .values()
                .any(|key| key.kind != InputKind::Keyboard && key.side == KeySide::Right),
        )
    }

    pub fn keyboard_held_sides(&self) -> (bool, bool) {
        let pressed = lock(&self.pressed);
        (
            pressed
                .values()
                .any(|key| key.kind == InputKind::Keyboard && key.side == KeySide::Left),
            pressed
                .values()
                .any(|key| key.kind == InputKind::Keyboard && key.side == KeySide::Right),
        )
    }

    pub fn pressed_overlays(&self, show_all: bool) -> Vec<KeyOverlay> {
        let pressed = lock(&self.pressed);
        let mut overlays = Vec::new();

        if show_all {
            let mut keys = pressed.values().cloned().collect::<Vec<_>>();
            keys.sort_by_key(|key| key.order);
            let overflow = keys.len().saturating_sub(64);
            for key in keys.into_iter().skip(overflow) {
                push_unique(&mut overlays, key.side, key.asset);
            }
            return overlays;
        }

        let latest_left = pressed
            .values()
            .filter(|key| key.side == KeySide::Left)
            .max_by_key(|key| key.order);
        let latest_right = pressed
            .values()
            .filter(|key| key.side == KeySide::Right)
            .max_by_key(|key| key.order);
        if let Some(key) = latest_left {
            push_unique(&mut overlays, key.side, key.asset);
        }
        if let Some(key) = latest_right {
            push_unique(&mut overlays, key.side, key.asset);
        }
        overlays
    }

    pub fn set_api_action(&self, action: ApiAction, duration_ms: u64) {
        let duration_ms = duration_ms.clamp(50, 60_000);
        *lock(&self.api_action) = Some(ApiActionState {
            action,
            expires: Instant::now() + Duration::from_millis(duration_ms),
        });
        self.wake_pet();
    }

    pub fn clear_api_action(&self) {
        let changed = lock(&self.api_action).take().is_some();
        if changed {
            self.wake_pet();
        }
    }

    pub fn api_action(&self) -> Option<ApiAction> {
        let mut guard = lock(&self.api_action);
        match guard.as_ref() {
            Some(state) if state.expires > Instant::now() => Some(state.action),
            Some(_) => {
                *guard = None;
                None
            }
            None => None,
        }
    }

    pub fn api_action_remaining(&self) -> Option<Duration> {
        let now = Instant::now();
        lock(&self.api_action)
            .as_ref()
            .filter(|state| state.expires > now)
            .map(|state| state.expires - now)
    }

    pub fn release_api_action(&self, action: ApiAction) -> bool {
        let mut guard = lock(&self.api_action);
        if guard
            .as_ref()
            .is_some_and(|state| state.expires > Instant::now() && state.action == action)
        {
            *guard = None;
            drop(guard);
            self.wake_pet();
            return true;
        }
        false
    }

    pub fn register_pending_api_auth(
        &self,
        app: String,
        decision: SyncSender<ApiAuthDecision>,
    ) -> Option<u64> {
        let mut guard = lock(&self.pending_api_auth);
        if guard.is_some() {
            return None;
        }
        let id = self.api_auth_counter.fetch_add(1, Ordering::Relaxed) + 1;
        *guard = Some(PendingApiAuth { id, app, decision });
        Some(id)
    }

    pub fn pending_api_auth(&self) -> Option<(u64, String)> {
        lock(&self.pending_api_auth)
            .as_ref()
            .map(|pending| (pending.id, pending.app.clone()))
    }

    pub fn resolve_pending_api_auth(&self, id: u64, decision: ApiAuthDecision) -> bool {
        let pending = {
            let mut guard = lock(&self.pending_api_auth);
            if guard.as_ref().is_some_and(|pending| pending.id == id) {
                guard.take()
            } else {
                None
            }
        };
        pending.is_some_and(|pending| pending.decision.send(decision).is_ok())
    }

    pub fn clear_pending_api_auth(&self, id: u64) {
        let mut guard = lock(&self.pending_api_auth);
        if guard.as_ref().is_some_and(|pending| pending.id == id) {
            *guard = None;
        }
    }

    fn clear_held(&self, kind: InputKind) {
        lock(&self.pressed).retain(|_, key| key.kind != kind);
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
        self.touch_seen.store(false, Ordering::Release);
        self.touch_activity();
        self.wake_pet();
    }

    #[cfg(any(target_os = "windows", test))]
    pub fn set_touch_pointer(&self, x: f32, y: f32) {
        let x = x.clamp(-1.0, 1.0);
        let y = y.clamp(-1.0, 1.0);
        let changed = !self.touch_seen.load(Ordering::Acquire)
            || self.touch_x_bits.load(Ordering::Relaxed) != x.to_bits()
            || self.touch_y_bits.load(Ordering::Relaxed) != y.to_bits();
        if !changed {
            return;
        }
        self.touch_x_bits.store(x.to_bits(), Ordering::Relaxed);
        self.touch_y_bits.store(y.to_bits(), Ordering::Relaxed);
        self.touch_seen.store(true, Ordering::Release);
        self.touch_activity();
        self.wake_pet();
    }

    pub fn touch_pointer(&self) -> Option<(f32, f32)> {
        self.touch_seen.load(Ordering::Acquire).then(|| {
            (
                f32::from_bits(self.touch_x_bits.load(Ordering::Relaxed)),
                f32::from_bits(self.touch_y_bits.load(Ordering::Relaxed)),
            )
        })
    }

    pub fn mouse_tracking_enabled(&self) -> bool {
        self.mouse_tracking_enabled.load(Ordering::Acquire)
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

    pub fn gamepad_dead_zone(&self) -> f32 {
        f32::from_bits(self.gamepad_dead_zone.load(Ordering::Relaxed))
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

    #[cfg(target_os = "windows")]
    pub fn quit_app(&self) {
        self.persist_typing_stats();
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

fn push_unique(overlays: &mut Vec<KeyOverlay>, side: KeySide, asset: &'static str) {
    if !overlays
        .iter()
        .any(|overlay| overlay.side == side && overlay.asset == asset)
    {
        overlays.push(KeyOverlay { asset, side });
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
    fn typing_stats_accumulate_and_are_preserved_in_settings_snapshots() {
        let settings = Settings {
            typing_stats_enabled: true,
            ..Settings::default()
        };
        let shared = Shared::new(settings);
        shared.add_typing_characters(2);
        shared.add_typing_characters(3);
        assert_eq!(shared.typing_stats(), (5, 5));
        shared.update_settings(|settings| settings.ignore_pointer = true);
        assert_eq!(shared.settings().typing_characters, 5);
    }

    #[test]
    fn typing_stats_toggle_and_reset_work_without_disk_writes() {
        let settings = Settings {
            typing_stats_enabled: false,
            ..Settings::default()
        };
        let shared = Shared::new(settings);
        shared.add_typing_characters(9);
        assert_eq!(shared.typing_stats(), (0, 0));
        shared.update_settings(|settings| settings.typing_stats_enabled = true);
        shared.add_typing_characters(4);
        assert_eq!(shared.typing_stats(), (4, 4));
        shared.reset_typing_stats_counters();
        assert_eq!(shared.typing_stats(), (0, 0));
    }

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
    fn touch_pointer_takes_precedence_until_the_mouse_moves() {
        let shared = Shared::new(Settings::default());
        shared.set_touch_pointer(0.25, -0.5);
        assert_eq!(shared.touch_pointer(), Some((0.25, -0.5)));
        shared.set_mouse_position(120, 80);
        assert_eq!(shared.touch_pointer(), None);
        assert_eq!(shared.mouse_position(), Some((120, 80)));
    }

    #[test]
    fn mouse_tracking_stops_when_pointer_and_hover_are_disabled() {
        let shared = Shared::new(Settings::default());
        assert!(shared.mouse_tracking_enabled());
        shared.update_settings(|settings| {
            settings.ignore_pointer = true;
            settings.fade_on_hover = true;
        });
        assert!(shared.mouse_tracking_enabled());
        shared.update_settings(|settings| settings.fade_on_hover = false);
        assert!(!shared.mouse_tracking_enabled());
    }

    #[test]
    fn gamepad_dead_zone_is_available_without_cloning_settings() {
        let shared = Shared::new(Settings::default());
        assert!((shared.gamepad_dead_zone() - 0.18).abs() < f32::EPSILON);
        shared.update_settings(|settings| settings.gamepad_dead_zone = 0.4);
        assert!((shared.gamepad_dead_zone() - 0.4).abs() < f32::EPSILON);
    }

    #[test]
    fn held_sides_tracks_keyboard_press_and_release() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        assert_eq!(shared.held_sides(), (false, false));
        assert_eq!(shared.keyboard_held_sides(), (true, false));
        shared.release_keyboard("KeyA");
        assert_eq!(shared.held_sides(), (false, false));
        assert_eq!(shared.keyboard_held_sides(), (false, false));
    }

    #[test]
    fn key_overlay_only_exists_while_held() {
        let shared = Shared::new(Settings::default());
        shared.press_keyboard("KeyA", "KeyA", KeySide::Left);
        let overlays = shared.pressed_overlays(false);
        assert_eq!(overlays.len(), 1);
        assert_eq!(overlays[0].asset, "KeyA");
        shared.release_keyboard("KeyA");
        assert!(shared.pressed_overlays(false).is_empty());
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
                    side: KeySide::Left
                },
                KeyOverlay {
                    asset: "LeftArrow",
                    side: KeySide::Right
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

    #[test]
    fn api_actions_release_only_matching_overrides_and_expire() {
        let shared = Shared::new(Settings::default());
        shared.set_api_action(ApiAction::Typing(KeySide::Right), 1_000);
        assert!(!shared.release_api_action(ApiAction::Paw(KeySide::Left)));
        assert_eq!(shared.api_action(), Some(ApiAction::Typing(KeySide::Right)));
        assert!(shared.api_action_remaining().is_some());
        assert!(shared.release_api_action(ApiAction::Typing(KeySide::Right)));
        assert_eq!(shared.api_action(), None);

        *lock(&shared.api_action) = Some(ApiActionState {
            action: ApiAction::Wave,
            expires: Instant::now() - Duration::from_millis(1),
        });
        assert_eq!(shared.api_action(), None);
        assert!(shared.api_action_remaining().is_none());
    }

    #[test]
    fn disabling_the_api_clears_actions_and_denies_pending_authorization() {
        let shared = Shared::new(Settings::default());
        shared.set_api_action(ApiAction::Wave, 1_000);
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        shared
            .register_pending_api_auth("Test App".to_owned(), sender)
            .expect("pending request");

        shared.update_settings(|settings| settings.action_api_enabled = false);

        assert_eq!(shared.api_action(), None);
        assert!(shared.pending_api_auth().is_none());
        assert!(matches!(
            receiver.recv().expect("decision"),
            ApiAuthDecision::Denied
        ));
    }
}
