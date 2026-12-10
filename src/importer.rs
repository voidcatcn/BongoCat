use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use mint_core::inp::write_inp_ext;
use mint_core::moc3::Moc3;
use mint_core::model::Model;
use serde_json::{Value, json};
use zip::ZipArchive;

use crate::safe_io::{self, MAX_MANIFEST_BYTES, MAX_MODEL_BYTES, MAX_PNG_BYTES};

const MAX_TEXTURES: usize = 64;
const MAX_TEXTURE_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_KEY_IMAGES: usize = 256;
const MAX_KEY_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_KEY_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 4096;
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ARCHIVE_FILE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug)]
pub struct ImportResult {
    pub name: String,
    pub inp_path: PathBuf,
}

pub fn import_model(source: &Path, destination: &Path) -> Result<ImportResult> {
    fs::create_dir_all(destination).context("创建自定义模型目录失败")?;
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "zip" {
        return import_legacy_zip(source, destination);
    }
    import_model_file(source, destination, None)
}

fn import_model_file(
    source: &Path,
    destination: &Path,
    name_override: Option<String>,
) -> Result<ImportResult> {
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let name = name_override.unwrap_or_else(|| {
        source
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Custom Model")
            .trim_end_matches(".model3")
            .to_owned()
    });

    let staging = create_staging_directory(destination)?;
    let result = (|| -> Result<()> {
        let (inp, background) = match extension.as_str() {
            "inp" => (
                patch_inp(
                    safe_io::read_limited(source, MAX_MODEL_BYTES, "Inox2D 模型")?,
                    &name,
                    None,
                )?,
                find_background(source),
            ),
            "moc3" => convert_live2d(source, &name)?,
            "json" => {
                let manifest = source;
                let moc = moc_from_manifest(manifest)?;
                convert_with_manifest(&moc, manifest, &name)?
            }
            _ => bail!("不支持的模型格式：请选择 .zip、.moc3、.model3.json 或 .inp"),
        };

        fs::write(staging.join("custom.inp"), inp).context("写入自定义 Inox2D 模型失败")?;
        if let Some(background) = background {
            let bytes = safe_io::read_limited(&background, MAX_PNG_BYTES, "自定义模型背景")?;
            safe_io::decode_png_limited(&bytes, "自定义模型背景")?;
            fs::write(staging.join("custom-background.png"), bytes)
                .context("写入自定义模型背景失败")?;
        }
        copy_key_images(source, &staging)?;
        Ok(())
    })();

    if let Err(error) = result {
        remove_path(&staging).ok();
        return Err(error);
    }

    if let Err(error) = commit_staged_import(destination, &staging) {
        remove_path(&staging).ok();
        return Err(error);
    }

    Ok(ImportResult {
        name,
        inp_path: destination.join("custom.inp"),
    })
}

fn import_legacy_zip(source: &Path, destination: &Path) -> Result<ImportResult> {
    let extraction = create_archive_extraction_directory(destination)?;
    let result = (|| -> Result<ImportResult> {
        let manifest = extract_legacy_zip_model(source, &extraction)?;
        let name = source
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Custom Model")
            .to_owned();
        import_model_file(&manifest, destination, Some(name))
    })();
    remove_path(&extraction).ok();
    result
}

