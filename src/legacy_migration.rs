use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use serde::Deserialize;
use serde_json::Value;

use crate::config::{MAX_SCALE, MIN_SCALE, ModelChoice, Settings, models_dir};
use crate::i18n::{Lang, tr};
use crate::importer;

const LEGACY_SETTINGS_FORMAT: &str = "bongocat/settings";
const LEGACY_SESSION_FORMAT: &str = "bongocat/session";
const MIGRATION_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct LegacySource {
    pub root: PathBuf,
    settings: LegacySettings,
    session: Option<LegacySession>,
}

#[derive(Debug)]
pub struct MigrationResult {
    pub settings: Settings,
    pub source: PathBuf,
    pub imported_model: Option<String>,
    pub legacy_autostart: Option<bool>,
    pub notes: Vec<String>,
}

impl MigrationResult {
    pub fn summary(&self, lang: Lang) -> String {
        let mut summary = match lang {
            Lang::Chinese => format!("已从上一代迁移：{}", self.source.display()),
            Lang::English => format!(
                "Migrated from the previous BongoCat: {}",
                self.source.display()
            ),
            Lang::ChineseTraditional => {
                format!("已從上一代 BongoCat 遷移：{}", self.source.display())
            }
            Lang::Japanese => format!(
                "以前の BongoCat から移行しました：{}",
                self.source.display()
            ),
            Lang::Korean => format!(
                "이전 BongoCat에서 마이그레이션했습니다: {}",
                self.source.display()
            ),
        };
        if let Some(model) = &self.imported_model {
            summary.push_str(&match lang {
                Lang::Chinese => format!("；已导入模型 {model}"),
                Lang::English => format!("; imported model {model}"),
                Lang::ChineseTraditional => format!("；已匯入模型 {model}"),
                Lang::Japanese => format!("；モデル {model} をインポートしました"),
                Lang::Korean => format!("; 모델 {model} 가져옴"),
            });
        }
        if !self.notes.is_empty() {
            let separator = match lang {
                Lang::English => "; ",
                Lang::Chinese | Lang::ChineseTraditional | Lang::Japanese | Lang::Korean => "；",
            };
            summary.push_str(separator);
            summary.push_str(&self.notes.join(separator));
        }
        summary
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacySettings {
    format: String,
    schema_version: u32,
    rendering: LegacyRendering,
    window: LegacyWindow,
    application: LegacyApplication,
    model_overrides: Vec<Value>,
    behavior_overrides: Vec<Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyRendering {
    model_mirrored: bool,
    model_flipped_vertically: bool,
    pointer_mirrored: bool,
    pointer_flipped_vertically: bool,
    ignore_pointer_input: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyWindow {
    always_on_top: bool,
    hide_on_pointer_over: bool,
    random_expression: bool,
    random_motion: bool,
    random_audio: bool,
    hide_delay_seconds: f64,
    hide_fade_seconds: f64,
    click_through: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyApplication {
    launch_at_login: bool,
    launch_at_login_as_admin: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacySession {
    format: String,
    schema_version: u32,
    window: LegacySessionWindow,
    active_model_id: Option<String>,
    additional_model_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacySessionWindow {
    scale_percent: f64,
    opacity_percent: f64,
    position: Option<LegacyPosition>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyPosition {
    x: i32,
    y: i32,
}

impl LegacySource {
    fn load(root: &Path) -> Option<Self> {
        let settings_path = root.join("config").join("settings.json");
        let bytes = fs::read(&settings_path).ok()?;
        let settings: LegacySettings = serde_json::from_slice(&bytes).ok()?;
        if !settings.format.is_empty() && settings.format != LEGACY_SETTINGS_FORMAT {
            return None;
        }
        if settings.schema_version > 1 {
            return None;
        }
        let session_path = root.join("state").join("session.json");
        let session = fs::read(&session_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<LegacySession>(&bytes).ok())
            .filter(|session| session.format.is_empty() || session.format == LEGACY_SESSION_FORMAT);
        Some(Self {
            root: root.to_path_buf(),
            settings,
            session,
        })
    }
}

pub fn detect() -> Option<LegacySource> {
    legacy_roots()
        .into_iter()
        .find_map(|root| LegacySource::load(&root))
}
pub fn migrate(
    mut settings: Settings,
    source: &LegacySource,
    lang: Lang,
) -> Result<MigrationResult> {
    let legacy = &source.settings;
    settings.mirror = legacy.rendering.model_mirrored;
    settings.flip_vertical = legacy.rendering.model_flipped_vertically;
    settings.mirror_pointer_x = legacy.rendering.pointer_mirrored;
    settings.mirror_pointer_y = legacy.rendering.pointer_flipped_vertically;
    settings.ignore_pointer = legacy.rendering.ignore_pointer_input;

    settings.fade_on_hover = legacy.window.hide_on_pointer_over;
    if legacy.window.hide_on_pointer_over {
        settings.hover_opacity = 0.0;
    }
    settings.always_on_top = legacy.window.always_on_top;
    settings.hover_delay_ms = seconds_to_millis(legacy.window.hide_delay_seconds, 0, 2_000);
    settings.fade_ms = seconds_to_millis(legacy.window.hide_fade_seconds, 80, 2_000);

    let mut notes = Vec::new();
    if legacy.window.random_expression || legacy.window.random_motion || legacy.window.random_audio
    {
        notes.push(
            tr(
                lang,
                "随机表情、动作和音频暂未迁移",
                "Random expressions, motions, and audio were not migrated",
            )
            .to_owned(),
        );
    }

    if legacy.window.click_through == Some(false) {
        notes.push(tr(lang, "上一代非穿透交互模式未迁移，新版仍由移动模式控制穿透", "The previous non-click-through interaction mode was not migrated; movement mode still controls click-through").to_owned());
    }
    if legacy.application.launch_at_login_as_admin == Some(true) {
        notes.push(
            tr(
                lang,
                "管理员自启改为当前用户自启",
                "Administrator startup was changed to current-user startup",
            )
            .to_owned(),
        );
    }
    if !legacy.model_overrides.is_empty() || !legacy.behavior_overrides.is_empty() {
        notes.push(
            tr(
                lang,
                "模型缩略图与行为覆盖需在新版重新设置",
                "Model thumbnails and behavior overrides must be set again in the new version",
            )
            .to_owned(),
        );
    }
    let mut imported_model = None;
    if let Some(session) = &source.session {
        settings.scale = (session.window.scale_percent as f32 / 100.0).clamp(MIN_SCALE, MAX_SCALE);
        settings.opacity = (session.window.opacity_percent as f32 / 100.0).clamp(0.01, 1.0);
        if let Some(position) = session.window.position {
            settings.position = Some((position.x, position.y));
        }

        if let Some(model_id) = session.active_model_id.as_deref() {
            match builtin_model_choice(model_id) {
                Some(choice) => settings.model_choice = choice,
                None => match import_active_custom_model(&source.root, model_id) {
                    Ok(imported) => {
                        settings.model_choice = ModelChoice::Custom;
                        settings.custom_model_name = Some(model_id.to_owned());
                        settings.custom_model_path = Some(imported.inp_path);
                        imported_model = Some(model_id.to_owned());
                    }
                    Err(error) => {
                        notes.push(if lang == Lang::Chinese {
                            format!("当前自定义模型未能迁移：{error}")
                        } else {
                            format!("The current custom model could not be migrated: {error}")
                        });
                        settings.model_choice = ModelChoice::Auto;
                    }
                },
            }
        }
        if !session.additional_model_ids.is_empty() {
            notes.push(
                tr(
                    lang,
                    "其他模型库条目需在设置页手动导入",
                    "Other model-library entries must be imported manually from Settings",
                )
                .to_owned(),
            );
        }
    }

    settings.legacy_migration_version = MIGRATION_VERSION;
    settings.clamp();
    Ok(MigrationResult {
        settings,
        source: source.root.clone(),
        imported_model,
        legacy_autostart: Some(legacy.application.launch_at_login),
        notes,
    })
}

fn builtin_model_choice(model_id: &str) -> Option<ModelChoice> {
    match model_id.to_ascii_lowercase().as_str() {
        "auto" => Some(ModelChoice::Auto),
        "standard" => Some(ModelChoice::Standard),
        "keyboard" => Some(ModelChoice::Keyboard),
        "gamepad" => Some(ModelChoice::Gamepad),
        _ => None,
    }
}

fn import_active_custom_model(root: &Path, model_id: &str) -> Result<importer::ImportResult> {
    if model_id.is_empty()
        || model_id == "."
        || model_id == ".."
        || model_id.contains(['/', '\\', ':'])
    {
        return Err(anyhow!("模型 id 不安全：{model_id}"));
    }
    let model_root = root.join("models").join(model_id);
    let manifest = find_model_manifest(&model_root)
        .ok_or_else(|| anyhow!("在 {} 中找不到 model3.json", model_root.display()))?;
    importer::import_model(&manifest, &models_dir())
}

fn find_model_manifest(root: &Path) -> Option<PathBuf> {
    let direct = root.join("cat.model3.json");
    if direct.is_file() {
        return Some(direct);
    }
    let resources = root.join("resources");
    if let Ok(entries) = fs::read_dir(&resources) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".model3.json"))
            {
                return Some(path);
            }
        }
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let entries = fs::read_dir(&directory).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|name| name.to_str()) != Some("resources") {
                    stack.push(path);
                }
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".model3.json"))
            {
                return Some(path);
            }
        }
    }
    None
}

