use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use glam::{Mat4, Vec2};
use image::ImageFormat;
use inox2d::model::Model;
use inox2d::node::InoxNodeUuid;
use inox2d::node::components::{Mask, MaskMode, Masks};
use inox2d::node::drawables::{CompositeComponents, TexturedMeshComponents};
use inox2d::render::{CompositeRenderCtx, InoxRenderer, InoxRendererExt, TexturedMeshRenderCtx};

use crate::config::ModelChoice;
use crate::key_images;
use crate::model::{InpModel, load_inp};
use crate::rig::{Evaluation, Rig};
use crate::shared::{InputKind, KeyOverlay, KeySide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    Standard,
    Keyboard,
    Gamepad,
    Custom,
}

impl SceneKind {
    pub fn from_input(kind: InputKind) -> Self {
        match kind {
            InputKind::Keyboard => Self::Keyboard,
            InputKind::Gamepad => Self::Gamepad,
            _ => Self::Standard,
        }
    }

    pub fn from_choice(choice: ModelChoice, input: InputKind) -> Self {
        match choice {
            ModelChoice::Auto => Self::from_input(input),
            ModelChoice::Standard => Self::Standard,
            ModelChoice::Keyboard => Self::Keyboard,
            ModelChoice::Gamepad => Self::Gamepad,
            ModelChoice::Custom => Self::Custom,
        }
    }

    fn builtin_index(self) -> Option<usize> {
        match self {
            Self::Standard => Some(0),
            Self::Keyboard => Some(1),
            Self::Gamepad => Some(2),
            Self::Custom => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct VisualState {
    pub scene: SceneKind,
    pub left_paw: f32,
    pub right_paw: f32,
    pub wave: f32,
    pub flip_vertical: bool,
    pub pointer: Vec2,
    pub left_stick: Vec2,
    pub right_stick: Vec2,
    pub opacity: f32,
}

#[derive(Clone)]
struct Bitmap {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Bitmap {
    fn decode(bytes: &[u8]) -> Result<Self> {
        let image = image::load_from_memory_with_format(bytes, ImageFormat::Png)
            .context("解码 PNG 资产失败")?
            .into_rgba8();
        Ok(Self {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        })
    }

    fn from_png(bytes: &[u8]) -> Result<Self> {
        let mut bitmap = Self::decode(bytes)?;
        premultiply(&mut bitmap.rgba);
        Ok(bitmap)
    }

    fn from_inp_texture(bytes: &[u8]) -> Result<Self> {
        Self::decode(bytes)
    }

    fn transparent() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        }
    }
}

struct KeyImageBank {
    left: HashMap<String, Bitmap>,
    right: HashMap<String, Bitmap>,
    canonical_gamepad_names: bool,
}

impl KeyImageBank {
    fn from_embedded(
        left: &'static [(&'static str, &'static [u8])],
        right: &'static [(&'static str, &'static [u8])],
    ) -> Result<Self> {
        Ok(Self {
            left: decode_key_images(left)?,
            right: decode_key_images(right)?,
            canonical_gamepad_names: false,
        })
    }

    fn from_directory(root: &Path) -> Result<Self> {
        let left = load_key_image_directory(&root.join("left"))?;
        let right = load_key_image_directory(&root.join("right"))?;
        let canonical_gamepad_names = left.contains_key("LeftShoulder")
            || right.contains_key("RightShoulder")
            || left.contains_key("DpadUp")
            || right.contains_key("DpadUp");
        Ok(Self {
            left,
            right,
            canonical_gamepad_names,
        })
    }

    fn empty() -> Self {
        Self {
            left: HashMap::new(),
            right: HashMap::new(),
            canonical_gamepad_names: false,
        }
    }

    fn get(&self, overlay: &KeyOverlay) -> Option<&Bitmap> {
        let images = match overlay.side {
            KeySide::Left => &self.left,
            KeySide::Right => &self.right,
        };
        if self.canonical_gamepad_names
            && let Some(candidates) = canonical_gamepad_candidates(overlay.asset)
            && let Some(bitmap) = candidates
                .iter()
                .find_map(|candidate| images.get(*candidate))
        {
            return Some(bitmap);
        }
        images
            .get(overlay.asset)
            .or_else(|| key_asset_alias(overlay.asset).and_then(|alias| images.get(alias)))
    }
}

fn decode_key_images(
    entries: &'static [(&'static str, &'static [u8])],
) -> Result<HashMap<String, Bitmap>> {
    entries
        .iter()
        .map(|(name, bytes)| Ok(((*name).to_owned(), Bitmap::from_png(bytes)?)))
        .collect()
}

fn load_key_image_directory(directory: &Path) -> Result<HashMap<String, Bitmap>> {
    let mut images = HashMap::new();
    if !directory.is_dir() {
        return Ok(images);
    }
    for entry in fs::read_dir(directory)
        .with_context(|| format!("读取按键图层目录失败：{}", directory.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("png") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        let bytes =
            fs::read(&path).with_context(|| format!("读取按键图层失败：{}", path.display()))?;
        images.insert(name.to_owned(), Bitmap::from_png(&bytes)?);
    }
    Ok(images)
}

fn canonical_gamepad_candidates(asset: &str) -> Option<&'static [&'static str]> {
    match asset {
        "DPadUp" => Some(&["DpadUp", "DPadUp"]),
        "DPadDown" => Some(&["DpadDown", "DPadDown"]),
        "DPadLeft" => Some(&["DpadLeft", "DPadLeft"]),
        "DPadRight" => Some(&["DpadRight", "DPadRight"]),
        "LeftTrigger" => Some(&["LeftShoulder", "LeftTrigger"]),
        "LeftTrigger2" => Some(&["LeftTrigger", "LeftTrigger2"]),
        "RightTrigger" => Some(&["RightShoulder", "RightTrigger"]),
        "RightTrigger2" => Some(&["RightTrigger", "RightTrigger2"]),
        _ => None,
    }
}

fn key_asset_alias(asset: &str) -> Option<&'static str> {
    match asset {
        "AltGr" => Some("Alt"),
        "ControlLeft" | "ControlRight" => Some("Control"),
        "ShiftLeft" | "ShiftRight" => Some("Shift"),
        "MetaLeft" | "MetaRight" => Some("Meta"),
        "Function" | "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10"
        | "F11" | "F12" => Some("Fn"),
        "Return" => Some("Enter"),
        "BackSlash" => Some("Backslash"),
        "Kp0" => Some("Num0"),
        "Kp1" => Some("Num1"),
        "Kp2" => Some("Num2"),
        "Kp3" => Some("Num3"),
        "Kp4" => Some("Num4"),
        "Kp5" => Some("Num5"),
        "Kp6" => Some("Num6"),
        "Kp7" => Some("Num7"),
        "Kp8" => Some("Num8"),
        "Kp9" => Some("Num9"),
        "KpReturn" => Some("Return"),
        "KpDelete" => Some("Dot"),
        "KpMinus" => Some("Minus"),
        "KpPlus" => Some("Equal"),
        "KpDivide" => Some("Slash"),
        _ => None,
    }
}
struct SceneBundle {
    model: Model,
    rig: Rig,
    textures: Vec<Bitmap>,
    canvas: Vec2,
}

impl SceneBundle {
    fn new(data: &[u8]) -> Result<Self> {
        let InpModel { model, rig, canvas } = load_inp(data)?;
        let textures = model
            .textures
            .iter()
            .map(|texture| Bitmap::from_inp_texture(&texture.data))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            model,
            rig,
            textures,
            canvas,
        })
    }
}

