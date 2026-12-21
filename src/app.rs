use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use rune::native_surface::{ByteFrame, ColorInfo, Format, Matrix, Transfer};
use rune::tok::{self, motion, radius, type_};
use rune::{
    Align, CloseResponse, Cursor, Cx, Drag, El, NativeSurface, Phase, PointerEvent, SurfaceFit,
    TextStyle, Tx, col, el, row, spacer, text,
};

use crate::autostart;
use crate::cache_policy::ResourceBudget;
use crate::config::{
    MAX_FPS, MAX_RENDER_QUALITY, MAX_RESOURCE_BUDGET, MAX_SCALE, MIN_FPS, MIN_RENDER_QUALITY,
    MIN_RESOURCE_BUDGET, MIN_SCALE, ModelChoice, Settings,
};
use crate::i18n::{DetailMessage, Lang, Language, detail_message, tr};
use crate::importer;
use crate::model_library::{self, ModelEntry};
use crate::render::{CatRenderer, SceneKind, VisualState};
use crate::shared::{ApiAction, InputKind, KeyOverlay, Shared};
use crate::update::{self, UpdateInfo};

pub const PET_BASE_WIDTH: f32 = 612.0;
pub const PET_BASE_HEIGHT: f32 = 354.0;
pub const SETTINGS_WIDTH: f32 = 640.0;
pub const SETTINGS_HEIGHT: f32 = 700.0;

const SETTINGS_PADDING: f32 = 18.0;
const SETTINGS_GAP: f32 = 12.0;
const SETTINGS_SIDEBAR_WIDTH: f32 = 184.0;
const CARD_PADDING: f32 = 16.0;
const CARD_INNER_WIDTH: f32 = SETTINGS_WIDTH
    - SETTINGS_PADDING * 2.0
    - SETTINGS_SIDEBAR_WIDTH
    - SETTINGS_GAP
    - CARD_PADDING * 2.0;

const BRAND_TITLE: TextStyle = TextStyle::new(17.0, 650.0);
const APP_TITLE: TextStyle = TextStyle::new(20.0, 650.0);
const BODY_TEXT: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
const SECTION_TITLE: TextStyle = TextStyle::new(12.0, 600.0);
const LANGUAGE_TITLE: TextStyle = TextStyle::new(13.0, 600.0);
const NUMERIC_LABEL: TextStyle = TextStyle::new(12.0, 500.0).features("'tnum' 1");
const METRIC: TextStyle = TextStyle::new(20.0, 650.0).features("'tnum' 1");
const ENDPOINT_TEXT: TextStyle = TextStyle::new(12.0, 500.0).mono().features("'tnum' 1");
const MAX_RENDER_SCALE: f32 = 1.5;
const MAX_SUPERSAMPLE_FACTOR: f32 = 4.0;
const INPUT_IDLE_RETURN_SECONDS: f32 = 0.7;
const POINTER_RENDER_FPS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ButtonTone {
    Primary,
    Secondary,
    Danger,
    DangerFilled,
}

#[derive(Clone, Copy)]
struct ButtonPalette {
    fill: rune::Color,
    hover: rune::Color,
    press: rune::Color,
    foreground: rune::Color,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StatusTone {
    #[default]
    Neutral,
    Success,
    Error,
}

fn is_dark_theme(theme: tok::Theme) -> bool {
    theme.bg.r < 0.2
}

fn primary_fill() -> rune::Color {
    rune::oklch(0.56, 0.18, 357.0)
}

fn primary_hover() -> rune::Color {
    rune::oklch(0.50, 0.18, 357.0)
}

fn primary_press() -> rune::Color {
    rune::oklch(0.46, 0.17, 357.0)
}

fn danger_fill() -> rune::Color {
    rune::oklch(0.56, 0.17, 25.0)
}

fn danger_hover() -> rune::Color {
    rune::oklch(0.50, 0.17, 25.0)
}

fn danger_press() -> rune::Color {
    rune::oklch(0.46, 0.16, 25.0)
}

fn success_text_color(theme: tok::Theme) -> rune::Color {
    if is_dark_theme(theme) {
        rune::oklch(0.78, 0.12, 152.0)
    } else {
        rune::oklch(0.46, 0.10, 152.0)
    }
}

fn danger_text_color(theme: tok::Theme) -> rune::Color {
    if is_dark_theme(theme) {
        rune::oklch(0.78, 0.12, 25.0)
    } else {
        rune::oklch(0.46, 0.14, 25.0)
    }
}

fn status_color(tone: StatusTone, theme: tok::Theme) -> rune::Color {
    match tone {
        StatusTone::Neutral => theme.text_secondary,
        StatusTone::Success => success_text_color(theme),
        StatusTone::Error => danger_text_color(theme),
    }
}

fn button_palette(tone: ButtonTone, theme: tok::Theme, accent: rune::Color) -> ButtonPalette {
    match tone {
        ButtonTone::Primary => ButtonPalette {
            fill: primary_fill(),
            hover: primary_hover(),
            press: primary_press(),
            foreground: rune::Color::WHITE,
        },
        ButtonTone::Secondary => ButtonPalette {
            fill: theme.control_track,
            hover: accent.alpha(0.10),
            press: accent.alpha(0.16),
            foreground: theme.text,
        },
        ButtonTone::Danger => ButtonPalette {
            fill: theme.control_track,
            hover: danger_fill().alpha(0.14),
            press: danger_fill().alpha(0.22),
            foreground: danger_text_color(theme),
        },
        ButtonTone::DangerFilled => ButtonPalette {
            fill: danger_fill(),
            hover: danger_hover(),
            press: danger_press(),
            foreground: rune::Color::WHITE,
        },
    }
}

pub struct PetWindow {
    shared: Arc<Shared>,
    surface: NativeSurface,
    renderer: CatRenderer,
    settings: Settings,
    settings_version: u64,
    opacity: f32,
    hovered: bool,
    hover_since: Option<f64>,
    edit_mode: bool,
    click_through: Option<bool>,
    always_on_top: Option<bool>,
    mirror: Option<bool>,
    last_left_hits: u32,
    last_right_hits: u32,

    left_pulse: PawPulse,
    right_pulse: PawPulse,

    pointer: glam::Vec2,
    left_stick: glam::Vec2,
    right_stick: glam::Vec2,
    last_time: Option<f64>,
    revision: u64,
    drag_origin: Option<(i32, i32)>,
    drag_pointer_origin: Option<(i32, i32)>,
    debug_paws: Option<(f32, f32)>,
    debug_keyboard_paws: Option<(f32, f32)>,
    debug_wave: Option<f32>,
    debug_opacity: Option<f32>,
    applied_scale: f32,
    loaded_custom_path: Option<PathBuf>,
    last_render_signature: Option<RenderSignature>,
    last_overlays: Vec<KeyOverlay>,
    last_render_at: Option<f64>,
}

#[derive(Clone, PartialEq)]
struct RenderSignature {
    scene: SceneKind,
    left_paw: i32,
    right_paw: i32,
    keyboard_left: i32,
    keyboard_right: i32,
    wave: i32,
    pointer_x: i32,
    pointer_y: i32,
    left_stick_x: i32,
    left_stick_y: i32,
    right_stick_x: i32,
    right_stick_y: i32,
    opacity: i32,
    flip_vertical: bool,
    blink_closed: bool,
    width: u32,
    height: u32,
}

impl RenderSignature {
    fn same_except_pointer(&self, other: &Self) -> bool {
        self.scene == other.scene
            && self.left_paw == other.left_paw
            && self.right_paw == other.right_paw
            && self.keyboard_left == other.keyboard_left
            && self.keyboard_right == other.keyboard_right
            && self.wave == other.wave
            && self.left_stick_x == other.left_stick_x
            && self.left_stick_y == other.left_stick_y
            && self.right_stick_x == other.right_stick_x
            && self.right_stick_y == other.right_stick_y
            && self.opacity == other.opacity
            && self.flip_vertical == other.flip_vertical
            && self.blink_closed == other.blink_closed
            && self.width == other.width
            && self.height == other.height
    }
}

fn frame_interval(fps_limit: u32) -> f64 {
    1.0 / fps_limit.clamp(MIN_FPS, MAX_FPS) as f64
}

fn render_due(now: f64, last_render_at: Option<f64>, fps_limit: u32) -> bool {
    last_render_at.is_none_or(|last| now - last >= frame_interval(fps_limit))
}

fn effective_render_fps(fps_limit: u32, pointer_only: bool) -> u32 {
    if pointer_only {
        fps_limit.min(POINTER_RENDER_FPS)
    } else {
        fps_limit
    }
}

fn render_scale_for(
    display_scale: f32,
    model_scale: f32,
    render_quality: u32,
    budget_scale: f32,
) -> f32 {
    let quality = render_quality.clamp(MIN_RENDER_QUALITY, MAX_RENDER_QUALITY) as f32 / 100.0;
    let budget_quality = quality * budget_scale.clamp(0.01, 1.0);
    let natural_scale = (display_scale.clamp(0.5, 2.0) * model_scale).max(0.01);
    let render_floor = budget_quality.min(natural_scale * MAX_SUPERSAMPLE_FACTOR);
    natural_scale
        .max(render_floor)
        .min(MAX_RENDER_SCALE * budget_quality)
}

fn model_scale_slider_value(scale: f32) -> f32 {
    let scale = scale.clamp(MIN_SCALE, MAX_SCALE);
    ((scale / MIN_SCALE).ln() / (MAX_SCALE / MIN_SCALE).ln()).clamp(0.0, 1.0)
}

fn model_scale_from_slider(value: f32) -> f32 {
    MIN_SCALE * (MAX_SCALE / MIN_SCALE).powf(value.clamp(0.0, 1.0))
}

fn resource_budget_for(settings: &Settings) -> ResourceBudget {
    ResourceBudget::new(
        settings.cpu_budget_percent,
        settings.ram_budget_percent,
        settings.gpu_budget_percent,
    )
}

fn should_return_to_idle(
    input_kind: InputKind,
    left_held: bool,
    right_held: bool,
    idle_seconds: f32,
) -> bool {
    input_kind != InputKind::Idle
        && !left_held
        && !right_held
        && idle_seconds >= INPUT_IDLE_RETURN_SECONDS
}

fn apply_api_visual(
    action: Option<ApiAction>,
    fallback_input: InputKind,
    paws: &mut (f32, f32),
    keyboard: &mut (f32, f32),
    wave: &mut f32,
) -> (InputKind, Option<glam::Vec2>) {
    let Some(action) = action else {
        return (fallback_input, None);
    };
    match action {
        ApiAction::Wave => {
            *wave = 1.0;
            (InputKind::Idle, None)
        }
        ApiAction::Look { x, y } => (
            InputKind::Pointer,
            Some(glam::Vec2::new(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))),
        ),
        ApiAction::Paw(side) => {
            match side {
                crate::shared::KeySide::Left => paws.0 = 1.0,
                crate::shared::KeySide::Right => paws.1 = 1.0,
            }
            (InputKind::Pointer, None)
        }
        ApiAction::Typing(side) => {
            match side {
                crate::shared::KeySide::Left => keyboard.0 = 1.0,
                crate::shared::KeySide::Right => keyboard.1 = 1.0,
            }
            (InputKind::Keyboard, None)
        }
    }
}

fn pointer_from_bounds(mouse_x: i32, mouse_y: i32, bounds: ((i32, i32), (u32, u32))) -> glam::Vec2 {
    let ((left, top), (width, height)) = bounds;
    let width = width.max(1) as f32;
    let height = height.max(1) as f32;
    glam::Vec2::new(
        ((mouse_x - left) as f32 / width * 2.0 - 1.0).clamp(-1.0, 1.0),
        (1.0 - (mouse_y - top) as f32 / height * 2.0).clamp(-1.0, 1.0),
    )
}

fn window_point_to_screen(
    window_position: (i32, i32),
    x: f32,
    y: f32,
    display_scale: f32,
) -> (i32, i32) {
    dragged_position(window_position, x, y, display_scale)
}

fn dragged_position(origin: (i32, i32), dx: f32, dy: f32, display_scale: f32) -> (i32, i32) {
    let scale = if display_scale.is_finite() {
        display_scale.clamp(0.5, 4.0)
    } else {
        1.0
    };
    (
        origin.0.saturating_add((dx * scale).round() as i32),
        origin.1.saturating_add((dy * scale).round() as i32),
    )
}

fn visual_key(value: f32) -> i32 {
    (value * 4096.0).round() as i32
}

impl PetWindow {
    fn lang(&self) -> Lang {
        self.settings.language.resolve()
    }

    pub fn new(shared: Arc<Shared>) -> anyhow::Result<Self> {
        let settings = shared.settings();
        let surface = NativeSurface::new();
        surface.set_mirrored(settings.mirror);
        let mut renderer = CatRenderer::new()?;
        renderer.set_resource_budget(resource_budget_for(&settings));
        if let Err(error) = renderer.set_custom_model(settings.custom_model_path.as_deref()) {
            eprintln!("加载自定义模型失败: {error:#}");
        }
        Ok(Self {
            shared,
            surface,
            renderer,
            settings: settings.clone(),
            settings_version: 0,
            opacity: 1.0,
            hovered: false,
            hover_since: None,
            edit_mode: false,
            click_through: None,
            always_on_top: None,
            mirror: None,
            last_left_hits: 0,
            last_right_hits: 0,

            left_pulse: PawPulse::default(),
            right_pulse: PawPulse::default(),

            pointer: glam::Vec2::ZERO,
            left_stick: glam::Vec2::ZERO,
            right_stick: glam::Vec2::ZERO,
            last_time: None,
            revision: 0,
            drag_origin: None,
            drag_pointer_origin: None,
            debug_paws: None,
            debug_keyboard_paws: None,
            debug_wave: None,
            debug_opacity: None,
            applied_scale: settings.scale,
            loaded_custom_path: settings.custom_model_path,
            last_render_signature: None,
            last_overlays: Vec::new(),
            last_render_at: None,
        })
    }
}

fn pet_panic_init() -> PetWindow {
    panic!("PetWindow is supplied by WindowSpec::state")
}

fn pet_view(state: &PetWindow, cx: &mut Cx<PetWindow>) -> El {
    let theme = tok::theme(cx.system_dark());
    let lang = state.lang();
    let surface = el()
        .key("pet-surface")
        .w_full()
        .h_full()
        .native_surface(&state.surface, SurfaceFit::Fill);

    let mut root = col()
        .key("pet-root")
        .w_full()
        .h_full()
        .on_pointer_move_local(pet_pointer_move)
        .child(surface);

    if state.edit_mode {
        let accent = tok::accent(2, cx.system_dark());
        root = root
            .border(2.0, accent)
            .cursor(Cursor::Grab)
            .on_drag(pet_drag)
            .child(
                row()
                    .key("move-hint")
                    .absolute(14.0, 14.0)
                    .h(32.0)
                    .px(12.0)
                    .center_y()
                    .gap(8.0)
                    .radius(radius::LG)
                    .fill(theme.card)
                    .shadow(4.0, 12.0, theme.shadow_soft)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(accent))
                    .child(
                        text(tr(lang, "拖动猫咪", "Drag Cat"))
                            .font(type_::LABEL)
                            .color(theme.text),
                    )
                    .child(
                        text(tr(lang, "移动模式已开启", "Movement Mode On"))
                            .font(type_::LABEL)
                            .color(theme.text_secondary),
                    ),
            );
    }

    root
}