fn create_archive_extraction_directory(destination: &Path) -> Result<PathBuf> {
    let extraction = destination.join(format!(
        ".zip-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    ));
    fs::create_dir(&extraction)
        .with_context(|| format!("创建 ZIP 导入临时目录失败：{}", extraction.display()))?;
    Ok(extraction)
}

fn extract_legacy_zip_model(source: &Path, extraction: &Path) -> Result<PathBuf> {
    let file =
        File::open(source).with_context(|| format!("打开 ZIP 模型包失败：{}", source.display()))?;
    let mut archive = ZipArchive::new(file)
        .with_context(|| format!("解析 ZIP 模型包失败：{}", source.display()))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        bail!("ZIP 模型包文件数量超过上限（最大 {MAX_ARCHIVE_ENTRIES} 个）");
    }
    let names = archive
        .file_names()
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    let manifest_name = select_legacy_zip_manifest(&names)
        .ok_or_else(|| anyhow!("ZIP 中没有找到 Live2D .model3.json 模型"))?;
    let manifest_directory = manifest_name
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory);
    let directory_prefix = format!("{}/", manifest_directory.trim_end_matches('/'));
    let mut total_bytes = 0u64;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .with_context(|| format!("读取 ZIP 条目失败：索引 {index}"))?;
        let Some(relative) = entry.enclosed_name() else {
            bail!("ZIP 包含不安全的文件路径：{}", entry.name());
        };
        let normalized = relative.to_string_lossy().replace('\\', "/");
        let inside_model = normalized == manifest_name
            || (manifest_directory.is_empty() || normalized.starts_with(&directory_prefix));
        if !inside_model {
            continue;
        }
        if entry.is_dir() {
            fs::create_dir_all(extraction.join(&relative))?;
            continue;
        }
        let size = entry.size();
        if size > MAX_ARCHIVE_FILE_BYTES {
            bail!("ZIP 内单个文件超过大小上限：{}", entry.name());
        }
        total_bytes = total_bytes.saturating_add(size);
        if total_bytes > MAX_ARCHIVE_BYTES {
            bail!("ZIP 解压后总大小超过上限（最大 512 MiB）");
        }
        let target = extraction.join(&relative);
        if !target.starts_with(extraction) {
            bail!("ZIP 文件路径越出临时目录：{}", entry.name());
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut bytes = Vec::with_capacity(size.min(MAX_ARCHIVE_FILE_BYTES) as usize);
        entry
            .by_ref()
            .take(MAX_ARCHIVE_FILE_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)
            .with_context(|| format!("解压 ZIP 文件失败：{}", entry.name()))?;
        if bytes.len() as u64 > MAX_ARCHIVE_FILE_BYTES {
            bail!("ZIP 内单个文件超过大小上限：{}", entry.name());
        }
        fs::write(&target, bytes)
            .with_context(|| format!("写入 ZIP 解压文件失败：{}", target.display()))?;
    }

    let manifest = extraction.join(manifest_name.replace('\\', "/"));
    if !manifest.is_file() {
        bail!("ZIP 中未能解压出模型清单");
    }
    Ok(manifest)
}

fn select_legacy_zip_manifest(names: &[String]) -> Option<String> {
    let normalized = names
        .iter()
        .filter(|name| name.to_ascii_lowercase().ends_with(".model3.json"))
        .map(|name| {
            (
                name.replace('\\', "/"),
                name.to_ascii_lowercase().replace('\\', "/"),
            )
        })
        .collect::<Vec<_>>();
    normalized
        .iter()
        .find(|(_, lower)| lower.contains("/img/standard/cat_model/"))
        .or_else(|| {
            normalized
                .iter()
                .find(|(_, lower)| lower.contains("/img/standard/"))
        })
        .or_else(|| normalized.first())
        .map(|(original, _)| original.clone())
}