struct Backgrounds {
    images: [Bitmap; 3],
}

impl Backgrounds {
    fn new() -> Result<Self> {
        Ok(Self {
            images: [
                Bitmap::from_png(include_bytes!("../assets/backgrounds/standard.png"))?,
                Bitmap::from_png(include_bytes!("../assets/backgrounds/keyboard.png"))?,
                Bitmap::from_png(include_bytes!("../assets/backgrounds/gamepad.png"))?,
            ],
        })
    }
}

struct Canvas {
    width: u32,
    height: u32,
    premultiplied: Vec<f32>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            premultiplied: Vec::new(),
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;
        self.premultiplied = vec![0.0; width as usize * height as usize * 4];
    }

    fn clear(&mut self) {
        self.premultiplied.fill(0.0);
    }

    fn blend_premultiplied(&mut self, x: u32, y: u32, color: [f32; 4], opacity: f32, mask: f32) {
        if x >= self.width || y >= self.height || color[3] <= 0.0 || opacity <= 0.0 {
            return;
        }
        let scale = opacity * mask;
        let alpha = (color[3] * scale).clamp(0.0, 1.0);
        if alpha <= f32::EPSILON {
            return;
        }
        let inverse = 1.0 - alpha;
        let index = ((y * self.width + x) * 4) as usize;
        let pixel = &mut self.premultiplied[index..index + 4];
        pixel[0] = color[0] * scale + pixel[0] * inverse;
        pixel[1] = color[1] * scale + pixel[1] * inverse;
        pixel[2] = color[2] * scale + pixel[2] * inverse;
        pixel[3] = alpha + pixel[3] * inverse;
    }

    fn draw_bitmap(&mut self, bitmap: &Bitmap) {
        if bitmap.width == 0 || bitmap.height == 0 {
            return;
        }
        for y in 0..self.height {
            let v = if self.height <= 1 {
                0.0
            } else {
                y as f32 / (self.height - 1) as f32
            };
            for x in 0..self.width {
                let u = if self.width <= 1 {
                    0.0
                } else {
                    x as f32 / (self.width - 1) as f32
                };
                let color = sample_bilinear(bitmap, u, v);
                self.blend_premultiplied(x, y, color, 1.0, 1.0);
            }
        }
    }

    fn draw_parts(&mut self, mut parts: Vec<PreparedPart>, textures: &[Bitmap]) {
        parts.sort_by(|a, b| {
            b.zsort
                .total_cmp(&a.zsort)
                .then_with(|| a.order.cmp(&b.order))
        });
        for part in parts {
            let Some(texture) = textures.get(part.texture_id) else {
                continue;
            };
            for triangle in &part.triangles {
                self.draw_triangle(
                    triangle,
                    texture,
                    part.tint,
                    part.opacity,
                    part.mask.as_ref().map(|mask| mask.as_slice()),
                );
            }
        }
    }

    fn draw_triangle(
        &mut self,
        triangle: &PreparedTriangle,
        texture: &Bitmap,
        tint: glam::Vec3,
        opacity: f32,
        mask: Option<&[f32]>,
    ) {
        let (a, b, c) = (triangle.a, triangle.b, triangle.c);
        let area = edge(a, b, c);
        if area.abs() <= 1e-6 {
            return;
        }
        let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as u32;
        let max_x = a.x.max(b.x).max(c.x).ceil().min(self.width as f32) as u32;
        let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as u32;
        let max_y = a.y.max(b.y).max(c.y).ceil().min(self.height as f32) as u32;
        if min_x >= max_x || min_y >= max_y {
            return;
        }

        for y in min_y..max_y {
            for x in min_x..max_x {
                let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = edge(b, c, point) / area;
                let w1 = edge(c, a, point) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let mask = mask
                    .and_then(|mask| mask.get((y * self.width + x) as usize))
                    .copied()
                    .unwrap_or(1.0);
                if mask <= 0.0 {
                    continue;
                }
                let uv = triangle.uv_a * w0 + triangle.uv_b * w1 + triangle.uv_c * w2;
                let sample = sample_bilinear(texture, uv.x, uv.y);
                let color = [
                    sample[0] * tint.x,
                    sample[1] * tint.y,
                    sample[2] * tint.z,
                    sample[3],
                ];
                self.blend_premultiplied(x, y, color, opacity, mask);
            }
        }
    }

    fn rasterize_mask(
        &self,
        triangles: &[PreparedTriangle],
        texture: &Bitmap,
        opacity: f32,
        target: &mut [f32],
    ) {
        for triangle in triangles {
            let (a, b, c) = (triangle.a, triangle.b, triangle.c);
            let area = edge(a, b, c);
            if area.abs() <= 1e-6 {
                continue;
            }
            let min_x = a.x.min(b.x).min(c.x).floor().max(0.0) as u32;
            let max_x = a.x.max(b.x).max(c.x).ceil().min(self.width as f32) as u32;
            let min_y = a.y.min(b.y).min(c.y).floor().max(0.0) as u32;
            let max_y = a.y.max(b.y).max(c.y).ceil().min(self.height as f32) as u32;
            for y in min_y..max_y {
                for x in min_x..max_x {
                    let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = edge(b, c, point) / area;
                    let w1 = edge(c, a, point) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let uv = triangle.uv_a * w0 + triangle.uv_b * w1 + triangle.uv_c * w2;
                    let alpha = sample_bilinear(texture, uv.x, uv.y)[3] * opacity;
                    let index = (y * self.width + x) as usize;
                    target[index] = target[index].max(alpha.clamp(0.0, 1.0));
                }
            }
        }
    }

    fn to_bgra(&self, opacity: f32, flip_vertical: bool) -> Vec<u8> {
        let opacity = opacity.clamp(0.0, 1.0);
        let width = self.width as usize;
        let height = self.height as usize;
        let mut out = vec![0u8; width * height * 4];
        let (source_pixels, remainder) = self.premultiplied.as_chunks::<4>();
        let (target_pixels, destination_remainder) = out.as_chunks_mut::<4>();
        debug_assert!(remainder.is_empty() && destination_remainder.is_empty());
        for (y, source_row) in source_pixels.chunks_exact(width).enumerate() {
            let target_y = if flip_vertical { height - 1 - y } else { y };
            let target_row = &mut target_pixels[target_y * width..(target_y + 1) * width];
            for (source, target) in source_row.iter().zip(target_row) {
                let alpha = source[3].clamp(0.0, 1.0);
                if alpha <= 1e-5 {
                    continue;
                }
                let inverse_alpha = 1.0 / alpha;
                target[0] = to_u8(source[2] * inverse_alpha);
                target[1] = to_u8(source[1] * inverse_alpha);
                target[2] = to_u8(source[0] * inverse_alpha);
                target[3] = to_u8(alpha * opacity);
            }
        }
        out
    }
}

