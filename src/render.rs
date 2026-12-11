use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::cache_policy::{AdaptiveCacheController, ResourceBudget};

use crate::safe_io;
use anyhow::{Context, Result};
use glam::{Mat4, Vec2};
use inox2d::model::Model;
use inox2d::node::InoxNodeUuid;
use inox2d::node::components::{Mask, MaskMode, Masks};
use inox2d::node::drawables::{CompositeComponents, TexturedMeshComponents};
use inox2d::render::{CompositeRenderCtx, InoxRenderer, InoxRendererExt, TexturedMeshRenderCtx};
use rayon::prelude::*;

use crate::config::ModelChoice;
use crate::key_images;
use crate::model::{InpModel, load_inp};
use crate::rig::{Evaluation, Rig};
use crate::shared::{InputKind, KeyOverlay, KeySide};

const MAX_KEY_IMAGES: usize = 256;
const MAX_KEY_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_KEY_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_MODEL_TEXTURES: usize = 256;
const MAX_MODEL_TEXTURE_PIXELS: u64 = 16 * 1024 * 1024;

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
            InputKind::Keyboard => Self::Standard,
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
}

#[derive(Clone, Copy)]
pub struct VisualState {
    pub scene: SceneKind,
    pub left_paw: f32,
    pub right_paw: f32,
    pub keyboard_left: f32,
    pub keyboard_right: f32,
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
    bounds: (u32, u32, u32, u32),
    opaque: bool,
}

impl Bitmap {
    fn decode(bytes: &[u8]) -> Result<Self> {
        let image = safe_io::decode_png_limited(bytes, "PNG 资源")?;
        let width = image.width();
        let height = image.height();
        let rgba = image.into_raw();
        let bounds = alpha_bounds(width, height, &rgba);
        let (left, top, bounds_width, bounds_height) = bounds;
        let mut cropped = Vec::with_capacity(bounds_width as usize * bounds_height as usize * 4);
        for y in top..top + bounds_height {
            let start = ((y * width + left) * 4) as usize;
            let end = start + bounds_width as usize * 4;
            cropped.extend_from_slice(&rgba[start..end]);
        }
        let opaque = !cropped.is_empty()
            && cropped
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == u8::MAX);
        Ok(Self {
            width,
            height,
            rgba: cropped,
            bounds,
            opaque,
        })
    }

    fn from_png(bytes: &[u8]) -> Result<Self> {
        let mut bitmap = Self::decode(bytes)?;
        premultiply(&mut bitmap.rgba);
        Ok(bitmap)
    }

    fn transparent() -> Self {
        Self {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
            bounds: (0, 0, 0, 0),
            opaque: false,
        }
    }
}

struct Texture {
    width: u32,
    height: u32,
    rgba: Vec<[f32; 4]>,
}

impl Texture {
    fn from_inp_texture(bytes: &[u8]) -> Result<Self> {
        let image = safe_io::decode_png_limited(bytes, "PNG 纹理")?;
        let width = image.width();
        let height = image.height();
        let rgba = image
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| {
                [
                    pixel[0] as f32 / 255.0,
                    pixel[1] as f32 / 255.0,
                    pixel[2] as f32 / 255.0,
                    pixel[3] as f32 / 255.0,
                ]
            })
            .collect();
        Ok(Self {
            width,
            height,
            rgba,
        })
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
    let mut total_bytes = 0u64;
    let mut total_pixels = 0u64;
    for entry in fs::read_dir(directory)
        .with_context(|| format!("读取按键图层目录失败：{}", directory.display()))?
    {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("png") {
            continue;
        }
        if images.len() >= MAX_KEY_IMAGES {
            anyhow::bail!("按键图层数量超过上限（最大 {MAX_KEY_IMAGES} 个）");
        }
        let Some(name) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        let bytes = safe_io::read_limited(&path, safe_io::MAX_PNG_BYTES, "按键图层")?;
        total_bytes = total_bytes.saturating_add(bytes.len() as u64);
        if total_bytes > MAX_KEY_IMAGE_BYTES {
            anyhow::bail!("按键图层总大小超过上限（最大 64 MiB）");
        }
        let bitmap = Bitmap::from_png(&bytes)?;
        total_pixels =
            total_pixels.saturating_add(u64::from(bitmap.width) * u64::from(bitmap.height));
        if total_pixels > MAX_KEY_IMAGE_PIXELS {
            anyhow::bail!("按键图层像素总量超过上限（最大 1600 万像素）");
        }
        images.insert(name.to_owned(), bitmap);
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
    textures: Vec<Texture>,
    canvas: Vec2,
}

impl SceneBundle {
    fn new(data: &[u8]) -> Result<Self> {
        let InpModel {
            mut model,
            rig,
            canvas,
        } = load_inp(data)?;
        if model.textures.len() > MAX_MODEL_TEXTURES {
            anyhow::bail!("模型纹理数量超过上限（最大 {MAX_MODEL_TEXTURES} 个）");
        }
        let mut texture_pixels = 0u64;
        let textures = model
            .textures
            .iter()
            .map(|texture| {
                let decoded = Texture::from_inp_texture(&texture.data)?;
                texture_pixels = texture_pixels
                    .saturating_add(u64::from(decoded.width) * u64::from(decoded.height));
                if texture_pixels > MAX_MODEL_TEXTURE_PIXELS {
                    anyhow::bail!("模型纹理像素总量超过上限（最大 1600 万像素）");
                }
                Ok(decoded)
            })
            .collect::<Result<Vec<_>>>()?;
        model.textures.clear();
        model.textures.shrink_to_fit();
        Ok(Self {
            model,
            rig,
            textures,
            canvas,
        })
    }
}

const DEFAULT_PART_CACHE_LIMIT_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_MASK_CACHE_LIMIT_BYTES: usize = 4 * 1024 * 1024;

struct MaskSnapshotCache {
    width: u32,
    height: u32,
    bytes: usize,
    limit_bytes: usize,
    entries: Vec<(u64, Arc<MaskSnapshot>)>,
}

impl Default for MaskSnapshotCache {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            bytes: 0,
            limit_bytes: DEFAULT_MASK_CACHE_LIMIT_BYTES,
            entries: Vec::new(),
        }
    }
}

impl MaskSnapshotCache {
    fn set_limit(&mut self, limit_bytes: usize) {
        self.limit_bytes = limit_bytes;
        if self.bytes > limit_bytes {
            self.bytes = 0;
            self.entries.clear();
        }
    }

    fn prepare(&mut self, width: u32, height: u32) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.bytes = 0;
            self.entries.clear();
        }
    }

    fn get_or_insert(&mut self, hash: u64, pixels: &[f32]) -> Arc<MaskSnapshot> {
        if let Some(index) = self.entries.iter().position(|(key, _)| *key == hash) {
            let entry = self.entries.remove(index);
            let snapshot = Arc::clone(&entry.1);
            self.entries.push(entry);
            return snapshot;
        }
        let snapshot = Arc::new(MaskSnapshot {
            pixels: pixels.to_vec(),
            hash,
        });
        let bytes = snapshot.pixels.len() * size_of::<f32>();
        if bytes > self.limit_bytes {
            return snapshot;
        }
        while self.bytes.saturating_add(bytes) > self.limit_bytes && !self.entries.is_empty() {
            let (_, removed) = self.entries.remove(0);
            self.bytes = self
                .bytes
                .saturating_sub(removed.pixels.len() * size_of::<f32>());
        }
        self.bytes = self.bytes.saturating_add(bytes);
        self.entries.push((hash, Arc::clone(&snapshot)));
        snapshot
    }
}

struct PartCache {
    width: u32,
    height: u32,
    bytes: usize,
    limit_bytes: usize,
    entries: Vec<PartCacheEntry>,
}

impl Default for PartCache {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            bytes: 0,
            limit_bytes: DEFAULT_PART_CACHE_LIMIT_BYTES,
            entries: Vec::new(),
        }
    }
}

impl PartCache {
    fn set_limit(&mut self, limit_bytes: usize) {
        self.limit_bytes = limit_bytes;
        if self.bytes > limit_bytes {
            self.bytes = 0;
            self.entries.clear();
        }
    }

