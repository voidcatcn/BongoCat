#![deny(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod action_api;
mod app;
mod autostart;
mod cache_policy;
mod config;
mod i18n;
mod icon;
mod importer;
mod input;
mod key_images;
mod legacy_migration;
mod model;
mod model_library;
mod platform_memory;
mod render;
mod rig;
mod safe_io;
mod shared;
mod stability;
mod touch_input;
mod tray;
mod typing_stats;
mod update;

use app::build_windows;
use config::Settings;
use shared::Shared;

fn main() {
    stability::install_panic_hook();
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
        match legacy_migration::migrate(settings.clone(), &source, settings.language.resolve()) {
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
        action_api::spawn(shared.clone());
    }
    let _tray: Option<tray::AppTray> = if rune::is_headless() {
        None
    } else {
        tray::create(shared.clone())
    };

    rune::run_windows(move |displays| {
        let pet = build_windows(shared.clone(), displays, start_hidden)
            .unwrap_or_else(|error| panic!("无法创建 BongoCat 窗口: {error:#}"));
        vec![pet.boxed()]
    });
}

fn configure_render_threads() {
    let requested = std::env::var("BONGO_RENDER_THREADS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|threads| (1..=8).contains(threads));
    let threads = requested.unwrap_or_else(|| {
        std::thread::available_parallelism()
            .map(|threads| threads.get().min(2))
            .unwrap_or(1)
    });
    if let Err(error) = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|index| format!("bongo-render-{index}"))
        .build_global()
    {
        eprintln!("初始化渲染线程池失败: {error}");
    }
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