fn create_staging_directory(destination: &Path) -> Result<PathBuf> {
    let staging = destination.join(format!(
        ".import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    ));
    fs::create_dir(&staging)
        .with_context(|| format!("创建模型导入临时目录失败：{}", staging.display()))?;
    Ok(staging)
}

fn commit_staged_import(destination: &Path, staging: &Path) -> Result<()> {
    let backup = destination.join(format!(
        ".import-backup-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos())
    ));
    fs::create_dir(&backup).context("创建模型导入回滚目录失败")?;

    let names = ["custom.inp", "custom-background.png", "key-images"];
    let mut backed_up = Vec::new();
    let mut installed = Vec::new();
    let result = (|| -> Result<()> {
        for name in names {
            let target = destination.join(name);
            if target.exists() {
                fs::rename(&target, backup.join(name))
                    .with_context(|| format!("备份旧模型资源失败：{}", target.display()))?;
                backed_up.push(name);
            }
        }
        for name in names {
            let source = staging.join(name);
            if source.exists() {
                fs::rename(&source, destination.join(name))
                    .with_context(|| format!("安装新模型资源失败：{}", source.display()))?;
                installed.push(name);
            }
        }
        Ok(())
    })();

    if let Err(error) = result {
        let mut rollback_errors = Vec::new();
        for name in installed.into_iter().rev() {
            if let Err(error) = remove_path(&destination.join(name)) {
                rollback_errors.push(format!("{name}: {error}"));
            }
        }
        for name in backed_up.into_iter().rev() {
            if let Err(error) = fs::rename(backup.join(name), destination.join(name)) {
                rollback_errors.push(format!("{name}: {error}"));
            }
        }
        remove_path(&backup).ok();
        if rollback_errors.is_empty() {
            return Err(error);
        }
        bail!("{error:#}；回滚旧模型失败：{}", rollback_errors.join("；"));
    }

    remove_path(&backup).ok();
    remove_path(staging).ok();
    Ok(())
}

fn convert_live2d(source: &Path, name: &str) -> Result<(Vec<u8>, Option<PathBuf>)> {
    let manifest = find_manifest_for_moc(source)?;
    convert_with_manifest(source, &manifest, name)
}

fn convert_with_manifest(
    moc_path: &Path,
    manifest: &Path,
    name: &str,
) -> Result<(Vec<u8>, Option<PathBuf>)> {
    let manifest_json: Value = serde_json::from_slice(&safe_io::read_limited(
        manifest,
        MAX_MANIFEST_BYTES,
        "模型清单",
    )?)
    .with_context(|| format!("解析 {} 失败", manifest.display()))?;
    let directory = manifest.parent().unwrap_or_else(|| Path::new("."));
    let texture_refs = manifest_json["FileReferences"]["Textures"]
        .as_array()
        .ok_or_else(|| anyhow!("模型清单缺少 FileReferences.Textures"))?;
    if texture_refs.len() > MAX_TEXTURES {
        bail!("模型纹理数量超过上限（最大 {MAX_TEXTURES} 个）");
    }
    let mut textures = Vec::with_capacity(texture_refs.len());
    let mut texture_pixels = 0u64;
    for texture in texture_refs {
        let texture = texture
            .as_str()
            .ok_or_else(|| anyhow!("模型清单包含无效纹理路径"))?;
        let path = safe_io::resolve_contained_file(directory, texture)?;
        let image = safe_io::load_png_file(&path, "模型纹理")?;
        texture_pixels =
            texture_pixels.saturating_add(u64::from(image.width()) * u64::from(image.height()));
        if texture_pixels > MAX_TEXTURE_PIXELS {
            bail!("模型纹理像素总量超过上限（最大 1600 万像素）");
        }
        textures.push(image);
    }
    if textures.is_empty() {
        bail!("模型没有可用纹理");
    }

    let moc_bytes = safe_io::read_limited(moc_path, MAX_MODEL_BYTES, "Live2D 模型")?;
    let moc = Moc3::parse(&moc_bytes).map_err(|error| anyhow!("解析 Live2D 模型失败：{error}"))?;
    let mut model = Model::new(&moc);
    model.hide_default_hidden(moc_path);
    let mut raw = Vec::new();
    write_inp_ext(&moc, &mut model, &textures, &[], &mut raw).context("转换为 Inochi2D 失败")?;
    let inp = patch_inp(
        raw,
        name,
        Some((moc.canvas.width as u32, moc.canvas.height as u32)),
    )?;
    Ok((inp, find_background(manifest)))
}

fn moc_from_manifest(manifest: &Path) -> Result<PathBuf> {
    let value: Value = serde_json::from_slice(&safe_io::read_limited(
        manifest,
        MAX_MANIFEST_BYTES,
        "模型清单",
    )?)
    .context("解析模型清单失败")?;
    let moc = value["FileReferences"]["Moc"]
        .as_str()
        .ok_or_else(|| anyhow!("模型清单缺少 FileReferences.Moc"))?;
    let directory = manifest.parent().unwrap_or_else(|| Path::new("."));
    safe_io::resolve_contained_file(directory, moc)
}

fn find_manifest_for_moc(moc: &Path) -> Result<PathBuf> {
    let direct = moc.with_extension("model3.json");
    if direct.is_file() {
        return Ok(direct);
    }
    let directory = moc.parent().unwrap_or_else(|| Path::new("."));
    let mut found = Vec::new();
    for entry in fs::read_dir(directory)
        .context("扫描模型目录失败")?
        .flatten()
    {
        let path = entry.path();
        if !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".model3.json"))
        {
            continue;
        }
        let Ok(data) = safe_io::read_limited(&path, MAX_MANIFEST_BYTES, "模型清单") else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&data) else {
            continue;
        };
        let Some(reference) = value["FileReferences"]["Moc"].as_str() else {
            continue;
        };
        if Path::new(reference)
            .file_name()
            .is_some_and(|name| name == moc.file_name().unwrap_or_default())
        {
            found.push(path);
        }
    }
    match found.len() {
        0 => bail!("同目录下没有找到引用此 .moc3 的 model3.json"),
        1 => Ok(found.remove(0)),
        _ => bail!("找到多个 model3.json，请直接选择对应的 .model3.json"),
    }
}