fn pet_poll(state: &mut PetWindow, now: f64, tx: &mut Tx) -> bool {
    if state.shared.quit_requested() {
        tx.quit();
        return false;
    }

    if state.shared.take_settings_toggle() {
        state.shared.toggle_settings();
    }
    state.renderer.maintain();

    let mut ui_changed = false;
    let mut force_render = state.revision == 0;
    let edit_mode = state.shared.edit_mode();
    if state.edit_mode != edit_mode {
        state.edit_mode = edit_mode;
        ui_changed = true;
    }

    let version = state.shared.settings_version();
    if state.settings_version != version {
        state.settings = state.shared.settings();
        state.settings_version = version;
        state
            .renderer
            .set_resource_budget(resource_budget_for(&state.settings));
        force_render = true;
        if state.loaded_custom_path != state.settings.custom_model_path {
            if let Err(error) = state
                .renderer
                .set_custom_model(state.settings.custom_model_path.as_deref())
            {
                eprintln!("加载自定义模型失败: {error:#}");
            }
            state.loaded_custom_path = state.settings.custom_model_path.clone();
        }
    }

    let has_pet_window = state.shared.pet_window();
    if let Some(window) = has_pet_window.as_ref() {
        let click_through = !state.edit_mode;
        if state.click_through != Some(click_through) {
            if let Err(error) = window.set_click_through(click_through) {
                eprintln!("设置鼠标穿透失败: {error}");
            }
            state.click_through = Some(click_through);
        }

        if state.always_on_top != Some(state.settings.always_on_top) {
            window.set_always_on_top(state.settings.always_on_top);
            state.always_on_top = Some(state.settings.always_on_top);
        }

        if (state.applied_scale - state.settings.scale).abs() > 0.001 {
            window.resize_instant((
                PET_BASE_WIDTH * state.settings.scale,
                PET_BASE_HEIGHT * state.settings.scale,
            ));
            state.applied_scale = state.settings.scale;
        }
    }

    if state.mirror != Some(state.settings.mirror) {
        state.surface.set_mirrored(state.settings.mirror);
        state.mirror = Some(state.settings.mirror);
    }

    let dt = state
        .last_time
        .map(|last| (now - last).clamp(0.0, 0.1) as f32)
        .unwrap_or(0.0);
    state.last_time = Some(now);

    let mouse_position = state.shared.mouse_position();
    let mut pointer = state
        .shared
        .touch_pointer()
        .map(|(x, y)| glam::Vec2::new(x, y))
        .unwrap_or(glam::Vec2::ZERO);
    let touch_pointer = state.shared.touch_pointer().is_some();
    let mut pointer_inside = false;
    if let (Some(window), Some((mouse_x, mouse_y))) = (has_pet_window.as_ref(), mouse_position)
        && let Some(placement) = window.placement()
    {
        let (left, top) = placement.content_position;
        pointer_inside = mouse_x >= left
            && mouse_y >= top
            && mouse_x < left + placement.content_size.0 as i32
            && mouse_y < top + placement.content_size.1 as i32;
        let display_bounds = placement
            .display
            .unwrap_or((placement.content_position, placement.content_size));
        if !touch_pointer {
            pointer = pointer_from_bounds(mouse_x, mouse_y, display_bounds);
        }
    }

    if pointer_inside && state.settings.fade_on_hover && !state.edit_mode {
        state.hover_since.get_or_insert(now);
    } else {
        state.hover_since = None;
    }
    let hover_delay = state.settings.hover_delay_ms as f64 / 1_000.0;
    state.hovered = state.settings.fade_on_hover
        && !state.edit_mode
        && state
            .hover_since
            .is_some_and(|since| now - since >= hover_delay);

    if state.settings.mirror_pointer_x {
        pointer.x = -pointer.x;
    }
    if state.settings.mirror_pointer_y {
        pointer.y = -pointer.y;
    }

    let idle_hidden = state.settings.idle_hide
        && !state.edit_mode
        && state.shared.idle_seconds() >= state.settings.idle_hide_delay_ms as f32 / 1_000.0;
    let target_opacity = if idle_hidden {
        0.0
    } else {
        state.settings.opacity
            * if state.hovered {
                state.settings.hover_opacity
            } else {
                1.0
            }
    };
    let fade_seconds = state.settings.fade_ms as f32 / 1_000.0;
    let max_step = if fade_seconds > 0.0 {
        dt / fade_seconds
    } else {
        1.0
    };
    state.opacity = move_towards(state.opacity, target_opacity, max_step);
    let (left_hits, right_hits) = state.shared.pulses();
    let left_delta = left_hits.wrapping_sub(state.last_left_hits);
    let right_delta = right_hits.wrapping_sub(state.last_right_hits);
    state.last_left_hits = left_hits;
    state.last_right_hits = right_hits;
    if left_delta > 0 {
        state.left_pulse.kick(now);
    }
    if right_delta > 0 {
        state.right_pulse.kick(now);
    }

    let (left_held, right_held) = state.shared.held_sides();
    let (keyboard_left_held, keyboard_right_held) = state.shared.keyboard_held_sides();
    let mut input_kind = state.shared.last_input();
    if should_return_to_idle(
        input_kind,
        left_held || keyboard_left_held,
        right_held || keyboard_right_held,
        state.shared.idle_seconds(),
    ) {
        state.shared.set_last_input(InputKind::Idle);
        input_kind = InputKind::Idle;
    }
    let left_paw = state
        .debug_paws
        .map(|paws| paws.0)
        .unwrap_or_else(|| state.left_pulse.update(now, dt, left_held));
    let right_paw = state
        .debug_paws
        .map(|paws| paws.1)
        .unwrap_or_else(|| state.right_pulse.update(now, dt, right_held));
    let keyboard_left = state
        .debug_keyboard_paws
        .map(|paws| paws.0)
        .unwrap_or(keyboard_left_held as u8 as f32);
    let keyboard_right = state
        .debug_keyboard_paws
        .map(|paws| paws.1)
        .unwrap_or(keyboard_right_held as u8 as f32);

    let mut paws = (left_paw, right_paw);
    let mut keyboard_paws = (keyboard_left, keyboard_right);
    let mut wave = state.debug_wave.unwrap_or(0.0);
    let api_action = state.shared.api_action();
    let (scene_input, api_pointer) = apply_api_visual(
        api_action,
        input_kind,
        &mut paws,
        &mut keyboard_paws,
        &mut wave,
    );
    let left_paw = paws.0;
    let right_paw = paws.1;
    let keyboard_left = keyboard_paws.0;
    let keyboard_right = keyboard_paws.1;

    let scene = SceneKind::from_choice(state.settings.model_choice, scene_input);
    let (left_stick, right_stick) = state.shared.gamepad_sticks();
    let left_target = glam::Vec2::new(left_stick.0, left_stick.1);
    let right_target = glam::Vec2::new(right_stick.0, right_stick.1);
    let smoothing = 1.0 - (-dt * 10.0).exp();
    if let Some(api_pointer) = api_pointer {
        state.pointer = api_pointer;
    } else {
        state.pointer += (pointer - state.pointer) * smoothing;
    }
    state.left_stick += (left_target - state.left_stick) * smoothing;
    state.right_stick += (right_target - state.right_stick) * smoothing;

    let opacity = state.debug_opacity.unwrap_or(state.opacity);
    let budget_scale = state.renderer.render_scale();
    let scale = render_scale_for(
        tx.scale(),
        state.settings.scale,
        state.settings.render_quality,
        budget_scale,
    );
    let width = (PET_BASE_WIDTH * scale).round() as u32;
    let height = (PET_BASE_HEIGHT * scale).round() as u32;
    let overlays = state
        .shared
        .pressed_overlays(state.settings.show_all_pressed_keys);
    let visual = VisualState {
        scene,
        left_paw,
        right_paw,
        keyboard_left,
        keyboard_right,
        wave,
        flip_vertical: state.settings.flip_vertical,
        pointer: state.pointer,
        left_stick: state.left_stick,
        right_stick: state.right_stick,
        opacity,
    };
    let signature = RenderSignature {
        scene,
        left_paw: visual_key(left_paw),
        right_paw: visual_key(right_paw),
        keyboard_left: visual_key(keyboard_left),
        keyboard_right: visual_key(keyboard_right),
        wave: visual_key(wave),
        pointer_x: visual_key(state.pointer.x),
        pointer_y: visual_key(state.pointer.y),
        left_stick_x: visual_key(state.left_stick.x),
        left_stick_y: visual_key(state.left_stick.y),
        right_stick_x: visual_key(state.right_stick.x),
        right_stick_y: visual_key(state.right_stick.y),
        opacity: visual_key(opacity),
        flip_vertical: state.settings.flip_vertical,
        blink_closed: crate::render::blink_closed(now as f32),
        width,
        height,
    };
    let overlays_changed = state.last_overlays.as_slice() != overlays.as_slice();
    let pointer_only = !overlays_changed
        && state
            .last_render_signature
            .as_ref()
            .is_some_and(|last| signature.same_except_pointer(last));
    let should_render = force_render
        || overlays_changed
        || state.last_render_signature.as_ref() != Some(&signature);
    let target_fps = effective_render_fps(state.settings.fps_limit, pointer_only);
    let interval = frame_interval(target_fps);
    let draw_now = should_render && render_due(now, state.last_render_at, target_fps);
    if draw_now {
        state.last_render_at = Some(now);
        match state.renderer.render_with_fps(
            width, height, now as f32, dt, &visual, &overlays, target_fps,
        ) {
            Ok(pixels) => {
                state.revision = state.revision.wrapping_add(1);
                let frame = ByteFrame {
                    width,
                    height,
                    format: Format::Bgra,
                    color: ColorInfo {
                        matrix: Matrix::Bt709,
                        transfer: Transfer::Srgb,
                    },
                    planes: [pixels, Vec::new()],
                };
                match state.surface.push_bytes(frame, state.revision) {
                    Ok(()) => {
                        state.last_render_signature = Some(signature);
                        state.last_overlays.clear();
                        state.last_overlays.extend_from_slice(&overlays);
                    }
                    Err(error) => eprintln!("提交猫咪帧失败: {error}"),
                }
            }
            Err(error) => eprintln!("渲染猫咪失败: {error:#}"),
        }
    }
    let mut wake_after = if should_render {
        if draw_now {
            Duration::from_secs_f64(interval)
        } else {
            let last = state.last_render_at.unwrap_or(now);
            Duration::from_secs_f64((interval - (now - last)).max(0.001))
        }
    } else {
        Duration::from_millis(250)
    };
    if let Some(remaining) = state.shared.api_action_remaining() {
        wake_after = wake_after.min(remaining.saturating_add(Duration::from_millis(16)));
    }
    tx.wake_after(wake_after);
    ui_changed
}

fn pet_pointer_move(state: &mut PetWindow, pointer: PointerEvent, tx: &mut Tx) {
    let Some(window) = state.shared.pet_window() else {
        return;
    };
    let Some(placement) = window.placement() else {
        return;
    };
    let position = window_point_to_screen(
        placement.content_position,
        pointer.window_x,
        pointer.window_y,
        tx.scale(),
    );
    state.shared.set_mouse_position(position.0, position.1);
}

fn pet_drag(state: &mut PetWindow, drag: &mut Drag, tx: &mut Tx) {
    if !state.edit_mode {
        return;
    }
    let Some(window) = state.shared.pet_window() else {
        return;
    };

    match drag.phase {
        Phase::Down => {
            let Some(placement) = window.placement() else {
                return;
            };
            state.drag_origin = Some(placement.position);
            let pointer =
                window_point_to_screen(placement.content_position, drag.x, drag.y, tx.scale());
            state.drag_pointer_origin = Some(pointer);
            state.shared.set_mouse_position(pointer.0, pointer.1);
        }
        Phase::Move => {
            if let Some(origin) = state.drag_origin {
                let position = dragged_position(origin, drag.dx, drag.dy, tx.scale());
                window.set_position(position);
                state.settings.position = Some(position);
            }
            if let Some(pointer_origin) = state.drag_pointer_origin {
                let pointer = dragged_position(pointer_origin, drag.dx, drag.dy, tx.scale());
                state.shared.set_mouse_position(pointer.0, pointer.1);
            }
        }
        Phase::Up => {
            let Some(origin) = state.drag_origin else {
                return;
            };
            let position = if drag.cancelled() {
                origin
            } else {
                dragged_position(origin, drag.dx, drag.dy, tx.scale())
            };
            window.set_position(position);
            state.drag_origin = None;
            state.drag_pointer_origin = None;
            state.settings.position = Some(position);
            state.shared.replace_settings(state.settings.clone());
            persist_shared(&state.shared);
        }
    }
}

fn pet_scene_wave(state: &mut PetWindow) {
    state.debug_paws = Some((0.0, 0.0));
    state.debug_wave = Some(1.0);
}

fn pet_scene_keyboard_left(state: &mut PetWindow) {
    state.shared.set_last_input(InputKind::Keyboard);
    state.debug_keyboard_paws = Some((1.0, 0.0));
}

fn pet_scene_keyboard_right(state: &mut PetWindow) {
    state.shared.set_last_input(InputKind::Keyboard);
    state.debug_keyboard_paws = Some((0.0, 1.0));
}

fn pet_scene_gamepad(state: &mut PetWindow) {
    state.shared.set_last_input(InputKind::Gamepad);
}

fn pet_scene_hover(state: &mut PetWindow) {
    state.debug_opacity = Some(0.18);
}

enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available,
    Error(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SettingsSection {
    #[default]
    Appearance,
    Behavior,
    Input,
    System,
}

impl SettingsSection {
    const ALL: [Self; 4] = [Self::Appearance, Self::Behavior, Self::Input, Self::System];

    fn key(self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::Behavior => "behavior",
            Self::Input => "input",
            Self::System => "system",
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Appearance => tr(lang, "外观与模型", "Appearance & Models"),
            Self::Behavior => tr(lang, "交互行为", "Behavior"),
            Self::Input => tr(lang, "输入设备", "Input Devices"),
            Self::System => tr(lang, "系统维护", "System"),
        }
    }

    fn nav_label(self, lang: Lang) -> &'static str {
        match self {
            Self::Appearance => tr(lang, "外观与模型", "Appearance"),
            Self::Behavior => tr(lang, "交互行为", "Behavior"),
            Self::Input => tr(lang, "输入设备", "Input Devices"),
            Self::System => tr(lang, "系统维护", "System"),
        }
    }

    fn description(self, lang: Lang) -> &'static str {
        match self {
            Self::Appearance => tr(
                lang,
                "选择桌宠模型，调整显示尺寸、透明度与渲染性能。",
                "Choose models and tune size, opacity, and rendering performance.",
            ),
            Self::Behavior => tr(
                lang,
                "设置移动、置顶、鼠标淡出和待机隐藏方式。",
                "Configure movement, topmost mode, hover fade, and idle hiding.",
            ),
            Self::Input => tr(
                lang,
                "分别控制键盘、鼠标和手柄反馈。",
                "Control keyboard, mouse, and gamepad feedback independently.",
            ),
            Self::System => tr(
                lang,
                "管理开机启动、更新、本地动作 API、旧版迁移与配置文件。",
                "Manage startup, updates, the local action API, legacy migration, and configuration files.",
            ),
        }
    }
}

