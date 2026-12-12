use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::models_dir;
use crate::importer::{self, ImportResult};
use crate::safe_io;

const METADATA_FILE: &str = "model.json";
const MAX_METADATA_BYTES: u64 = 64 * 1024;
const MAX_DISPLAY_NAME_CHARS: usize = 96;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    pub name: String,
    pub inp_path: PathBuf,
    pub directory: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ModelMetadata {
    name: String,
}

pub fn list() -> Vec<ModelEntry> {
    list_in(&models_dir())
}

pub fn import(source: &Path) -> Result<ImportResult> {
    import_into(source, &models_dir())
}

pub fn delete(entry: &ModelEntry) -> Result<()> {
    delete_in(&models_dir(), entry)
}

fn list_in(library: &Path) -> Vec<ModelEntry> {
    let mut entries = Vec::new();
    let legacy = library.join("custom.inp");
    if is_regular_file(&legacy) {
        let name = read_metadata_name(&library.join(METADATA_FILE))
            .unwrap_or_else(|| "Imported model".to_owned());
        entries.push(ModelEntry {
            name,
            inp_path: legacy,
            directory: None,
        });
    }

    let Ok(directory) = fs::read_dir(library) else {
        return entries;
    };
    for item in directory.flatten() {
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let directory = item.path();
        let inp_path = directory.join("custom.inp");
        if !is_regular_file(&inp_path) {
            continue;
        }
        let name = read_metadata_name(&directory.join(METADATA_FILE))
            .or_else(|| item.file_name().to_str().map(ToOwned::to_owned))
            .map(|name| display_name(&name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Imported model".to_owned());
        entries.push(ModelEntry {
            name,
            inp_path,
            directory: Some(directory),
        });
    }
    entries.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.inp_path.cmp(&right.inp_path))
    });
    entries
}

fn import_into(source: &Path, library: &Path) -> Result<ImportResult> {
    fs::create_dir_all(library).context("创建模型库目录失败")?;
    let destination = create_model_directory(library, source)?;
    let result = (|| -> Result<ImportResult> {
        let imported = importer::import_model(source, &destination)?;
        let metadata = ModelMetadata {
            name: display_name(&imported.name),
        };
        fs::write(
            destination.join(METADATA_FILE),
            serde_json::to_vec_pretty(&metadata).context("序列化模型元数据失败")?,
        )
        .context("写入模型元数据失败")?;
        Ok(imported)
    })();
    if result.is_err() {
        fs::remove_dir_all(&destination).ok();
    }
    result
}

fn create_model_directory(library: &Path, source: &Path) -> Result<PathBuf> {
    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("model");
    let name = sanitize_component(stem);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    for attempt in 0..10 {
        let suffix = if attempt == 0 {
            format!("{timestamp}")
        } else {
            format!("{timestamp}-{attempt}")
        };
        let destination = library.join(format!("model-{name}-{suffix}"));
        match fs::create_dir(&destination) {
            Ok(()) => return Ok(destination),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error).context("创建模型库条目目录失败"),
        }
    }
    bail!("无法创建唯一的模型库目录")
}

fn delete_in(library: &Path, entry: &ModelEntry) -> Result<()> {
    let root = library.canonicalize().context("解析模型库目录失败")?;
    if let Some(directory) = &entry.directory {
        let target = directory
            .canonicalize()
            .with_context(|| format!("解析模型目录失败：{}", directory.display()))?;
        if target == root || !target.starts_with(&root) {
            bail!("拒绝删除模型库目录之外的路径");
        }
        fs::remove_dir_all(target).context("删除模型目录失败")?;
        return Ok(());
    }

    let legacy_inp = root
        .join("custom.inp")
        .canonicalize()
        .context("解析旧模型路径失败")?;
    let target_inp = entry
        .inp_path
        .canonicalize()
        .with_context(|| format!("解析旧模型路径失败：{}", entry.inp_path.display()))?;
    if target_inp != legacy_inp {
        bail!("拒绝删除模型库之外的旧模型路径");
    }
    for name in ["custom.inp", "custom-background.png", METADATA_FILE] {
        let path = root.join(name);
        if path.exists() {
            fs::remove_file(&path)
                .with_context(|| format!("删除模型文件失败：{}", path.display()))?;
        }
    }
    let key_images = root.join("key-images");
    if key_images.exists() {
        fs::remove_dir_all(&key_images).context("删除旧模型按键图层失败")?;
    }
    Ok(())
}

fn read_metadata_name(path: &Path) -> Option<String> {
    if !is_regular_file(path) {
        return None;
    }
    let bytes = safe_io::read_limited(path, MAX_METADATA_BYTES, "模型元数据").ok()?;
    let metadata: ModelMetadata = serde_json::from_slice(&bytes).ok()?;
    let name = display_name(&metadata.name);
    (!name.is_empty()).then_some(name)
}

fn display_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_DISPLAY_NAME_CHARS)
        .collect()
}

fn sanitize_component(name: &str) -> String {
    let mut sanitized = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .take(48)
        .collect::<String>();
    sanitized = sanitized.trim_matches(['_', '.', ' ']).to_owned();
    if sanitized.is_empty() {
        "model".to_owned()
    } else {
        sanitized
    }
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_file())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "bongo-cat-library-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn imports_lists_and_deletes_a_library_model() {
        let root = temp_root("lifecycle");
        let library = root.join("models");
        let source = root.join("standard.inp");
        fs::create_dir_all(&root).unwrap();
        fs::write(&source, include_bytes!("../assets/models/standard.inp")).unwrap();

        let imported = import_into(&source, &library).expect("library import");
        assert!(imported.inp_path.starts_with(&library));
        let entries = list_in(&library);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "standard");
        assert_eq!(entries[0].inp_path, imported.inp_path);

        delete_in(&library, &entries[0]).expect("library delete");
        assert!(list_in(&library).is_empty());
        assert!(library.is_dir());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn legacy_single_slot_is_listed_and_can_be_deleted() {
        let root = temp_root("legacy");
        let library = root.join("models");
        fs::create_dir_all(&library).unwrap();
        fs::write(
            library.join("custom.inp"),
            include_bytes!("../assets/models/standard.inp"),
        )
        .unwrap();

        let entries = list_in(&library);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].directory.is_none());
        delete_in(&library, &entries[0]).expect("legacy delete");
        assert!(!library.join("custom.inp").exists());
        fs::remove_dir_all(root).ok();
    }
}