pub struct CatRenderer {
    scenes: [SceneBundle; 3],
    backgrounds: Backgrounds,
    keyboard_keys: KeyImageBank,
    gamepad_keys: KeyImageBank,
    custom_scene: Option<SceneBundle>,
    custom_background: Bitmap,
    custom_keys: KeyImageBank,
    custom_path: Option<PathBuf>,
    canvas: Canvas,
}

impl CatRenderer {
    pub fn new() -> Result<Self> {
        Ok(Self {
            scenes: [
                SceneBundle::new(include_bytes!("../assets/models/standard.inp"))?,
                SceneBundle::new(include_bytes!("../assets/models/keyboard.inp"))?,
                SceneBundle::new(include_bytes!("../assets/models/gamepad.inp"))?,
            ],
            backgrounds: Backgrounds::new()?,
            keyboard_keys: KeyImageBank::from_embedded(
                key_images::LEFT,
                key_images::KEYBOARD_RIGHT,
            )?,
            gamepad_keys: KeyImageBank::from_embedded(
                key_images::GAMEPAD_LEFT,
                key_images::GAMEPAD_RIGHT,
            )?,
            custom_scene: None,
            custom_background: Bitmap::transparent(),
            custom_keys: KeyImageBank::empty(),
            custom_path: None,
            canvas: Canvas::new(),
        })
    }