impl UpdateStatus {
    fn label(&self, lang: Lang) -> String {
        match self {
            Self::Idle => tr(lang, "尚未检查更新", "Update not checked yet").to_owned(),
            Self::Checking => tr(lang, "正在检查更新…", "Checking for updates…").to_owned(),
            Self::UpToDate => tr(lang, "当前已是最新版本", "You are up to date").to_owned(),
            Self::Available => {
                tr(lang, "发现新版本，可下载更新", "A new version is available").to_owned()
            }
            Self::Error(error) => detail_message(lang, DetailMessage::UpdateCheckFailed, error),
        }
    }

    fn tone(&self) -> StatusTone {
        match self {
            Self::Idle | Self::Checking => StatusTone::Neutral,
            Self::UpToDate | Self::Available => StatusTone::Success,
            Self::Error(_) => StatusTone::Error,
        }
    }
}

pub struct SettingsWindow {
    shared: Arc<Shared>,
    settings: Settings,
    settings_version: u64,
    status: InputKind,
    typing_session_characters: u64,
    typing_total_characters: u64,
    import_receiver: Option<Receiver<Result<importer::ImportResult, String>>>,
    import_status: Option<String>,
    import_status_tone: StatusTone,
    pending_delete: Option<PathBuf>,
    update_receiver: Option<Receiver<Result<Option<UpdateInfo>, String>>>,
    update_status: UpdateStatus,
    update_info: Option<UpdateInfo>,
    system_status: Option<String>,
    system_status_tone: StatusTone,
    pending_api_auth: Option<(u64, String)>,
    api_status: Option<String>,
    api_status_tone: StatusTone,
    legacy_available: bool,
    section: SettingsSection,
    icon: rune::Pixels,
}

impl SettingsWindow {
    fn lang(&self) -> Lang {
        self.settings.language.resolve()
    }

    pub fn new(shared: Arc<Shared>) -> Self {
        let settings = shared.settings();
        let status = shared.last_input();
        let (typing_session_characters, typing_total_characters) = shared.typing_stats();
        let pending_api_auth = shared.pending_api_auth();
        let section = if pending_api_auth.is_some() {
            SettingsSection::System
        } else {
            SettingsSection::default()
        };
        let mut state = Self {
            shared,
            settings,
            settings_version: 0,
            status,
            typing_session_characters,
            typing_total_characters,
            import_receiver: None,
            import_status: None,
            import_status_tone: StatusTone::Neutral,
            pending_delete: None,
            update_receiver: None,
            update_status: UpdateStatus::Idle,
            update_info: None,
            system_status: None,
            system_status_tone: StatusTone::Neutral,
            pending_api_auth,
            api_status: None,
            api_status_tone: StatusTone::Neutral,
            legacy_available: crate::legacy_migration::detect().is_some(),
            section,
            icon: rendered_icon_pixels(),
        };
        if state.settings.auto_check_updates && !rune::is_headless() {
            state.start_update_check();
        }
        state
    }

    fn start_update_check(&mut self) {
        if self.update_receiver.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.update_receiver = Some(receiver);
        self.update_status = UpdateStatus::Checking;
        self.update_info = None;
        let spawn = thread::Builder::new()
            .name("bongo-update-check".to_owned())
            .spawn(move || {
                let result = update::check().map_err(|error| format!("{error:#}"));
                let _ = sender.send(result);
            });
        if let Err(error) = spawn {
            self.update_receiver = None;
            self.update_status = UpdateStatus::Error(detail_message(
                self.lang(),
                DetailMessage::UpdateCheckFailed,
                &error.to_string(),
            ));
        }
    }
}

fn rendered_icon_pixels() -> rune::Pixels {
    let icon = image::load_from_memory(include_bytes!("../assets/icons/bongocat-wave-128.png"))
        .expect("embedded BongoCat icon must decode")
        .into_rgba8();
    let pixels = rune::Pixels::new();
    let (width, height) = icon.dimensions();
    pixels.set(width, height, icon.into_raw());
    pixels
}
fn settings_panic_init() -> SettingsWindow {
    panic!("SettingsWindow is supplied by WindowSpec::state")
}

fn settings_view(state: &SettingsWindow, cx: &mut Cx<SettingsWindow>) -> El {
    let dark = cx.system_dark();
    let theme = tok::theme(dark);
    let accent = tok::accent(2, dark);
    let lang = state.lang();
    let page = match state.section {
        SettingsSection::Appearance => appearance_page(state, theme, accent),
        SettingsSection::Behavior => behavior_page(state, theme, accent),
        SettingsSection::Input => input_page(state, theme, accent),
        SettingsSection::System => system_page(state, theme, accent),
    };

    col()
        .key("settings-root")
        .w_full()
        .h_full()
        .fill(theme.bg)
        .padding(SETTINGS_PADDING)
        .gap(SETTINGS_GAP)
        .child(settings_header(state, theme, accent))
        .child(
            row()
                .key("settings-workspace")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(SETTINGS_GAP)
                .child(settings_sidebar(state, theme, accent))
                .child(
                    col()
                        .key("settings-content")
                        .grow(1.0)
                        .h_full()
                        .min_h(0.0)
                        .gap(10.0)
                        .child(
                            col()
                                .key("settings-page-header")
                                .w_full()
                                .gap(2.0)
                                .child(
                                    text(state.section.label(lang))
                                        .font(APP_TITLE)
                                        .color(theme.text),
                                )
                                .child(
                                    text(state.section.description(lang))
                                        .w_full()
                                        .wrap()
                                        .font(BODY_TEXT)
                                        .color(theme.text_secondary),
                                ),
                        )
                        .child(
                            col()
                                .key(format!("settings-page-{}", state.section.key()))
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .scroll(rune::ScrollSpec {
                                    stick_bottom: false,
                                })
                                .gap(12.0)
                                .child(page),
                        ),
                ),
        )
        .child(
            row()
                .key("settings-actions")
                .w_full()
                .gap(10.0)
                .child(
                    action_button(
                        "quit",
                        tr(lang, "退出 BongoCat", "Quit BongoCat"),
                        ButtonTone::Secondary,
                        theme,
                        accent,
                        |state, tx| {
                            persist(state);
                            tx.quit();
                        },
                    )
                    .w(156.0),
                )
                .child(spacer())
                .child(
                    action_button(
                        "hide-settings",
                        tr(lang, "完成", "Done"),
                        ButtonTone::Primary,
                        theme,
                        accent,
                        |state, _| {
                            state.shared.hide_settings();
                        },
                    )
                    .w(156.0),
                ),
        )
        .child(
            text(tr(
                lang,
                "Ctrl+Alt+B 设置 · K/M/G 输入 · T 置顶 · H 猫咪",
                "Ctrl+Alt+B Settings · K/M/G Input · T Topmost · H Cat",
            ))
            .key("shortcut-hint")
            .w_full()
            .align(Align::Center)
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        )
}

fn settings_header(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let mut header = row()
        .key("settings-header")
        .w_full()
        .h(46.0)
        .center_y()
        .gap(12.0)
        .child(
            el().size(42.0, 42.0)
                .radius(14.0)
                .fill(accent.alpha(0.16))
                .center()
                .child(
                    el().size(36.0, 36.0)
                        .pixels_fit(&state.icon, SurfaceFit::Fill),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .gap(0.0)
                .child(text("BongoCat").font(BRAND_TITLE).color(theme.text))
                .child(
                    text(format!(
                        "Rust · Inox2D · Rune · v{}",
                        env!("CARGO_PKG_VERSION")
                    ))
                    .truncate()
                    .font(BODY_TEXT)
                    .color(theme.text_secondary),
                ),
        );
    if state.shared.edit_mode() {
        header = header.child(compact_chip(tr(lang, "正在编辑", "Editing"), theme, accent));
    }
    header.child(status_chip(state.status.label(lang), lang, theme, accent))
}

fn settings_sidebar(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let mut nav = col().key("settings-nav").w_full().gap(4.0);
    for section in SettingsSection::ALL {
        nav = nav.child(settings_nav_item(
            section,
            state.section == section,
            lang,
            theme,
            accent,
        ));
    }

    col()
        .key("settings-sidebar")
        .w(SETTINGS_SIDEBAR_WIDTH)
        .h_full()
        .padding(10.0)
        .gap(12.0)
        .radius(16.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(nav)
        .child(spacer())
        .child(
            col()
                .key("settings-summary")
                .w_full()
                .padding(10.0)
                .gap(3.0)
                .radius(12.0)
                .fill(theme.bg)
                .child(
                    text(current_model_label(state))
                        .font(type_::LABEL)
                        .color(theme.text)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{} FPS · {}% {}",
                        state.settings.fps_limit,
                        state.settings.render_quality,
                        tr(lang, "渲染质量", "quality")
                    ))
                    .font(NUMERIC_LABEL)
                    .color(theme.text_secondary),
                ),
        )
}

