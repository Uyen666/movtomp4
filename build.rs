//! Build script to embed the Windows `.ico` icon and version metadata into `.exe` binaries.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/icon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "movtomp4");
            res.set(
                "FileDescription",
                "Lossless-first MOV/MKV to MP4 Smart Remuxer",
            );
            res.set("LegalCopyright", "Copyright (c) 2026 Uyen666 (MIT License)");
            if let Err(err) = res.compile() {
                println!("cargo:warning=Failed to embed Windows icon resource: {err}");
            }
        }
    }
}
