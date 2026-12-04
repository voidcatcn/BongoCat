use std::path::Path;

use anyhow::{Context, Result};
use auto_launch::{AutoLaunch, AutoLaunchBuilder};

use crate::shared::Shared;

const APP_NAME: &str = "BongoCat";

pub fn is_enabled() -> Result<bool> {
    if crate::config::portable_mode() {
        return Ok(false);
    }
    if !launcher()?.is_enabled().context("读取开机自启动状态失败")? {
        return Ok(false);
    }
    #[cfg(target_os = "windows")]
    let matches_current_app = registered_command_matches(&exe_path()?);
    #[cfg(not(target_os = "windows"))]
    let matches_current_app = true;
    Ok(matches_current_app)
}
pub fn set_enabled(enabled: bool) -> Result<()> {
    validate_request(enabled, crate::config::portable_mode())?;
    let launcher = launcher()?;
    if enabled {
        launcher.enable().context("启用开机自启动失败")
    } else {
        launcher.disable().context("关闭开机自启动失败")
    }
}

pub fn sync_shared(shared: &Shared) {
    if crate::config::portable_mode() {
        if shared.settings().autostart {
            shared.update_settings(|settings| settings.autostart = false);
            if let Err(error) = shared.save_settings() {
                eprintln!("保存便携模式开机自启动状态失败: {error}");
            }
        }
        if let Err(error) = set_enabled(false) {
            eprintln!("清理便携模式开机自启动失败: {error:#}");
        }
        return;
    }
    let Ok(enabled) = is_enabled() else {
        return;
    };
    if shared.settings().autostart == enabled {
        return;
    }
    shared.update_settings(|settings| settings.autostart = enabled);
    if let Err(error) = shared.save_settings() {
        eprintln!("保存开机自启动状态失败: {error}");
    }
}

fn validate_request(enabled: bool, portable: bool) -> Result<()> {
    if enabled && portable {
        anyhow::bail!("便携模式不支持开机自启动");
    }
    Ok(())
}

fn launcher() -> Result<AutoLaunch> {
    let path = exe_path()?;
    launcher_for(&path, APP_NAME)
}

fn exe_path() -> Result<std::path::PathBuf> {
    std::env::current_exe().context("无法确定 BongoCat 程序路径")
}

#[cfg(target_os = "windows")]
fn registered_command_matches(path: &Path) -> bool {
    const RUN_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    let Ok(key) = windows_registry::CURRENT_USER.open(RUN_KEY) else {
        return false;
    };
    let Ok(command) = key.get_string(APP_NAME) else {
        return false;
    };
    let command = command.to_ascii_lowercase();
    let path = path.to_string_lossy().to_ascii_lowercase();
    command.contains(&path) && command.contains("--autostart")
}

fn launcher_for(path: &Path, name: &str) -> Result<AutoLaunch> {
    #[cfg(target_os = "windows")]
    let path = format!("\"{}\"", path.display());
    #[cfg(not(target_os = "windows"))]
    let path = path.to_string_lossy().into_owned();
    let mut builder = AutoLaunchBuilder::new();
    builder
        .set_app_name(name)
        .set_app_path(&path)
        .set_args(&["--autostart"]);
    #[cfg(target_os = "windows")]
    builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    builder.build().context("初始化开机自启动失败")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_mode_rejects_enabling_autostart() {
        assert!(validate_request(true, true).is_err());
        assert!(validate_request(false, true).is_ok());
        assert!(validate_request(true, false).is_ok());
    }
}