fn settings_nav_item(
    section: SettingsSection,
    selected: bool,
    lang: Lang,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    row()
        .key(format!("settings-nav-{}", section.key()))
        .w_full()
        .h(44.0)
        .px(10.0)
        .gap(9.0)
        .center_y()
        .radius(10.0)
        .fill(if selected {
            accent.alpha(0.10)
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if selected {
            accent.alpha(0.14)
        } else {
            theme.hover
        })
        .press(if selected {
            accent.alpha(0.18)
        } else {
            theme.press
        })
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .role("tab")
        .label(section.nav_label(lang))
        .checked(selected)
        .focusable(true)
        .on_press_tx(move |state: &mut SettingsWindowState, tx: &mut Tx| {
            set_settings_section(state, section);
            tx.instant();
        })
        .child(el().size(6.0, 6.0).radius(3.0).fill(if selected {
            accent
        } else {
            rune::Color::TRANSPARENT
        }))
        .child(
            text(section.nav_label(lang))
                .grow(1.0)
                .truncate()
                .font(if selected { type_::TITLE } else { type_::LABEL })
                .color(if selected {
                    theme.text
                } else {
                    theme.text_secondary
                }),
        )
}

fn model_library_card(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let entries = model_library::list();
    let mut card = card(theme).key("model-library-card").child(section_title(
        tr(lang, "已导入模型", "Imported Models"),
        theme,
    ));
    if entries.is_empty() {
        return card.child(
            text(tr(
                lang,
                "还没有导入模型。导入后会在这里管理、切换和删除。",
                "No imported models yet. Imported models appear here for switching and deletion.",
            ))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        );
    }
    for (index, entry) in entries.into_iter().enumerate() {
        let selected = state
            .settings
            .custom_model_path
            .as_ref()
            .is_some_and(|path| path == &entry.inp_path);
        let pending = state
            .pending_delete
            .as_ref()
            .is_some_and(|path| path == &entry.inp_path);
        card = card.child(model_library_row(
            index, entry, selected, pending, lang, theme, accent,
        ));
    }
    card
}

fn model_library_row(
    index: usize,
    entry: ModelEntry,
    selected: bool,
    pending: bool,
    lang: Lang,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    let display_name = if entry.directory.is_none() && entry.name == "Imported model" {
        tr(lang, "导入的模型", "Imported model").to_owned()
    } else {
        entry.name.clone()
    };
    let select_entry = entry.clone();
    let delete_entry = entry.clone();
    let select_label = if selected {
        tr(lang, "已使用", "Selected")
    } else {
        tr(lang, "使用", "Use")
    };
    let delete_label = if pending {
        tr(lang, "确认删除", "Confirm")
    } else {
        tr(lang, "删除", "Delete")
    };
    row()
        .key(format!("model-library-{index}"))
        .w_full()
        .min_h(48.0)
        .center_y()
        .gap(8.0)
        .child(el().size(6.0, 6.0).radius(3.0).fill(if selected {
            accent
        } else {
            theme.control_track
        }))
        .child(
            text(display_name)
                .grow(1.0)
                .truncate()
                .font(type_::LABEL)
                .color(theme.text),
        )
        .child(library_action_button(
            format!("model-use-{index}"),
            select_label,
            if selected {
                ButtonTone::Primary
            } else {
                ButtonTone::Secondary
            },
            theme,
            accent,
            move |state| select_model_entry(state, select_entry.clone()),
        ))
        .child(library_action_button(
            format!("model-delete-{index}"),
            delete_label,
            if pending {
                ButtonTone::DangerFilled
            } else {
                ButtonTone::Danger
            },
            theme,
            accent,
            move |state| request_delete_model(state, delete_entry.clone()),
        ))
}

fn library_action_button<F>(
    key: String,
    label: &'static str,
    tone: ButtonTone,
    theme: tok::Theme,
    accent: rune::Color,
    action: F,
) -> El
where
    F: Fn(&mut SettingsWindowState) + 'static,
{
    let palette = button_palette(tone, theme, accent);
    row()
        .key(key)
        .h(44.0)
        .px(14.0)
        .center()
        .radius(10.0)
        .fill(palette.fill)
        .hover_fill(palette.hover)
        .press(palette.press)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .role("button")
        .label(label)
        .focusable(true)
        .on_press(move |state| action(state))
        .child(
            text(label)
                .font(type_::LABEL)
                .color(palette.foreground)
                .truncate(),
        )
}

fn select_model_entry(state: &mut SettingsWindowState, entry: ModelEntry) {
    state.settings.custom_model_path = Some(entry.inp_path);
    state.settings.custom_model_name = Some(entry.name);
    state.settings.model_choice = ModelChoice::Custom;
    state.pending_delete = None;
    sync_settings(state);
    persist(state);
}

fn request_delete_model(state: &mut SettingsWindowState, entry: ModelEntry) {
    let lang = state.lang();
    if state.pending_delete.as_ref() != Some(&entry.inp_path) {
        state.pending_delete = Some(entry.inp_path.clone());
        state.import_status = Some(
            tr(
                lang,
                "再次点击“删除”以确认",
                "Click Delete again to confirm",
            )
            .to_owned(),
        );
        state.import_status_tone = StatusTone::Neutral;
        return;
    }

    match model_library::delete(&entry) {
        Ok(()) => {
            if state.settings.custom_model_path.as_ref() == Some(&entry.inp_path) {
                state.settings.custom_model_path = None;
                state.settings.custom_model_name = None;
                state.settings.model_choice = ModelChoice::Auto;
            }
            state.pending_delete = None;
            state.import_status = Some(detail_message(
                lang,
                DetailMessage::ModelDeleted,
                &entry.name,
            ));
            state.import_status_tone = StatusTone::Success;
            sync_settings(state);
            persist(state);
        }
        Err(error) => {
            state.pending_delete = None;
            state.import_status = Some(detail_message(
                lang,
                DetailMessage::ModelDeleteFailed,
                &format!("{error:#}"),
            ));
            state.import_status_tone = StatusTone::Error;
        }
    }
}

fn appearance_page(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let importing = state.import_receiver.is_some();
    let custom_available = state
        .settings
        .custom_model_path
        .as_ref()
        .is_some_and(|path| path.exists());
    let custom_status = state.import_status.clone().unwrap_or_else(|| {
        state.settings.custom_model_name.clone().unwrap_or_else(|| {
            tr(
                lang,
                "支持 .zip / .moc3 / .model3.json / .inp",
                "Supports .zip / .moc3 / .model3.json / .inp",
            )
            .to_owned()
        })
    });
    let model_card = card(theme)
        .key("model-card")
        .child(section_title(tr(lang, "模型选择", "Model Source"), theme))
        .child(
            col()
                .key("model-choices")
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .key("model-choices-primary")
                        .w_full()
                        .gap(6.0)
                        .child(model_choice_button(
                            "auto",
                            tr(lang, "自动", "Auto"),
                            ModelChoice::Auto,
                            state.settings.model_choice,
                            true,
                            theme,
                            accent,
                        ))
                        .child(model_choice_button(
                            "standard",
                            tr(lang, "标准", "Standard"),
                            ModelChoice::Standard,
                            state.settings.model_choice,
                            true,
                            theme,
                            accent,
                        ))
                        .child(model_choice_button(
                            "keyboard",
                            tr(lang, "键盘", "Keyboard"),
                            ModelChoice::Keyboard,
                            state.settings.model_choice,
                            true,
                            theme,
                            accent,
                        )),
                )
                .child(
                    row()
                        .key("model-choices-secondary")
                        .w_full()
                        .gap(6.0)
                        .child(model_choice_button(
                            "gamepad",
                            tr(lang, "手柄", "Gamepad"),
                            ModelChoice::Gamepad,
                            state.settings.model_choice,
                            true,
                            theme,
                            accent,
                        ))
                        .child(model_choice_button(
                            "custom",
                            tr(lang, "自定义", "Custom"),
                            ModelChoice::Custom,
                            state.settings.model_choice,
                            custom_available,
                            theme,
                            accent,
                        )),
                ),
        )
        .child(
            col()
                .key("import-row")
                .w_full()
                .gap(8.0)
                .child(
                    action_button(
                        "import-model",
                        if importing {
                            tr(lang, "正在导入…", "Importing…")
                        } else {
                            tr(lang, "导入模型…", "Import Model…")
                        },
                        ButtonTone::Secondary,
                        theme,
                        accent,
                        start_import,
                    )
                    .disabled(importing)
                    .w_full(),
                )
                .child(
                    text(custom_status)
                        .w_full()
                        .wrap()
                        .font(BODY_TEXT)
                        .color(status_color(state.import_status_tone, theme)),
                ),
        );

    let display_card = card(theme)
        .key("display-card")
        .child(section_title(
            tr(lang, "窗口与显示", "Window & Display"),
            theme,
        ))
        .child(slider_row(SliderRow {
            key: "size-slider",
            title: tr(lang, "猫咪大小", "Cat Size"),
            value_text: format!("{:.0}%", state.settings.scale * 100.0),
            value: model_scale_slider_value(state.settings.scale),
            theme,
            accent,
            on_live: set_model_scale,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "global-opacity-slider",
            title: tr(lang, "整体不透明度", "Overall Opacity"),
            value_text: format!("{:.0}%", state.settings.opacity * 100.0),
            value: ((state.settings.opacity - 0.01) / 0.99).clamp(0.0, 1.0),
            theme,
            accent,
            on_live: set_global_opacity,
            on_commit: persist,
        }))
        .child(toggle_row(
            "mirror",
            tr(lang, "水平镜像", "Horizontal Mirror"),
            tr(
                lang,
                "猫咪、背景与按键图层一起左右翻转",
                "Flip the cat, background, and key layers horizontally",
            ),
            state.settings.mirror,
            ToggleField::Mirror,
            theme,
            accent,
        ))
        .child(toggle_row(
            "flip-vertical",
            tr(lang, "垂直翻转", "Vertical Flip"),
            tr(
                lang,
                "猫咪、背景与按键图层一起上下翻转",
                "Flip the cat, background, and key layers vertically",
            ),
            state.settings.flip_vertical,
            ToggleField::FlipVertical,
            theme,
            accent,
        ));

    let performance_card = card(theme)
        .key("performance-card")
        .child(section_title(tr(lang, "渲染性能", "Rendering Performance"), theme))
        .child(slider_row(SliderRow {
            key: "fps-slider",
            title: tr(lang, "帧率上限", "Frame Rate Limit"),
            value_text: format!("{} FPS", state.settings.fps_limit),
            value: (state.settings.fps_limit.saturating_sub(MIN_FPS) as f32
                / (MAX_FPS - MIN_FPS) as f32)
                .clamp(0.0, 1.0),
            theme,
            accent,
            on_live: set_fps_limit,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "render-quality-slider",
            title: tr(lang, "渲染质量", "Render Quality"),
            value_text: format!("{}%", state.settings.render_quality),
            value: (state
                .settings
                .render_quality
                .saturating_sub(MIN_RENDER_QUALITY) as f32
                / (MAX_RENDER_QUALITY - MIN_RENDER_QUALITY) as f32)
                .clamp(0.0, 1.0),
            theme,
            accent,
            on_live: set_render_quality,
            on_commit: persist,
        }))
        .child(
            text(tr(lang, "降低帧率或渲染质量可减少 CPU 与 GPU 占用；空闲时不会持续重绘。", "Lower the frame rate or render quality to reduce CPU and GPU usage; idle frames are not redrawn continuously."))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text_secondary),
        )
        .child(
            text(tr(lang, "关闭鼠标输入和悬停淡出后，程序不再追踪全局鼠标移动。", "Global mouse tracking stops when both mouse input and hover fade are disabled."))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text_secondary),
        );

    let resource_card = card(theme)
        .key("resource-budget-card")
        .child(section_title(tr(lang, "资源预算", "Resource Budgets"), theme))
        .child(
            text(
                tr(lang, "百分比表示允许使用的当前剩余资源。预算越低，缓存、渲染分辨率与帧时间目标越保守。", "Percentages are shares of currently available resources. Lower budgets make caches, render resolution, and frame-time targets more conservative."),
            )
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        )
        .child(slider_row(SliderRow {
            key: "cpu-budget-slider",
            title: tr(lang, "CPU 预算", "CPU Budget"),
            value_text: format!("{}%", state.settings.cpu_budget_percent),
            value: resource_budget_slider_value(state.settings.cpu_budget_percent),
            theme,
            accent,
            on_live: set_cpu_budget,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "ram-budget-slider",
            title: tr(lang, "内存预算", "Memory Budget"),
            value_text: format!("{}%", state.settings.ram_budget_percent),
            value: resource_budget_slider_value(state.settings.ram_budget_percent),
            theme,
            accent,
            on_live: set_ram_budget,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "gpu-budget-slider",
            title: tr(lang, "GPU 预算", "GPU Budget"),
            value_text: format!("{}%", state.settings.gpu_budget_percent),
            value: resource_budget_slider_value(state.settings.gpu_budget_percent),
            theme,
            accent,
            on_live: set_gpu_budget,
            on_commit: persist,
        }))
        .child(
            text(tr(lang, "CPU 与 GPU 预算共同限制像素吞吐并参与帧时间自适应；GPU 预算不依赖厂商驱动接口。", "CPU and GPU budgets cap pixel throughput and participate in frame-time adaptation. GPU budgeting does not depend on vendor driver APIs."))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text_secondary),
        );

    col()
        .key("appearance-page")
        .w_full()
        .gap(12.0)
        .child(model_card)
        .child(model_library_card(state, theme, accent))
        .child(display_card)
        .child(performance_card)
        .child(resource_card)
}

fn behavior_page(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let window_card = card(theme)
        .key("window-card")
        .child(section_title(
            tr(lang, "桌宠窗口", "Desktop Pet Window"),
            theme,
        ))
        .child(toggle_row(
            "edit-mode",
            tr(lang, "移动模式", "Movement Mode"),
            tr(
                lang,
                "关闭鼠标穿透，可拖动猫咪调整位置",
                "Disable mouse click-through to drag and position the cat",
            ),
            state.shared.edit_mode(),
            ToggleField::EditMode,
            theme,
            accent,
        ))
        .child(toggle_row(
            "always-on-top",
            tr(lang, "始终置顶", "Always on Top"),
            tr(
                lang,
                "让猫咪保持在其他窗口上方，快捷键 Ctrl+Alt+T",
                "Keep the cat above other windows; shortcut Ctrl+Alt+T",
            ),
            state.settings.always_on_top,
            ToggleField::AlwaysOnTop,
            theme,
            accent,
        ))
        .child(toggle_row(
            "mirror-pointer-x",
            tr(lang, "鼠标 X 轴反向", "Invert Mouse X Axis"),
            tr(
                lang,
                "修正模型对鼠标左右方向的响应",
                "Reverse the model response to horizontal pointer movement",
            ),
            state.settings.mirror_pointer_x,
            ToggleField::MirrorPointerX,
            theme,
            accent,
        ))
        .child(toggle_row(
            "mirror-pointer-y",
            tr(lang, "鼠标 Y 轴反向", "Invert Mouse Y Axis"),
            tr(
                lang,
                "修正模型对鼠标上下方向的响应",
                "Reverse the model response to vertical pointer movement",
            ),
            state.settings.mirror_pointer_y,
            ToggleField::MirrorPointerY,
            theme,
            accent,
        ));

    let fade_card = card(theme)
        .key("fade-card")
        .child(section_title(tr(lang, "鼠标悬停", "Mouse Hover"), theme))
        .child(toggle_row(
            "fade-enabled",
            tr(lang, "悬停时渐隐", "Fade on Hover"),
            tr(
                lang,
                "鼠标放到猫咪上后降低不透明度",
                "Reduce opacity while the pointer is over the cat",
            ),
            state.settings.fade_on_hover,
            ToggleField::Fade,
            theme,
            accent,
        ))
        .child(slider_row(SliderRow {
            key: "hover-delay-slider",
            title: tr(lang, "触发延迟", "Trigger Delay"),
            value_text: format!("{} ms", state.settings.hover_delay_ms),
            value: state.settings.hover_delay_ms as f32 / 2_000.0,
            theme,
            accent,
            on_live: set_hover_delay,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "opacity-slider",
            title: tr(lang, "悬停不透明度", "Hover Opacity"),
            value_text: format!("{:.0}%", state.settings.hover_opacity * 100.0),
            value: state.settings.hover_opacity,
            theme,
            accent,
            on_live: set_hover_opacity,
            on_commit: persist,
        }))
        .child(slider_row(SliderRow {
            key: "fade-slider",
            title: tr(lang, "渐隐时长", "Fade Duration"),
            value_text: format!("{} ms", state.settings.fade_ms),
            value: state.settings.fade_ms as f32 / 2_000.0,
            theme,
            accent,
            on_live: set_fade_duration,
            on_commit: persist,
        }));

    let idle_card = card(theme)
        .key("idle-card")
        .child(section_title(tr(lang, "待机隐藏", "Idle Hiding"), theme))
        .child(toggle_row(
            "idle-hide",
            tr(lang, "无操作时隐藏", "Hide When Idle"),
            tr(
                lang,
                "键盘、鼠标或手柄活动会立即唤醒猫咪",
                "Keyboard, mouse, or gamepad activity wakes the cat immediately",
            ),
            state.settings.idle_hide,
            ToggleField::IdleHide,
            theme,
            accent,
        ))
        .child(slider_row(SliderRow {
            key: "idle-delay-slider",
            title: tr(lang, "等待时间", "Wait Time"),
            value_text: format!(
                "{:.0} {}",
                state.settings.idle_hide_delay_ms as f32 / 1_000.0,
                tr(lang, "秒", "sec")
            ),
            value: ((state.settings.idle_hide_delay_ms as f32 - 5_000.0) / 595_000.0)
                .clamp(0.0, 1.0),
            theme,
            accent,
            on_live: set_idle_delay,
            on_commit: persist,
        }));

    col()
        .key("behavior-page")
        .w_full()
        .gap(12.0)
        .child(window_card)
        .child(fade_card)
        .child(idle_card)
}

fn input_page(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let input_card = card(theme)
        .key("input-card")
        .child(section_title(tr(lang, "输入来源", "Input Sources"), theme))
        .child(toggle_row(
            "keyboard-input",
            tr(lang, "键盘", "Keyboard"),
            tr(
                lang,
                "按键时驱动猫咪打字手势",
                "Drive the typing gesture from key presses",
            ),
            !state.settings.ignore_keyboard,
            ToggleField::KeyboardInput,
            theme,
            accent,
        ))
        .child(toggle_row(
            "pointer-input",
            tr(lang, "鼠标", "Mouse"),
            tr(
                lang,
                "点击与滚轮时驱动猫爪",
                "Drive the paws from clicks and wheel input",
            ),
            !state.settings.ignore_pointer,
            ToggleField::PointerInput,
            theme,
            accent,
        ))
        .child(toggle_row(
            "gamepad-input",
            tr(lang, "手柄", "Gamepad"),
            tr(
                lang,
                "按键和摇杆会驱动对应手势",
                "Drive matching gestures from buttons and sticks",
            ),
            !state.settings.ignore_gamepad,
            ToggleField::GamepadInput,
            theme,
            accent,
        ));

    let feedback_card = card(theme)
        .key("feedback-card")
        .child(section_title(tr(lang, "按键反馈", "Key Feedback"), theme))
        .child(toggle_row(
            "show-all-keys",
            tr(lang, "显示所有按下的按键", "Show All Held Keys"),
            tr(lang, "关闭时每只猫爪只显示最后按下的按键", "When disabled, each paw shows only the most recently pressed key"),
            state.settings.show_all_pressed_keys,
            ToggleField::ShowAllKeys,
            theme,
            accent,
        ))
        .child(slider_row(SliderRow {
            key: "dead-zone-slider",
            title: tr(lang, "手柄摇杆死区", "Gamepad Stick Dead Zone"),
            value_text: format!("{:.0}%", state.settings.gamepad_dead_zone * 100.0),
            value: (state.settings.gamepad_dead_zone / 0.9).clamp(0.0, 1.0),
            theme,
            accent,
            on_live: set_gamepad_dead_zone,
            on_commit: persist,
        }))
        .child(
            text(tr(lang, "若手柄静止时猫爪仍抖动，可适当提高死区；需要更灵敏时则降低。", "Raise the dead zone if the paws jitter while the stick is idle; lower it for faster response."))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text_secondary),
        );

    col()
        .key("input-page")
        .w_full()
        .gap(12.0)
        .child(input_card)
        .child(feedback_card)
}