fn copy_key_images(source: &Path, destination: &Path) -> Result<()> {
    let root = source
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .context("解析模型目录失败")?;
    let target = destination.join("key-images");
    let mut count = 0usize;
    let mut total_bytes = 0u64;
    let mut total_pixels = 0u64;

    for (side, candidates) in [
        (
            "left",
            ["resources/left-keys", "key-images/left", "left-keys"],
        ),
        (
            "right",
            ["resources/right-keys", "key-images/right", "right-keys"],
        ),
    ] {
        let Some(source_directory) = candidates
            .into_iter()
            .map(|candidate| root.join(candidate))
            .find(|candidate| candidate.is_dir())
        else {
            continue;
        };
        let source_directory = source_directory
            .canonicalize()
            .with_context(|| format!("解析按键图层目录失败：{}", source_directory.display()))?;
        if !source_directory.starts_with(&root) {
            bail!("按键图层目录越出模型目录：{}", source_directory.display());
        }

        let target_directory = target.join(side);
        fs::create_dir_all(&target_directory).context("创建自定义模型按键图层目录失败")?;
        for entry in fs::read_dir(&source_directory)
            .with_context(|| format!("读取按键图层目录失败：{}", source_directory.display()))?
        {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("png") {
                continue;
            }
            count += 1;
            if count > MAX_KEY_IMAGES {
                bail!("按键图层数量超过上限（最大 {MAX_KEY_IMAGES} 个）");
            }
            let bytes = safe_io::read_limited(&path, MAX_PNG_BYTES, "按键图层")?;
            total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            if total_bytes > MAX_KEY_IMAGE_BYTES {
                bail!("按键图层总大小超过上限（最大 64 MiB）");
            }
            let image = safe_io::decode_png_limited(&bytes, "按键图层")?;
            total_pixels =
                total_pixels.saturating_add(u64::from(image.width()) * u64::from(image.height()));
            if total_pixels > MAX_KEY_IMAGE_PIXELS {
                bail!("按键图层像素总量超过上限（最大 1600 万像素）");
            }
            fs::write(target_directory.join(entry.file_name()), bytes)
                .with_context(|| format!("复制按键图层失败：{}", path.display()))?;
        }
    }
    Ok(())
}

fn find_background(source: &Path) -> Option<PathBuf> {
    let directory = source.parent().unwrap_or_else(|| Path::new("."));
    [
        "resources/background.png",
        "background.png",
        "custom-background.png",
    ]
    .into_iter()
    .find_map(|candidate| safe_io::resolve_contained_file(directory, candidate).ok())
}

