//! Interactive `egui` desktop UI for batch smart remuxing.

use crate::fonts::install_system_cjk_fonts;
use crate::i18n::Lang;
use crossbeam_channel::{Receiver, Sender};
use eframe::egui;
use movtomp4::ffmpeg::{
    choose_strategy, collect_video_files, convert_file, discover_ffmpeg, format_bytes,
    open_folder_in_file_manager, probe_media, ConvertError, ConvertOptions, ConvertResult,
    FfmpegLocation, MediaInfo, OverwritePolicy, RemuxStrategy, SUPPORTED_EXTENSIONS,
};
use rfd::FileDialog;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone)]
enum ProbeState {
    Pending,
    Ready(MediaInfo),
    Error(String),
}

#[derive(Debug, Clone)]
enum JobState {
    Queued,
    Running { progress: f32 },
    Done(ConvertResult),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone)]
struct QueueItem {
    id: u64,
    input_path: PathBuf,
    probe: ProbeState,
    job: JobState,
}

enum AppMsg {
    FfmpegDetected(Option<FfmpegLocation>),
    ItemProbed {
        id: u64,
        result: Result<MediaInfo, String>,
    },
    ItemStarted {
        id: u64,
    },
    ItemProgress {
        id: u64,
        progress: f32,
    },
    ItemFinished {
        id: u64,
        result: Result<ConvertResult, ConvertError>,
    },
    BatchFinished {
        succeeded: usize,
        failed: usize,
        cancelled: bool,
        total_bytes: u64,
        total_secs: f64,
        all_video_lossless: bool,
    },
}

/// Main `eframe` application state.
pub struct RemuxApp {
    lang: Lang,
    dark_mode: bool,
    ffmpeg: Option<FfmpegLocation>,
    checking_ffmpeg: bool,
    status_banner: String,
    options: ConvertOptions,
    queue: Vec<QueueItem>,
    next_id: u64,
    is_converting: bool,
    cancel_flag: Arc<AtomicBool>,
    batch_total: usize,
    batch_completed: usize,
    last_output_dir: Option<PathBuf>,
    sender: Sender<AppMsg>,
    receiver: Receiver<AppMsg>,
    egui_ctx: egui::Context,
}

impl RemuxApp {
    /// Initializes the GUI, installs runtime system CJK fonts, discovers FFmpeg,
    /// and optionally preloads initial dropped files/folders.
    pub fn new(cc: &eframe::CreationContext<'_>, initial_paths: Vec<PathBuf>) -> Self {
        let _loaded_font = install_system_cjk_fonts(&cc.egui_ctx);
        let lang = Lang::detect_system();
        let dark_mode = cc.egui_ctx.style().visuals.dark_mode;

        let (sender, receiver) = crossbeam_channel::unbounded();
        let mut app = Self {
            lang,
            dark_mode,
            ffmpeg: None,
            checking_ffmpeg: true,
            status_banner: lang
                .t("正在偵測 FFmpeg 環境...", "Detecting FFmpeg...")
                .to_string(),
            options: ConvertOptions::default(),
            queue: Vec::new(),
            next_id: 1,
            is_converting: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            batch_total: 0,
            batch_completed: 0,
            last_output_dir: None,
            sender,
            receiver,
            egui_ctx: cc.egui_ctx.clone(),
        };

        if !initial_paths.is_empty() {
            app.enqueue_paths(&initial_paths);
        }

        app.refresh_ffmpeg(None);
        app
    }

    fn refresh_ffmpeg(&mut self, custom_path: Option<PathBuf>) {
        self.checking_ffmpeg = true;
        self.status_banner = self
            .lang
            .t("正在偵測 FFmpeg 環境...", "Detecting FFmpeg...")
            .to_string();
        let tx = self.sender.clone();
        let ctx = self.egui_ctx.clone();

        thread::spawn(move || {
            let detected = discover_ffmpeg(custom_path.as_deref());
            let _ = tx.send(AppMsg::FfmpegDetected(detected));
            ctx.request_repaint();
        });
    }