fn system_page(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let update_status = if let Some(info) = &state.update_info {
        format!(
            "{} v{} · {} v{} · {}",
            tr(lang, "发现新版本", "New version"),
            info.latest_version,
            tr(lang, "当前版本", "current"),
            env!("CARGO_PKG_VERSION"),
            if info.accelerated {
                tr(lang, "中国镜像", "China mirror")
            } else {
                tr(lang, "GitHub 直连", "GitHub direct")
            }
        )
    } else {
        state.update_status.label(lang)
    };
    let checking_update = matches!(state.update_status, UpdateStatus::Checking);
    let update_tone = state.update_status.tone();
    let check_update_label = if checking_update {
        tr(lang, "正在检查更新…", "Checking for updates…")
    } else {
        tr(lang, "检查更新", "Check for Updates")
    };
    let mut update_actions = row().key("update-actions").w_full().gap(10.0).child(
        action_button(
            "check-update",
            check_update_label,
            ButtonTone::Secondary,
            theme,
            accent,
            start_update_check,
        )
        .disabled(checking_update)
        .grow(1.0),
    );
    if state.update_info.is_some() {
        update_actions = update_actions.child(
            action_button(
                "download-update",
                tr(lang, "下载更新", "Download Update"),
                ButtonTone::Primary,
                theme,
                accent,
                download_update,
            )
            .grow(1.0),
        );
    }

    let language_card = card(theme)
        .key("language-card")
        .child(section_title(tr(lang, "语言", "Language"), theme))
        .child(language_choices_row(
            "language-choices-primary",
            &Language::ALL[..3],
            lang,
            state.settings.language,
            theme,
            accent,
        ))
        .child(language_choices_row(
            "language-choices-secondary",
            &Language::ALL[3..],
            lang,
            state.settings.language,
            theme,
            accent,
        ));

    let autostart_available = !crate::config::portable_mode();
    let startup_card = card(theme)
        .key("startup-card")
        .child(section_title(
            tr(lang, "启动与更新", "Startup & Updates"),
            theme,
        ))
        .child(
            toggle_row(
                "autostart",
                tr(lang, "登录时自动启动", "Launch at Login"),
                if autostart_available {
                    tr(
                        lang,
                        "使用当前程序路径注册登录启动项",
                        "Register the current executable as a login item",
                    )
                } else {
                    tr(
                        lang,
                        "便携模式不支持开机自启动",
                        "Launch at login is unavailable in Portable Mode",
                    )
                },
                state.settings.autostart,
                ToggleField::Autostart,
                theme,
                accent,
            )
            .disabled(!autostart_available),
        )
        .child(toggle_row(
            "auto-check-updates",
            tr(lang, "自动检查更新", "Automatically Check for Updates"),
            tr(
                lang,
                "启动时检查新版本，中国大陆会自动使用镜像",
                "Check for updates on startup; mainland China uses the mirror automatically",
            ),
            state.settings.auto_check_updates,
            ToggleField::AutoCheckUpdates,
            theme,
            accent,
        ))
        .child(update_actions)
        .child(
            text(update_status)
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(status_color(update_tone, theme)),
        );

    let session_characters = state.typing_session_characters;
    let total_characters = state.typing_total_characters;
    let typing_card = card(theme)
        .key("typing-stats-card")
        .child(section_title(tr(lang, "打字统计", "Typing Statistics"), theme))
        .child(toggle_row(
            "typing-stats-enabled",
            tr(lang, "启用打字统计", "Enable Typing Statistics"),
            tr(lang, "默认关闭；开启后会读取焦点控件文本用于计数，仅在内存中处理", "Disabled by default; when enabled, focused control text is used for counting and processed only in memory"),
            state.settings.typing_stats_enabled,
            ToggleField::TypingStats,
            theme,
            accent,
        ))
        .child(
            row()
                .w_full()
                .gap(28.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(format!("{session_characters} {}", tr(lang, "字符", "chars")))
                                .font(METRIC)
                                .color(theme.text),
                        )
                        .child(
                            text(tr(lang, "本次运行", "This Session"))
                                .font(type_::LABEL)
                                .color(theme.text_secondary),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(format!("{total_characters} {}", tr(lang, "字符", "chars")))
                                .font(METRIC)
                                .color(theme.text),
                        )
                        .child(
                            text(tr(lang, "累计输入", "Total Input"))
                                .font(type_::LABEL)
                                .color(theme.text_secondary),
                        ),
                ),
        )
        .child(
            text(tr(lang, "仅保存字符数量，不保存输入内容；开启后会短暂读取焦点控件文本，切换窗口或密码控件时清零", "Only counts are stored, never input content. When enabled, focused text is read briefly and cleared when switching windows or to password controls."))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text_secondary),
        )
        .child(
            action_button(
                "clear-typing-stats",
                tr(lang, "清除统计", "Clear Statistics"),
                ButtonTone::Danger,
                theme,
                accent,
                clear_typing_stats,
            )
            .w_full(),
        );

    let migration_card = card(theme)
        .key("migration-card")
        .child(section_title(
            tr(lang, "迁移与存储", "Migration & Storage"),
            theme,
        ))
        .child(
            action_button(
                "legacy-migration",
                tr(
                    lang,
                    "从上一代 BongoCat 迁移",
                    "Migrate from Legacy BongoCat",
                ),
                ButtonTone::Secondary,
                theme,
                accent,
                start_legacy_migration,
            )
            .w_full(),
        )
        .child(
            text(state.system_status.clone().unwrap_or_else(|| {
                if state.settings.legacy_migration_version > 0 {
                    tr(
                        lang,
                        "上一代迁移已完成，可再次执行以覆盖当前设置",
                        "Legacy migration is complete; run again to overwrite current settings",
                    )
                    .to_owned()
                } else if state.legacy_available {
                    tr(
                        lang,
                        "检测到上一代 BongoCat 数据，点击上方按钮迁移",
                        "Legacy BongoCat data detected; use the button above to migrate",
                    )
                    .to_owned()
                } else {
                    tr(
                        lang,
                        "未检测到上一代 BongoCat 数据",
                        "No legacy BongoCat data detected",
                    )
                    .to_owned()
                }
            }))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(status_color(state.system_status_tone, theme)),
        )
        .child(
            text(format!(
                "{}: {}",
                if crate::config::portable_mode() {
                    tr(lang, "便携设置", "Portable Settings")
                } else {
                    tr(lang, "设置文件", "Settings File")
                },
                crate::config::config_path().display()
            ))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        );

    let mut page = col().key("system-page").w_full().gap(12.0);
    if let Some((_, app)) = state.pending_api_auth.as_ref() {
        page = page.child(api_authorization_card(app, lang, theme, accent));
    }
    page.child(startup_card)
        .child(language_card)
        .child(action_api_card(state, theme, accent))
        .child(typing_card)
        .child(migration_card)
}

fn pending_api_request_text(lang: Lang, app: &str) -> String {
    match lang {
        Lang::English => format!("“{app}” requested permission to control BongoCat actions."),
        Lang::Chinese => format!("“{app}” 请求控制 BongoCat 的猫咪动作。"),
        Lang::ChineseTraditional => format!("「{app}」要求控制 BongoCat 的貓咪動作。"),
        Lang::Japanese => {
            format!("「{app}」が BongoCat の猫アクションを制御する権限を要求しています。")
        }
        Lang::Korean => format!("“{app}”에서 BongoCat의 고양이 동작을 제어할 권한을 요청했습니다."),
    }
}

fn api_authorization_card(app: &str, lang: Lang, theme: tok::Theme, accent: rune::Color) -> El {
    card(theme)
        .key("action-api-authorization-card")
        .border(1.5, accent)
        .child(section_title(
            tr(lang, "待授权请求", "Pending Authorization Request"),
            theme,
        ))
        .child(
            text(pending_api_request_text(lang, app))
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(theme.text),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    action_button(
                        "action-api-allow",
                        tr(lang, "允许", "Allow"),
                        ButtonTone::Primary,
                        theme,
                        accent,
                        approve_pending_api_authorization,
                    )
                    .grow(1.0),
                )
                .child(
                    action_button(
                        "action-api-deny",
                        tr(lang, "拒绝", "Deny"),
                        ButtonTone::Secondary,
                        theme,
                        accent,
                        deny_pending_api_authorization,
                    )
                    .grow(1.0),
                ),
        )
}

fn action_api_card(state: &SettingsWindow, theme: tok::Theme, accent: rune::Color) -> El {
    let lang = state.lang();
    let enabled = state.settings.action_api_enabled;
    let mut card = card(theme)
        .key("action-api-card")
        .child(section_title(
            tr(lang, "第三方动作 API", "Third-Party Action API"),
            theme,
        ))
        .child(toggle_row(
            "action-api-enabled",
            tr(lang, "启用动作 API", "Enable Action API"),
            tr(
                lang,
                "仅接受本机连接。每个应用都必须先在此处获得批准，才能发送动作。",
                "Only local connections are accepted. Every app must be approved here before it can send actions.",
            ),
            enabled,
            ToggleField::ActionApi,
            theme,
            accent,
        ))
        .child(
            row()
                .w_full()
                .min_h(22.0)
                .center_y()
                .gap(8.0)
                .child(
                    text(format!("{}:", tr(lang, "接口地址", "Endpoint")))
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                )
                .child(
                    text(crate::action_api::LISTEN_ADDR)
                        .grow(1.0)
                        .truncate()
                        .font(ENDPOINT_TEXT)
                        .color(theme.text),
                ),
        )
        .child(
            text(tr(
                lang,
                "应用应先向 /v1/authorize 发送 POST 请求并等待本窗口批准；完整说明见 docs/action-api.zh-CN.md。",
                "Apps should POST to /v1/authorize and wait for approval in this window; see docs/action-api.md for the full guide.",
            ))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        );

    if enabled && !rune::is_headless() && !crate::action_api::is_running() {
        card = card.child(
            text(tr(
                lang,
                "服务不可用，端口可能已被占用。",
                "Service unavailable; the port may already be in use.",
            ))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(status_color(StatusTone::Error, theme)),
        );
    }

    card = card.child(section_title(
        tr(lang, "已授权应用", "Authorized Apps"),
        theme,
    ));
    let authorizations = &state.settings.action_api_authorizations;
    if authorizations.is_empty() {
        card = card.child(
            text(tr(
                lang,
                "尚未授权第三方应用",
                "No third-party apps authorized",
            ))
            .w_full()
            .wrap()
            .font(BODY_TEXT)
            .color(theme.text_secondary),
        );
    } else {
        for (index, authorization) in authorizations.iter().enumerate() {
            let app = authorization.app.clone();
            card = card.child(
                row()
                    .key(format!("action-api-app-{index}"))
                    .w_full()
                    .min_h(48.0)
                    .center_y()
                    .gap(8.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(accent))
                    .child(
                        text(authorization.app.clone())
                            .grow(1.0)
                            .truncate()
                            .font(type_::LABEL)
                            .color(theme.text),
                    )
                    .child(api_action_button(
                        format!("action-api-revoke-{index}"),
                        tr(lang, "撤销", "Revoke"),
                        theme,
                        accent,
                        move |state, tx| revoke_api_app(state, tx, app.clone()),
                    )),
            );
        }
    }

    if let Some(status) = state.api_status.as_ref() {
        card = card.child(
            text(status.clone())
                .w_full()
                .wrap()
                .font(BODY_TEXT)
                .color(status_color(state.api_status_tone, theme)),
        );
    }
    card
}

fn api_action_button<F>(
    key: String,
    label: &'static str,
    theme: tok::Theme,
    accent: rune::Color,
    action: F,
) -> El
where
    F: Fn(&mut SettingsWindowState, &mut Tx) + 'static,
{
    let palette = button_palette(ButtonTone::Danger, theme, accent);
    row()
        .key(key)
        .h(44.0)
        .px(14.0)
        .center()
        .radius(10.0)
        .fill(palette.fill)
        .hover_fill(palette.hover)
        .press(palette.press)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .role("button")
        .label(label)
        .focusable(true)
        .on_press_tx(move |state: &mut SettingsWindowState, tx: &mut Tx| action(state, tx))
        .child(
            text(label)
                .font(type_::LABEL)
                .color(palette.foreground)
                .truncate(),
        )
}

fn refresh_api_settings(state: &mut SettingsWindowState) {
    state.settings = state.shared.settings();
    state.settings_version = state.shared.settings_version();
}

fn approve_pending_api_authorization(state: &mut SettingsWindowState, tx: &mut Tx) {
    let lang = state.lang();
    let Some((id, app)) = state.pending_api_auth.clone() else {
        return;
    };
    match crate::action_api::approve_pending(&state.shared, id, &app) {
        Ok(()) => {
            refresh_api_settings(state);
            state.pending_api_auth = None;
            state.api_status = Some(tr(lang, "已保存授权", "Authorization saved").to_owned());
            state.api_status_tone = StatusTone::Success;
        }
        Err(error) => {
            eprintln!("批准第三方应用授权失败: {error:#}");
            state.pending_api_auth = state.shared.pending_api_auth();
            state.api_status = Some(if state.pending_api_auth.is_none() {
                tr(
                    lang,
                    "授权请求已失效",
                    "Authorization request is no longer available",
                )
                .to_owned()
            } else {
                tr(
                    lang,
                    "无法更新授权。请检查配置文件权限后重试。",
                    "Could not update authorization. Check the configuration file permissions and try again.",
                )
                .to_owned()
            });
            state.api_status_tone = StatusTone::Error;
        }
    }
    tx.instant();
}

fn deny_pending_api_authorization(state: &mut SettingsWindowState, tx: &mut Tx) {
    let lang = state.lang();
    let Some((id, _)) = state.pending_api_auth.take() else {
        return;
    };
    let denied = crate::action_api::deny_pending(&state.shared, id);
    state.api_status = Some(
        tr(
            lang,
            if denied {
                "已拒绝授权请求"
            } else {
                "授权请求已失效"
            },
            if denied {
                "Authorization request denied"
            } else {
                "Authorization request is no longer available"
            },
        )
        .to_owned(),
    );
    state.api_status_tone = if denied {
        StatusTone::Neutral
    } else {
        StatusTone::Error
    };
    tx.instant();
}

fn revoke_api_app(state: &mut SettingsWindowState, tx: &mut Tx, app: String) {
    let lang = state.lang();
    match crate::action_api::revoke_app(&state.shared, &app) {
        Ok(()) => {
            refresh_api_settings(state);
            state.api_status = Some(tr(lang, "已撤销授权", "Authorization revoked").to_owned());
            state.api_status_tone = StatusTone::Success;
        }
        Err(error) => {
            eprintln!("撤销第三方应用授权失败: {error:#}");
            state.api_status = Some(
                tr(
                    lang,
                    "无法更新授权。请检查配置文件权限后重试。",
                    "Could not update authorization. Check the configuration file permissions and try again.",
                )
                .to_owned(),
            );
            state.api_status_tone = StatusTone::Error;
        }
    }
    tx.instant();
}