    pub fn set_custom_model(&mut self, model_path: Option<&Path>) -> Result<()> {
        if self.custom_path.as_deref() == model_path {
            return Ok(());
        }
        let Some(model_path) = model_path.filter(|path| path.exists()) else {
            self.custom_scene = None;
            self.custom_background = Bitmap::transparent();
            self.custom_keys = KeyImageBank::empty();
            self.custom_path = None;
            return Ok(());
        };
        let data = fs::read(model_path)
            .with_context(|| format!("读取自定义模型失败：{}", model_path.display()))?;
        let scene = SceneBundle::new(&data)?;
        let root = model_path.parent().unwrap_or_else(|| Path::new("."));
        let background_path = model_path.with_file_name("custom-background.png");
        let background = if background_path.exists() {
            Bitmap::from_png(&fs::read(&background_path)?)?
        } else {
            Bitmap::transparent()
        };
        let key_images = match KeyImageBank::from_directory(&root.join("key-images")) {
            Ok(images) => images,
            Err(error) => {
                eprintln!("加载自定义模型按键图层失败: {error:#}");
                KeyImageBank::empty()
            }
        };
        self.custom_scene = Some(scene);
        self.custom_background = background;
        self.custom_keys = key_images;
        self.custom_path = Some(model_path.to_path_buf());
        Ok(())
    }

    pub fn render(
        &mut self,
        width: u32,
        height: u32,
        elapsed: f32,
        dt: f32,
        state: &VisualState,
        overlays: &[KeyOverlay],
    ) -> Result<Vec<u8>> {
        self.render_internal(width, height, elapsed, dt, state, overlays, false)
    }

