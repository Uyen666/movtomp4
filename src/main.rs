#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod i18n;

use app::RemuxApp;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;

const ICON_RGBA_64: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    if ICON_RGBA_64.len() == 64 * 64 * 4 {
        Some(Arc::new(egui::IconData {
            rgba: ICON_RGBA_64.to_vec(),
            width: 64,
            height: 64,
        }))
    } else {
        None
    }
}

fn main() -> eframe::Result<()> {
    // Support dragging files or folders directly onto the executable icon.
    let initial_paths: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([780.0, 580.0])
        .with_min_inner_size([620.0, 460.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "movtomp4 - Smart Lossless Remuxer",
        options,
        Box::new(move |cc| Box::new(RemuxApp::new(cc, initial_paths))),
    )
}
