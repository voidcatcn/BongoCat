use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};

pub const MAX_MODEL_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_PNG_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_PNG_DIMENSION: u32 = 8192;
pub const MAX_PNG_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_PNG_ALLOC_BYTES: u64 = 128 * 1024 * 1024;

pub fn read_limited(path: &Path, limit: u64, label: &str) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("打开{label}失败：{}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("读取{label}失败：{}", path.display()))?;
    if bytes.len() as u64 > limit {
        bail!(
            "{label}超过大小上限（{} MiB）：{}",
            limit / 1024 / 1024,
            path.display()
        );
    }
    Ok(bytes)
}

pub fn decode_png_limited(bytes: &[u8], label: &str) -> Result<RgbaImage> {
    if bytes.len() as u64 > MAX_PNG_BYTES {
        bail!("{label}超过 PNG 大小上限");
    }

    let mut reader = ImageReader::new(Cursor::new(bytes));
    reader.set_format(ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PNG_DIMENSION);
    limits.max_image_height = Some(MAX_PNG_DIMENSION);
    limits.max_alloc = Some(MAX_PNG_ALLOC_BYTES);
    reader.limits(limits);
    let image = reader
        .decode()
        .with_context(|| format!("解码{label}失败"))?
        .into_rgba8();
    let pixels = u64::from(image.width()) * u64::from(image.height());
    if pixels > MAX_PNG_PIXELS {
        bail!(
            "{label}像素数量超过上限（最大 {} 万像素）",
            MAX_PNG_PIXELS / 10_000
        );
    }
    Ok(image)
}

pub fn load_png_file(path: &Path, label: &str) -> Result<RgbaImage> {
    let bytes = read_limited(path, MAX_PNG_BYTES, label)?;
    decode_png_limited(&bytes, label)
}

pub(crate) fn path_is_unsafe(path: &Path) -> bool {
    let component_unsafe = path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::RootDir));

    #[cfg(not(windows))]
    {
        component_unsafe
    }

    #[cfg(windows)]
    {
        if component_unsafe
            || path
                .components()
                .any(|component| matches!(component, Component::Prefix(_)))
        {
            return true;
        }
        path.components().any(|component| {
            let Component::Normal(name) = component else {
                return false;
            };
            let name = name.to_string_lossy();
            let trimmed = name.trim_end_matches([' ', '.']);
            trimmed.is_empty()
                || trimmed != name
                || name.contains(':')
                || matches!(
                    trimmed
                        .split('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                )
        })
    }
}

pub fn resolve_contained_file(base: &Path, relative: &str) -> Result<PathBuf> {
    let relative = relative.trim().replace('\\', "/");
    if relative.is_empty() {
        bail!("模型引用了空路径");
    }
    let relative_path = Path::new(&relative);
    if path_is_unsafe(relative_path) {
        bail!("模型引用包含不安全路径：{relative}");
    }

    let base = base
        .canonicalize()
        .with_context(|| format!("解析模型目录失败：{}", base.display()))?;
    let candidate = base
        .join(relative_path)
        .canonicalize()
        .with_context(|| format!("解析模型资源路径失败：{relative}"))?;
    if !candidate.starts_with(&base) {
        bail!("模型资源越出模型目录：{relative}");
    }
    if !candidate.is_file() {
        bail!("模型资源不是普通文件：{relative}");
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "bongo-cat-safe-io-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn bounded_read_rejects_oversized_files() {
        let root = temp_root("read-limit");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("large.bin");
        std::fs::write(&path, [0u8; 16]).unwrap();
        assert!(read_limited(&path, 8, "测试文件").is_err());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn malformed_png_inputs_do_not_panic() {
        use std::panic::catch_unwind;
        for bytes in [
            Vec::new(),
            b"not a png".to_vec(),
            vec![0x89, b'P', b'N', b'G', 0, 0, 0],
            vec![0xff; 1024],
        ] {
            let result = catch_unwind(|| decode_png_limited(&bytes, "恶意 PNG"));
            assert!(result.is_ok(), "PNG decoder panicked");
            assert!(result.unwrap().is_err(), "invalid PNG was accepted");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_reserved_names_and_ads_are_rejected() {
        assert!(path_is_unsafe(Path::new("CON")));
        assert!(path_is_unsafe(Path::new("NUL.txt")));
        assert!(path_is_unsafe(Path::new("normal.txt:stream")));
        assert!(path_is_unsafe(Path::new("trailing.")));
        assert!(!path_is_unsafe(Path::new("normal.png")));
    }

    #[test]
    fn contained_paths_reject_parent_and_absolute_components() {
        let root = temp_root("contained");
        let model = root.join("model");
        std::fs::create_dir_all(&model).unwrap();
        std::fs::write(model.join("ok.png"), []).unwrap();
        std::fs::write(root.join("outside.png"), []).unwrap();

        assert!(resolve_contained_file(&model, "ok.png").is_ok());
        assert!(resolve_contained_file(&model, "../outside.png").is_err());
        assert!(resolve_contained_file(&model, "C:/Windows/win.ini").is_err());
        assert!(resolve_contained_file(&model, "\\\\server\\share\\file.png").is_err());
        std::fs::remove_dir_all(root).ok();
    }
}