    pub fn render_icon(&mut self, width: u32, height: u32, state: &VisualState) -> Result<Vec<u8>> {
        self.render_internal(width, height, 0.0, 0.0, state, &[], true)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_internal(
        &mut self,
        width: u32,
        height: u32,
        elapsed: f32,
        dt: f32,
        state: &VisualState,
        overlays: &[KeyOverlay],
        icon_only: bool,
    ) -> Result<Vec<u8>> {
        self.canvas.resize(width, height);
        self.canvas.clear();

        let overrides = parameter_overrides(state, elapsed);
        let (bundle, background, split_background, key_images) = match state.scene {
            SceneKind::Custom => match self.custom_scene.as_mut() {
                Some(custom) => (custom, &self.custom_background, true, &self.custom_keys),
                None => {
                    let index = SceneKind::Standard.builtin_index().unwrap_or_default();
                    (
                        &mut self.scenes[index],
                        &self.backgrounds.images[index],
                        true,
                        &self.keyboard_keys,
                    )
                }
            },
            SceneKind::Gamepad => (
                &mut self.scenes[2],
                &self.backgrounds.images[2],
                false,
                &self.gamepad_keys,
            ),
            scene => {
                let index = scene.builtin_index().unwrap_or_default();
                (
                    &mut self.scenes[index],
                    &self.backgrounds.images[index],
                    scene == SceneKind::Standard,
                    &self.keyboard_keys,
                )
            }
        };
        let evaluation = bundle.rig.evaluate(&overrides);

        let puppet = &mut bundle.model.puppet;
        puppet.begin_frame();
        puppet.end_frame(dt.max(0.0));

        let collector = Collector::new(
            width,
            height,
            bundle.canvas,
            &bundle.textures,
            &evaluation,
            &bundle.rig,
            icon_only,
        );
        collector.draw(&bundle.model.puppet);
        let (background_parts, foreground_parts) = collector.finish();

        if icon_only {
            let mut parts = background_parts;
            parts.extend(foreground_parts);
            self.canvas.draw_parts(parts, &bundle.textures);
        } else if split_background {
            self.canvas.draw_parts(background_parts, &bundle.textures);
            self.canvas.draw_bitmap(background);
            self.canvas.draw_parts(foreground_parts, &bundle.textures);
        } else {
            self.canvas.draw_bitmap(background);
            let mut parts = background_parts;
            parts.extend(foreground_parts);
            self.canvas.draw_parts(parts, &bundle.textures);
        }

        if !icon_only {
            for overlay in overlays {
                if state.scene == SceneKind::Standard && overlay.side == KeySide::Right {
                    continue;
                }
                if let Some(bitmap) = key_images.get(overlay) {
                    self.canvas.draw_bitmap(bitmap);
                }
            }
        }
        Ok(self.canvas.to_bgra(state.opacity, state.flip_vertical))
    }
}
fn parameter_overrides(state: &VisualState, elapsed: f32) -> HashMap<String, Vec2> {
    let mut values = HashMap::new();
    let cycle = elapsed.rem_euclid(4.8);
    let blink = if (0.02..0.12).contains(&cycle) || (4.48..4.58).contains(&cycle) {
        0.0
    } else {
        1.0
    };
    values.insert("挥手".to_owned(), Vec2::new(state.wave * 30.0, 0.0));
    values.insert("左眼 开闭".to_owned(), Vec2::new(blink, 0.0));
    values.insert("右眼".to_owned(), Vec2::new(blink, 0.0));

    match state.scene {
        SceneKind::Standard => {
            values.insert("鼠标X".to_owned(), Vec2::new(state.pointer.x * 30.0, 0.0));
            values.insert("鼠标Y".to_owned(), Vec2::new(state.pointer.y * 30.0, 0.0));
            values.insert("鼠标左键按下".to_owned(), Vec2::new(state.left_paw, 0.0));
            values.insert("鼠标右键按下".to_owned(), Vec2::new(state.right_paw, 0.0));
            values.insert(
                "键盘按下".to_owned(),
                Vec2::new(state.left_paw.max(state.right_paw), 0.0),
            );
            values.insert(
                "角度".to_owned(),
                Vec2::new(state.pointer.x * 30.0, state.pointer.y * 30.0),
            );
        }
        SceneKind::Keyboard => {
            values.insert("左手按下".to_owned(), Vec2::new(state.left_paw, 0.0));
            values.insert("右手按下".to_owned(), Vec2::new(state.right_paw, 0.0));
            values.insert(
                "角度".to_owned(),
                Vec2::new((state.right_paw - state.left_paw) * 12.0, 0.0),
            );
        }
        SceneKind::Custom => {
            values.insert("鼠标X".to_owned(), Vec2::new(state.pointer.x * 30.0, 0.0));
            values.insert("鼠标Y".to_owned(), Vec2::new(state.pointer.y * 30.0, 0.0));
            values.insert("鼠标左键按下".to_owned(), Vec2::new(state.left_paw, 0.0));
            values.insert("鼠标右键按下".to_owned(), Vec2::new(state.right_paw, 0.0));
            values.insert("左手按下".to_owned(), Vec2::new(state.left_paw, 0.0));
            values.insert("右手按下".to_owned(), Vec2::new(state.right_paw, 0.0));
            values.insert(
                "左摇杆X".to_owned(),
                Vec2::new(state.left_stick.x * 30.0, 0.0),
            );
            values.insert(
                "左摇杆Y".to_owned(),
                Vec2::new(state.left_stick.y * 30.0, 0.0),
            );
            values.insert(
                "右摇杆X".to_owned(),
                Vec2::new(state.right_stick.x * 30.0, 0.0),
            );
            values.insert(
                "右摇杆Y".to_owned(),
                Vec2::new(state.right_stick.y * 30.0, 0.0),
            );
            values.insert(
                "角度".to_owned(),
                Vec2::new(state.left_stick.x * 30.0, state.left_stick.y * 30.0),
            );
        }
        SceneKind::Gamepad => {
            values.insert("左手按下".to_owned(), Vec2::new(state.left_paw, 0.0));
            values.insert("右手按下".to_owned(), Vec2::new(state.right_paw, 0.0));
            values.insert(
                "左摇杆X".to_owned(),
                Vec2::new(state.left_stick.x * 30.0, 0.0),
            );
            values.insert(
                "左摇杆Y".to_owned(),
                Vec2::new(state.left_stick.y * 30.0, 0.0),
            );
            values.insert(
                "右摇杆X".to_owned(),
                Vec2::new(state.right_stick.x * 30.0, 0.0),
            );
            values.insert(
                "右摇杆Y".to_owned(),
                Vec2::new(state.right_stick.y * 30.0, 0.0),
            );
            let left_active = state.left_stick.length() > 0.12 || state.left_paw > 0.05;
            let right_active = state.right_stick.length() > 0.12 || state.right_paw > 0.05;
            values.insert(
                "左摇杆点亮".to_owned(),
                Vec2::new(left_active as u8 as f32, 0.0),
            );
            values.insert(
                "右摇杆点亮".to_owned(),
                Vec2::new(right_active as u8 as f32, 0.0),
            );
            values.insert(
                "显示摇杆左手".to_owned(),
                Vec2::new(left_active as u8 as f32, 0.0),
            );
            values.insert(
                "显示摇杆右手".to_owned(),
                Vec2::new(right_active as u8 as f32, 0.0),
            );
            values.insert(
                "角度".to_owned(),
                Vec2::new(state.left_stick.x * 30.0, state.left_stick.y * 30.0),
            );
        }
    }
    values
}

struct PreparedTriangle {
    a: Vec2,
    b: Vec2,
    c: Vec2,
    uv_a: Vec2,
    uv_b: Vec2,
    uv_c: Vec2,
}

struct PreparedPart {
    texture_id: usize,
    zsort: f32,
    order: usize,
    opacity: f32,
    tint: glam::Vec3,
    triangles: Vec<PreparedTriangle>,
    mask: Option<Arc<Vec<f32>>>,
}

struct Collector<'a> {
    width: u32,
    height: u32,
    canvas: Vec2,
    textures: &'a [Bitmap],
    evaluation: &'a Evaluation,
    rig: &'a Rig,
    parts: RefCell<Vec<PreparedPart>>,
    background_parts: RefCell<Vec<PreparedPart>>,
    mask_accum: RefCell<Vec<f32>>,
    mask_source: RefCell<Vec<f32>>,
    mask_mode: Cell<u8>,
    source_dirty: Cell<bool>,
    masked: Cell<bool>,
    order: Cell<usize>,
    icon_only: bool,
}

