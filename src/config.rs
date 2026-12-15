use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

const DEFAULT_HOVER_OPACITY: f32 = 0.14;
const DEFAULT_FADE_MS: u32 = 360;
const DEFAULT_IDLE_HIDE_DELAY_MS: u32 = 60_000;
pub const MIN_SCALE: f32 = 0.10;
pub const MAX_SCALE: f32 = 3.0;
pub const MIN_FPS: u32 = 10;
pub const MAX_FPS: u32 = 144;
pub const MIN_RENDER_QUALITY: u32 = 50;
pub const MAX_RENDER_QUALITY: u32 = 200;
pub const MIN_RESOURCE_BUDGET: u32 = 1;
pub const MAX_RESOURCE_BUDGET: u32 = 100;
pub const MAX_ACTION_API_APP_NAME_CHARS: usize = 80;
pub const MAX_ACTION_API_AUTHORIZATIONS: usize = 32;
const DEFAULT_RENDER_QUALITY: u32 = 100;
const DEFAULT_RESOURCE_BUDGET: u32 = 100;
const DEFAULT_FPS: u32 = 30;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ActionApiAuthorization {
    pub app: String,
    pub token_hash: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelChoice {
    #[default]
    Auto,
    Standard,
    Keyboard,
    Gamepad,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub fade_on_hover: bool,
    pub hover_delay_ms: u32,
    pub hover_opacity: f32,
    pub fade_ms: u32,
    pub idle_hide: bool,
    pub idle_hide_delay_ms: u32,
    pub opacity: f32,
    pub mirror: bool,
    pub flip_vertical: bool,
    pub mirror_pointer_x: bool,
    pub mirror_pointer_y: bool,
    pub always_on_top: bool,
    pub scale: f32,
    pub fps_limit: u32,
    pub render_quality: u32,
    pub cpu_budget_percent: u32,
    pub ram_budget_percent: u32,
    pub gpu_budget_percent: u32,
    pub position: Option<(i32, i32)>,
    pub model_choice: ModelChoice,
    pub custom_model_path: Option<PathBuf>,
    pub custom_model_name: Option<String>,
    pub ignore_keyboard: bool,
    pub ignore_pointer: bool,
    pub ignore_gamepad: bool,
    pub show_all_pressed_keys: bool,
    pub gamepad_dead_zone: f32,
    pub autostart: bool,
    pub auto_check_updates: bool,
    pub typing_characters: u64,
    pub typing_stats_enabled: bool,
    pub action_api_enabled: bool,
    pub action_api_authorizations: Vec<ActionApiAuthorization>,
    pub language: Language,
    pub legacy_migration_version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fade_on_hover: true,
            hover_delay_ms: 0,
            hover_opacity: DEFAULT_HOVER_OPACITY,
            fade_ms: DEFAULT_FADE_MS,
            idle_hide: false,
            idle_hide_delay_ms: DEFAULT_IDLE_HIDE_DELAY_MS,
            opacity: 1.0,
            mirror: false,
            flip_vertical: false,
            mirror_pointer_x: false,
            mirror_pointer_y: false,
            always_on_top: true,
            scale: 0.88,
            fps_limit: DEFAULT_FPS,
            render_quality: DEFAULT_RENDER_QUALITY,
            cpu_budget_percent: DEFAULT_RESOURCE_BUDGET,
            ram_budget_percent: DEFAULT_RESOURCE_BUDGET,
            gpu_budget_percent: DEFAULT_RESOURCE_BUDGET,
            position: None,
            model_choice: ModelChoice::Auto,
            custom_model_path: None,
            custom_model_name: None,
            ignore_keyboard: false,
            ignore_pointer: false,
            ignore_gamepad: false,
            show_all_pressed_keys: false,
            gamepad_dead_zone: 0.18,
            autostart: false,
            auto_check_updates: true,
            typing_characters: 0,
            typing_stats_enabled: false,
            action_api_enabled: true,
            action_api_authorizations: Vec::new(),
            language: Language::Auto,
            legacy_migration_version: 0,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = config_path();
        let mut settings = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(settings) => settings,
                Err(error) => {
                    eprintln!("读取设置失败，已使用默认设置: {error}");
                    if let Some(backup) = backup_invalid_settings(&path) {
                        eprintln!("损坏的设置已备份到 {}", backup.display());
                    }
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                eprintln!("读取设置文件失败，已使用默认设置: {error}");
                Self::default()
            }
        };
        settings.clamp();
        settings
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, json)?;
        fs::rename(temporary, path)
    }

    pub fn clamp(&mut self) {
        self.hover_delay_ms = self.hover_delay_ms.min(2_000);
        self.hover_opacity = self.hover_opacity.clamp(0.0, 1.0);
        self.fade_ms = self.fade_ms.clamp(80, 2_000);
        self.idle_hide_delay_ms = self.idle_hide_delay_ms.clamp(5_000, 600_000);
        self.opacity = self.opacity.clamp(0.01, 1.0);
        self.scale = self.scale.clamp(MIN_SCALE, MAX_SCALE);
        self.fps_limit = self.fps_limit.clamp(MIN_FPS, MAX_FPS);
        self.render_quality = self
            .render_quality
            .clamp(MIN_RENDER_QUALITY, MAX_RENDER_QUALITY);
        self.cpu_budget_percent = self
            .cpu_budget_percent
            .clamp(MIN_RESOURCE_BUDGET, MAX_RESOURCE_BUDGET);
        self.ram_budget_percent = self
            .ram_budget_percent
            .clamp(MIN_RESOURCE_BUDGET, MAX_RESOURCE_BUDGET);
        self.gpu_budget_percent = self
            .gpu_budget_percent
            .clamp(MIN_RESOURCE_BUDGET, MAX_RESOURCE_BUDGET);
        self.gamepad_dead_zone = self.gamepad_dead_zone.clamp(0.0, 0.9);
        self.action_api_authorizations.retain_mut(|authorization| {
            authorization.app = authorization
                .app
                .chars()
                .filter(|character| !character.is_control())
                .take(MAX_ACTION_API_APP_NAME_CHARS)
                .collect::<String>()
                .trim()
                .to_owned();
            authorization.token_hash = authorization.token_hash.trim().to_ascii_lowercase();
            !authorization.app.is_empty()
                && authorization.token_hash.len() == 64
                && authorization
                    .token_hash
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
        });
        let excess = self
            .action_api_authorizations
            .len()
            .saturating_sub(MAX_ACTION_API_AUTHORIZATIONS);
        if excess > 0 {
            self.action_api_authorizations.drain(..excess);
        }
        if self.model_choice == ModelChoice::Custom
            && !self
                .custom_model_path
                .as_ref()
                .is_some_and(|path| path.exists())
        {
            self.model_choice = ModelChoice::Auto;
        }
    }
}