fn current_model_label(state: &SettingsWindow) -> String {
    let lang = state.lang();
    match state.settings.model_choice {
        ModelChoice::Auto => tr(lang, "自动选择模型", "Auto model").to_owned(),
        ModelChoice::Standard => tr(lang, "标准模型", "Standard model").to_owned(),
        ModelChoice::Keyboard => tr(lang, "键盘模型", "Keyboard model").to_owned(),
        ModelChoice::Gamepad => tr(lang, "手柄模型", "Gamepad model").to_owned(),
        ModelChoice::Custom => state
            .settings
            .custom_model_name
            .clone()
            .unwrap_or_else(|| tr(lang, "自定义模型", "Custom model").to_owned()),
    }
}

fn language_choices_row(
    key: &'static str,
    languages: &[Language],
    lang: Lang,
    selected: Language,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    let mut row = row().key(key).w_full().gap(6.0);
    for &language in languages {
        row = row.child(language_choice_button(
            language.key(),
            language.native_label(),
            language.label(lang),
            language,
            selected,
            theme,
            accent,
        ));
    }
    row
}

fn language_choice_button(
    key: &'static str,
    primary: &'static str,
    secondary: &'static str,
    language: Language,
    selected: Language,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    let active = language == selected;
    let palette = button_palette(
        if active {
            ButtonTone::Primary
        } else {
            ButtonTone::Secondary
        },
        theme,
        accent,
    );
    col()
        .key(key)
        .grow(1.0)
        .h(56.0)
        .center()
        .gap(1.0)
        .radius(10.0)
        .fill(palette.fill)
        .hover_fill(palette.hover)
        .press(palette.press)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .role("button")
        .label(primary)
        .focusable(true)
        .on_press_tx(move |state: &mut SettingsWindowState, tx: &mut Tx| {
            set_language(state, tx, language)
        })
        .child(
            text(primary)
                .w_full()
                .align(Align::Center)
                .truncate()
                .font(LANGUAGE_TITLE)
                .color(palette.foreground),
        )
        .child(
            text(secondary)
                .w_full()
                .align(Align::Center)
                .truncate()
                .font(type_::LABEL)
                .color(if active {
                    rune::Color::WHITE.alpha(0.92)
                } else {
                    theme.text_secondary
                }),
        )
}

fn set_language(state: &mut SettingsWindowState, tx: &mut Tx, language: Language) {
    state.settings.language = language;
    sync_settings(state);
    persist(state);
    tx.set_title(tr(state.lang(), "BongoCat 设置", "BongoCat Settings"));
}

fn compact_chip(label: &'static str, theme: tok::Theme, accent: rune::Color) -> El {
    row()
        .h(26.0)
        .px(10.0)
        .center_y()
        .gap(7.0)
        .radius(13.0)
        .fill(accent.alpha(0.10))
        .child(el().size(6.0, 6.0).radius(3.0).fill(accent))
        .child(text(label).font(type_::LABEL).color(theme.text))
}

fn set_settings_section(state: &mut SettingsWindowState, section: SettingsSection) {
    state.section = section;
}

fn settings_poll(state: &mut SettingsWindow, _now: f64, tx: &mut Tx) -> bool {
    let lang = state.lang();
    let mut changed = false;
    let version = state.shared.settings_version();
    if state.settings_version != version {
        state.settings = state.shared.settings();
        state.settings_version = version;
        changed = true;
    }
    let status = state.shared.last_input();
    if state.status != status {
        state.status = status;
        changed = true;
    }
    let (typing_session_characters, typing_total_characters) = state.shared.typing_stats();
    if state.typing_session_characters != typing_session_characters
        || state.typing_total_characters != typing_total_characters
    {
        state.typing_session_characters = typing_session_characters;
        state.typing_total_characters = typing_total_characters;
        changed = true;
    }
    let pending_api_auth = state.shared.pending_api_auth();
    if state.pending_api_auth != pending_api_auth {
        let became_pending = state.pending_api_auth.is_none() && pending_api_auth.is_some();
        state.pending_api_auth = pending_api_auth;
        if became_pending {
            state.section = SettingsSection::System;
            state.shared.show_settings();
        }
        changed = true;
    }

    let incoming = state
        .import_receiver
        .as_ref()
        .and_then(|receiver| match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Disconnected) => Some(Err(tr(
                lang,
                "模型导入线程意外结束",
                "Model import thread ended unexpectedly",
            )
            .to_owned())),
            Err(TryRecvError::Empty) => None,
        });
    if let Some(result) = incoming {
        state.import_receiver = None;
        match result {
            Ok(imported) => {
                state.settings.custom_model_path = Some(imported.inp_path);
                state.settings.custom_model_name = Some(imported.name.clone());
                state.settings.model_choice = ModelChoice::Custom;
                state.import_status = Some(detail_message(
                    lang,
                    DetailMessage::ModelImported,
                    &imported.name,
                ));
                state.import_status_tone = StatusTone::Success;
                sync_settings(state);
                persist(state);
            }
            Err(error) => {
                state.import_status = Some(detail_message(
                    lang,
                    DetailMessage::ModelImportFailed,
                    &error,
                ));
                state.import_status_tone = StatusTone::Error;
            }
        }
        changed = true;
    }

    let update = state
        .update_receiver
        .as_ref()
        .and_then(|receiver| match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Disconnected) => Some(Err(tr(
                lang,
                "更新检查线程意外结束",
                "Update-check thread ended unexpectedly",
            )
            .to_owned())),
            Err(TryRecvError::Empty) => None,
        });
    if let Some(result) = update {
        state.update_receiver = None;
        match result {
            Ok(Some(info)) => {
                state.update_info = Some(info);
                state.update_status = UpdateStatus::Available;
            }
            Ok(None) => {
                state.update_info = None;
                state.update_status = UpdateStatus::UpToDate;
            }
            Err(error) => {
                state.update_info = None;
                state.update_status = UpdateStatus::Error(error);
            }
        }
        changed = true;
    }

    tx.wake_after(Duration::from_millis(if state.shared.settings_visible() {
        250
    } else {
        1_000
    }));
    changed
}

fn settings_close_request(state: &mut SettingsWindow, _tx: &mut Tx) -> CloseResponse {
    if state.shared.quit_requested() {
        return CloseResponse::Close;
    }
    state.shared.hide_settings();
    CloseResponse::Defer
}

fn card(theme: tok::Theme) -> El {
    col()
        .w_full()
        .padding(CARD_PADDING)
        .gap(10.0)
        .radius(16.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
}

fn section_title(label: &'static str, theme: tok::Theme) -> El {
    text(label)
        .w_full()
        .font(SECTION_TITLE)
        .color(theme.text_secondary)
}

fn status_chip(label: &'static str, lang: Lang, theme: tok::Theme, accent: rune::Color) -> El {
    compact_chip(label, theme, accent).label(format!(
        "{}: {label}",
        tr(lang, "当前输入", "Current input")
    ))
}

#[derive(Clone, Copy)]
enum ToggleField {
    Fade,
    Mirror,
    FlipVertical,
    MirrorPointerX,
    MirrorPointerY,
    AlwaysOnTop,
    EditMode,
    KeyboardInput,
    PointerInput,
    GamepadInput,
    ShowAllKeys,
    IdleHide,
    Autostart,
    AutoCheckUpdates,
    TypingStats,
    ActionApi,
}

fn toggle_row(
    key: &'static str,
    title: &'static str,
    description: &'static str,
    value: bool,
    field: ToggleField,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    let knob_x = if value { 18.0 } else { 2.0 };
    let switch = el()
        .size(38.0, 22.0)
        .radius(11.0)
        .fill(if value { accent } else { theme.control_off })
        .motion(motion::SNAPPY)
        .child(
            el().size(18.0, 18.0)
                .radius(9.0)
                .absolute(knob_x, 2.0)
                .fill(theme.knob)
                .shadow(1.0, 2.0, theme.knob_shadow),
        );

    row()
        .key(key)
        .w_full()
        .min_h(46.0)
        .center_y()
        .gap(14.0)
        .radius(10.0)
        .role("switch")
        .label(title)
        .checked(value)
        .focusable(true)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .on_press(move |state: &mut SettingsWindowState| toggle_field(state, field))
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).truncate().font(type_::LABEL).color(theme.text))
                .child(
                    text(description)
                        .wrap()
                        .font(BODY_TEXT)
                        .color(theme.text_secondary),
                ),
        )
        .child(switch)
}

struct SliderRow {
    key: &'static str,
    title: &'static str,
    value_text: String,
    value: f32,
    theme: tok::Theme,
    accent: rune::Color,
    on_live: fn(&mut SettingsWindowState, f32),
    on_commit: fn(&SettingsWindowState),
}

fn slider_row(spec: SliderRow) -> El {
    let SliderRow {
        key,
        title,
        value_text,
        value,
        theme,
        accent,
        on_live,
        on_commit,
    } = spec;
    let width = CARD_INNER_WIDTH;
    let knob = 18.0;
    let hit_height = 44.0;
    let track_y = (hit_height - 4.0) / 2.0;
    let knob_y = (hit_height - knob) / 2.0;
    let travel = width - knob;
    let to_value = move |x: f32| ((x - knob / 2.0) / travel).clamp(0.0, 1.0);
    let knob_x = value * travel;

    col()
        .key(key)
        .w_full()
        .gap(7.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(text(title).truncate().font(type_::LABEL).color(theme.text))
                .child(
                    text(value_text)
                        .font(NUMERIC_LABEL)
                        .color(theme.text_secondary)
                        .align(Align::End)
                        .grow(1.0),
                ),
        )
        .child(
            el().key("track-hit")
                .w(width)
                .h(hit_height)
                .role("slider")
                .label(title)
                .focusable(true)
                .focus_ring(2.0, 2.0, accent)
                .focus_ring_radius(6.0)
                .on_drag(
                    move |state: &mut SettingsWindowState, drag, tx| match drag.phase {
                        Phase::Down => {
                            drag.data = value;
                            if (drag.x - knob_x - knob / 2.0).abs() > knob / 2.0 + 3.0 {
                                on_live(state, to_value(drag.x));
                            }
                        }
                        Phase::Move => {
                            on_live(state, to_value(drag.x));
                            tx.instant();
                        }
                        Phase::Up => {
                            if drag.cancelled() {
                                on_live(state, drag.data);
                            } else {
                                on_commit(state);
                            }
                        }
                    },
                )
                .child(
                    el().size(width, 4.0)
                        .absolute(0.0, track_y)
                        .radius(2.0)
                        .fill(theme.control_track),
                )
                .child(
                    el().size(knob / 2.0 + knob_x, 4.0)
                        .absolute(0.0, track_y)
                        .radius(2.0)
                        .fill(accent),
                )
                .child(
                    el().size(knob, knob)
                        .absolute(knob_x, knob_y)
                        .radius(knob / 2.0)
                        .fill(theme.knob)
                        .border(0.5, theme.edge)
                        .shadow(1.0, 2.0, theme.knob_shadow),
                ),
        )
}

fn action_button(
    key: &'static str,
    label: &'static str,
    tone: ButtonTone,
    theme: tok::Theme,
    accent: rune::Color,
    handler: fn(&mut SettingsWindowState, &mut Tx),
) -> El {
    let palette = button_palette(tone, theme, accent);
    row()
        .key(key)
        .h(44.0)
        .center()
        .radius(11.0)
        .fill(palette.fill)
        .hover_fill(palette.hover)
        .press(palette.press)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(11.0)
        .role("button")
        .label(label)
        .focusable(true)
        .on_press_tx(handler)
        .child(
            text(label)
                .grow(1.0)
                .align(Align::Center)
                .truncate()
                .font(type_::LABEL)
                .color(palette.foreground),
        )
}

fn model_choice_button(
    key: &'static str,
    label: &'static str,
    choice: ModelChoice,
    selected: ModelChoice,
    enabled: bool,
    theme: tok::Theme,
    accent: rune::Color,
) -> El {
    let active = choice == selected;
    let palette = button_palette(
        if active {
            ButtonTone::Primary
        } else {
            ButtonTone::Secondary
        },
        theme,
        accent,
    );
    row()
        .key(key)
        .grow(1.0)
        .h(44.0)
        .center()
        .radius(10.0)
        .fill(palette.fill)
        .hover_fill(palette.hover)
        .press(palette.press)
        .focus_ring(2.0, 2.0, accent)
        .focus_ring_radius(10.0)
        .role("button")
        .label(label)
        .disabled(!enabled)
        .focusable(enabled)
        .on_press(move |state: &mut SettingsWindowState| set_model_choice(state, choice))
        .child(
            text(label)
                .w_full()
                .align(Align::Center)
                .truncate()
                .font(type_::LABEL)
                .color(if enabled {
                    palette.foreground
                } else {
                    theme.text_secondary
                }),
        )
}

fn set_model_choice(state: &mut SettingsWindowState, choice: ModelChoice) {
    if choice == ModelChoice::Custom
        && !state
            .settings
            .custom_model_path
            .as_ref()
            .is_some_and(|path| path.exists())
    {
        return;
    }
    state.settings.model_choice = choice;
    sync_settings(state);
    persist(state);
}

fn set_render_quality(state: &mut SettingsWindowState, value: f32) {
    let span = (MAX_RENDER_QUALITY - MIN_RENDER_QUALITY) as f32;
    state.settings.render_quality =
        (MIN_RENDER_QUALITY as f32 + value.clamp(0.0, 1.0) * span).round() as u32;
    sync_settings(state);
}

fn resource_budget_slider_value(percent: u32) -> f32 {
    let percent = percent.clamp(MIN_RESOURCE_BUDGET, MAX_RESOURCE_BUDGET);
    (percent.saturating_sub(MIN_RESOURCE_BUDGET) as f32
        / (MAX_RESOURCE_BUDGET - MIN_RESOURCE_BUDGET) as f32)
        .clamp(0.0, 1.0)
}

fn resource_budget_from_slider(value: f32) -> u32 {
    let span = (MAX_RESOURCE_BUDGET - MIN_RESOURCE_BUDGET) as f32;
    (MIN_RESOURCE_BUDGET as f32 + value.clamp(0.0, 1.0) * span).round() as u32
}

fn set_cpu_budget(state: &mut SettingsWindowState, value: f32) {
    state.settings.cpu_budget_percent = resource_budget_from_slider(value);
    sync_settings(state);
}

fn set_ram_budget(state: &mut SettingsWindowState, value: f32) {
    state.settings.ram_budget_percent = resource_budget_from_slider(value);
    sync_settings(state);
}

fn set_gpu_budget(state: &mut SettingsWindowState, value: f32) {
    state.settings.gpu_budget_percent = resource_budget_from_slider(value);
    sync_settings(state);
}