impl<'a> Collector<'a> {
    fn new(
        width: u32,
        height: u32,
        canvas: Vec2,
        textures: &'a [Bitmap],
        evaluation: &'a Evaluation,
        rig: &'a Rig,
        icon_only: bool,
    ) -> Self {
        Self {
            width,
            height,
            canvas,
            textures,
            evaluation,
            rig,
            parts: RefCell::new(Vec::new()),
            background_parts: RefCell::new(Vec::new()),
            mask_accum: RefCell::new(Vec::new()),
            mask_source: RefCell::new(Vec::new()),
            mask_mode: Cell::new(0),
            source_dirty: Cell::new(false),
            masked: Cell::new(false),
            order: Cell::new(0),
            icon_only,
        }
    }

    fn finish(self) -> (Vec<PreparedPart>, Vec<PreparedPart>) {
        (self.background_parts.into_inner(), self.parts.into_inner())
    }

    fn commit_mask(&self) {
        if !self.source_dirty.replace(false) {
            return;
        }
        let source = self.mask_source.borrow();
        let mut accum = self.mask_accum.borrow_mut();
        for (target, source) in accum.iter_mut().zip(source.iter()) {
            if self.mask_mode.get() == 1 {
                *target *= 1.0 - source;
            } else {
                *target = target.max(*source);
            }
        }
    }

    fn prepare(
        &self,
        components: &TexturedMeshComponents<'_>,
        texture_id: usize,
    ) -> Vec<PreparedTriangle> {
        let scale = (self.width as f32 / self.canvas.x).min(self.height as f32 / self.canvas.y);
        let center = Vec2::new(self.width as f32 / 2.0, self.height as f32 / 2.0);
        let deform = self.evaluation.deform_for(texture_id);
        let transformed = components
            .mesh
            .vertices
            .iter()
            .enumerate()
            .map(|(index, vertex)| {
                let offset = deform
                    .and_then(|deform| deform.get(index))
                    .copied()
                    .unwrap_or(Vec2::ZERO);
                center + transform_vertex(components.transform, *vertex + offset) * scale
            })
            .collect::<Vec<_>>();

        let mut triangles = Vec::with_capacity(components.mesh.indices.len() / 3);
        for index in components.mesh.indices.as_chunks::<3>().0 {
            let (Some(&a), Some(&b), Some(&c)) = (
                transformed.get(index[0] as usize),
                transformed.get(index[1] as usize),
                transformed.get(index[2] as usize),
            ) else {
                continue;
            };
            let (Some(&uv_a), Some(&uv_b), Some(&uv_c)) = (
                components.mesh.uvs.get(index[0] as usize),
                components.mesh.uvs.get(index[1] as usize),
                components.mesh.uvs.get(index[2] as usize),
            ) else {
                continue;
            };
            triangles.push(PreparedTriangle {
                a,
                b,
                c,
                uv_a,
                uv_b,
                uv_c,
            });
        }
        triangles
    }

    fn effective_opacity(&self, texture_id: usize, base: f32) -> f32 {
        self.evaluation
            .opacity
            .get(texture_id)
            .and_then(|opacity| *opacity)
            .unwrap_or(base)
            .clamp(0.0, 1.0)
    }
}

