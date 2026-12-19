#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use dualsave::app::DualSaveApp;
use dualsave::config::AppConfig;
use dualsave::logging;
use dualsave::storage::AppPaths;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let paths = AppPaths::system_default();
    let _ = paths.ensure_dirs();
    let config = AppConfig::load(&paths).unwrap_or_default();
    logging::init(&paths.logs_dir(), &config.log_level);
    tracing::info!("DualSave {} starting", env!("CARGO_PKG_VERSION"));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("DualSave")
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([880.0, 560.0]);
    match eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(err) => tracing::warn!("window icon could not be decoded: {err}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "DualSave",
        options,
        Box::new(move |cc| Ok(Box::new(DualSaveApp::new(cc, paths, config)))),
    )
}
