#![windows_subsystem = "windows"]

mod core;
mod gui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([1120.0, 660.0])
            .with_title("Project Builder — VRChat avatar project builder"),
        ..Default::default()
    };

    eframe::run_native(
        "VRC Project Builder",
        options,
        Box::new(|cc| Ok(Box::new(gui::App::new(cc)))),
    )
}