    fn prepare(&mut self, width: u32, height: u32) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.bytes = 0;
            self.entries.clear();
        }
    }

    fn entry_mut(&mut self, index: usize) -> &mut PartCacheEntry {
        if self.entries.len() <= index {
            self.entries.resize_with(index + 1, PartCacheEntry::default);
        }
        &mut self.entries[index]
    }
}

#[derive(Default)]
struct PartCacheEntry {
    key: Option<u64>,
    stable: bool,
    image: Option<CachedPartImage>,
}

struct CachedPartImage {
    key: u64,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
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

    fn draw_bitmap(&mut self, bitmap: &Bitmap) {
        self.draw_bitmap_opacity(bitmap, 1.0);
    }

    fn draw_bitmap_opacity(&mut self, bitmap: &Bitmap, opacity: f32) {
        let (left, top, width, height) = bitmap.bounds;
        if width == 0 || height == 0 || bitmap.width == 0 || bitmap.height == 0 {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        if opacity <= f32::EPSILON {
            return;
        }
        let canvas_width = self.width;
        let canvas_height = self.height;
        let scale_x = canvas_width as f32 / bitmap.width as f32;
        let scale_y = canvas_height as f32 / bitmap.height as f32;
        let dest_left = (left as f32 * scale_x).floor().max(0.0) as u32;
        let dest_top = (top as f32 * scale_y).floor().max(0.0) as u32;
        let dest_right = ((left + width) as f32 * scale_x)
            .ceil()
            .min(canvas_width as f32) as u32;
        let dest_bottom = ((top + height) as f32 * scale_y)
            .ceil()
            .min(canvas_height as f32) as u32;
        if dest_left >= dest_right || dest_top >= dest_bottom {
            return;
        }

        // The legacy artwork and backgrounds are authored at the native
        // 612x354 canvas size. Avoid four texel fetches plus bilerp when the
        // bitmap already maps 1:1 onto the destination canvas.
        if bitmap.width == canvas_width && bitmap.height == canvas_height {
            let source_width = width as usize;
            let (source_pixels, remainder) = bitmap.rgba.as_chunks::<4>();
            let (target_pixels, destination_remainder) = self.premultiplied.as_chunks_mut::<4>();
            debug_assert!(remainder.is_empty() && destination_remainder.is_empty());
            for y in dest_top..dest_bottom {
                let source_row = &source_pixels[(y - top) as usize * source_width..];
                let target_row = &mut target_pixels[y as usize * canvas_width as usize..];
                for x in dest_left..dest_right {
                    let source = source_row[(x - dest_left) as usize];
                    let alpha = (source[3] as f32 / 255.0) * opacity;
                    if alpha <= f32::EPSILON {
                        continue;
                    }
                    let target = &mut target_row[x as usize];
                    if alpha >= 1.0 - f32::EPSILON {
                        target.copy_from_slice(&[
                            source[0] as f32 / 255.0,
                            source[1] as f32 / 255.0,
                            source[2] as f32 / 255.0,
                            1.0,
                        ]);
                    } else {
                        let inverse = 1.0 - alpha;
                        target[0] = source[0] as f32 / 255.0 * opacity + target[0] * inverse;
                        target[1] = source[1] as f32 / 255.0 * opacity + target[1] * inverse;
                        target[2] = source[2] as f32 / 255.0 * opacity + target[2] * inverse;
                        target[3] = alpha + target[3] * inverse;
                    }
                }
            }
            return;
        }

        let u_denominator = canvas_width.saturating_sub(1).max(1) as f32;
        let v_denominator = canvas_height.saturating_sub(1).max(1) as f32;
        let shade_row = |target_row: &mut [f32], y: u32| {
            let v = y as f32 / v_denominator;
            for x in dest_left..dest_right {
                let u = x as f32 / u_denominator;
                let color = sample_bitmap_bilinear(bitmap, u, v);
                let alpha = (if bitmap.opaque { 1.0 } else { color[3] }).clamp(0.0, 1.0) * opacity;
                if alpha <= f32::EPSILON {
                    continue;
                }
                let index = x as usize * 4;
                let pixel = &mut target_row[index..index + 4];
                if bitmap.opaque && alpha >= 1.0 - f32::EPSILON {
                    pixel.copy_from_slice(&color);
                } else {
                    let inverse = 1.0 - alpha;
                    pixel[0] = color[0] * opacity + pixel[0] * inverse;
                    pixel[1] = color[1] * opacity + pixel[1] * inverse;
                    pixel[2] = color[2] * opacity + pixel[2] * inverse;
                    pixel[3] = alpha + pixel[3] * inverse;
                }
            }
        };
        let rows = dest_bottom - dest_top;
        let columns = dest_right - dest_left;
        let row_values = canvas_width as usize * 4;
        if u64::from(rows) * u64::from(columns) >= 16_384 {
            self.premultiplied
                .par_chunks_mut(row_values)
                .enumerate()
                .skip(dest_top as usize)
                .take(rows as usize)
                .for_each(|(y, row)| shade_row(row, y as u32));
        } else {
            for y in dest_top..dest_bottom {
                let start = y as usize * row_values;
                shade_row(&mut self.premultiplied[start..start + row_values], y);
            }
        }
    }
    #[cfg(test)]
    fn draw_parts(&mut self, parts: Vec<PreparedPart>, textures: &[Texture]) {
        let mut cache = PartCache::default();
        self.draw_parts_with_cache(parts, textures, &mut cache);
    }

    fn draw_parts_with_cache(
        &mut self,
        mut parts: Vec<PreparedPart>,
        textures: &[Texture],
        cache: &mut PartCache,
    ) {
        parts.sort_by(|a, b| {
            b.zsort
                .total_cmp(&a.zsort)
                .then_with(|| a.order.cmp(&b.order))
        });
        cache.prepare(self.width, self.height);
        for part in parts {
            if part.opacity <= f32::EPSILON {
                continue;
            }
            let Some(texture) = textures.get(part.texture_id) else {
                continue;
            };
            let key = prepared_part_key(&part, self.width, self.height);
            cache.entry_mut(part.order);
            if let Some(image) = cache.entries[part.order]
                .image
                .as_ref()
                .filter(|image| image.key == key)
            {
                self.draw_cached_part(image);
                cache.entries[part.order].key = Some(key);
                cache.entries[part.order].stable = true;
                continue;
            }

            let same_as_last = cache.entries[part.order].key == Some(key);
            let stable_last_frame = cache.entries[part.order].stable;
            if !same_as_last && let Some(old) = cache.entries[part.order].image.take() {
                cache.bytes = cache.bytes.saturating_sub(old.pixels.len());
            }
            cache.entries[part.order].key = Some(key);
            cache.entries[part.order].stable = same_as_last;

            if same_as_last && stable_last_frame {
                let old_bytes = cache.entries[part.order]
                    .image
                    .as_ref()
                    .map_or(0, |image| image.pixels.len());
                let required = prepared_part_bounds(&part, self.width, self.height)
                    .map_or(0, |bounds| {
                        (bounds.2 - bounds.0) as usize * (bounds.3 - bounds.1) as usize * 4
                    });
                let occupied = cache.bytes.saturating_sub(old_bytes);
                if required > 0 && occupied.saturating_add(required) <= cache.limit_bytes {
                    if let Some(image) = self.build_cached_part(&part, texture) {
                        cache.bytes = occupied.saturating_add(image.pixels.len());
                        cache.entries[part.order].image = Some(image);
                        let image = cache.entries[part.order].image.as_ref().unwrap();
                        self.draw_cached_part(image);
                        continue;
                    }
                } else {
                    cache.entries[part.order].stable = false;
                }
            }
            self.draw_part(
                &part.triangles,
                texture,
                part.tint,
                part.opacity,
                part.mask.as_ref().map(|mask| mask.pixels.as_slice()),
            );
        }
    }

    fn build_cached_part(&self, part: &PreparedPart, texture: &Texture) -> Option<CachedPartImage> {
        let (left, top, right, bottom) = prepared_part_bounds(part, self.width, self.height)?;
        let width = right - left;
        let height = bottom - top;
        let mut triangles = Vec::new();
        for triangle in &part.triangles {
            if let Some(translated) = triangle.translated(left, top) {
                triangles.push(translated);
            }
        }
        let mut local = Canvas {
            width,
            height,
            premultiplied: vec![0.0; width as usize * height as usize * 4],
        };
        let local_mask = part.mask.as_ref().map(|mask| {
            let source_width = self.width as usize;
            let row_width = width as usize;
            let mut cropped = Vec::with_capacity(row_width * height as usize);
            for y in top..bottom {
                let start = y as usize * source_width + left as usize;
                cropped.extend_from_slice(&mask.pixels[start..start + row_width]);
            }
            cropped
        });
        local.draw_part(
            &triangles,
            texture,
            part.tint,
            part.opacity,
            local_mask.as_deref(),
        );
        let pixels = local
            .premultiplied
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| {
                [
                    to_u8(pixel[0]),
                    to_u8(pixel[1]),
                    to_u8(pixel[2]),
                    to_u8(pixel[3]),
                ]
            })
            .collect();
        Some(CachedPartImage {
            key: prepared_part_key(part, self.width, self.height),
            left,
            top,
            width,
            height,
            pixels,
        })
    }