impl InoxRenderer for Collector<'_> {
    fn on_begin_masks(&self, masks: &Masks) {
        let initial = if !self.icon_only && masks.has_masks() {
            0.0
        } else {
            1.0
        };
        self.mask_accum
            .borrow_mut()
            .resize((self.width * self.height) as usize, initial);
        self.mask_accum.borrow_mut().fill(initial);
        self.mask_source
            .borrow_mut()
            .resize((self.width * self.height) as usize, 0.0);
        self.masked.set(false);
        self.source_dirty.set(false);
    }

    fn on_begin_mask(&self, mask: &Mask) {
        self.commit_mask();
        self.mask_source.borrow_mut().fill(0.0);
        self.mask_mode.set(match mask.mode {
            MaskMode::Mask => 0,
            MaskMode::Dodge => 1,
        });
        self.source_dirty.set(false);
    }

    fn on_begin_masked_content(&self) {
        self.commit_mask();
        self.masked.set(true);
    }

    fn on_end_mask(&self) {
        self.masked.set(false);
    }

    fn draw_textured_mesh_content(
        &self,
        as_mask: bool,
        components: &TexturedMeshComponents<'_>,
        _render_ctx: &TexturedMeshRenderCtx,
        _id: InoxNodeUuid,
    ) {
        let texture_id = components.texture.tex_albedo.raw();
        if self.icon_only && as_mask {
            return;
        }
        if self.icon_only
            && self.rig.part(texture_id).is_some_and(|part| {
                (part.name.starts_with("ArtMesh")
                    && !matches!(part.name.as_str(), "ArtMesh21" | "ArtMesh22"))
                    || matches!(
                        part.name.as_str(),
                        "bg" | "table" | "table2" | "mouse" | "mouse_left" | "mouse_right"
                    )
            })
        {
            return;
        }
        let Some(texture) = self.textures.get(texture_id) else {
            return;
        };
        let triangles = self.prepare(components, texture_id);
        let opacity = if as_mask && self.mask_mode.get() == 1 {
            // MINT keeps an invisible table mesh solely as a DodgeMask source.
            // Its artwork opacity must not weaken the geometric table clipping.
            1.0
        } else {
            self.effective_opacity(texture_id, components.drawable.blending.opacity)
        };

        if as_mask {
            let mut source = self.mask_source.borrow_mut();
            let canvas = Canvas {
                width: self.width,
                height: self.height,
                premultiplied: Vec::new(),
            };
            canvas.rasterize_mask(&triangles, texture, opacity, &mut source);
            self.source_dirty.set(true);
            return;
        }

        let mask = self
            .masked
            .get()
            .then(|| Arc::new(self.mask_accum.borrow().clone()));
        let base_zsort = self.rig.part(texture_id).map_or(0.0, |part| part.zsort);
        let z_offset = self
            .evaluation
            .z_offset
            .get(texture_id)
            .copied()
            .unwrap_or_default();
        let order = self.order.get();
        self.order.set(order + 1);
        let before_background = self
            .rig
            .part(texture_id)
            .is_some_and(|part| part.name == "table2" || part.name == "bg");
        let part = PreparedPart {
            texture_id,
            zsort: base_zsort + z_offset,
            order,
            opacity,
            tint: components.drawable.blending.tint,
            triangles,
            mask,
        };
        if before_background {
            self.background_parts.borrow_mut().push(part);
        } else {
            self.parts.borrow_mut().push(part);
        }
    }

    fn begin_composite_content(
        &self,
        _as_mask: bool,
        _components: &CompositeComponents<'_>,
        _render_ctx: &CompositeRenderCtx,
        _id: InoxNodeUuid,
    ) {
    }

    fn finish_composite_content(
        &self,
        _as_mask: bool,
        _components: &CompositeComponents<'_>,
        _render_ctx: &CompositeRenderCtx,
        _id: InoxNodeUuid,
    ) {
    }
}

fn transform_vertex(transform: &Mat4, vertex: Vec2) -> Vec2 {
    let transformed = *transform * vertex.extend(0.0).extend(1.0);
    Vec2::new(transformed.x, transformed.y)
}

fn edge(a: Vec2, b: Vec2, point: Vec2) -> f32 {
    (point.x - a.x) * (b.y - a.y) - (point.y - a.y) * (b.x - a.x)
}

fn sample_bilinear(bitmap: &Bitmap, u: f32, v: f32) -> [f32; 4] {
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let x = u * bitmap.width.saturating_sub(1) as f32;
    let y = v * bitmap.height.saturating_sub(1) as f32;
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(bitmap.width.saturating_sub(1));
    let y1 = (y0 + 1).min(bitmap.height.saturating_sub(1));
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let top = lerp4(texel(bitmap, x0, y0), texel(bitmap, x1, y0), tx);
    let bottom = lerp4(texel(bitmap, x0, y1), texel(bitmap, x1, y1), tx);
    lerp4(top, bottom, ty)
}

