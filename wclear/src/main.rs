// In release builds, do not open a console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fsrule;
mod rules;
mod task;

#[cfg(windows)]
mod app;
mod config;
#[cfg(windows)]
mod elevate;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod leftovers;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod volcache;

#[cfg(windows)]
fn main() -> eframe::Result {
    let cfg = config::Config::load();
    cfg.language.set();
    let title =
        if elevate::is_elevated() { common::tr("wclear (administrador)", "wclear (administrator)") } else { "wclear" };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([920.0, 720.0])
            .with_min_inner_size([560.0, 420.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/wclear.png")).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("wclear", options, Box::new(|cc| Ok(Box::new(app::WclearApp::new(cc, cfg)))))
}

#[cfg(not(windows))]
fn main() {
    eprintln!("wclear only runs on Windows.");
}