fn set_fps_limit(state: &mut SettingsWindowState, value: f32) {
    let span = (MAX_FPS - MIN_FPS) as f32;
    state.settings.fps_limit = (MIN_FPS as f32 + value.clamp(0.0, 1.0) * span).round() as u32;
    sync_settings(state);
}

fn set_model_scale(state: &mut SettingsWindowState, value: f32) {
    state.settings.scale = model_scale_from_slider(value);
    sync_settings(state);
}

fn clear_typing_stats(state: &mut SettingsWindowState, _tx: &mut Tx) {
    state.shared.clear_typing_stats();
    state.typing_session_characters = 0;
    state.typing_total_characters = 0;
    state.settings.typing_characters = 0;
}

fn start_update_check(state: &mut SettingsWindowState, tx: &mut Tx) {
    state.start_update_check();
    tx.instant();
}

fn download_update(state: &mut SettingsWindowState, tx: &mut Tx) {
    let Some(info) = state.update_info.as_ref() else {
        return;
    };
    if let Err(error) = tx.open_url(&info.download_url) {
        state.update_status = UpdateStatus::Error(error.to_string());
        tx.instant();
    }
}

fn start_legacy_migration(state: &mut SettingsWindowState, tx: &mut Tx) {
    let lang = state.lang();
    let Some(source) = crate::legacy_migration::detect() else {
        state.system_status = Some(
            tr(
                lang,
                "未找到上一代 BongoCat 数据",
                "No legacy BongoCat data found",
            )
            .to_owned(),
        );
        state.system_status_tone = StatusTone::Neutral;
        tx.instant();
        return;
    };
    match crate::legacy_migration::migrate(state.settings.clone(), &source, lang) {
        Ok(result) => {
            let mut summary = result.summary(lang);
            let mut tone = StatusTone::Success;
            let legacy_autostart = result.legacy_autostart;
            state.settings = result.settings;
            if let Some(enabled) = legacy_autostart {
                match autostart::set_enabled(enabled) {
                    Ok(()) => {
                        state.settings.autostart = enabled;
                        summary.push_str(if enabled {
                            tr(lang, "；已启用开机自启", "; launch at login enabled")
                        } else {
                            tr(lang, "；已关闭开机自启", "; launch at login disabled")
                        });
                    }
                    Err(error) => {
                        tone = StatusTone::Error;
                        summary.push_str(&detail_message(
                            lang,
                            DetailMessage::AutostartMigrationFailed,
                            &format!("{error:#}"),
                        ));
                    }
                }
            }
            state.system_status = Some(summary);
            state.system_status_tone = tone;
            state.legacy_available = true;
            sync_settings(state);
            persist(state);
        }
        Err(error) => {
            state.system_status = Some(detail_message(
                lang,
                DetailMessage::LegacyMigrationFailed,
                &format!("{error:#}"),
            ));
            state.system_status_tone = StatusTone::Error;
        }
    }
    tx.instant();
}

fn start_import(state: &mut SettingsWindowState, _tx: &mut Tx) {
    let lang = state.lang();
    if state.import_receiver.is_some() {
        return;
    }
    let Some(path) = rfd::FileDialog::new()
        .set_title(tr(
            lang,
            "导入 BongoCat / Live2D 模型",
            "Import BongoCat / Live2D Model",
        ))
        .add_filter(
            tr(lang, "支持的模型", "Supported Models"),
            &["zip", "moc3", "json", "inp"],
        )
        .pick_file()
    else {
        return;
    };

    let (sender, receiver) = mpsc::channel();
    state.import_receiver = Some(receiver);
    state.import_status = Some(tr(lang, "正在转换模型…", "Converting model…").to_owned());
    state.import_status_tone = StatusTone::Neutral;
    let spawn = thread::Builder::new()
        .name("bongo-model-import".to_owned())
        .spawn(move || {
            let result = model_library::import(&path).map_err(|error| format!("{error:#}"));
            let _ = sender.send(result);
        });
    if let Err(error) = spawn {
        state.import_receiver = None;
        state.import_status = Some(detail_message(
            lang,
            DetailMessage::ModelImportFailed,
            &error.to_string(),
        ));
        state.import_status_tone = StatusTone::Error;
    }
}

fn toggle_field(state: &mut SettingsWindowState, field: ToggleField) {
    match field {
        ToggleField::EditMode => {
            let enabled = !state.shared.edit_mode();
            state.shared.set_edit_mode(enabled);
            apply_click_through(state);
        }
        ToggleField::Fade => {
            state.settings.fade_on_hover = !state.settings.fade_on_hover;
            sync_settings(state);
            persist(state);
        }
        ToggleField::Mirror => {
            state.settings.mirror = !state.settings.mirror;
            sync_settings(state);
            persist(state);
        }
        ToggleField::FlipVertical => {
            state.settings.flip_vertical = !state.settings.flip_vertical;
            sync_settings(state);
            persist(state);
        }
        ToggleField::MirrorPointerX => {
            state.settings.mirror_pointer_x = !state.settings.mirror_pointer_x;
            sync_settings(state);
            persist(state);
        }
        ToggleField::MirrorPointerY => {
            state.settings.mirror_pointer_y = !state.settings.mirror_pointer_y;
            sync_settings(state);
            persist(state);
        }
        ToggleField::AlwaysOnTop => {
            state.settings.always_on_top = !state.settings.always_on_top;
            sync_settings(state);
            if let Some(window) = state.shared.pet_window() {
                window.set_always_on_top(state.settings.always_on_top);
            }
            persist(state);
        }
        ToggleField::KeyboardInput => {
            state.settings.ignore_keyboard = !state.settings.ignore_keyboard;
            sync_settings(state);
            persist(state);
        }
        ToggleField::PointerInput => {
            state.settings.ignore_pointer = !state.settings.ignore_pointer;
            sync_settings(state);
            persist(state);
        }
        ToggleField::GamepadInput => {
            state.settings.ignore_gamepad = !state.settings.ignore_gamepad;
            sync_settings(state);
            persist(state);
        }
        ToggleField::ShowAllKeys => {
            state.settings.show_all_pressed_keys = !state.settings.show_all_pressed_keys;
            sync_settings(state);
            persist(state);
        }
        ToggleField::IdleHide => {
            state.settings.idle_hide = !state.settings.idle_hide;
            sync_settings(state);
            persist(state);
        }
        ToggleField::Autostart => {
            if crate::config::portable_mode() {
                state.settings.autostart = false;
                sync_settings(state);
                persist(state);
                return;
            }
            let enabled = !state.settings.autostart;
            match autostart::set_enabled(enabled) {
                Ok(()) => {
                    state.settings.autostart = enabled;
                    sync_settings(state);
                    persist(state);
                }
                Err(error) => eprintln!("切换开机自启动失败: {error:#}"),
            }
        }
        ToggleField::TypingStats => {
            state.settings.typing_stats_enabled = !state.settings.typing_stats_enabled;
            sync_settings(state);
            persist(state);
        }
        ToggleField::ActionApi => {
            state.settings.action_api_enabled = !state.settings.action_api_enabled;
            sync_settings(state);
            persist(state);
            state.pending_api_auth = state.shared.pending_api_auth();
            state.api_status = None;
            state.api_status_tone = StatusTone::Neutral;
        }
        ToggleField::AutoCheckUpdates => {
            state.settings.auto_check_updates = !state.settings.auto_check_updates;
            sync_settings(state);
            persist(state);
            if state.settings.auto_check_updates
                && !matches!(
                    state.update_status,
                    UpdateStatus::Checking | UpdateStatus::Available
                )
            {
                state.start_update_check();
            }
        }
    }
}
fn apply_click_through(state: &SettingsWindowState) {
    if let Some(window) = state.shared.pet_window()
        && let Err(error) = window.set_click_through(!state.shared.edit_mode())
    {
        eprintln!("设置鼠标穿透失败: {error}");
    }
}

fn set_hover_delay(state: &mut SettingsWindowState, value: f32) {
    state.settings.hover_delay_ms = (value * 2_000.0).round().clamp(0.0, 2_000.0) as u32;
    sync_settings(state);
}

fn set_global_opacity(state: &mut SettingsWindowState, value: f32) {
    state.settings.opacity = (0.01 + value.clamp(0.0, 1.0) * 0.99).clamp(0.01, 1.0);
    sync_settings(state);
}

fn set_idle_delay(state: &mut SettingsWindowState, value: f32) {
    let milliseconds = 5_000.0 + value.clamp(0.0, 1.0) * 595_000.0;
    state.settings.idle_hide_delay_ms = (milliseconds / 1_000.0).round() as u32 * 1_000;
    sync_settings(state);
}

fn set_gamepad_dead_zone(state: &mut SettingsWindowState, value: f32) {
    state.settings.gamepad_dead_zone = (value.clamp(0.0, 1.0) * 0.9).clamp(0.0, 0.9);
    sync_settings(state);
}

fn set_hover_opacity(state: &mut SettingsWindowState, value: f32) {
    state.settings.hover_opacity = value.clamp(0.0, 1.0);
    sync_settings(state);
}

fn set_fade_duration(state: &mut SettingsWindowState, value: f32) {
    state.settings.fade_ms = (value * 2_000.0).round().clamp(80.0, 2_000.0) as u32;
    sync_settings(state);
}

fn sync_settings(state: &mut SettingsWindowState) {
    state.settings = state.shared.replace_settings(state.settings.clone());
    state.settings_version = state.shared.settings_version();
}

fn persist(state: &SettingsWindowState) {
    persist_shared(&state.shared);
}

fn persist_shared(shared: &Shared) {
    if let Err(error) = shared.save_settings() {
        eprintln!("保存设置失败: {error}");
    }
}

fn move_towards(current: f32, target: f32, max_delta: f32) -> f32 {
    if (target - current).abs() <= max_delta {
        target
    } else if target > current {
        current + max_delta
    } else {
        current - max_delta
    }
}

#[derive(Default)]
struct PawPulse {
    value: f32,
    velocity: f32,
    target: f32,
    hold_until: f64,
}

impl PawPulse {
    fn kick(&mut self, now: f64) {
        self.target = 1.0;
        self.hold_until = now + 0.12;
        self.value = self.value.max(0.68);
    }

    fn update(&mut self, now: f64, dt: f32, held: bool) -> f32 {
        if held {
            self.target = 1.0;
            self.hold_until = now + 0.12;
            self.value = self.value.max(0.68);
        } else if now >= self.hold_until {
            self.target = 0.0;
        }
        let stiffness = 190.0;
        let damping = 25.0;
        self.velocity += (self.target - self.value) * stiffness * dt;
        self.velocity *= (-damping * dt).exp();
        self.value = (self.value + self.velocity * dt).clamp(0.0, 1.0);
        if self.target == 0.0 && self.value < 0.002 && self.velocity.abs() < 0.002 {
            self.value = 0.0;
            self.velocity = 0.0;
        }
        self.value
    }
}