fn patch_inp(data: Vec<u8>, name: &str, canvas: Option<(u32, u32)>) -> Result<Vec<u8>> {
    if data.len() < 12 || &data[..8] != b"TRNSRTS\0" {
        bail!("不是有效的 Inochi2D INP 文件");
    }
    let length = u32::from_be_bytes(data[8..12].try_into()?) as usize;
    let payload_end = 12usize
        .checked_add(length)
        .ok_or_else(|| anyhow!("INP 参数长度溢出"))?;
    let payload = data
        .get(12..payload_end)
        .ok_or_else(|| anyhow!("INP 参数被截断"))?;
    let mut json: Value = serde_json::from_slice(payload).context("解析 INP 参数失败")?;
    let meta = json
        .get_mut("meta")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| anyhow!("INP 缺少 meta"))?;
    meta.insert("name".into(), json!(name));
    meta.insert("version".into(), json!("1.0"));
    meta.insert(
        "rigger".into(),
        json!(meta.get("rigger").cloned().unwrap_or(json!("MINT"))),
    );
    meta.insert(
        "artist".into(),
        json!(
            meta.get("artist")
                .cloned()
                .unwrap_or(json!("BongoCat custom model"))
        ),
    );
    meta.insert("rights".into(), Value::Null);
    meta.insert("copyright".into(), Value::Null);
    meta.insert("licenseURL".into(), Value::Null);
    meta.insert("contact".into(), Value::Null);
    meta.insert("reference".into(), Value::Null);
    meta.insert("thumbnailId".into(), json!(0));
    meta.insert("preservePixels".into(), json!(false));
    if let Some((width, height)) = canvas {
        meta.insert("bongoCanvas".into(), json!([width, height]));
    }
    json.as_object_mut()
        .ok_or_else(|| anyhow!("INP 参数根节点必须是对象"))?
        .insert(
            "physics".into(),
            json!({"pixelsPerMeter": 1000.0, "gravity": 9.8}),
        );
    remove_empty_masks(&mut json);

    let payload = serde_json::to_vec(&json).context("序列化 INP 参数失败")?;
    let mut out = Vec::with_capacity(12 + payload.len() + data.len() - payload_end);
    out.extend_from_slice(b"TRNSRTS\0");
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&data[payload_end..]);
    Ok(out)
}

fn remove_empty_masks(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map
                .get("masks")
                .is_some_and(|masks| masks.as_array().is_some_and(Vec::is_empty))
            {
                map.remove("masks");
            }
            for value in map.values_mut() {
                remove_empty_masks(value);
            }
        }
        Value::Array(values) => {
            for value in values {
                remove_empty_masks(value);
            }
        }
        _ => {}
    }
}