    fn enqueue_paths(&mut self, raw_paths: &[PathBuf]) {
        let expanded = collect_video_files(raw_paths);
        let ignored_files = raw_paths
            .iter()
            .filter(|p| p.is_file() && !expanded.contains(p))
            .count();

        let existing: HashSet<PathBuf> = self.queue.iter().map(|q| q.input_path.clone()).collect();
        let mut newly_added: Vec<(u64, PathBuf)> = Vec::new();

        for path in expanded {
            if existing.contains(&path) {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            self.queue.push(QueueItem {
                id,
                input_path: path.clone(),
                probe: ProbeState::Pending,
                job: JobState::Queued,
            });
            newly_added.push((id, path));
        }

        if !newly_added.is_empty() {
            self.status_banner = if ignored_files > 0 {
                match self.lang {
                    Lang::ZhTw => format!(
                        "已加入 {} 個影片檔（已略過 {} 個不支援格式）。",
                        newly_added.len(),
                        ignored_files
                    ),
                    Lang::En => format!(
                        "Added {} video(s) ({} unsupported file(s) skipped).",
                        newly_added.len(),
                        ignored_files
                    ),
                }
            } else {
                match self.lang {
                    Lang::ZhTw => {
                        format!("已加入 {} 個影片檔，正在分析編碼資訊...", newly_added.len())
                    }
                    Lang::En => {
                        format!("Added {} video(s). Probing codecs...", newly_added.len())
                    }
                }
            };
            self.spawn_probe_batch(newly_added);
        } else if ignored_files > 0 {
            self.status_banner = match self.lang {
                Lang::ZhTw => format!(
                    "略過 {} 個不支援檔案（支援格式：{}）。",
                    ignored_files,
                    SUPPORTED_EXTENSIONS.join(", ")
                ),
                Lang::En => format!(
                    "Skipped {} unsupported file(s) (supported: {}).",
                    ignored_files,
                    SUPPORTED_EXTENSIONS.join(", ")
                ),
            };
        } else if !raw_paths.is_empty() {
            self.status_banner = self
                .lang
                .t(
                    "未發現新的支援影片檔（可能已在佇列中或資料夾內無相容檔案）。",
                    "No new supported video files found (already queued or empty folder).",
                )
                .to_string();
        }
    }

    fn spawn_probe_batch(&self, items: Vec<(u64, PathBuf)>) {
        let Some(ffmpeg_loc) = &self.ffmpeg else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let ffmpeg_path = ffmpeg_loc.path.clone();
        let tx = self.sender.clone();
        let ctx = self.egui_ctx.clone();

        thread::spawn(move || {
            for (id, path) in items {
                let result = probe_media(&ffmpeg_path, &path);
                let _ = tx.send(AppMsg::ItemProbed { id, result });
                ctx.request_repaint();
            }
        });
    }

    fn probe_pending_items(&self) {
        let pending: Vec<(u64, PathBuf)> = self
            .queue
            .iter()
            .filter(|q| matches!(q.probe, ProbeState::Pending | ProbeState::Error(_)))
            .map(|q| (q.id, q.input_path.clone()))
            .collect();
        self.spawn_probe_batch(pending);
    }

    fn start_batch_conversion(&mut self) {
        let Some(ffmpeg_loc) = &self.ffmpeg else {
            self.status_banner = self
                .lang
                .t("尚未設定 FFmpeg，無法開始轉檔。", "FFmpeg is not configured.")
                .to_string();
            return;
        };

        let jobs: Vec<(u64, PathBuf, Option<MediaInfo>)> = self
            .queue
            .iter_mut()
            .filter(|item| !matches!(item.job, JobState::Done(_)))
            .map(|item| {
                item.job = JobState::Queued;
                let info = match &item.probe {
                    ProbeState::Ready(m) => Some(m.clone()),
                    _ => None,
                };
                (item.id, item.input_path.clone(), info)
            })
            .collect();

        if jobs.is_empty() {
            self.status_banner = self
                .lang
                .t("佇列中沒有待處理的檔案。", "No pending files in queue.")
                .to_string();
            return;
        }

        self.is_converting = true;
        self.batch_total = jobs.len();
        self.batch_completed = 0;
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        self.status_banner = match self.lang {
            Lang::ZhTw => format!("開始批次處理 {} 個檔案...", self.batch_total),
            Lang::En => format!("Processing {} file(s)...", self.batch_total),
        };

        let ffmpeg_path = ffmpeg_loc.path.clone();
        let options = self.options.clone();
        let cancel_flag = Arc::clone(&self.cancel_flag);
        let tx = self.sender.clone();
        let ctx = self.egui_ctx.clone();

        thread::spawn(move || {
            let mut succeeded = 0usize;
            let mut failed = 0usize;
            let mut cancelled = false;
            let mut total_bytes = 0u64;
            let mut total_secs = 0.0f64;
            let mut all_video_lossless = true;

            for (id, input_path, cached_info) in jobs {
                if cancel_flag.load(Ordering::Relaxed) {
                    cancelled = true;
                    break;
                }

                let _ = tx.send(AppMsg::ItemStarted { id });
                ctx.request_repaint();

                let tx_prog = tx.clone();
                let ctx_prog = ctx.clone();
                let mut last_sent = -1.0_f32;

                let result = convert_file(
                    &ffmpeg_path,
                    &input_path,
                    cached_info.as_ref(),
                    &options,
                    &cancel_flag,
                    |progress| {
                        if (progress - last_sent).abs() >= 0.01 || progress >= 1.0 {
                            last_sent = progress;
                            let _ = tx_prog.send(AppMsg::ItemProgress { id, progress });
                            ctx_prog.request_repaint();
                        }
                    },
                );

                match &result {
                    Ok(res) => {
                        succeeded += 1;
                        total_bytes = total_bytes.saturating_add(res.input_size);
                        total_secs += res.elapsed_secs;
                        if matches!(res.strategy, RemuxStrategy::TranscodeH264 { .. }) {
                            all_video_lossless = false;
                        }
                    }
                    Err(ConvertError::Cancelled) => cancelled = true,
                    Err(_) => failed += 1,
                }

                let _ = tx.send(AppMsg::ItemFinished { id, result });
                ctx.request_repaint();

                if cancelled {
                    break;
                }
            }

            let _ = tx.send(AppMsg::BatchFinished {
                succeeded,
                failed,
                cancelled,
                total_bytes,
                total_secs,
                all_video_lossless,
            });
            ctx.request_repaint();
        });
    }

    fn process_messages(&mut self) {
        while let Ok(msg) = self.receiver.try_recv() {
            match msg {
                AppMsg::FfmpegDetected(loc) => {
                    self.checking_ffmpeg = false;
                    self.ffmpeg = loc;
                    if let Some(found) = &self.ffmpeg {
                        self.status_banner = match self.lang {
                            Lang::ZhTw => format!(
                                "FFmpeg 就緒（{}），拖曳影片或資料夾即可開始無損封裝。",
                                self.lang.ffmpeg_source(found.source)
                            ),
                            Lang::En => format!(
                                "FFmpeg ready ({}). Drop video files or folders to remux losslessly.",
                                self.lang.ffmpeg_source(found.source)
                            ),
                        };
                        self.probe_pending_items();
                    } else {
                        self.status_banner = self
                            .lang
                            .t(
                                "找不到 FFmpeg！請將 ffmpeg 放在程式同目錄、加入系統 PATH，或手動指定。",
                                "FFmpeg not found! Place ffmpeg next to the app, add it to PATH, or pick it manually.",
                            )
                            .to_string();
                    }
                }
                AppMsg::ItemProbed { id, result } => {
                    if let Some(item) = self.queue.iter_mut().find(|q| q.id == id) {
                        item.probe = match result {
                            Ok(info) => ProbeState::Ready(info),
                            Err(err) => ProbeState::Error(err),
                        };
                    }
                }
                AppMsg::ItemStarted { id } => {
                    if let Some(item) = self.queue.iter_mut().find(|q| q.id == id) {
                        item.job = JobState::Running { progress: 0.0 };
                    }
                }
                AppMsg::ItemProgress { id, progress } => {
                    if let Some(item) = self.queue.iter_mut().find(|q| q.id == id) {
                        if matches!(item.job, JobState::Running { .. }) {
                            item.job = JobState::Running { progress };
                        }
                    }
                }
                AppMsg::ItemFinished { id, result } => {
                    self.batch_completed += 1;
                    if let Some(item) = self.queue.iter_mut().find(|q| q.id == id) {
                        match result {
                            Ok(res) => {
                                if let Some(parent) = res.output_path.parent() {
                                    self.last_output_dir = Some(parent.to_path_buf());
                                }
                                item.job = JobState::Done(res);
                            }
                            Err(ConvertError::Cancelled) => {
                                item.job = JobState::Cancelled;
                            }
                            Err(err) => {
                                item.job = JobState::Failed(err.to_string());
                            }
                        }
                    }
                }
                AppMsg::BatchFinished {
                    succeeded,
                    failed,
                    cancelled,
                    total_bytes,
                    total_secs,
                    all_video_lossless,
                } => {
                    self.is_converting = false;
                    let size_str = format_bytes(total_bytes);
                    self.status_banner = if cancelled {
                        match self.lang {
                            Lang::ZhTw => format!(
                                "批次轉檔已取消（已完成 {succeeded} 個，失敗 {failed} 個）。"
                            ),
                            Lang::En => format!(
                                "Batch cancelled ({succeeded} succeeded, {failed} failed)."
                            ),
                        }
                    } else if failed == 0 && succeeded > 0 {
                        match (self.lang, all_video_lossless) {
                            (Lang::ZhTw, true) => format!(
                                "全部完成！{succeeded} 個檔案 ({size_str}) 僅耗時 {total_secs:.2}s｜視訊 100% 原始畫質零壓縮"
                            ),
                            (Lang::ZhTw, false) => format!(
                                "全部完成！{succeeded} 個檔案 ({size_str}) 耗時 {total_secs:.2}s（含相容轉碼）"
                            ),
                            (Lang::En, true) => format!(
                                "All done! {succeeded} file(s) ({size_str}) in {total_secs:.2}s | 100% lossless video stream"
                            ),
                            (Lang::En, false) => format!(
                                "All done! {succeeded} file(s) ({size_str}) in {total_secs:.2}s (with H.264 fallback)"
                            ),
                        }
                    } else {
                        match self.lang {
                            Lang::ZhTw => format!(
                                "處理結束：成功 {succeeded} 個 ({size_str}, {total_secs:.2}s)，失敗 {failed} 個。"
                            ),
                            Lang::En => format!(
                                "Finished: {succeeded} succeeded ({size_str}, {total_secs:.2}s), {failed} failed."
                            ),
                        }
                    };
                }
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        if self.is_converting {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.enqueue_paths(&dropped);
        }
    }

    fn pending_job_count(&self) -> usize {
        self.queue
            .iter()
            .filter(|q| !matches!(q.job, JobState::Done(_)))
            .count()
    }
}

impl eframe::App for RemuxApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_messages();
        self.handle_dropped_files(ctx);

        let lang = self.lang;
        let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());

        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading(lang.t(
                    "MOV / MKV → MP4 智慧無損重封裝工具",
                    "MOV / MKV → MP4 Smart Lossless Remuxer",
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .small()
                            .weak(),
                    );
                    if ui
                        .small_button(if self.dark_mode {
                            lang.t("淺色", "Light")
                        } else {
                            lang.t("深色", "Dark")
                        })
                        .clicked()
                    {
                        self.dark_mode = !self.dark_mode;
                        ctx.set_visuals(if self.dark_mode {
                            egui::Visuals::dark()
                        } else {
                            egui::Visuals::light()
                        });
                    }
                    if ui
                        .small_button(match lang {
                            Lang::ZhTw => "EN",
                            Lang::En => "繁中",
                        })
                        .clicked()
                    {
                        self.lang = self.lang.toggled();
                    }
                });
            });
            ui.add_space(4.0);

            // FFmpeg status bar
            ui.horizontal_wrapped(|ui| {
                if self.checking_ffmpeg {
                    ui.spinner();
                    ui.label(lang.t("正在偵測 FFmpeg...", "Detecting FFmpeg..."));
                } else if let Some(loc) = &self.ffmpeg {
                    ui.colored_label(
                        egui::Color32::from_rgb(46, 160, 67),
                        format!(
                            "● {} ({})",
                            lang.t("FFmpeg 就緒", "FFmpeg Ready"),
                            lang.ffmpeg_source(loc.source)
                        ),
                    );
                    ui.label(
                        egui::RichText::new(loc.path.display().to_string())
                            .small()
                            .weak(),
                    );
                } else {
                    ui.colored_label(
                        egui::Color32::from_rgb(218, 54, 51),
                        lang.t("● 找不到 FFmpeg", "● FFmpeg Not Found"),
                    );
                    ui.hyperlink_to(
                        lang.t("下載 FFmpeg", "Download FFmpeg"),
                        "https://ffmpeg.org/download.html",
                    );
                }

                ui.add_enabled_ui(!self.is_converting && !self.checking_ffmpeg, |ui| {
                    if ui
                        .small_button(lang.t("指定 FFmpeg", "Select FFmpeg"))
                        .clicked()
                    {
                        let mut dialog = FileDialog::new();
                        #[cfg(windows)]
                        {
                            dialog = dialog.add_filter("FFmpeg", &["exe"]);
                        }
                        if let Some(path) = dialog.pick_file() {
                            self.refresh_ffmpeg(Some(path));
                        }
                    }
                    if ui.small_button(lang.t("重新偵測", "Re-detect")).clicked() {
                        self.refresh_ffmpeg(None);
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.is_converting {
                    ui.spinner();
                }
                ui.label(&self.status_banner);
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("footer_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let pending = self.pending_job_count();

                if self.is_converting {
                    let cancel_btn = egui::Button::new(
                        egui::RichText::new(lang.t("取消轉檔", "Cancel"))
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(195, 55, 55));
                    if ui.add(cancel_btn).clicked() {
                        self.cancel_flag.store(true, Ordering::Relaxed);
                        self.status_banner = lang
                            .t(
                                "正在中止目前轉檔並清理殘檔...",
                                "Cancelling current job and cleaning up partial file...",
                            )
                            .to_string();
                    }

                    let overall = if self.batch_total > 0 {
                        (self.batch_completed as f32 / self.batch_total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(overall)
                            .text(format!(
                                "{} {}/{}",
                                lang.t("整體進度", "Overall"),
                                self.batch_completed,
                                self.batch_total
                            ))
                            .animate(true),
                    );
                } else {
                    let can_start = self.ffmpeg.is_some() && pending > 0;
                    let start_label = match lang {
                        Lang::ZhTw => format!("開始批次處理 ({pending} 個檔案)"),
                        Lang::En => format!("Start Batch Remux ({pending} file(s))"),
                    };
                    let start_btn = egui::Button::new(
                        egui::RichText::new(start_label)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(if can_start {
                        egui::Color32::from_rgb(35, 134, 54)
                    } else {
                        egui::Color32::from_gray(90)
                    });

                    if ui.add_enabled(can_start, start_btn).clicked() {
                        self.start_batch_conversion();
                    }

                    if let Some(dir) = self
                        .options
                        .output_dir
                        .as_ref()
                        .or(self.last_output_dir.as_ref())
                        .cloned()
                    {
                        if ui
                            .button(lang.t("開啟輸出資料夾", "Open Output Folder"))
                            .clicked()
                        {
                            if let Err(e) = open_folder_in_file_manager(&dir) {
                                self.status_banner = e;
                            }
                        }
                    }
                }
            });
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            // Drop zone & action buttons
            let drop_stroke = if is_hovering_files && !self.is_converting {
                egui::Stroke::new(2.0, egui::Color32::from_rgb(88, 166, 255))
            } else {
                ui.visuals().widgets.noninteractive.bg_stroke
            };

            egui::Frame::group(ui.style())
                .stroke(drop_stroke)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(lang.t(
                                "拖曳多個影片檔或整個資料夾到此處（支援 .mov / .mkv / .m4v / .ts / .mts / .flv / .mp4）",
                                "Drop video files or folders here (.mov / .mkv / .m4v / .ts / .mts / .flv / .mp4)",
                            ))
                            .strong(),
                        );
                        ui.add_space(6.0);
                        ui.add_enabled_ui(!self.is_converting, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .button(lang.t("加入影片檔 (可多選)", "Add Videos"))
                                    .clicked()
                                {
                                    if let Some(paths) = FileDialog::new()
                                        .add_filter("Videos", SUPPORTED_EXTENSIONS)
                                        .pick_files()
                                    {
                                        self.enqueue_paths(&paths);
                                    }
                                }
                                if ui
                                    .button(lang.t("加入整個資料夾", "Add Folder"))
                                    .clicked()
                                {
                                    if let Some(dir) = FileDialog::new().pick_folder() {
                                        self.enqueue_paths(&[dir]);
                                    }
                                }
                                if ui
                                    .button(lang.t("清除已完成", "Clear Done"))
                                    .clicked()
                                {
                                    self.queue
                                        .retain(|q| !matches!(q.job, JobState::Done(_)));
                                }
                                if ui.button(lang.t("全部清空", "Clear All")).clicked() {
                                    self.queue.clear();
                                    self.status_banner =
                                        lang.t("已清空佇列。", "Queue cleared.").to_string();
                                }
                            });
                        });
                        ui.add_space(4.0);
                    });
                });

            ui.add_space(8.0);

            // Options panel
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_enabled_ui(!self.is_converting, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let output_display = self
                            .options
                            .output_dir
                            .as_ref()
                            .map(|d| d.display().to_string())
                            .unwrap_or_else(|| {
                                lang.t("與來源檔案相同資料夾", "Same folder as source")
                                    .to_string()
                            });
                        ui.label(format!(
                            "{}: {output_display}",
                            lang.t("輸出位置", "Output")
                        ));
                        if ui.small_button(lang.t("更換位置", "Change")).clicked() {
                            if let Some(dir) = FileDialog::new().pick_folder() {
                                self.options.output_dir = Some(dir);
                            }
                        }
                        if self.options.output_dir.is_some()
                            && ui.small_button(lang.t("重設預設", "Reset")).clicked()
                        {
                            self.options.output_dir = None;
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(
                            &mut self.options.preserve_timestamps,
                            lang.t("保留原始日期與時間戳", "Preserve timestamps"),
                        )
                        .on_hover_text(lang.t(
                            "保留容器 Metadata 與原檔修改時間，避免轉檔後拍攝日期全變成今天。",
                            "Copy container metadata and original file modified time.",
                        ));

                        ui.checkbox(
                            &mut self.options.faststart,
                            lang.t("串流最佳化 (+faststart)", "Web faststart"),
                        )
                        .on_hover_text(lang.t(
                            "將 MP4 moov 索引移至檔頭，網頁與手機播放免下載完整檔案。",
                            "Move MP4 moov atom to the front for instant web/mobile playback.",
                        ));

                        ui.checkbox(
                            &mut self.options.strip_audio,
                            lang.t("移除音軌 (靜音)", "Strip audio (mute)"),
                        )
                        .on_hover_text(lang.t(
                            "移除音訊 (-an)，適合無需現場環境音的實驗室錄影。",
                            "Drop audio streams (-an) for silent lab/screen recordings.",
                        ));

                        ui.checkbox(
                            &mut self.options.allow_transcode_fallback,
                            lang.t("不相容視訊自動轉 H.264", "Auto-transcode incompatible video"),
                        )
                        .on_hover_text(lang.t(
                            "遇到 ProRes/MJPEG 等 MP4 無法無損裝入的視訊時，自動改採高品質 H.264 (CRF 18) 轉碼。",
                            "Transcode ProRes/MJPEG to high-quality H.264 (CRF 18) when lossless MP4 remux is impossible.",
                        ));

                        let mut overwrite =
                            self.options.overwrite_policy == OverwritePolicy::Overwrite;
                        if ui
                            .checkbox(
                                &mut overwrite,
                                lang.t("同名直接覆寫", "Overwrite existing"),
                            )
                            .on_hover_text(lang.t(
                                "未勾選時若目標已存在同名 .mp4，將自動加 _1/_2 序號避免誤蓋。",
                                "When unchecked, existing .mp4 files are preserved by appending _1, _2, etc.",
                            ))
                            .changed()
                        {
                            self.options.overwrite_policy = if overwrite {
                                OverwritePolicy::Overwrite
                            } else {
                                OverwritePolicy::RenameIfExists
                            };
                        }
                    });
                });
            });

            ui.add_space(8.0);
            let queue_title = match lang {
                Lang::ZhTw => format!("待處理佇列（共 {} 個檔案）", self.queue.len()),
                Lang::En => format!("Queue ({} file(s))", self.queue.len()),
            };
            ui.label(egui::RichText::new(queue_title).strong());
            ui.separator();

            if self.queue.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(36.0);
                    ui.label(
                        egui::RichText::new(lang.t(
                            "目前沒有檔案。拖入 .mov / .mkv 影片即可自動分析並預覽無損策略。",
                            "No files yet. Drop .mov / .mkv videos to inspect codecs and preview the lossless remux tier.",
                        ))
                        .weak(),
                    );
                });
                return;
            }

            let mut remove_id: Option<u64> = None;
            let mut open_dir_req: Option<PathBuf> = None;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for item in &self.queue {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());

                            ui.horizontal(|ui| {
                                let name = item
                                    .input_path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| item.input_path.display().to_string());
                                ui.label(egui::RichText::new(name).strong());

                                if let ProbeState::Ready(info) = &item.probe {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "({})",
                                            format_bytes(info.file_size_bytes)
                                        ))
                                        .small()
                                        .weak(),
                                    );
                                    let strategy = choose_strategy(info, &self.options);
                                    let badge_color = match strategy {
                                        RemuxStrategy::DirectRemux => {
                                            egui::Color32::from_rgb(46, 160, 67)
                                        }
                                        RemuxStrategy::VideoCopyAudioAac { .. } => {
                                            egui::Color32::from_rgb(56, 139, 253)
                                        }
                                        RemuxStrategy::TranscodeH264 { .. } => {
                                            egui::Color32::from_rgb(210, 153, 34)
                                        }
                                        RemuxStrategy::IncompatibleVideo { .. } => {
                                            egui::Color32::from_rgb(218, 54, 51)
                                        }
                                    };
                                    ui.colored_label(
                                        badge_color,
                                        format!("[{}]", lang.strategy_badge(&strategy)),
                                    );
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if !self.is_converting
                                            && ui.small_button(lang.t("移除", "Remove")).clicked()
                                        {
                                            remove_id = Some(item.id);
                                        }
                                        if let JobState::Done(res) = &item.job {
                                            if ui
                                                .small_button(lang.t("開啟位置", "Reveal"))
                                                .clicked()
                                            {
                                                if let Some(parent) = res.output_path.parent() {
                                                    open_dir_req = Some(parent.to_path_buf());
                                                }
                                            }
                                        }
                                    },
                                );
                            });

                            match &item.probe {
                                ProbeState::Pending => {
                                    ui.label(
                                        egui::RichText::new(
                                            lang.t("正在分析串流編碼...", "Probing streams..."),
                                        )
                                        .small()
                                        .weak(),
                                    );
                                }
                                ProbeState::Ready(info) => {
                                    ui.label(
                                        egui::RichText::new(lang.codec_summary(info))
                                            .small()
                                            .weak(),
                                    );
                                }
                                ProbeState::Error(err) => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(218, 54, 51),
                                        egui::RichText::new(format!(
                                            "{}: {err}",
                                            lang.t("探測失敗", "Probe failed")
                                        ))
                                        .small(),
                                    );
                                }
                            }

                            match &item.job {
                                JobState::Queued => {}
                                JobState::Running { progress } => {
                                    ui.add(
                                        egui::ProgressBar::new(*progress)
                                            .show_percentage()
                                            .animate(true),
                                    );
                                }
                                JobState::Done(res) => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(46, 160, 67),
                                        egui::RichText::new(format!(
                                            "✓ {} ({:.2}s | {}) → {}",
                                            lang.t("完成", "Done"),
                                            res.elapsed_secs,
                                            format_bytes(res.output_size),
                                            res.output_path.display()
                                        ))
                                        .small(),
                                    );
                                }
                                JobState::Failed(err) => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(218, 54, 51),
                                        egui::RichText::new(format!(
                                            "✕ {}: {err}",
                                            lang.t("失敗", "Failed")
                                        ))
                                        .small(),
                                    );
                                }
                                JobState::Cancelled => {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(210, 153, 34),
                                        egui::RichText::new(
                                            lang.t("■ 已取消", "■ Cancelled"),
                                        )
                                        .small(),
                                    );
                                }
                            }
                        });
                        ui.add_space(4.0);
                    }
                });

            if let Some(id) = remove_id {
                self.queue.retain(|q| q.id != id);
            }
            if let Some(dir) = open_dir_req {
                if let Err(e) = open_folder_in_file_manager(&dir) {
                    self.status_banner = e;
                }
            }
        });
    }
}
