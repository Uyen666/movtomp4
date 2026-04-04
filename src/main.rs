#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // Hide console window in release mode

use eframe::egui;
use rfd::FileDialog;
use std::path::PathBuf;
use std::thread;

enum AppMsg {
    FfmpegReady(bool, String), // success, message
    ConversionDone(bool, String),
}

struct FfmpegApp {
    input_path: Option<PathBuf>,
    status: String,
    ffmpeg_ready: bool,
    is_busy: bool,
    output_dir: Option<PathBuf>,
    receiver: crossbeam_channel::Receiver<AppMsg>,
    sender: crossbeam_channel::Sender<AppMsg>,
}

impl FfmpegApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Customize fonts for Chinese characters support
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "msjh".to_owned(),
            egui::FontData::from_static(include_bytes!("C:/Windows/Fonts/msjh.ttc")), // Microsoft JhengHei 
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "msjh".to_owned());
        cc.egui_ctx.set_fonts(fonts);

        let (sender, receiver) = crossbeam_channel::unbounded();

        let app = Self {
            input_path: None,
            status: "正在檢查並下載 FFmpeg 環境... 請稍候...".to_string(), // Checking FFmpeg...
            ffmpeg_ready: false,
            is_busy: true,
            output_dir: None,
            receiver,
            sender: sender.clone(),
        };

        // 檢查本地是否已經有 ffmpeg.exe
        let tx = sender.clone();
        thread::spawn(move || {
            let ffmpeg_path = std::path::Path::new(".\\ffmpeg.exe");
            if ffmpeg_path.exists() {
                let _ = tx.send(AppMsg::FfmpegReady(true, "FFmpeg 就緒！請拖拉或選擇 MOV 檔案。".to_string()));
            } else {
                let err_msg = "找不到 FFmpeg！\n請確保已將 ffmpeg.exe 放在此程式相同的資料夾內。".to_string();
                let _ = tx.send(AppMsg::FfmpegReady(false, err_msg));
            }
        });

        app
    }

    fn convert_video(&mut self) {
        if let Some(input) = &self.input_path {
            self.is_busy = true;
            self.status = "轉檔中...".to_string();

            let input_path = input.clone();
            let mut output_path = input.clone();
            
            // 如果有自訂輸出資料夾，就改到那裡
            if let Some(dir) = &self.output_dir {
                if let Some(filename) = input_path.file_name() {
                    let mut new_output = dir.clone();
                    new_output.push(filename);
                    output_path = new_output;
                }
            }
            output_path.set_extension("mp4");

            let tx = self.sender.clone();
            
            thread::spawn(move || {
                // 直接使用本地的 ffmpeg.exe
                let mut cmd = std::process::Command::new(".\\ffmpeg.exe");
                cmd.args(["-y", "-i"])
                   .arg(&input_path)
                   .args(["-c", "copy"])
                   .arg(&output_path);
                   
                let result = cmd.spawn();
                    
                match result {
                    Ok(mut child) => {
                        let status = child.wait().unwrap();
                        if status.success() {
                            let _ = tx.send(AppMsg::ConversionDone(true, format!("成功！已儲存至:\n{}", output_path.display())));
                        } else {
                            let _ = tx.send(AppMsg::ConversionDone(false, "轉檔失敗 (詳情請見終端機)".to_string()));
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(AppMsg::ConversionDone(false, format!("執行錯誤: {}", e)));
                    }
                }
            });
        }
    }
}

impl eframe::App for FfmpegApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Handle background thread messages
        if let Ok(msg) = self.receiver.try_recv() {
            match msg {
                AppMsg::FfmpegReady(success, msg) => {
                    self.ffmpeg_ready = success;
                    self.status = msg;
                    self.is_busy = false;
                }
                AppMsg::ConversionDone(_success, msg) => {
                    self.status = msg;
                    self.is_busy = false;
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("無損 MOV 轉 MP4 重頭包裝工具");
            ui.separator();

            if self.is_busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(&self.status);
                });
            } else {
                ui.label(&self.status);
            }

            ui.add_space(20.0);

            // Drag and drop zone area
            let _response = ui.group(|ui| {
                ui.set_min_size(egui::vec2(ui.available_width(), 100.0));
                ui.vertical_centered(|ui| {
                    ui.add_space(30.0);
                    ui.label("你可以將 .mov 檔案拖拉進這個視窗");
                    ui.add_space(10.0);
                    if ui.button("或點擊這裡手動選擇檔案").clicked() {
                        if let Some(path) = FileDialog::new()
                            .add_filter("MOV 影片檔", &["mov", "MOV"])
                            .pick_file() 
                        {
                            self.input_path = Some(path);
                        }
                    }
                    ui.add_space(30.0);
                });
            }).response;

            // Handle drag and drop files
            ctx.input(|i| {
                if !i.raw.dropped_files.is_empty() {
                    let first_file = &i.raw.dropped_files[0];
                    if let Some(path) = &first_file.path {
                        if let Some(ext) = path.extension() {
                            if ext.to_string_lossy().to_lowercase() == "mov" {
                                self.input_path = Some(path.clone());
                            }
                        }
                    }
                }
            });

            ui.add_space(20.0);

            if let Some(input) = &self.input_path {
                ui.label(format!("已選擇檔案: {}", input.display()));
                
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let output_display = if let Some(dir) = &self.output_dir {
                        dir.display().to_string()
                    } else {
                        "與來源檔案相同資料夾".to_string()
                    };
                    ui.label(format!("儲存位置: {}", output_display));
                    if ui.button("更換位置").clicked() {
                        if let Some(path) = FileDialog::new()
                            .pick_folder() 
                        {
                            self.output_dir = Some(path);
                        }
                    }
                    if self.output_dir.is_some() {
                        if ui.button("重設預設").clicked() {
                            self.output_dir = None;
                        }
                    }
                });

                ui.add_space(20.0);
                ui.horizontal_centered(|ui| {
                    if !self.is_busy && self.ffmpeg_ready {
                        if ui.button("開始轉檔！").clicked() {
                            self.convert_video();
                        }
                    }
                });
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([500.0, 400.0])
            .with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };
    
    eframe::run_native(
        "Lossless MOV to MP4 Converter",
        options,
        Box::new(|cc| Box::new(FfmpegApp::new(cc))),
    )
}
