//! Cross-platform runtime CJK system font discovery and loading for `egui`.

use eframe::egui;
use std::path::PathBuf;

/// Returns ordered candidate system font paths for the current operating system.
///
/// The list prioritizes Traditional/Simplified Chinese sans-serif fonts so CJK UI
/// labels render cleanly without bundling proprietary font files at compile time.
pub fn candidate_cjk_font_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let fonts_dir = windir.join("Fonts");
        vec![
            fonts_dir.join("msjh.ttc"),    // Microsoft JhengHei (Traditional Chinese)
            fonts_dir.join("msyh.ttc"),    // Microsoft YaHei (Simplified Chinese)
            fonts_dir.join("mingliu.ttc"), // MingLiU
            fonts_dir.join("simsun.ttc"),  // SimSun
            fonts_dir.join("kaiu.ttf"),    // DFKai-SB
        ]
    }

    #[cfg(target_os = "macos")]
    {
        vec![
            PathBuf::from("/System/Library/Fonts/PingFang.ttc"),
            PathBuf::from("/System/Library/Fonts/STHeiti Medium.ttc"),
            PathBuf::from("/System/Library/Fonts/STHeiti Light.ttc"),
            PathBuf::from("/System/Library/Fonts/Hiragino Sans GB.ttc"),
            PathBuf::from("/Library/Fonts/Arial Unicode.ttf"),
        ]
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        vec![
            PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
            PathBuf::from("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
            PathBuf::from("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc"),
            PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansTC-Regular.otf"),
            PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"),
            PathBuf::from("/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc"),
        ]
    }
}

/// Loads the first available system CJK font at runtime and installs it into `ctx`.
///
/// Returns `Some(path)` if a system font was loaded, or `None` if no candidate
/// font was readable (falling back safely to `egui`'s bundled default fonts).
pub fn install_system_cjk_fonts(ctx: &egui::Context) -> Option<PathBuf> {
    for path in candidate_cjk_font_paths() {
        if let Ok(bytes) = std::fs::read(&path) {
            let mut fonts = egui::FontDefinitions::default();
            let font_name = "system_cjk".to_owned();
            fonts
                .font_data
                .insert(font_name.clone(), egui::FontData::from_owned(bytes));

            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, font_name.clone());

            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push(font_name);

            ctx.set_fonts(fonts);
            return Some(path);
        }
    }
    None
}