fn seconds_to_millis(seconds: f64, minimum: u32, maximum: u32) -> u32 {
    if !seconds.is_finite() {
        return minimum;
    }
    (seconds * 1_000.0)
        .round()
        .clamp(f64::from(minimum), f64::from(maximum)) as u32
}
fn legacy_roots() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|root| vec![root.join("BongoCat")])
            .unwrap_or_default();
    }

    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| {
                vec![
                    home.join("Library")
                        .join("Application Support")
                        .join("BongoCat"),
                ]
            })
            .unwrap_or_default();
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            });
        return root
            .map(|root| vec![root.join("BongoCat")])
            .unwrap_or_default();
    }

    #[allow(unreachable_code)]
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_fixture() -> &'static str {
        r#"{
          "format": "bongocat/settings",
          "schemaVersion": 1,
          "rendering": {
            "modelMirrored": true,
            "modelFlippedVertically": true,
            "pointerMirrored": true,
            "pointerFlippedVertically": true,
            "ignorePointerInput": true
          },
          "window": {
            "alwaysOnTop": false,
            "hideOnPointerOver": true,
            "hideDelaySeconds": 0.4,
            "hideFadeSeconds": 0.7
          },
          "application": {"launchAtLogin": true}
        }"#
    }

    fn session_fixture() -> &'static str {
        r#"{
          "format": "bongocat/session",
          "schemaVersion": 1,
          "window": {
            "scalePercent": 55.0,
            "opacityPercent": 90.0,
            "position": {"x": 120, "y": 340}
          },
          "activeModelId": "standard",
          "additionalModelIds": []
        }"#
    }

    #[test]
    fn reads_and_maps_previous_generation_settings() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-legacy-migration-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::create_dir_all(root.join("state")).unwrap();
        std::fs::write(root.join("config/settings.json"), legacy_fixture()).unwrap();
        std::fs::write(root.join("state/session.json"), session_fixture()).unwrap();

        let source = LegacySource::load(&root).expect("legacy source");
        let migrated = migrate(Settings::default(), &source, Lang::Chinese).expect("migration");
        assert!(migrated.settings.mirror);
        assert!(migrated.settings.flip_vertical);
        assert!(migrated.settings.mirror_pointer_x);
        assert!(migrated.settings.mirror_pointer_y);
        assert!(migrated.settings.ignore_pointer);
        assert!(!migrated.settings.always_on_top);
        assert_eq!(migrated.settings.hover_opacity, 0.0);
        assert_eq!(migrated.settings.hover_delay_ms, 400);
        assert_eq!(migrated.settings.fade_ms, 700);
        assert!((migrated.settings.scale - 0.55).abs() < 1e-6);
        assert!((migrated.settings.opacity - 0.90).abs() < 1e-6);
        assert_eq!(migrated.settings.position, Some((120, 340)));
        assert_eq!(migrated.settings.model_choice, ModelChoice::Standard);
        assert_eq!(migrated.settings.legacy_migration_version, 1);
        assert_eq!(migrated.legacy_autostart, Some(true));

        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn second_migration_is_idempotent() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-legacy-idempotent-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("config")).unwrap();
        std::fs::write(root.join("config/settings.json"), legacy_fixture()).unwrap();
        let source = LegacySource::load(&root).expect("legacy source");
        let first = migrate(Settings::default(), &source, Lang::Chinese).expect("first migration");
        let second =
            migrate(first.settings.clone(), &source, Lang::Chinese).expect("second migration");
        assert_eq!(
            serde_json::to_value(&first.settings).unwrap(),
            serde_json::to_value(&second.settings).unwrap()
        );
        std::fs::remove_dir_all(root).ok();
    }
}
