// In release builds, do not open a console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod highlight;
mod json;

fn main() -> eframe::Result {
    let cfg = config::Config::load();
    cfg.language.set();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("JSON Formatter")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/json.png")).unwrap_or_default()),
        ..Default::default()
    };
    let file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    eframe::run_native(
        "JSON Formatter",
        options,
        Box::new(|cc| Ok(Box::new(app::JsonApp::new(cc, cfg).with_file(file)))),
    )
}