fn backup_invalid_settings(path: &Path) -> Option<PathBuf> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let backup = path.with_extension(format!("json.invalid-{timestamp}"));
    fs::rename(path, &backup).ok().map(|()| backup)
}

pub fn config_path() -> PathBuf {
    config_root().join("settings.json")
}

pub fn models_dir() -> PathBuf {
    config_root().join("models")
}

pub fn portable_mode() -> bool {
    portable_root().is_some()
}

fn config_root() -> PathBuf {
    portable_root().unwrap_or_else(appdata_root)
}

fn portable_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|executable| portable_root_from_executable(&executable))
}

fn portable_root_from_executable(executable: &std::path::Path) -> Option<PathBuf> {
    let directory = executable.parent()?;
    if directory.join(".aip-install.toml").is_file() {
        return None;
    }
    directory
        .join("portable")
        .is_file()
        .then(|| directory.to_path_buf())
}

fn appdata_root() -> PathBuf {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    root.join("BongoCat")
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_marker_selects_the_executable_directory() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-portable-config-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let executable = root.join("BongoCat.exe");
        std::fs::write(&executable, []).unwrap();
        assert_eq!(portable_root_from_executable(&executable), None);
        std::fs::write(root.join("portable"), []).unwrap();
        assert_eq!(
            portable_root_from_executable(&executable),
            Some(root.clone())
        );
        std::fs::write(root.join(".aip-install.toml"), []).unwrap();
        assert_eq!(portable_root_from_executable(&executable), None);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn invalid_settings_are_backed_up_before_defaults_are_used() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-invalid-settings-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("settings.json");
        std::fs::write(&path, b"{not json").unwrap();
        let backup = backup_invalid_settings(&path).expect("backup path");
        assert!(!path.exists());
        assert!(backup.exists());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn model_scale_accepts_the_full_supported_range() {
        let mut settings = Settings {
            scale: 0.1,
            ..Settings::default()
        };
        settings.clamp();
        assert_eq!(settings.scale, MIN_SCALE);
        settings.scale = 8.0;
        settings.clamp();
        assert_eq!(settings.scale, MAX_SCALE);
    }

    #[test]
    fn frame_limit_is_clamped_to_the_supported_range() {
        let mut settings = Settings {
            fps_limit: 1,
            ..Settings::default()
        };
        settings.clamp();
        assert_eq!(settings.fps_limit, MIN_FPS);
        settings.fps_limit = 1_000;
        settings.clamp();
        assert_eq!(settings.fps_limit, MAX_FPS);
    }

    #[test]
    fn render_quality_is_clamped_to_the_supported_range() {
        let mut settings = Settings {
            render_quality: 1,
            ..Settings::default()
        };
        settings.clamp();
        assert_eq!(settings.render_quality, MIN_RENDER_QUALITY);
        settings.render_quality = 1_000;
        settings.clamp();
        assert_eq!(settings.render_quality, MAX_RENDER_QUALITY);
    }
    #[test]
    fn resource_budgets_are_clamped_to_the_supported_range() {
        let mut settings = Settings {
            cpu_budget_percent: 0,
            ram_budget_percent: 1_000,
            gpu_budget_percent: 50,
            ..Settings::default()
        };
        settings.clamp();
        assert_eq!(settings.cpu_budget_percent, MIN_RESOURCE_BUDGET);
        assert_eq!(settings.ram_budget_percent, MAX_RESOURCE_BUDGET);
        assert_eq!(settings.gpu_budget_percent, 50);
    }

    #[test]
    fn older_settings_files_gain_legacy_input_defaults() {
        let mut settings: Settings = serde_json::from_str("{}").expect("empty settings");
        assert!(!settings.typing_stats_enabled);
        settings.clamp();
        assert!(!settings.ignore_keyboard);
        assert!(!settings.ignore_pointer);
        assert!(!settings.ignore_gamepad);
        assert!(!settings.show_all_pressed_keys);
        assert!((settings.gamepad_dead_zone - 0.18).abs() < f32::EPSILON);
        assert_eq!(settings.cpu_budget_percent, DEFAULT_RESOURCE_BUDGET);
        assert_eq!(settings.ram_budget_percent, DEFAULT_RESOURCE_BUDGET);
        assert_eq!(settings.gpu_budget_percent, DEFAULT_RESOURCE_BUDGET);
        assert_eq!(settings.language, Language::Auto);
        assert!(settings.action_api_enabled);
        assert!(settings.action_api_authorizations.is_empty());
    }

    #[test]
    fn action_api_authorizations_are_sanitized_and_hashes_are_strict() {
        let valid_hash = "A".repeat(64);
        let mut settings = Settings {
            action_api_authorizations: vec![
                ActionApiAuthorization {
                    app: "  App\u{7} Name  ".to_owned(),
                    token_hash: format!("  {valid_hash}  "),
                },
                ActionApiAuthorization {
                    app: "Invalid hash".to_owned(),
                    token_hash: "deadbeef".to_owned(),
                },
                ActionApiAuthorization {
                    app: "\u{1}\u{2}".to_owned(),
                    token_hash: "b".repeat(64),
                },
            ],
            ..Settings::default()
        };
        settings.clamp();
        assert_eq!(settings.action_api_authorizations.len(), 1);
        let authorization = &settings.action_api_authorizations[0];
        assert_eq!(authorization.app, "App Name");
        assert_eq!(authorization.token_hash, "a".repeat(64));

        let mut many = Settings {
            action_api_authorizations: (0..40)
                .map(|index| ActionApiAuthorization {
                    app: format!("App {index}"),
                    token_hash: "b".repeat(64),
                })
                .collect(),
            ..Settings::default()
        };
        many.clamp();
        assert_eq!(
            many.action_api_authorizations.len(),
            MAX_ACTION_API_AUTHORIZATIONS
        );
        assert_eq!(many.action_api_authorizations.first().unwrap().app, "App 8");
        assert_eq!(many.action_api_authorizations.last().unwrap().app, "App 39");
    }
}
