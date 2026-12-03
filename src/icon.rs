use std::fs::{self, File};
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use glam::Vec2;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, ImageFormat, RgbaImage, imageops};

use crate::render::{CatRenderer, SceneKind, VisualState};

const SOURCE_WIDTH: u32 = 1224;
const SOURCE_HEIGHT: u32 = 708;
const ICON_SIZE: u32 = 1024;
const ICON_MARGIN: u32 = 56;

pub fn generate_icon_assets(output: &Path) -> Result<()> {
    fs::create_dir_all(output)
        .with_context(|| format!("创建图标目录失败：{}", output.display()))?;
    let icon = render_wave_icon()?;
    for size in [1024, 512, 256, 128, 64, 32] {
        let image = if size == ICON_SIZE {
            icon.clone()
        } else {
            imageops::resize(&icon, size, size, imageops::FilterType::Lanczos3)
        };
        image
            .save_with_format(
                output.join(format!("bongocat-wave-{size}.png")),
                ImageFormat::Png,
            )
            .with_context(|| format!("写入 {size}x{size} PNG 图标失败"))?;
    }
    icon.save_with_format(output.join("bongocat-wave.png"), ImageFormat::Png)
        .context("写入 BongoCat PNG 图标失败")?;

    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let image = imageops::resize(&icon, size, size, imageops::FilterType::Lanczos3);
        frames.push(IcoFrame::as_png(
            image.as_raw(),
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    let mut ico =
        File::create(output.join("bongocat-wave.ico")).context("创建 BongoCat ICO 图标失败")?;
    IcoEncoder::new(&mut ico)
        .encode_images(&frames)
        .context("编码 BongoCat ICO 图标失败")?;
    Ok(())
}

fn render_wave_icon() -> Result<RgbaImage> {
    let mut renderer = CatRenderer::new()?;
    let state = VisualState {
        scene: SceneKind::Standard,
        left_paw: 0.0,
        right_paw: 0.0,
        keyboard_left: 0.0,
        keyboard_right: 0.0,
        wave: 1.0,
        flip_vertical: false,
        pointer: Vec2::new(0.12, -0.08),
        left_stick: Vec2::ZERO,
        right_stick: Vec2::ZERO,
        opacity: 1.0,
    };
    let bgra = renderer
        .render_icon(SOURCE_WIDTH, SOURCE_HEIGHT, &state)
        .context("渲染 BongoCat 挥手图标失败")?;
    let mut rgba = bgra;
    let (pixels, remainder) = rgba.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixels {
        pixel.swap(0, 2);
    }
    let source = RgbaImage::from_raw(SOURCE_WIDTH, SOURCE_HEIGHT, rgba)
        .ok_or_else(|| anyhow!("渲染图标像素尺寸无效"))?;
    let bounds = alpha_bounds(&source).ok_or_else(|| anyhow!("图标渲染结果没有可见像素"))?;
    let cropped = imageops::crop_imm(&source, bounds.0, bounds.1, bounds.2, bounds.3).to_image();
    let max_content = ICON_SIZE.saturating_sub(ICON_MARGIN * 2);
    let scale = (max_content as f32 / cropped.width() as f32)
        .min(max_content as f32 / cropped.height() as f32);
    let width = ((cropped.width() as f32 * scale).round() as u32).max(1);
    let height = ((cropped.height() as f32 * scale).round() as u32).max(1);
    let resized = imageops::resize(&cropped, width, height, imageops::FilterType::Lanczos3);
    let mut canvas = RgbaImage::new(ICON_SIZE, ICON_SIZE);
    let x = (ICON_SIZE - width) / 2;
    let y = (ICON_SIZE - height) / 2;
    imageops::overlay(&mut canvas, &resized, i64::from(x), i64::from(y));
    Ok(canvas)
}

fn alpha_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0;
    let mut max_y = 0;
    let mut found = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] <= 8 {
            continue;
        }
        found = true;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    found.then_some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_icon_has_a_transparent_background_and_visible_cat() {
        let icon = render_wave_icon().expect("rendered icon");
        assert_eq!(icon.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(icon.get_pixel(0, 0)[3], 0);
        assert!(icon.pixels().any(|pixel| pixel[3] > 0));
        assert!(
            icon.enumerate_pixels().any(|(x, _, pixel)| {
                x > ICON_SIZE / 2
                    && pixel[0] > 180
                    && pixel[1] < 180
                    && pixel[2] < 180
                    && pixel[3] > 0
            }),
            "the waving right paw and its pads must stay visible"
        );
    }
}