pub fn build_windows(
    shared: Arc<Shared>,
    displays: &[rune::Display],
    start_hidden: bool,
) -> anyhow::Result<rune::WindowSpec<PetWindow>> {
    let settings = shared.settings();
    let display = displays
        .iter()
        .find(|display| display.primary)
        .or_else(|| displays.first());
    let position = settings.position.unwrap_or_else(|| {
        let Some(display) = display else {
            return (80, 80);
        };
        let scale = display.scale as f32;
        let width = (PET_BASE_WIDTH * settings.scale * scale).round() as i32;
        let height = (PET_BASE_HEIGHT * settings.scale * scale).round() as i32;
        (
            display.position.0 + display.size.0 as i32 - width - 32,
            display.position.1 + display.size.1 as i32 - height - 52,
        )
    });

    let pet = PetWindow::new(Arc::clone(&shared))?;
    let pet_state = Arc::clone(&shared);
    let mut pet_spec = rune::WindowSpec::new(
        "pet",
        rune::AppSpec {
            title: "BongoCat",
            size: (
                PET_BASE_WIDTH * settings.scale,
                PET_BASE_HEIGHT * settings.scale,
            ),
            min_size: Some((PET_BASE_WIDTH * MIN_SCALE, PET_BASE_HEIGHT * MIN_SCALE)),
            init: pet_panic_init,
            view: pet_view,
            scenes: &[
                ("wave", pet_scene_wave),
                ("hover", pet_scene_hover),
                ("keyboard-left", pet_scene_keyboard_left),
                ("keyboard-right", pet_scene_keyboard_right),
                ("gamepad", pet_scene_gamepad),
            ],
            fonts: &[],
            families: ("Inter", "ui-monospace"),
            setup: None,
            poll: Some(pet_poll),
            on_key: None,
        },
    )
    .state(pet)
    .configured_options(
        rune::WindowOptions {
            transparent: true,
            borderless: true,
            click_through: true,
            always_on_top: settings.always_on_top,
            visible: true,
            position: Some(position),
            physical_size: None,
            min_size: Some((PET_BASE_WIDTH * MIN_SCALE, PET_BASE_HEIGHT * MIN_SCALE)),
            max_size: Some((PET_BASE_WIDTH * MAX_SCALE, PET_BASE_HEIGHT * MAX_SCALE)),
            resizable: false,
        }
        .windows(
            rune::WindowsWindowOptions::default()
                .tool_window(true)
                .no_activate(true)
                .undecorated_shadow(false),
        ),
    )
    .on_created(move |window| {
        pet_state.attach_pet_window(window.clone());
        window.set_always_on_top(pet_state.settings().always_on_top);
        if let Err(error) = window.set_click_through(!pet_state.edit_mode()) {
            eprintln!("初始化鼠标穿透失败: {error}");
        }
    });

    let settings_window = SettingsWindow::new(Arc::clone(&shared));
    let settings_state = Arc::clone(&shared);
    let settings_spec = rune::WindowSpec::new(
        "settings",
        rune::AppSpec {
            title: tr(
                settings.language.resolve(),
                "BongoCat 设置",
                "BongoCat Settings",
            ),
            size: (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            min_size: Some((SETTINGS_WIDTH, SETTINGS_HEIGHT)),
            init: settings_panic_init,
            view: settings_view,
            scenes: &[],
            fonts: &[],
            families: ("Inter", "ui-monospace"),
            setup: None,
            poll: Some(settings_poll),
            on_key: None,
        },
    )
    .state(settings_window)
    .options(rune::WindowOptions {
        resizable: false,
        min_size: Some((SETTINGS_WIDTH, SETTINGS_HEIGHT)),
        visible: !start_hidden,
        ..Default::default()
    })
    .on_close_request(settings_close_request)
    .on_created(move |window| {
        settings_state.attach_settings_window(window);
        if settings_state.pending_api_auth().is_some() {
            settings_state.show_settings();
        } else if start_hidden {
            settings_state.hide_settings();
        }
    });

    let (_settings_app, _settings_window_handle) = pet_spec.app.window(settings_spec);
    let pet_app = pet_spec.app.handle();
    shared.set_pet_waker(Arc::new(move || pet_app.wake()));

    Ok(pet_spec)
}

type SettingsWindowState = SettingsWindow;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sidebar_switches_pages() {
        let settings = Settings {
            auto_check_updates: false,
            ..Settings::default()
        };
        let state = SettingsWindow::new(Shared::new(settings));
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        let (x, y) = runtime.find("settings-nav-input").expect("input tab");
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(1.0 / 60.0);
        assert_eq!(runtime.state.section, SettingsSection::Input);
    }

    #[test]
    fn settings_navigation_accepts_touch_taps() {
        let settings = Settings {
            auto_check_updates: false,
            ..Settings::default()
        };
        let state = SettingsWindow::new(Shared::new(settings));
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        let (x, y) = runtime.find("settings-nav-input").expect("input tab");
        runtime.touch(1, rune::TouchPhase::Started, x, y, 0.0);
        runtime.touch(1, rune::TouchPhase::Ended, x, y, 0.05);
        runtime.frame(1.0 / 60.0);
        assert_eq!(runtime.state.section, SettingsSection::Input);
    }

    #[test]
    fn language_selector_exposes_all_six_options() {
        let settings = Settings {
            auto_check_updates: false,
            language: Language::English,
            ..Settings::default()
        };
        let mut state = SettingsWindow::new(Shared::new(settings));
        state.section = SettingsSection::System;
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        for language in Language::ALL {
            let key = language.key();
            assert!(
                runtime
                    .elements()
                    .iter()
                    .any(|element| element.key.as_deref() == Some(key)),
                "missing {key}"
            );
        }
    }

    #[test]
    fn system_page_keeps_autostart_visible_in_every_language() {
        for language in [
            Language::English,
            Language::ChineseSimplified,
            Language::ChineseTraditional,
            Language::Japanese,
            Language::Korean,
        ] {
            let settings = Settings {
                auto_check_updates: false,
                language,
                ..Settings::default()
            };
            let mut state = SettingsWindow::new(Shared::new(settings));
            state.section = SettingsSection::System;
            let mut runtime = rune::Runtime::new(
                state,
                settings_view,
                (SETTINGS_WIDTH, SETTINGS_HEIGHT),
                rune::Env::new(false, 1.0),
            );
            runtime.frame(0.0);
            let elements = runtime.elements();
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("action-api-enabled")),
                "action API control missing for {language:?}"
            );
            let autostart = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("autostart"))
                .unwrap_or_else(|| panic!("autostart control missing for {language:?}"));
            let viewport = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("settings-page-system"))
                .expect("system viewport");
            assert!(
                autostart.rect[1] + autostart.rect[3] <= viewport.rect[1] + viewport.rect[3] + 1.0,
                "autostart is below the initial viewport for {language:?}: {:?} vs {:?}",
                autostart.rect,
                viewport.rect
            );
            for element in elements {
                let right = element.rect[0] + element.rect[2];
                assert!(
                    right <= SETTINGS_WIDTH + 1.0,
                    "element overflows width for {language:?}: key={:?} path={} rect={:?}",
                    element.key,
                    element.path,
                    element.rect
                );
            }
        }
    }

    #[test]
    fn api_visual_overrides_drive_expected_pet_actions() {
        let mut paws = (0.2, 0.3);
        let mut keyboard = (0.4, 0.5);
        let mut wave = 0.0;
        let (input, pointer) = apply_api_visual(
            None,
            InputKind::Keyboard,
            &mut paws,
            &mut keyboard,
            &mut wave,
        );
        assert_eq!(input, InputKind::Keyboard);
        assert!(pointer.is_none());
        assert_eq!(paws, (0.2, 0.3));
        assert_eq!(keyboard, (0.4, 0.5));

        let (input, pointer) = apply_api_visual(
            Some(ApiAction::Wave),
            InputKind::Pointer,
            &mut paws,
            &mut keyboard,
            &mut wave,
        );
        assert_eq!(input, InputKind::Idle);
        assert!(pointer.is_none());
        assert_eq!(wave, 1.0);

        let (input, pointer) = apply_api_visual(
            Some(ApiAction::Look { x: 0.25, y: -0.5 }),
            InputKind::Idle,
            &mut paws,
            &mut keyboard,
            &mut wave,
        );
        assert_eq!(input, InputKind::Pointer);
        let pointer = pointer.expect("look pointer");
        assert!((pointer.x - 0.25).abs() < 1e-6);
        assert!((pointer.y + 0.5).abs() < 1e-6);

        let (input, pointer) = apply_api_visual(
            Some(ApiAction::Paw(crate::shared::KeySide::Left)),
            InputKind::Keyboard,
            &mut paws,
            &mut keyboard,
            &mut wave,
        );
        assert_eq!(input, InputKind::Pointer);
        assert!(pointer.is_none());
        assert_eq!(paws, (1.0, 0.3));

        let (input, pointer) = apply_api_visual(
            Some(ApiAction::Typing(crate::shared::KeySide::Right)),
            InputKind::Pointer,
            &mut paws,
            &mut keyboard,
            &mut wave,
        );
        assert_eq!(input, InputKind::Keyboard);
        assert!(pointer.is_none());
        assert_eq!(keyboard, (0.4, 1.0));
    }

    #[test]
    fn pending_api_authorization_card_exposes_allow_and_deny() {
        let shared = Shared::new(Settings {
            auto_check_updates: false,
            ..Settings::default()
        });
        let (sender, _receiver) = mpsc::sync_channel(1);
        shared
            .register_pending_api_auth("Test App".to_owned(), sender)
            .expect("pending authorization");
        let state = SettingsWindow::new(shared);
        assert_eq!(state.section, SettingsSection::System);
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(runtime.find("action-api-allow").is_some());
        assert!(runtime.find("action-api-deny").is_some());
    }

    #[test]
    fn settings_controls_align_and_keep_touch_targets() {
        let settings = Settings {
            auto_check_updates: false,
            ..Settings::default()
        };
        let state = SettingsWindow::new(Shared::new(settings));
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        let elements = runtime.elements();
        let display_card = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("display-card"))
            .expect("display card");
        let expected_slider_x = display_card.rect[0] + CARD_PADDING;
        for key in ["size-slider", "global-opacity-slider"] {
            let slider = elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!((slider.rect[0] - expected_slider_x).abs() < 1.0);
            assert!((slider.rect[2] - CARD_INNER_WIDTH).abs() < 1.0);
        }
        for track in elements
            .iter()
            .filter(|element| element.key.as_deref() == Some("track-hit"))
        {
            assert!(track.rect[3] >= 44.0, "slider target is {:?}", track.rect);
            assert!((track.rect[2] - CARD_INNER_WIDTH).abs() < 1.0);
        }
        for key in ["auto", "standard", "keyboard", "gamepad", "custom"] {
            let button = elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing model button {key}"));
            assert!(button.rect[3] >= 44.0, "{key} target is {:?}", button.rect);
            assert!(button.rect[0] + button.rect[2] <= SETTINGS_WIDTH + 1.0);
        }
        let quit = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("quit"))
            .expect("quit button");
        let done = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("hide-settings"))
            .expect("done button");
        assert!((quit.rect[0] - SETTINGS_PADDING).abs() < 1.0);
        assert!((done.rect[0] + done.rect[2] - (SETTINGS_WIDTH - SETTINGS_PADDING)).abs() < 1.0);
        assert_eq!(quit.rect[2], 156.0);
        assert_eq!(done.rect[2], 156.0);
    }

    #[test]
    fn settings_pages_never_overflow_in_any_language() {
        for language in [
            Language::English,
            Language::ChineseSimplified,
            Language::ChineseTraditional,
            Language::Japanese,
            Language::Korean,
        ] {
            for section in SettingsSection::ALL {
                let settings = Settings {
                    auto_check_updates: false,
                    language,
                    ..Settings::default()
                };
                let mut state = SettingsWindow::new(Shared::new(settings));
                state.section = section;
                let mut runtime = rune::Runtime::new(
                    state,
                    settings_view,
                    (SETTINGS_WIDTH, SETTINGS_HEIGHT),
                    rune::Env::new(false, 1.0),
                );
                runtime.frame(0.0);
                for element in runtime.elements() {
                    let right = element.rect[0] + element.rect[2];
                    assert!(
                        right <= SETTINGS_WIDTH + 1.0,
                        "overflow in {language:?} {:?}: key={:?} rect={:?}",
                        section,
                        element.key,
                        element.rect
                    );
                }
            }
        }
    }

    #[test]
    fn primary_and_semantic_colors_meet_contrast_targets() {
        fn contrast_ratio(left: rune::Color, right: rune::Color) -> f32 {
            fn luminance(color: rune::Color) -> f32 {
                0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
            }
            let left = luminance(left);
            let right = luminance(right);
            (left.max(right) + 0.05) / (left.min(right) + 0.05)
        }

        assert!(contrast_ratio(primary_fill(), rune::Color::WHITE) >= 4.5);
        assert!(contrast_ratio(danger_fill(), rune::Color::WHITE) >= 4.5);
        for dark in [false, true] {
            let theme = tok::theme(dark);
            assert!(contrast_ratio(primary_fill(), theme.card) >= 3.0);
            assert!(contrast_ratio(danger_fill(), theme.card) >= 3.0);
            assert!(contrast_ratio(status_color(StatusTone::Success, theme), theme.card) >= 4.5);
            assert!(contrast_ratio(status_color(StatusTone::Error, theme), theme.card) >= 4.5);
        }
    }

    #[test]
    fn settings_open_on_the_appearance_page() {
        assert_eq!(SettingsSection::default(), SettingsSection::Appearance);
        assert_eq!(SettingsSection::ALL.len(), 4);
        assert_eq!(
            SettingsSection::Appearance.label(Lang::English),
            "Appearance & Models"
        );
        assert_eq!(
            SettingsSection::Appearance.nav_label(Lang::English),
            "Appearance"
        );
    }

    #[test]
    fn appearance_page_exposes_all_resource_budget_sliders() {
        let settings = Settings {
            auto_check_updates: false,
            ..Settings::default()
        };
        let state = SettingsWindow::new(Shared::new(settings));
        let mut runtime = rune::Runtime::new(
            state,
            settings_view,
            (SETTINGS_WIDTH, SETTINGS_HEIGHT),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(runtime.find("cpu-budget-slider").is_some());
        assert!(runtime.find("ram-budget-slider").is_some());
        assert!(runtime.find("gpu-budget-slider").is_some());
    }

    #[test]
    fn input_scene_returns_to_idle_after_keys_are_released() {
        assert!(should_return_to_idle(
            InputKind::Keyboard,
            false,
            false,
            INPUT_IDLE_RETURN_SECONDS
        ));
        assert!(!should_return_to_idle(
            InputKind::Keyboard,
            true,
            false,
            INPUT_IDLE_RETURN_SECONDS
        ));
        assert!(!should_return_to_idle(
            InputKind::Keyboard,
            false,
            false,
            INPUT_IDLE_RETURN_SECONDS - 0.01
        ));
        assert!(!should_return_to_idle(
            InputKind::Idle,
            false,
            false,
            INPUT_IDLE_RETURN_SECONDS
        ));
    }

    #[test]
    fn pointer_only_frames_use_the_lower_pointer_rate() {
        assert_eq!(effective_render_fps(60, true), POINTER_RENDER_FPS);
        assert_eq!(effective_render_fps(144, true), POINTER_RENDER_FPS);
        assert_eq!(effective_render_fps(24, true), 24);
        assert_eq!(effective_render_fps(60, false), 60);
    }

    #[test]
    fn render_throttle_honors_the_selected_fps_limit() {
        assert!(render_due(0.0, None, 60));
        assert!(!render_due(0.010, Some(0.0), 60));
        assert!(render_due(0.017, Some(0.0), 60));
        assert!(!render_due(0.050, Some(0.0), 10));
        assert!(render_due(0.101, Some(0.0), 10));
        assert_eq!(frame_interval(1), 1.0 / MIN_FPS as f64);
        assert_eq!(frame_interval(1_000), 1.0 / MAX_FPS as f64);
    }

    #[test]
    fn pointer_tracks_the_whole_display_instead_of_the_pet_window() {
        let bounds = ((0, 0), (1920, 1080));
        let top_centre = pointer_from_bounds(960, 0, bounds);
        assert!(top_centre.x.abs() < 1e-6);
        assert!((top_centre.y - 1.0).abs() < 1e-6);
        let bottom_left = pointer_from_bounds(0, 1080, bounds);
        assert!((bottom_left.x + 1.0).abs() < 1e-6);
        assert!((bottom_left.y + 1.0).abs() < 1e-6);
    }

    #[test]
    fn touch_pointer_converts_window_points_to_screen_space() {
        assert_eq!(
            window_point_to_screen((100, 120), 32.0, 20.0, 1.5),
            (148, 150)
        );
    }

    #[test]
    fn drag_uses_pointer_delta_at_the_current_display_scale() {
        assert_eq!(dragged_position((100, 120), 48.0, 30.0, 1.0), (148, 150));
        assert_eq!(dragged_position((100, 120), 32.0, 20.0, 1.5), (148, 150));
        assert_eq!(dragged_position((100, 120), f32::NAN, 0.0, 1.0), (100, 120));
    }

    #[test]
    fn model_size_slider_uses_a_logarithmic_range() {
        assert!((model_scale_from_slider(0.0) - MIN_SCALE).abs() < 1e-6);
        assert!((model_scale_from_slider(1.0) - MAX_SCALE).abs() < 1e-6);
        let low_step = model_scale_from_slider(0.1) - model_scale_from_slider(0.0);
        let high_step = model_scale_from_slider(1.0) - model_scale_from_slider(0.9);
        assert!(low_step < high_step);
        for value in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let scale = model_scale_from_slider(value);
            assert!((model_scale_slider_value(scale) - value).abs() < 1e-6);
        }
    }

    #[test]
    fn render_quality_supersamples_small_models_and_scales_large_models() {
        assert!((render_scale_for(1.0, 0.25, 100, 1.0) - 1.0).abs() < 1e-6);
        assert!((render_scale_for(1.0, 3.0, 100, 1.0) - MAX_RENDER_SCALE).abs() < 1e-6);
        assert!((render_scale_for(1.0, 3.0, 200, 1.0) - 3.0).abs() < 1e-6);
        assert!((render_scale_for(1.0, 0.25, 50, 1.0) - 0.5).abs() < 1e-6);
        assert!((render_scale_for(1.0, 0.25, 100, 0.5) - 0.5).abs() < 1e-6);
        assert!((render_scale_for(1.0, MIN_SCALE, 100, 1.0) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn inactive_paw_returns_to_rest_while_the_other_side_keeps_typing() {
        let mut released = PawPulse::default();
        released.kick(0.0);
        let mut now = 0.05;
        for _ in 0..120 {
            released.update(now, 1.0 / 60.0, false);
            now += 1.0 / 60.0;
        }
        assert!(released.value < 0.01);

        let mut held = PawPulse::default();
        for frame in 0..60 {
            held.update(frame as f64 / 60.0, 1.0 / 60.0, true);
        }
        assert!(held.value > 0.8);
    }
}