    fn draw_cached_part(&mut self, image: &CachedPartImage) {
        let canvas_width = self.width as usize;
        let row_values = canvas_width * 4;
        let source_width = image.width as usize;
        let source_row_values = source_width * 4;
        let left = image.left as usize;
        let top = image.top as usize;
        let rows = image.height as usize;
        let shade_row = |target_row: &mut [f32], source: &[u8]| {
            for x in 0..source_width {
                let source_index = x * 4;
                let alpha = source[source_index + 3];
                if alpha == 0 {
                    continue;
                }
                let target_index = (left + x) * 4;
                let pixel = &mut target_row[target_index..target_index + 4];
                if alpha == u8::MAX {
                    pixel.copy_from_slice(&[
                        source[source_index] as f32 / 255.0,
                        source[source_index + 1] as f32 / 255.0,
                        source[source_index + 2] as f32 / 255.0,
                        1.0,
                    ]);
                } else {
                    let alpha = alpha as f32 / 255.0;
                    let inverse = 1.0 - alpha;
                    pixel[0] = source[source_index] as f32 / 255.0 + pixel[0] * inverse;
                    pixel[1] = source[source_index + 1] as f32 / 255.0 + pixel[1] * inverse;
                    pixel[2] = source[source_index + 2] as f32 / 255.0 + pixel[2] * inverse;
                    pixel[3] = alpha + pixel[3] * inverse;
                }
            }
        };
        if rows.saturating_mul(source_width) >= 16_384 {
            self.premultiplied
                .par_chunks_mut(row_values)
                .enumerate()
                .skip(top)
                .take(rows)
                .for_each(|(y, row)| {
                    let source_y = y - top;
                    let source = &image.pixels
                        [source_y * source_row_values..(source_y + 1) * source_row_values];
                    shade_row(row, source);
                });
        } else {
            for y in top..top + rows {
                let source_y = y - top;
                let source =
                    &image.pixels[source_y * source_row_values..(source_y + 1) * source_row_values];
                let start = y * row_values;
                shade_row(&mut self.premultiplied[start..start + row_values], source);
            }
        }
    }

    fn draw_part(
        &mut self,
        triangles: &[PreparedTriangle],
        texture: &Texture,
        tint: glam::Vec3,
        opacity: f32,
        mask: Option<&[f32]>,
    ) {
        let Some(min_y) = triangles
            .iter()
            .map(|triangle| triangle.min_y)
            .min()
            .map(|value| value.min(self.height))
        else {
            return;
        };
        let max_y = triangles
            .iter()
            .map(|triangle| triangle.max_y)
            .max()
            .unwrap_or(min_y)
            .min(self.height);
        if min_y >= max_y {
            return;
        }

        let width = self.width;
        let row_values = width as usize * 4;
        let shade_row = |target_row: &mut [f32], y: u32| {
            let mask_row = mask.map(|mask| {
                let start = y as usize * width as usize;
                &mask[start..start + width as usize]
            });
            for triangle in triangles {
                if y < triangle.min_y || y >= triangle.max_y {
                    continue;
                }
                let max_x = triangle.max_x.min(width);
                if triangle.min_x >= max_x {
                    continue;
                }
                let point = Vec2::new(triangle.min_x as f32 + 0.5, y as f32 + 0.5);
                let mut w0 = edge(triangle.b, triangle.c, point) * triangle.inverse_area;
                let mut w1 = edge(triangle.c, triangle.a, point) * triangle.inverse_area;
                let mut uv = triangle.uv_c
                    + (triangle.uv_a - triangle.uv_c) * w0
                    + (triangle.uv_b - triangle.uv_c) * w1;
                for x in triangle.min_x..max_x {
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                        let mask = mask_row.map_or(1.0, |row| row[x as usize]);
                        if mask > 0.0 {
                            let sample = sample_bilinear(texture, uv.x, uv.y);
                            let color = [
                                sample[0] * tint.x,
                                sample[1] * tint.y,
                                sample[2] * tint.z,
                                sample[3],
                            ];
                            let scale = opacity * mask;
                            let alpha = (color[3] * scale).clamp(0.0, 1.0);
                            if alpha > f32::EPSILON {
                                let inverse = 1.0 - alpha;
                                let index = (x * 4) as usize;
                                let pixel = &mut target_row[index..index + 4];
                                pixel[0] = color[0] * scale + pixel[0] * inverse;
                                pixel[1] = color[1] * scale + pixel[1] * inverse;
                                pixel[2] = color[2] * scale + pixel[2] * inverse;
                                pixel[3] = alpha + pixel[3] * inverse;
                            }
                        }
                    }
                    w0 += triangle.w0_step;
                    w1 += triangle.w1_step;
                    uv += triangle.uv_step;
                }
            }
        };

