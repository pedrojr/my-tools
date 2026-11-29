// In release builds, do not open a console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod highlight;
mod json;

fn main() -> eframe::Result {
    let cfg = config::Config::load();
    cfg.language.set();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("JSON Formatter")
        .with_min_inner_size([640.0, 400.0])
        .with_drag_and_drop(true)
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/json.png")).unwrap_or_default());
    // Reopen where the user left the window, or centered at the default size.
    let saved = cfg.window.filter(common::window::WindowState::on_screen);
    viewport = match saved {
        Some(s) => viewport.with_position([s.x, s.y]).with_inner_size([s.w, s.h]).with_maximized(s.maximized),
        None => viewport.with_inner_size([1200.0, 760.0]),
    };
    let options = eframe::NativeOptions { viewport, centered: saved.is_none(), ..Default::default() };
    let file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    eframe::run_native(
        "JSON Formatter",
        options,
        Box::new(|cc| Ok(Box::new(app::JsonApp::new(cc, cfg).with_file(file)))),
    )
}