fn remove_path(path: &Path) -> std::io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "bongo-cat-import-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn imports_previous_key_artwork_with_the_model() {
        let root = temp_root("key-images");
        let source_directory = root.join("source");
        let resources = source_directory.join("resources").join("left-keys");
        let destination = root.join("models");
        std::fs::create_dir_all(&resources).unwrap();
        std::fs::write(
            source_directory.join("cat.inp"),
            include_bytes!("../assets/models/keyboard.inp"),
        )
        .unwrap();
        std::fs::write(
            resources.join("KeyA.png"),
            include_bytes!("../assets/key-images/left/KeyA.png"),
        )
        .unwrap();

        import_model(&source_directory.join("cat.inp"), &destination)
            .expect("model and key artwork should import");
        assert!(
            destination
                .join("key-images")
                .join("left")
                .join("KeyA.png")
                .exists()
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn imports_an_inp_model_into_the_custom_slot() {
        let root = temp_root("inp");
        let source = root.join("source.inp");
        let destination = root.join("models");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&source, include_bytes!("../assets/models/standard.inp")).unwrap();

        let imported = import_model(&source, &destination).expect("import should succeed");
        assert_eq!(imported.name, "source");
        assert!(imported.inp_path.exists());
        let data = std::fs::read(&imported.inp_path).unwrap();
        crate::model::load_inp(&data).expect("imported model should parse");

        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn failed_import_preserves_previous_model() {
        let root = temp_root("preserve");
        let destination = root.join("models");
        std::fs::create_dir_all(&destination).unwrap();
        let existing = destination.join("custom.inp");
        std::fs::write(&existing, b"previous model").unwrap();
        let invalid = root.join("invalid.inp");
        std::fs::write(&invalid, b"not an inp").unwrap();

        assert!(import_model(&invalid, &destination).is_err());
        assert_eq!(std::fs::read(&existing).unwrap(), b"previous model");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn manifest_paths_cannot_escape_the_model_directory() {
        let root = temp_root("manifest-path");
        let model = root.join("model");
        std::fs::create_dir_all(&model).unwrap();
        let manifest = model.join("cat.model3.json");
        std::fs::write(&manifest, r#"{"FileReferences":{"Moc":"../outside.moc3"}}"#).unwrap();

        assert!(moc_from_manifest(&manifest).is_err());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn legacy_zip_prefers_the_standard_live2d_model() {
        let names = vec![
            "skin/img/keyboard/cat_model/keyboard.model3.json".to_owned(),
            "skin/img/standard/cat_model/cat.model3.json".to_owned(),
            "skin/img/gamepad/cat_model/cat.model3.json".to_owned(),
        ];
        assert_eq!(
            select_legacy_zip_manifest(&names).as_deref(),
            Some("skin/img/standard/cat_model/cat.model3.json")
        );
    }

    #[test]
    fn external_legacy_zip_package_can_be_imported() {
        let Ok(archive) = std::env::var("BONGO_TEST_LEGACY_ZIP") else {
            return;
        };
        let root = temp_root("legacy-zip");
        let destination = root.join("models");
        let imported = import_model(Path::new(&archive), &destination)
            .expect("legacy BongoCat ZIP package should import");
        assert!(!imported.name.is_empty());
        let data = std::fs::read(&imported.inp_path).unwrap();
        let model = crate::model::load_inp(&data).expect("converted model should parse");
        assert!(model.canvas.x > 0.0 && model.canvas.y > 0.0);

        let mut renderer = crate::render::CatRenderer::new().expect("renderer");
        renderer
            .set_custom_model(Some(&imported.inp_path))
            .expect("converted model should load");
        let state = crate::render::VisualState {
            scene: crate::render::SceneKind::Custom,
            left_paw: 0.0,
            right_paw: 0.0,
            keyboard_left: 0.0,
            keyboard_right: 0.0,
            wave: 0.0,
            flip_vertical: false,
            pointer: glam::Vec2::ZERO,
            left_stick: glam::Vec2::ZERO,
            right_stick: glam::Vec2::ZERO,
            opacity: 1.0,
        };
        let frame = renderer
            .render(612, 354, 0.0, 0.0, &state, &[])
            .expect("converted model should render");
        assert!(
            frame.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
            "converted model should produce visible pixels"
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn external_old_live2d_package_can_be_imported() {
        let Ok(manifest) = std::env::var("BONGO_TEST_MODEL3") else {
            return;
        };
        let root = temp_root("live2d");
        let destination = root.join("models");
        let imported = import_model(Path::new(&manifest), &destination)
            .expect("previous Live2D package should import");
        let data = std::fs::read(&imported.inp_path).unwrap();
        let model = crate::model::load_inp(&data).expect("converted model should parse");
        assert!(model.canvas.x > 0.0 && model.canvas.y > 0.0);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn patches_a_converted_model_payload() {
        let data = include_bytes!("../assets/models/standard.inp").to_vec();
        let patched = patch_inp(data, "Imported", Some((612, 354))).expect("patch should succeed");
        let length = u32::from_be_bytes(patched[8..12].try_into().unwrap()) as usize;
        let payload: Value = serde_json::from_slice(&patched[12..12 + length]).unwrap();
        assert_eq!(payload["meta"]["name"], "Imported");
        assert_eq!(payload["physics"]["pixelsPerMeter"], 1000.0);
    }
}
