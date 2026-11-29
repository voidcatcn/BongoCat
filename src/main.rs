#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod icon;
mod importer;
mod input;
mod key_images;
mod legacy_migration;
mod model;
mod render;
mod rig;
mod shared;
mod tray;

use app::build_windows;
use config::Settings;
use shared::Shared;

fn main() {
    configure_render_threads();

    if let Some(output) = icon_output_argument() {
        if let Err(error) = icon::generate_icon_assets(&output) {
            eprintln!("生成 BongoCat 图标失败: {error:#}");
            std::process::exit(1);
        }
        println!("BongoCat 图标已渲染到 {}", output.display());
        return;
    }

    let start_hidden = std::env::args_os().any(|arg| arg == "--autostart");
    let had_settings = config::config_path().exists();
    let mut settings = Settings::load();
    if !rune::is_headless()
        && !had_settings
        && let Some(source) = legacy_migration::detect()
    {
        match legacy_migration::migrate(settings.clone(), &source) {
            Ok(result) => {
                settings = result.settings;
                if let Err(error) = settings.save() {
                    eprintln!("保存上一代迁移设置失败: {error}");
                }
            }
            Err(error) => eprintln!("自动迁移上一代设置失败: {error:#}"),
        }
    }
    let shared = Shared::new(settings);
    if !rune::is_headless() {
        autostart::sync_shared(&shared);
        input::spawn(shared.clone());
    }
    let _tray: Option<tray::AppTray> = if rune::is_headless() {
        None
    } else {
        tray::create(shared.clone())
    };

    rune::run_windows(move |displays| {
        let (pet, settings) =
            build_windows(shared.clone(), displays, start_hidden).unwrap_or_else(|error| {
                panic!("无法创建 BongoCat 窗口: {error:#}");
            });
        vec![pet.boxed(), settings.boxed()]
    });
}

fn configure_render_threads() {
    let threads = std::thread::available_parallelism()
        .map(|threads| threads.get().min(4))
        .unwrap_or(2);
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|index| format!("bongo-render-{index}"))
        .build_global();
}
fn icon_output_argument() -> Option<std::path::PathBuf> {
    let mut args = std::env::args_os();
    while let Some(argument) = args.next() {
        if argument == "--render-icon" {
            return args.next().map(std::path::PathBuf::from);
        }
    }
    None
}