        let rows = (max_y - min_y) as usize;
        if rows.saturating_mul(width as usize) >= 16_384 {
            self.premultiplied
                .par_chunks_mut(row_values)
                .enumerate()
                .skip(min_y as usize)
                .take(rows)
                .for_each(|(y, row)| shade_row(row, y as u32));
        } else {
            for y in min_y..max_y {
                let start = y as usize * row_values;
                shade_row(&mut self.premultiplied[start..start + row_values], y);
            }
        }
    }

    fn rasterize_mask(
        &self,
        triangles: &[PreparedTriangle],
        texture: &Texture,
        opacity: f32,
        target: &mut [f32],
    ) {
        let Some(min_y) = triangles
            .iter()
            .map(|triangle| triangle.min_y)
            .min()
            .map(|value| value.min(self.height))
        else {
            return;
        };
        let max_y = triangles
            .iter()
            .map(|triangle| triangle.max_y)
            .max()
            .unwrap_or(min_y)
            .min(self.height);
        if min_y >= max_y {
            return;
        }

        let width = self.width;
        let shade_row = |row: &mut [f32], y: u32| {
            for triangle in triangles {
                if y < triangle.min_y || y >= triangle.max_y {
                    continue;
                }
                let max_x = triangle.max_x.min(width);
                if triangle.min_x >= max_x {
                    continue;
                }
                let point = Vec2::new(triangle.min_x as f32 + 0.5, y as f32 + 0.5);
                let mut w0 = edge(triangle.b, triangle.c, point) * triangle.inverse_area;
                let mut w1 = edge(triangle.c, triangle.a, point) * triangle.inverse_area;
                let mut uv = triangle.uv_c
                    + (triangle.uv_a - triangle.uv_c) * w0
                    + (triangle.uv_b - triangle.uv_c) * w1;
                for x in triangle.min_x..max_x {
                    let w2 = 1.0 - w0 - w1;
                    if w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4 {
                        let alpha = sample_bilinear_alpha(texture, uv.x, uv.y) * opacity;
                        let pixel = &mut row[x as usize];
                        *pixel = pixel.max(alpha.clamp(0.0, 1.0));
                    }
                    w0 += triangle.w0_step;
                    w1 += triangle.w1_step;
                    uv += triangle.uv_step;
                }
            }
        };

        let rows = (max_y - min_y) as usize;
        if rows.saturating_mul(width as usize) >= 16_384 {
            target
                .par_chunks_mut(width as usize)
                .enumerate()
                .skip(min_y as usize)
                .take(rows)
                .for_each(|(y, row)| shade_row(row, y as u32));
        } else {
            for y in min_y..max_y {
                let start = y as usize * width as usize;
                shade_row(&mut target[start..start + width as usize], y);
            }
        }
    }
    fn capture_cached_image(&self) -> CachedPartImage {
        let pixels = self
            .premultiplied
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| {
                [
                    to_u8(pixel[0]),
                    to_u8(pixel[1]),
                    to_u8(pixel[2]),
                    to_u8(pixel[3]),
                ]
            })
            .collect();
        CachedPartImage {
            key: 0,
            left: 0,
            top: 0,
            width: self.width,
            height: self.height,
            pixels,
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
        target_pixels
            .par_chunks_mut(width)
            .enumerate()
            .for_each(|(target_y, target_row)| {
                let source_y = if flip_vertical {
                    height - 1 - target_y
                } else {
                    target_y
                };
                let source_row = &source_pixels[source_y * width..(source_y + 1) * width];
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
            });
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum RenderSetKey {
    Builtin(usize),
    Custom(PathBuf),
}

struct RenderSet {
    bundle: SceneBundle,
    background: Bitmap,
    split_background: bool,
    key_images: KeyImageBank,
    part_cache: PartCache,
    mask_cache: RefCell<MaskSnapshotCache>,
    mask_accum: RefCell<Vec<f32>>,
    mask_source: RefCell<Vec<f32>>,
    background_layer: Option<CachedPartImage>,
}

impl RenderSet {
    fn builtin(index: usize) -> Result<Self> {
        let index = index.min(2);
        let model = match index {
            1 => include_bytes!("../assets/models/keyboard.inp").as_slice(),
            2 => include_bytes!("../assets/models/gamepad.inp").as_slice(),
            _ => include_bytes!("../assets/models/standard.inp").as_slice(),
        };
        let background = match index {
            1 => include_bytes!("../assets/backgrounds/keyboard.png").as_slice(),
            2 => include_bytes!("../assets/backgrounds/gamepad.png").as_slice(),
            _ => include_bytes!("../assets/backgrounds/standard.png").as_slice(),
        };
        let key_images = if index == 2 {
            KeyImageBank::from_embedded(key_images::GAMEPAD_LEFT, key_images::GAMEPAD_RIGHT)?
        } else {
            KeyImageBank::from_embedded(key_images::LEFT, key_images::KEYBOARD_RIGHT)?
        };
        Ok(Self {
            bundle: SceneBundle::new(model)?,
            background: Bitmap::from_png(background)?,
            split_background: index == 0,
            key_images,
            part_cache: PartCache::default(),
            mask_cache: RefCell::new(MaskSnapshotCache::default()),
            mask_accum: RefCell::new(Vec::new()),
            mask_source: RefCell::new(Vec::new()),
            background_layer: None,
        })
    }

    fn custom(model_path: &Path) -> Result<Self> {
        let data = safe_io::read_limited(model_path, safe_io::MAX_MODEL_BYTES, "自定义模型")?;
        let bundle = SceneBundle::new(&data)?;
        let root = model_path.parent().unwrap_or_else(|| Path::new("."));
        let background_path = model_path.with_file_name("custom-background.png");
        let background = if background_path.exists() {
            let bytes =
                safe_io::read_limited(&background_path, safe_io::MAX_PNG_BYTES, "自定义模型背景")?;
            Bitmap::from_png(&bytes)?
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
        Ok(Self {
            bundle,
            background,
            split_background: true,
            key_images,
            part_cache: PartCache::default(),
            mask_cache: RefCell::new(MaskSnapshotCache::default()),
            mask_accum: RefCell::new(Vec::new()),
            mask_source: RefCell::new(Vec::new()),
            background_layer: None,
        })
    }
}

pub struct CatRenderer {
    active: Option<(RenderSetKey, RenderSet)>,
    custom_path: Option<PathBuf>,
    canvas: Canvas,
    adaptive: AdaptiveCacheController,
}

impl CatRenderer {
    pub fn new() -> Result<Self> {
        Ok(Self {
            active: None,
            custom_path: None,
            canvas: Canvas::new(),
            adaptive: AdaptiveCacheController::new(),
        })
    }

    pub fn set_resource_budget(&mut self, resource_budget: ResourceBudget) {
        if self.adaptive.set_resource_budget(resource_budget) {
            self.apply_cache_budget();
        }
    }

    pub fn render_scale(&self) -> f32 {
        self.adaptive.render_scale()
    }

    pub fn set_custom_model(&mut self, model_path: Option<&Path>) -> Result<()> {
        let next = model_path
            .filter(|path| path.exists())
            .map(Path::to_path_buf);
        if self.custom_path == next {
            return Ok(());
        }
        let replacing_custom = matches!(
            self.active.as_ref().map(|(key, _)| key),
            Some(RenderSetKey::Custom(_))
        );
        self.custom_path = next;
        if replacing_custom {
            self.active = None;
        }
        Ok(())
    }

    fn render_set_key(&self, scene: SceneKind) -> RenderSetKey {
        match scene {
            SceneKind::Custom => self
                .custom_path
                .as_ref()
                .filter(|path| path.exists())
                .cloned()
                .map(RenderSetKey::Custom)
                .unwrap_or(RenderSetKey::Builtin(0)),
            SceneKind::Gamepad => RenderSetKey::Builtin(2),
            SceneKind::Keyboard => RenderSetKey::Builtin(1),
            SceneKind::Standard => RenderSetKey::Builtin(0),
        }
    }

    fn ensure_render_set(&mut self, key: RenderSetKey) -> Result<()> {
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _)| active == &key)
        {
            return Ok(());
        }
        let set = match &key {
            RenderSetKey::Builtin(index) => RenderSet::builtin(*index)?,
            RenderSetKey::Custom(path) => match RenderSet::custom(path) {
                Ok(set) => set,
                Err(error) => {
                    eprintln!("加载自定义模型失败，已回退到标准模型: {error:#}");
                    self.custom_path = None;
                    RenderSet::builtin(0)?
                }
            },
        };
        self.active = Some((key, set));
        Ok(())
    }

    pub fn maintain(&mut self) {
        if self.adaptive.maintain() {
            self.apply_cache_budget();
        }
    }

    fn apply_cache_budget(&mut self) {
        let budget = self.adaptive.budget();
        if let Some((_, set)) = self.active.as_mut() {
            set.part_cache.set_limit(budget.part_bytes);
            set.mask_cache.get_mut().set_limit(budget.mask_bytes);
            if !budget.background_layer {
                set.background_layer = None;
            }
        }
    }

    #[cfg(test)]
    pub fn render(
        &mut self,
        width: u32,
        height: u32,
        elapsed: f32,
        dt: f32,
        state: &VisualState,
        overlays: &[KeyOverlay],
    ) -> Result<Vec<u8>> {
        self.render_with_fps(width, height, elapsed, dt, state, overlays, 30)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_fps(
        &mut self,
        width: u32,
        height: u32,
        elapsed: f32,
        dt: f32,
        state: &VisualState,
        overlays: &[KeyOverlay],
        fps_limit: u32,
    ) -> Result<Vec<u8>> {
        self.maintain();
        let started = Instant::now();
        let result = self.render_internal(width, height, elapsed, dt, state, overlays, false);
        let frame_ms = started.elapsed().as_secs_f32() * 1_000.0;
        if self.adaptive.observe_frame(frame_ms, fps_limit) {
            self.apply_cache_budget();
        }
        result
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
        let key = self.render_set_key(state.scene);
        self.ensure_render_set(key)?;
        self.apply_cache_budget();
        let cache_background = self.adaptive.budget().background_layer;
        let RenderSet {
            bundle,
            background,
            split_background,
            key_images,
            part_cache,
            mask_cache,
            mask_accum,
            mask_source,
            background_layer,
        } = &mut self.active.as_mut().expect("render set was loaded").1;

        self.canvas.resize(width, height);
        mask_cache.get_mut().prepare(width, height);
        if background_layer
            .as_ref()
            .is_some_and(|layer| layer.width != width || layer.height != height)
        {
            *background_layer = None;
        }
        self.canvas.clear();

        let overrides = parameter_overrides(state, elapsed);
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
            mask_cache,
            mask_accum,
            mask_source,
            icon_only,
        );
        collector.draw(&bundle.model.puppet);
        let (background_parts, foreground_parts) = collector.finish();

        if icon_only {
            let mut parts = background_parts;
            parts.extend(foreground_parts);
            self.canvas
                .draw_parts_with_cache(parts, &bundle.textures, part_cache);
        } else if *split_background {
            if let Some(layer) = background_layer.as_ref() {
                self.canvas.draw_cached_part(layer);
            } else {
                self.canvas
                    .draw_parts_with_cache(background_parts, &bundle.textures, part_cache);
                self.canvas.draw_bitmap(background);
                if cache_background {
                    *background_layer = Some(self.canvas.capture_cached_image());
                }
            }
            self.canvas
                .draw_parts_with_cache(foreground_parts, &bundle.textures, part_cache);
        } else {
            self.canvas.draw_bitmap(background);
            let mut parts = background_parts;
            parts.extend(foreground_parts);
            self.canvas
                .draw_parts_with_cache(parts, &bundle.textures, part_cache);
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

pub fn blink_closed(elapsed: f32) -> bool {
    let cycle = elapsed.rem_euclid(4.8);
    (0.02..0.12).contains(&cycle) || (4.48..4.58).contains(&cycle)
}
fn parameter_overrides(state: &VisualState, elapsed: f32) -> HashMap<&'static str, Vec2> {
    let mut values = HashMap::new();
    let blink = if blink_closed(elapsed) { 0.0 } else { 1.0 };
    values.insert("挥手", Vec2::new(state.wave * 30.0, 0.0));
    values.insert("左眼 开闭", Vec2::new(blink, 0.0));
    values.insert("右眼", Vec2::new(blink, 0.0));

    match state.scene {
        SceneKind::Standard => {
            values.insert("鼠标X", Vec2::new(state.pointer.x * 30.0, 0.0));
            values.insert("鼠标Y", Vec2::new(state.pointer.y * 30.0, 0.0));
            values.insert("鼠标左键按下", Vec2::new(state.left_paw, 0.0));
            values.insert("鼠标右键按下", Vec2::new(state.right_paw, 0.0));
            values.insert(
                "键盘按下",
                Vec2::new(state.keyboard_left.max(state.keyboard_right), 0.0),
            );
            values.insert(
                "角度",
                Vec2::new(state.pointer.x * 30.0, state.pointer.y * 30.0),
            );
        }
        SceneKind::Keyboard => {
            values.insert("左手按下", Vec2::new(state.keyboard_left, 0.0));
            values.insert("右手按下", Vec2::new(state.keyboard_right, 0.0));
            values.insert(
                "角度",
                Vec2::new((state.keyboard_right - state.keyboard_left) * 12.0, 0.0),
            );
        }
        SceneKind::Custom => {
            values.insert("鼠标X", Vec2::new(state.pointer.x * 30.0, 0.0));
            values.insert("鼠标Y", Vec2::new(state.pointer.y * 30.0, 0.0));
            values.insert("鼠标左键按下", Vec2::new(state.left_paw, 0.0));
            values.insert("鼠标右键按下", Vec2::new(state.right_paw, 0.0));
            values.insert(
                "左手按下",
                Vec2::new(state.keyboard_left.max(state.left_paw), 0.0),
            );
            values.insert(
                "右手按下",
                Vec2::new(state.keyboard_right.max(state.right_paw), 0.0),
            );
            values.insert("左摇杆X", Vec2::new(state.left_stick.x * 30.0, 0.0));
            values.insert("左摇杆Y", Vec2::new(state.left_stick.y * 30.0, 0.0));
            values.insert("右摇杆X", Vec2::new(state.right_stick.x * 30.0, 0.0));
            values.insert("右摇杆Y", Vec2::new(state.right_stick.y * 30.0, 0.0));
            values.insert(
                "角度",
                Vec2::new(state.left_stick.x * 30.0, state.left_stick.y * 30.0),
            );
        }
        SceneKind::Gamepad => {
            values.insert("左手按下", Vec2::new(state.left_paw, 0.0));
            values.insert("右手按下", Vec2::new(state.right_paw, 0.0));
            values.insert("左摇杆X", Vec2::new(state.left_stick.x * 30.0, 0.0));
            values.insert("左摇杆Y", Vec2::new(state.left_stick.y * 30.0, 0.0));
            values.insert("右摇杆X", Vec2::new(state.right_stick.x * 30.0, 0.0));
            values.insert("右摇杆Y", Vec2::new(state.right_stick.y * 30.0, 0.0));
            let left_active = state.left_stick.length() > 0.12 || state.left_paw > 0.05;
            let right_active = state.right_stick.length() > 0.12 || state.right_paw > 0.05;
            values.insert("左摇杆点亮", Vec2::new(left_active as u8 as f32, 0.0));
            values.insert("右摇杆点亮", Vec2::new(right_active as u8 as f32, 0.0));
            values.insert("显示摇杆左手", Vec2::new(left_active as u8 as f32, 0.0));
            values.insert("显示摇杆右手", Vec2::new(right_active as u8 as f32, 0.0));
            values.insert(
                "角度",
                Vec2::new(state.left_stick.x * 30.0, state.left_stick.y * 30.0),
            );
        }
    }
    values
}

#[derive(Clone)]
struct PreparedTriangle {
    a: Vec2,
    b: Vec2,
    c: Vec2,
    uv_a: Vec2,
    uv_b: Vec2,
    uv_c: Vec2,
    min_x: u32,
    max_x: u32,
    min_y: u32,
    max_y: u32,
    inverse_area: f32,
    w0_step: f32,
    w1_step: f32,
    uv_step: Vec2,
}

impl PreparedTriangle {
    fn translated(&self, x: u32, y: u32) -> Option<Self> {
        let offset = Vec2::new(x as f32, y as f32);
        Self::new(
            self.a - offset,
            self.b - offset,
            self.c - offset,
            self.uv_a,
            self.uv_b,
            self.uv_c,
        )
    }

    fn new(a: Vec2, b: Vec2, c: Vec2, uv_a: Vec2, uv_b: Vec2, uv_c: Vec2) -> Option<Self> {
        let area = edge(a, b, c);
        if area.abs() <= 1e-6 {
            return None;
        }
        let inverse_area = 1.0 / area;
        let w0_step = (c.y - b.y) * inverse_area;
        let w1_step = (a.y - c.y) * inverse_area;
        Some(Self {
            a,
            b,
            c,
            uv_a,
            uv_b,
            uv_c,
            min_x: a.x.min(b.x).min(c.x).floor().max(0.0) as u32,
            max_x: a.x.max(b.x).max(c.x).ceil() as u32,
            min_y: a.y.min(b.y).min(c.y).floor().max(0.0) as u32,
            max_y: a.y.max(b.y).max(c.y).ceil() as u32,
            inverse_area,
            w0_step,
            w1_step,
            uv_step: (uv_a - uv_c) * w0_step + (uv_b - uv_c) * w1_step,
        })
    }
}

struct MaskSnapshot {
    pixels: Vec<f32>,
    hash: u64,
}

const MASK_HASH_SEED: u64 = 0xcbf2_9ce4_8422_2325;

#[inline]
fn mix_mask_hash(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

fn mix_mask_triangles(hash: &mut u64, triangles: &[PreparedTriangle]) {
    mix_mask_hash(hash, triangles.len() as u64);
    for triangle in triangles {
        for value in [
            triangle.a.x,
            triangle.a.y,
            triangle.b.x,
            triangle.b.y,
            triangle.c.x,
            triangle.c.y,
            triangle.uv_a.x,
            triangle.uv_a.y,
            triangle.uv_b.x,
            triangle.uv_b.y,
            triangle.uv_c.x,
            triangle.uv_c.y,
        ] {
            mix_mask_hash(hash, u64::from(value.to_bits()));
        }
    }
}

#[derive(Clone)]
struct PreparedPart {
    texture_id: usize,
    zsort: f32,
    order: usize,
    opacity: f32,
    tint: glam::Vec3,
    triangles: Vec<PreparedTriangle>,
    mask: Option<Arc<MaskSnapshot>>,
}

fn prepared_part_bounds(
    part: &PreparedPart,
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for triangle in &part.triangles {
        let right = triangle.max_x.min(width);
        let bottom = triangle.max_y.min(height);
        if triangle.min_x >= right || triangle.min_y >= bottom {
            continue;
        }
        bounds = Some(
            bounds.map_or((triangle.min_x, triangle.min_y, right, bottom), |current| {
                (
                    current.0.min(triangle.min_x),
                    current.1.min(triangle.min_y),
                    current.2.max(right),
                    current.3.max(bottom),
                )
            }),
        );
    }
    bounds
}

fn prepared_part_key(part: &PreparedPart, width: u32, height: u32) -> u64 {
    let mut hasher = DefaultHasher::new();
    width.hash(&mut hasher);
    height.hash(&mut hasher);
    part.order.hash(&mut hasher);
    part.texture_id.hash(&mut hasher);
    part.opacity.to_bits().hash(&mut hasher);
    part.tint.x.to_bits().hash(&mut hasher);
    part.tint.y.to_bits().hash(&mut hasher);
    part.tint.z.to_bits().hash(&mut hasher);
    part.mask.as_ref().map(|mask| mask.hash).hash(&mut hasher);
    for triangle in &part.triangles {
        for value in [
            triangle.a.x,
            triangle.a.y,
            triangle.b.x,
            triangle.b.y,
            triangle.c.x,
            triangle.c.y,
            triangle.uv_a.x,
            triangle.uv_a.y,
            triangle.uv_b.x,
            triangle.uv_b.y,
            triangle.uv_c.x,
            triangle.uv_c.y,
        ] {
            value.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

struct Collector<'a> {
    width: u32,
    height: u32,
    canvas: Vec2,
    textures: &'a [Texture],
    evaluation: &'a Evaluation,
    rig: &'a Rig,
    parts: RefCell<Vec<PreparedPart>>,
    background_parts: RefCell<Vec<PreparedPart>>,
    mask_accum: &'a RefCell<Vec<f32>>,
    mask_source: &'a RefCell<Vec<f32>>,
    mask_snapshot: RefCell<Option<Arc<MaskSnapshot>>>,
    mask_cache: &'a RefCell<MaskSnapshotCache>,
    mask_hash: Cell<u64>,
    mask_mode: Cell<u8>,
    source_dirty: Cell<bool>,
    masked: Cell<bool>,
    order: Cell<usize>,
    icon_only: bool,
}

impl<'a> Collector<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        width: u32,
        height: u32,
        canvas: Vec2,
        textures: &'a [Texture],
        evaluation: &'a Evaluation,
        rig: &'a Rig,
        mask_cache: &'a RefCell<MaskSnapshotCache>,
        mask_accum: &'a RefCell<Vec<f32>>,
        mask_source: &'a RefCell<Vec<f32>>,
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
            mask_accum,
            mask_source,
            mask_snapshot: RefCell::new(None),
            mask_cache,
            mask_hash: Cell::new(MASK_HASH_SEED),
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
        if self.mask_mode.get() == 1 {
            accum
                .par_iter_mut()
                .zip(source.par_iter())
                .for_each(|(target, source)| *target *= 1.0 - source);
        } else {
            accum
                .par_iter_mut()
                .zip(source.par_iter())
                .for_each(|(target, source)| *target = target.max(*source));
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
            if let Some(triangle) = PreparedTriangle::new(a, b, c, uv_a, uv_b, uv_c) {
                triangles.push(triangle);
            }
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
        self.mask_hash.set(MASK_HASH_SEED);
        *self.mask_snapshot.borrow_mut() = None;
    }

    fn on_begin_mask(&self, mask: &Mask) {
        self.commit_mask();
        self.mask_source.borrow_mut().fill(0.0);
        let mode = match mask.mode {
            MaskMode::Mask => 0,
            MaskMode::Dodge => 1,
        };
        self.mask_mode.set(mode);
        let mut hash = self.mask_hash.get();
        mix_mask_hash(&mut hash, 0x6d61_736b);
        mix_mask_hash(&mut hash, mode as u64);
        self.mask_hash.set(hash);
        self.source_dirty.set(false);
        *self.mask_snapshot.borrow_mut() = None;
    }

    fn on_begin_masked_content(&self) {
        self.commit_mask();
        let mut snapshot = self.mask_snapshot.borrow_mut();
        if snapshot.is_none() {
            let hash = self.mask_hash.get();
            let snapshot_value = self
                .mask_cache
                .borrow_mut()
                .get_or_insert(hash, &self.mask_accum.borrow());
            *snapshot = Some(snapshot_value);
        }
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
            let mut hash = self.mask_hash.get();
            mix_mask_hash(&mut hash, texture_id as u64);
            mix_mask_hash(&mut hash, u64::from(opacity.to_bits()));
            mix_mask_triangles(&mut hash, &triangles);
            self.mask_hash.set(hash);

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
            .then(|| self.mask_snapshot.borrow().clone())
            .flatten();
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

fn alpha_bounds(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, u32, u32) {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut found = false;
    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4 + 3) as usize;
            if rgba.get(index).copied().unwrap_or_default() == 0 {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if found {
        (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
    } else {
        (0, 0, 0, 0)
    }
}
#[inline(always)]
fn sample_bilinear(texture: &Texture, u: f32, v: f32) -> [f32; 4] {
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let x = u * texture.width.saturating_sub(1) as f32;
    let y = v * texture.height.saturating_sub(1) as f32;
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(texture.width.saturating_sub(1));
    let y1 = (y0 + 1).min(texture.height.saturating_sub(1));
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let top = lerp4(
        texture_texel(texture, x0, y0),
        texture_texel(texture, x1, y0),
        tx,
    );
    let bottom = lerp4(
        texture_texel(texture, x0, y1),
        texture_texel(texture, x1, y1),
        tx,
    );
    lerp4(top, bottom, ty)
}

#[inline(always)]
fn sample_bilinear_alpha(texture: &Texture, u: f32, v: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let x = u * texture.width.saturating_sub(1) as f32;
    let y = v * texture.height.saturating_sub(1) as f32;
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(texture.width.saturating_sub(1));
    let y1 = (y0 + 1).min(texture.height.saturating_sub(1));
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let top = lerp(
        texture_texel(texture, x0, y0)[3],
        texture_texel(texture, x1, y0)[3],
        tx,
    );
    let bottom = lerp(
        texture_texel(texture, x0, y1)[3],
        texture_texel(texture, x1, y1)[3],
        tx,
    );
    lerp(top, bottom, ty)
}

#[inline(always)]
fn sample_bitmap_bilinear(bitmap: &Bitmap, u: f32, v: f32) -> [f32; 4] {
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
    let top = lerp4(
        bitmap_texel(bitmap, x0, y0),
        bitmap_texel(bitmap, x1, y0),
        tx,
    );
    let bottom = lerp4(
        bitmap_texel(bitmap, x0, y1),
        bitmap_texel(bitmap, x1, y1),
        tx,
    );
    lerp4(top, bottom, ty)
}

#[inline(always)]
fn texture_texel(texture: &Texture, x: u32, y: u32) -> [f32; 4] {
    texture.rgba[(y * texture.width + x) as usize]
}

#[inline(always)]
fn bitmap_texel(bitmap: &Bitmap, x: u32, y: u32) -> [f32; 4] {
    let (left, top, width, height) = bitmap.bounds;
    if width == 0 || height == 0 || x < left || y < top || x >= left + width || y >= top + height {
        return [0.0; 4];
    }
    let index = (((y - top) * width + x - left) * 4) as usize;
    let pixel = &bitmap.rgba[index..index + 4];
    [
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
        pixel[3] as f32 / 255.0,
    ]
}

#[inline(always)]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline(always)]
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
            keyboard_left: 0.0,
            keyboard_right: 0.0,
            wave: 0.0,
            flip_vertical: false,
            pointer: Vec2::ZERO,
            left_stick: Vec2::ZERO,
            right_stick: Vec2::ZERO,
            opacity: 1.0,
        }
    }

    #[test]
    #[ignore]
    fn benchmark_render_frames() {
        use std::time::Instant;
        crate::configure_render_threads();
        let mut renderer = CatRenderer::new().expect("renderer");
        let state = visual(SceneKind::Keyboard);
        for _ in 0..20 {
            renderer
                .render(612, 354, 0.0, 1.0 / 30.0, &state, &[])
                .expect("warmup");
        }
        let start = Instant::now();
        for _ in 0..200 {
            renderer
                .render(612, 354, 0.0, 1.0 / 30.0, &state, &[])
                .expect("frame");
        }
        let plain = start.elapsed() / 200;
        let overlay = KeyOverlay {
            asset: "KeyA",
            side: KeySide::Left,
        };
        let start = Instant::now();
        for _ in 0..200 {
            renderer
                .render(
                    612,
                    354,
                    0.0,
                    1.0 / 30.0,
                    &state,
                    std::slice::from_ref(&overlay),
                )
                .expect("overlay frame");
        }
        let with_overlay = start.elapsed() / 200;
        let mut typing = visual(SceneKind::Standard);
        for _ in 0..20 {
            renderer
                .render(612, 354, 0.0, 1.0 / 60.0, &typing, &[])
                .expect("typing warmup");
        }
        let start = Instant::now();
        for frame in 0..200 {
            typing.keyboard_left = if frame % 6 < 3 { 1.0 } else { 0.0 };
            renderer
                .render(612, 354, 0.0, 1.0 / 60.0, &typing, &[])
                .expect("typing frame");
        }
        let typing_time = start.elapsed() / 200;
        let (mask_entries, mask_bytes, part_bytes, background_bytes) = renderer
            .active
            .as_ref()
            .map(|(_, set)| {
                (
                    set.mask_cache.borrow().entries.len(),
                    set.mask_cache.borrow().bytes,
                    set.part_cache.bytes,
                    set.background_layer
                        .as_ref()
                        .map_or(0, |layer| layer.pixels.len()),
                )
            })
            .unwrap_or_default();
        let budget = renderer.adaptive.budget();
        eprintln!(
            "render baseline: plain={plain:?}, overlay={with_overlay:?}, typing={typing_time:?}, part_limit={}, mask_limit={}, mask_entries={mask_entries}, mask_bytes={mask_bytes}, part_bytes={part_bytes}, background_bytes={background_bytes}",
            budget.part_bytes, budget.mask_bytes
        );
    }

    #[test]
    #[ignore]
    fn benchmark_model_stages() {
        use std::time::{Duration, Instant};
        crate::configure_render_threads();
        let mut renderer = CatRenderer::new().expect("renderer");
        renderer
            .ensure_render_set(RenderSetKey::Builtin(1))
            .expect("keyboard render set");
        let CatRenderer { active, canvas, .. } = &mut renderer;
        let set = &mut active.as_mut().expect("active render set").1;
        let mut mask_cache = RefCell::new(MaskSnapshotCache::default());
        mask_cache.get_mut().prepare(612, 354);
        let mask_accum = RefCell::new(Vec::new());
        let mask_source = RefCell::new(Vec::new());
        let SceneBundle {
            model,
            rig,
            textures,
            ..
        } = &mut set.bundle;
        canvas.resize(612, 354);
        let state = visual(SceneKind::Keyboard);
        let overrides = parameter_overrides(&state, 0.0);
        let frames = 100u32;
        let mut evaluate_time = Duration::ZERO;
        let mut puppet_time = Duration::ZERO;
        let mut collect_time = Duration::ZERO;
        let mut draw_time = Duration::ZERO;
        for _ in 0..frames {
            let started = Instant::now();
            let evaluation = rig.evaluate(&overrides);
            evaluate_time += started.elapsed();

            let started = Instant::now();
            let puppet = &mut model.puppet;
            puppet.begin_frame();
            puppet.end_frame(1.0 / 60.0);
            puppet_time += started.elapsed();

            let started = Instant::now();
            let collector = Collector::new(
                612,
                354,
                Vec2::new(612.0, 354.0),
                textures,
                &evaluation,
                rig,
                &mask_cache,
                &mask_accum,
                &mask_source,
                false,
            );
            collector.draw(&model.puppet);
            let (background_parts, foreground_parts) = collector.finish();
            collect_time += started.elapsed();

            canvas.clear();
            let started = Instant::now();
            canvas.draw_parts(background_parts, textures);
            canvas.draw_bitmap(&set.background);
            canvas.draw_parts(foreground_parts, textures);
            draw_time += started.elapsed();
        }
        eprintln!(
            "model stages: evaluate={:?}, puppet={:?}, collect={:?}, draw={:?}",
            evaluate_time / frames,
            puppet_time / frames,
            collect_time / frames,
            draw_time / frames,
        );
    }

    #[test]
    #[ignore]
    fn benchmark_part_costs() {
        use std::time::Instant;
        crate::configure_render_threads();
        let mut renderer = CatRenderer::new().expect("renderer");
        renderer
            .ensure_render_set(RenderSetKey::Builtin(0))
            .expect("standard render set");
        let CatRenderer { active, .. } = &mut renderer;
        let set = &mut active.as_mut().expect("active render set").1;
        let mut state = visual(SceneKind::Standard);
        state.keyboard_left = 1.0;
        let overrides = parameter_overrides(&state, 0.0);
        let evaluation = set.bundle.rig.evaluate(&overrides);
        let puppet = &mut set.bundle.model.puppet;
        puppet.begin_frame();
        puppet.end_frame(1.0 / 60.0);
        let mask_cache = RefCell::new(MaskSnapshotCache::default());
        let mask_accum = RefCell::new(Vec::new());
        let mask_source = RefCell::new(Vec::new());
        let collector = Collector::new(
            612,
            354,
            set.bundle.canvas,
            &set.bundle.textures,
            &evaluation,
            &set.bundle.rig,
            &mask_cache,
            &mask_accum,
            &mask_source,
            false,
        );
        collector.draw(&set.bundle.model.puppet);
        let (mut background, mut foreground) = collector.finish();
        background.append(&mut foreground);
        let mut rows = Vec::new();
        for part in background {
            let name = set
                .bundle
                .rig
                .part(part.texture_id)
                .map_or("unknown", |meta| meta.name.as_str())
                .to_owned();
            let mut canvas = Canvas::new();
            canvas.resize(612, 354);
            let start = Instant::now();
            for _ in 0..10 {
                canvas.clear();
                canvas.draw_parts(vec![part.clone()], &set.bundle.textures);
            }
            let area = prepared_part_bounds(&part, 612, 354)
                .map_or(0, |(left, top, right, bottom)| {
                    (right - left) as u64 * (bottom - top) as u64
                });
            rows.push((
                start.elapsed() / 10,
                name,
                part.triangles.len(),
                part.mask.is_some(),
                area,
            ));
        }
        rows.sort_by_key(|row| std::cmp::Reverse(row.0));
        for (time, name, triangles, masked, area) in rows {
            eprintln!(
                "part {name}: {time:?}, triangles={triangles}, masked={masked}, pixels={area}"
            );
        }
    }

    #[test]
    #[ignore]
    fn benchmark_raster_stages() {
        use std::time::Instant;
        crate::configure_render_threads();
        let mut canvas = Canvas::new();
        canvas.resize(612, 354);
        canvas.clear();
        let background = Bitmap::from_png(include_bytes!("../assets/backgrounds/keyboard.png"))
            .expect("background");
        let frames = 100;
        let start = Instant::now();
        for _ in 0..frames {
            canvas.clear();
            canvas.draw_bitmap(&background);
        }
        let background_time = start.elapsed() / frames;
        let start = Instant::now();
        for _ in 0..frames {
            let _ = canvas.to_bgra(1.0, false);
        }
        let output_time = start.elapsed() / frames;
        eprintln!("raster stages: background={background_time:?}, to_bgra={output_time:?}");
    }

    #[test]
    fn triangle_uvs_stay_attached_to_the_correct_vertices() {
        let texture = Texture {
            width: 2,
            height: 2,
            rgba: vec![
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
            ],
        };
        let triangle = PreparedTriangle::new(
            Vec2::new(0.5, 0.5),
            Vec2::new(16.5, 0.5),
            Vec2::new(0.5, 16.5),
            Vec2::ZERO,
            Vec2::X,
            Vec2::Y,
        )
        .expect("triangle");
        let mut canvas = Canvas::new();
        canvas.resize(16, 16);
        canvas.clear();
        canvas.draw_parts(
            vec![PreparedPart {
                texture_id: 0,
                zsort: 0.0,
                order: 0,
                opacity: 1.0,
                tint: glam::Vec3::ONE,
                triangles: vec![triangle],
                mask: None,
            }],
            &[texture],
        );

        let pixel = |x: usize, y: usize| {
            let index = (y * 16 + x) * 4;
            &canvas.premultiplied[index..index + 4]
        };
        let origin = pixel(0, 0);
        assert!(origin[0] > 0.99 && origin[1] < 0.01 && origin[2] < 0.01);
        let right = pixel(15, 0);
        assert!(right[1] > 0.8 && right[0] < 0.2);
        let bottom = pixel(0, 15);
        assert!(bottom[2] > 0.8 && bottom[0] < 0.2);
    }

    #[test]
    fn cached_masked_parts_match_direct_rendering() {
        let texture = Texture {
            width: 2,
            height: 2,
            rgba: vec![[1.0, 1.0, 1.0, 1.0]; 4],
        };
        let triangle = PreparedTriangle::new(
            Vec2::new(0.5, 0.5),
            Vec2::new(15.5, 0.5),
            Vec2::new(0.5, 15.5),
            Vec2::ZERO,
            Vec2::X,
            Vec2::Y,
        )
        .expect("triangle");
        let mask = (0..16)
            .flat_map(|y| (0..16).map(move |x| if x < 8 && y < 8 { 0.25 } else { 1.0 }))
            .collect::<Vec<_>>();
        let part = PreparedPart {
            texture_id: 0,
            zsort: 0.0,
            order: 0,
            opacity: 1.0,
            tint: glam::Vec3::ONE,
            triangles: vec![triangle],
            mask: Some(Arc::new(MaskSnapshot {
                pixels: mask.clone(),
                hash: 42,
            })),
        };

        let mut direct = Canvas::new();
        direct.resize(16, 16);
        direct.clear();
        direct.draw_part(
            &part.triangles,
            &texture,
            part.tint,
            part.opacity,
            Some(&mask),
        );

        let mut cached = Canvas::new();
        cached.resize(16, 16);
        let mut cache = PartCache::default();
        for _ in 0..4 {
            cached.clear();
            cached.draw_parts_with_cache(
                vec![part.clone()],
                std::slice::from_ref(&texture),
                &mut cache,
            );
        }

        assert!(cache.entries[0].image.is_some());
        for (direct_pixel, cached_pixel) in direct
            .premultiplied
            .as_chunks::<4>()
            .0
            .iter()
            .zip(cached.premultiplied.as_chunks::<4>().0)
        {
            for (expected, actual) in direct_pixel.iter().zip(cached_pixel) {
                assert!((expected - actual).abs() <= 2.0 / 255.0);
            }
        }
    }

    #[test]
    fn mask_snapshots_are_reused_for_identical_masks() {
        let mut cache = MaskSnapshotCache::default();
        cache.prepare(2, 2);
        let pixels = vec![0.0, 0.25, 0.5, 1.0];
        let first = cache.get_or_insert(7, &pixels);
        let second = cache.get_or_insert(7, &pixels);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(cache.bytes, pixels.len() * size_of::<f32>());
        assert_eq!(first.pixels, pixels);

        cache.prepare(3, 2);
        assert!(cache.entries.is_empty());
        assert_eq!(cache.bytes, 0);
    }

    #[test]
    fn renderer_keeps_only_the_active_render_set() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        assert!(renderer.active.is_none());

        renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Standard), &[])
            .expect("standard frame");
        assert!(matches!(
            renderer.active.as_ref().map(|(key, _)| key),
            Some(RenderSetKey::Builtin(0))
        ));

        renderer
            .render(306, 177, 0.0, 0.0, &visual(SceneKind::Gamepad), &[])
            .expect("gamepad frame");
        assert!(matches!(
            renderer.active.as_ref().map(|(key, _)| key),
            Some(RenderSetKey::Builtin(2))
        ));
    }

    #[test]
    fn key_artwork_is_cropped_to_visible_bounds() {
        let bank = KeyImageBank::from_embedded(key_images::LEFT, key_images::KEYBOARD_RIGHT)
            .expect("key artwork");
        let mut full_bytes = 0usize;
        let mut cropped_bytes = 0usize;
        for bitmap in bank.left.values().chain(bank.right.values()) {
            let (_, _, width, height) = bitmap.bounds;
            assert_eq!(bitmap.rgba.len(), width as usize * height as usize * 4);
            full_bytes += bitmap.width as usize * bitmap.height as usize * 4;
            cropped_bytes += bitmap.rgba.len();
        }
        assert!(cropped_bytes * 4 < full_bytes);
    }

    #[test]
    fn all_original_scenes_render() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        for scene in [SceneKind::Standard, SceneKind::Keyboard, SceneKind::Gamepad] {
            let frame = renderer
                .render(612, 354, 0.0, 0.0, &visual(scene), &[])
                .expect("frame");
            assert!(
                frame.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
                "{scene:?} should render visible pixels"
            );
        }
    }

    #[test]
    fn cached_background_still_lets_foreground_changes_render() {
        let mut renderer = CatRenderer::new().expect("renderer should initialize");
        let idle = visual(SceneKind::Standard);
        for _ in 0..4 {
            renderer
                .render(306, 177, 0.0, 1.0 / 30.0, &idle, &[])
                .expect("idle warmup");
        }
        let before = renderer
            .render(306, 177, 0.0, 1.0 / 30.0, &idle, &[])
            .expect("cached idle frame");
        let mut pressed = idle;
        pressed.right_paw = 1.0;
        let after = renderer
            .render(306, 177, 0.0, 1.0 / 30.0, &pressed, &[])
            .expect("pressed frame");
        assert!(before.iter().zip(after).any(|(left, right)| *left != right));
    }

    #[test]
    fn right_mouse_input_does_not_hold_the_standard_keyboard_paw() {
        let mut state = visual(SceneKind::Standard);
        state.left_paw = 0.0;
        state.right_paw = 1.0;
        let values = parameter_overrides(&state, 0.0);
        assert_eq!(values["键盘按下"].x, 0.0);
        assert_eq!(values["鼠标右键按下"].x, 1.0);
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
            SceneKind::from_choice(ModelChoice::Auto, InputKind::Keyboard),
            SceneKind::Standard
        );
        assert_eq!(
            SceneKind::from_choice(ModelChoice::Auto, InputKind::Gamepad),
            SceneKind::Gamepad
        );
    }

    #[test]
    fn mutated_inp_models_do_not_panic_in_the_renderer() {
        use std::panic::catch_unwind;

        let original = include_bytes!("../assets/models/standard.inp");
        for offset in [0, 1, 7, 8, 9, 12, 20, 64, 128, 512, 1024, 4096, 16_384] {
            let mut data = original.to_vec();
            data[offset] ^= 0xff;
            let result = catch_unwind(|| SceneBundle::new(&data));
            assert!(result.is_ok(), "mutated INP offset {offset} panicked");
        }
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
        assert!(frame.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0));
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
        let state = visual(SceneKind::Keyboard);
        for _ in 0..4 {
            renderer
                .render(306, 177, 0.0, 0.0, &state, &[])
                .expect("idle warmup");
        }
        let idle = renderer
            .render(306, 177, 0.0, 0.0, &state, &[])
            .expect("idle frame");
        let mut pressed = visual(SceneKind::Keyboard);
        pressed.keyboard_left = 1.0;
        pressed.keyboard_right = 0.8;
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
