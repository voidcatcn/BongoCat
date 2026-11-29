use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use mint_core::inp::write_inp_ext;
use mint_core::moc3::Moc3;
use mint_core::model::Model;
use serde_json::{Value, json};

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

    let name = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Custom Model")
        .trim_end_matches(".model3")
        .to_owned();

    let (inp, background) = match extension.as_str() {
        "inp" => (
            patch_inp(fs::read(source)?, &name, None)?,
            find_background(source),
        ),
        "moc3" => convert_live2d(source, &name)?,
        "json" => {
            let manifest = source;
            let moc = moc_from_manifest(manifest)?;
            convert_with_manifest(&moc, manifest, &name)?
        }
        _ => bail!("不支持的模型格式：请选择 .moc3、.model3.json 或 .inp"),
    };

    let inp_path = destination.join("custom.inp");
    fs::write(&inp_path, inp).context("写入自定义 Inox2D 模型失败")?;

    let background_path = destination.join("custom-background.png");
    if let Some(background) = background {
        fs::copy(&background, &background_path).context("复制自定义模型背景失败")?;
    } else if background_path.exists() {
        fs::remove_file(&background_path).ok();
    }

    copy_key_images(source, destination)?;

    Ok(ImportResult { name, inp_path })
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
    let manifest_json: Value = serde_json::from_slice(
        &fs::read(manifest).with_context(|| format!("读取 {} 失败", manifest.display()))?,
    )
    .with_context(|| format!("解析 {} 失败", manifest.display()))?;
    let directory = manifest.parent().unwrap_or_else(|| Path::new("."));
    let textures = manifest_json["FileReferences"]["Textures"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|texture| {
            let path = directory.join(texture.as_str().unwrap_or_default().replace('\\', "/"));
            image::open(&path)
                .map(|image| image.into_rgba8())
                .with_context(|| format!("读取模型纹理失败：{}", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    if textures.is_empty() {
        bail!("模型没有可用纹理");
    }

    let moc = Moc3::parse(
        &fs::read(moc_path)
            .with_context(|| format!("读取 Live2D 模型失败：{}", moc_path.display()))?,
    )
    .map_err(|error| anyhow!("解析 Live2D 模型失败：{error}"))?;
    let mut model = Model::new(&moc);
    model.hide_default_hidden(moc_path);
    let mut raw = Vec::new();
    write_inp_ext(
        &moc,
        &mut model,
        &textures,
        &mint_core::inp::sidecars(moc_path),
        &mut raw,
    )
    .context("转换为 Inochi2D 失败")?;
    let inp = patch_inp(
        raw,
        name,
        Some((moc.canvas.width as u32, moc.canvas.height as u32)),
    )?;
    Ok((inp, find_background(manifest)))
}

fn moc_from_manifest(manifest: &Path) -> Result<PathBuf> {
    let value: Value = serde_json::from_slice(&fs::read(manifest).context("读取模型清单失败")?)
        .context("解析模型清单失败")?;
    let moc = value["FileReferences"]["Moc"]
        .as_str()
        .ok_or_else(|| anyhow!("模型清单缺少 FileReferences.Moc"))?;
    Ok(manifest
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(moc.replace('\\', "/")))
}

fn find_manifest_for_moc(moc: &Path) -> Result<PathBuf> {
    let direct = moc.with_extension("model3.json");
    if direct.exists() {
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
        let Ok(value) = fs::read(&path)
            .ok()
            .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
            .ok_or(())
        else {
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
    let target = destination.join("key-images");
    if target.exists() {
        fs::remove_dir_all(&target).context("清理旧自定义模型按键图层失败")?;
    }

    let root = source.parent().unwrap_or_else(|| Path::new("."));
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
        let target_directory = target.join(side);
        fs::create_dir_all(&target_directory).context("创建自定义模型按键图层目录失败")?;
        for entry in fs::read_dir(&source_directory)
            .with_context(|| format!("读取按键图层目录失败：{}", source_directory.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|value| value.to_str()) == Some("png") {
                fs::copy(&path, target_directory.join(entry.file_name()))
                    .with_context(|| format!("复制按键图层失败：{}", path.display()))?;
            }
        }
    }
    Ok(())
}
fn find_background(source: &Path) -> Option<PathBuf> {
    let directory = source.parent().unwrap_or_else(|| Path::new("."));
    [
        directory.join("resources").join("background.png"),
        directory.join("background.png"),
        directory.join("custom-background.png"),
    ]
    .into_iter()
    .find(|path| path.exists())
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
        .expect("INP payload is an object")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_previous_key_artwork_with_the_model() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-key-image-import-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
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
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-import-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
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
    fn external_old_live2d_package_can_be_imported() {
        let Ok(manifest) = std::env::var("BONGO_TEST_MODEL3") else {
            return;
        };
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-live2d-import-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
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
