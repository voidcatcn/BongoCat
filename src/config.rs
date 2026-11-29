use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const DEFAULT_HOVER_OPACITY: f32 = 0.14;
const DEFAULT_FADE_MS: u32 = 360;
const DEFAULT_IDLE_HIDE_DELAY_MS: u32 = 60_000;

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
            legacy_migration_version: 0,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = config_path();
        let mut settings = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .unwrap_or_default();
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
        self.scale = self.scale.clamp(0.5, 1.6);
        self.gamepad_dead_zone = self.gamepad_dead_zone.clamp(0.0, 0.9);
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

pub fn config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let root = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(not(target_os = "windows"))]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    root.join("BongoCat").join("settings.json")
}

pub fn models_dir() -> PathBuf {
    config_path()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("models")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_files_gain_legacy_input_defaults() {
        let mut settings: Settings = serde_json::from_str("{}").expect("empty settings");
        settings.clamp();
        assert!(!settings.ignore_keyboard);
        assert!(!settings.ignore_pointer);
        assert!(!settings.ignore_gamepad);
        assert!(!settings.show_all_pressed_keys);
        assert!((settings.gamepad_dead_zone - 0.18).abs() < f32::EPSILON);
    }
}
