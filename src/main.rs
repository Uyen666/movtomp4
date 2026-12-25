#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;

use app::RemuxApp;
use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    // Support dragging files or folders directly onto the executable icon.
    let initial_paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 560.0])
            .with_min_inner_size([600.0, 440.0]),
        ..Default::default()
    };

    eframe::run_native(
        "movtomp4 - 智慧無損影音重封裝工具",
        options,
        Box::new(move |cc| Box::new(RemuxApp::new(cc, initial_paths))),
    )
}