fn texel(bitmap: &Bitmap, x: u32, y: u32) -> [f32; 4] {
    let index = ((y * bitmap.width + x) * 4) as usize;
    let pixel = &bitmap.rgba[index..index + 4];
    [
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
        pixel[3] as f32 / 255.0,
    ]
}

fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn premultiply(rgba: &mut [u8]) {
    let (pixels, remainder) = rgba.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixels {
        let alpha = pixel[3] as u32;
        for channel in &mut pixel[..3] {
            *channel = ((*channel as u32 * alpha + 127) / 255) as u8;
        }
    }
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visual(scene: SceneKind) -> VisualState {
        VisualState {
            scene,
            left_paw: 0.0,
            right_paw: 0.0,
            wave: 0.0,
            flip_vertical: false,
            pointer: Vec2::ZERO,
            left_stick: Vec2::ZERO,
            right_stick: Vec2::ZERO,
            opacity: 1.0,
        }
    }

    #[test]
    fn all_original_scenes_render() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        for scene in [SceneKind::Standard, SceneKind::Keyboard, SceneKind::Gamepad] {
            let frame = renderer
                .render(612, 354, 0.0, 0.0, &visual(scene), &[])
                .expect("frame");
            assert!(
                frame.chunks_exact(4).any(|pixel| pixel[3] != 0),
                "{scene:?} should render visible pixels"
            );
        }
    }

    #[test]
    fn manual_model_choice_overrides_input_scene() {
        assert_eq!(
            SceneKind::from_choice(ModelChoice::Standard, InputKind::Gamepad),
            SceneKind::Standard
        );
        assert_eq!(
            SceneKind::from_choice(ModelChoice::Keyboard, InputKind::Pointer),
            SceneKind::Keyboard
        );
        assert_eq!(
            SceneKind::from_choice(ModelChoice::Auto, InputKind::Gamepad),
            SceneKind::Gamepad
        );
    }

    #[test]
    fn custom_inp_models_can_be_loaded_and_rendered() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-custom-render-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("key-images").join("left")).unwrap();
        let path = root.join("custom.inp");
        std::fs::write(&path, include_bytes!("../assets/models/standard.inp")).unwrap();
        std::fs::write(
            root.join("key-images").join("left").join("KeyA.png"),
            include_bytes!("../assets/key-images/left/KeyA.png"),
        )
        .unwrap();
        let mut renderer = CatRenderer::new().expect("renderer");
        renderer
            .set_custom_model(Some(&path))
            .expect("custom model should load");
        let frame = renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Custom), &[])
            .expect("custom frame");
        assert!(frame.chunks_exact(4).any(|pixel| pixel[3] != 0));
        let with_key = renderer
            .render(
                306,
                177,
                0.0,
                0.0,
                &visual(SceneKind::Custom),
                &[KeyOverlay {
                    asset: "KeyA",
                    side: KeySide::Left,
                }],
            )
            .expect("custom key overlay frame");
        assert!(
            frame
                .iter()
                .zip(&with_key)
                .any(|(without, with)| without != with),
            "custom model key artwork should load from key-images"
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn vertical_flip_reverses_the_finished_frame() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        let upright = renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Keyboard), &[])
            .expect("upright frame");
        let mut flipped_state = visual(SceneKind::Keyboard);
        flipped_state.flip_vertical = true;
        let flipped = renderer
            .render(306, 177, 0.0, 0.0, &flipped_state, &[])
            .expect("flipped frame");
        let row_bytes = 306 * 4;
        for y in 0..177 {
            let source = &upright[y * row_bytes..(y + 1) * row_bytes];
            let target_y = 176 - y;
            let target = &flipped[target_y * row_bytes..(target_y + 1) * row_bytes];
            assert_eq!(source, target, "row {y} should move to row {target_y}");
        }
    }

    #[test]
    fn pressed_key_artwork_is_drawn_above_the_model() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        let idle = renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Keyboard), &[])
            .expect("idle frame");
        let overlay = KeyOverlay {
            asset: "KeyA",
            side: KeySide::Left,
        };
        let pressed = renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Keyboard), &[overlay])
            .expect("key overlay frame");
        let diff = idle
            .iter()
            .zip(&pressed)
            .filter(|(left, right)| left != right)
            .count();
        assert!(diff > 0, "a held key should draw its artwork");
    }

    #[test]
    fn input_parameters_change_the_rendered_pixels() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        let idle = renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Keyboard), &[])
            .expect("idle frame");
        let mut pressed = visual(SceneKind::Keyboard);
        pressed.left_paw = 1.0;
        pressed.right_paw = 0.8;
        let active = renderer
            .render(306, 177, 0.0, 0.0, &pressed, &[])
            .expect("active frame");
        let diff = idle
            .iter()
            .zip(&active)
            .filter(|(left, right)| left != right)
            .count();
        assert!(diff > 0, "input parameters should change the cat");
    }
}
