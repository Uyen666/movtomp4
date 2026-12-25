//! Cross-platform FFmpeg discovery, stream probing, smart remux strategy selection,
//! and cancellable progress-reporting execution.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Supported input video container extensions (lowercase).
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mov", "mkv", "m4v", "ts", "mts", "m2ts", "flv", "mp4"];

/// Where the active FFmpeg binary was discovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfmpegSource {
    /// Located in the same directory as the application executable.
    NextToExecutable,
    /// Found in the operating system `PATH` environment variable.
    SystemPath,
    /// Found in the current working directory (useful during `cargo run`).
    WorkingDirectory,
    /// Explicitly chosen by the user.
    Custom,
}

impl FfmpegSource {
    /// Returns a human-readable Traditional Chinese label for the source.
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NextToExecutable => "程式同目錄",
            Self::SystemPath => "系統 PATH",
            Self::WorkingDirectory => "目前工作目錄",
            Self::Custom => "手動指定",
        }
    }
}

/// Discovered FFmpeg executable path and its discovery origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegLocation {
    /// Resolved path to the `ffmpeg` binary.
    pub path: PathBuf,
    /// Where this binary was resolved from.
    pub source: FfmpegSource,
}

/// Basic container and stream metadata extracted from `ffmpeg -i`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfo {
    /// Media duration in seconds, if reported by FFmpeg.
    pub duration_secs: Option<f64>,
    /// Lowercase video stream codec names (e.g., `"h264"`, `"hevc"`, `"prores"`).
    pub video_codecs: Vec<String>,
    /// Lowercase audio stream codec names (e.g., `"aac"`, `"pcm_s16le"`).
    pub audio_codecs: Vec<String>,
    /// Whether non-A/V streams (e.g., `Data: tmcd`, subtitles) are present.
    pub has_extra_streams: bool,
    /// Input file size in bytes.
    pub file_size_bytes: u64,
}

impl MediaInfo {
    /// Returns a concise summary of detected codecs for UI display.
    pub fn codec_summary(&self) -> String {
        let v = if self.video_codecs.is_empty() {
            "無視訊".to_string()
        } else {
            self.video_codecs.join("+")
        };
        let a = if self.audio_codecs.is_empty() {
            "無音訊".to_string()
        } else {
            self.audio_codecs.join("+")
        };
        if self.has_extra_streams {
            format!("視訊: {v} | 音訊: {a} (含額外資料軌將自動濾除)")
        } else {
            format!("視訊: {v} | 音訊: {a}")
        }
    }
}

/// Three-tier smart remuxing strategy selected from [`MediaInfo`] and [`ConvertOptions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemuxStrategy {
    /// Level 1: Bit-exact video (and audio, unless stripped) stream copy into MP4.
    DirectRemux,
    /// Level 2: Bit-exact video copy with incompatible audio (e.g., PCM) transcoded to AAC.
    VideoCopyAudioAac { audio_codec: String },
    /// Level 3: Video codec is incompatible with MP4; transcode to high-quality H.264 + AAC.
    TranscodeH264 { video_codec: String },
    /// Video codec is incompatible with MP4 and transcode fallback is disabled.
    IncompatibleVideo { video_codec: String },
}

impl RemuxStrategy {
    /// Short badge text for UI and CLI reporting.
    pub fn badge_zh(&self) -> String {
        match self {
            Self::DirectRemux => "L1 純無損秒轉".to_string(),
            Self::VideoCopyAudioAac { audio_codec } => {
                format!("L2 視訊無損 + 音訊轉AAC ({audio_codec})")
            }
            Self::TranscodeH264 { video_codec } => {
                format!("L3 相容轉碼 H.264 ({video_codec})")
            }
            Self::IncompatibleVideo { video_codec } => {
                format!("不相容 MP4 ({video_codec}，請開啟自動轉碼)")
            }
        }
    }
}

/// Policy when the destination `.mp4` path already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwritePolicy {
    /// Append a numeric suffix (`_1`, `_2`, ...) to prevent overwriting existing files.
    RenameIfExists,
    /// Overwrite existing destination files (never allowed to overwrite the input file itself).
    Overwrite,
}

/// User-configurable options controlling conversion behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertOptions {
    /// Optional custom output directory; defaults to the source file's directory.
    pub output_dir: Option<PathBuf>,
    /// Remove audio streams completely (`-an`).
    pub strip_audio: bool,
    /// Relocate MP4 `moov` atom to the beginning for fast web/mobile playback (`-movflags +faststart`).
    pub faststart: bool,
    /// Preserve container metadata (`-map_metadata 0`) and source file modification timestamp.
    pub preserve_timestamps: bool,
    /// Allow Level 3 fallback to high-quality H.264 when video codec cannot be remuxed into MP4.
    pub allow_transcode_fallback: bool,
    /// Behavior when destination `.mp4` already exists.
    pub overwrite_policy: OverwritePolicy,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            output_dir: None,
            strip_audio: false,
            faststart: true,
            preserve_timestamps: true,
            allow_transcode_fallback: false,
            overwrite_policy: OverwritePolicy::RenameIfExists,
        }
    }
}

/// Outcome of a successful single-file conversion.
#[derive(Debug, Clone)]
pub struct ConvertResult {
    /// Final output `.mp4` path written to disk.
    pub output_path: PathBuf,
    /// Strategy used for conversion.
    pub strategy: RemuxStrategy,
    /// Wall-clock duration in seconds.
    pub elapsed_secs: f64,
    /// Original input file size in bytes.
    pub input_size: u64,
    /// Output file size in bytes.
    pub output_size: u64,
}

/// Structured error returned by [`convert_file`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    /// Conversion was cancelled by the user.
    Cancelled,
    /// Input streams cannot be remuxed and transcode fallback is disabled.
    Incompatible { reason: String },
    /// Local filesystem or process spawning failure.
    Io(String),
    /// FFmpeg exited with a non-zero exit code.
    FfmpegFailed {
        exit_code: Option<i32>,
        stderr_tail: String,
    },
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => write!(f, "已由使用者取消"),
            Self::Incompatible { reason } => write!(f, "{reason}"),
            Self::Io(msg) => write!(f, "I/O 或執行錯誤: {msg}"),
            Self::FfmpegFailed {
                exit_code,
                stderr_tail,
            } => {
                let code = exit_code
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                if stderr_tail.is_empty() {
                    write!(f, "FFmpeg 執行失敗 (exit code: {code})")
                } else {
                    write!(f, "FFmpeg 執行失敗 (code {code}): {stderr_tail}")
                }
            }
        }
    }
}

/// Returns the platform-appropriate FFmpeg executable file name.
pub fn ffmpeg_binary_name() -> &'static str {
    #[cfg(windows)]
    {
        "ffmpeg.exe"
    }
    #[cfg(not(windows))]
    {
        "ffmpeg"
    }
}

/// Creates a `Command` configured to hide console windows on Windows.
fn new_hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Checks whether `path` has one of the supported input video extensions.
pub fn is_supported_video_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| SUPPORTED_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
}

/// Expands a mix of files and directories into a deduplicated, sorted list of supported video files.
pub fn collect_video_files(inputs: &[PathBuf]) -> Vec<PathBuf> {
    const MAX_DEPTH: usize = 8;
    let mut collected = BTreeSet::new();

    for input in inputs {
        if input.is_file() {
            if is_supported_video_file(input) {
                collected.insert(input.clone());
            }
        } else if input.is_dir() {
            collect_dir_recursive(input, 0, MAX_DEPTH, &mut collected);
        }
    }

    collected.into_iter().collect()
}

fn collect_dir_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    out: &mut BTreeSet<PathBuf>,
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_file() {
            if is_supported_video_file(&path) {
                out.insert(path);
            }
        } else if path.is_dir() {
            collect_dir_recursive(&path, depth + 1, max_depth, out);
        }
    }
}

/// Discovers a usable FFmpeg binary in priority order:
/// 1. Optional user-specified custom path
/// 2. Sibling of the current executable (`current_exe().parent()`)
/// 3. Any directory on the system `PATH`
/// 4. Current working directory (fallback for `cargo run` development)
pub fn discover_ffmpeg(custom_path: Option<&Path>) -> Option<FfmpegLocation> {
    if let Some(custom) = custom_path {
        if custom.is_file() {
            return Some(FfmpegLocation {
                path: custom.to_path_buf(),
                source: FfmpegSource::Custom,
            });
        }
    }

    let bin_name = ffmpeg_binary_name();

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidate = exe_dir.join(bin_name);
            if candidate.is_file() {
                return Some(FfmpegLocation {
                    path: candidate,
                    source: FfmpegSource::NextToExecutable,
                });
            }
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(FfmpegLocation {
                    path: candidate,
                    source: FfmpegSource::SystemPath,
                });
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(bin_name);
        if candidate.is_file() {
            return Some(FfmpegLocation {
                path: candidate,
                source: FfmpegSource::WorkingDirectory,
            });
        }
    }

    None
}

/// Probes media streams and duration by invoking `ffmpeg -hide_banner -i <input>`.
pub fn probe_media(ffmpeg_path: &Path, input_path: &Path) -> Result<MediaInfo, String> {
    let file_size_bytes = fs::metadata(input_path).map(|m| m.len()).unwrap_or(0);

    let output = new_hidden_command(ffmpeg_path)
        .args(["-hide_banner", "-i"])
        .arg(input_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("無法執行 FFmpeg 探測檔案: {e}"))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    let info = parse_ffmpeg_probe_output(&stderr, file_size_bytes);

    if info.video_codecs.is_empty() && info.audio_codecs.is_empty() {
        let tail = extract_error_summary(&stderr);
        return Err(if tail.is_empty() {
            "無法識別影片串流資訊".to_string()
        } else {
            format!("無法解析影片串流: {tail}")
        });
    }

    Ok(info)
}

/// Parses FFmpeg `-i` stderr output into [`MediaInfo`].
pub fn parse_ffmpeg_probe_output(stderr: &str, file_size_bytes: u64) -> MediaInfo {
    let mut duration_secs = None;
    let mut video_codecs = Vec::new();
    let mut audio_codecs = Vec::new();
    let mut has_extra_streams = false;

    for line in stderr.lines() {
        let trimmed = line.trim();

        if duration_secs.is_none() {
            if let Some(rest) = trimmed.strip_prefix("Duration:") {
                let ts = rest.split(',').next().unwrap_or("").trim();
                duration_secs = parse_hms_duration(ts);
            }
        }

        if trimmed.starts_with("Stream #0:") {
            if let Some(codec) = extract_stream_codec(trimmed, "Video:") {
                video_codecs.push(codec);
            } else if let Some(codec) = extract_stream_codec(trimmed, "Audio:") {
                audio_codecs.push(codec);
            } else if trimmed.contains("Data:") || trimmed.contains("Subtitle:") {
                has_extra_streams = true;
            }
        }
    }

    MediaInfo {
        duration_secs,
        video_codecs,
        audio_codecs,
        has_extra_streams,
        file_size_bytes,
    }
}

fn extract_stream_codec(line: &str, kind_marker: &str) -> Option<String> {
    let idx = line.find(kind_marker)?;
    let after = line[idx + kind_marker.len()..].trim();
    let token = after
        .split(|c: char| c.is_whitespace() || c == ',' || c == '(')
        .next()?
        .trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_ascii_lowercase())
    }
}

/// Parses `HH:MM:SS.xx` duration strings into seconds.
pub fn parse_hms_duration(raw: &str) -> Option<f64> {
    if raw.eq_ignore_ascii_case("N/A") {
        return None;
    }
    let mut parts = raw.split(':');
    let hours: f64 = parts.next()?.trim().parse().ok()?;
    let minutes: f64 = parts.next()?.trim().parse().ok()?;
    let seconds: f64 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let total = hours * 3600.0 + minutes * 60.0 + seconds;
    if total.is_finite() && total > 0.0 {
        Some(total)
    } else {
        None
    }
}

/// Returns whether a video codec can be reliably stream-copied into an MP4 container.
pub fn is_mp4_compatible_video(codec: &str) -> bool {
    matches!(
        codec.to_ascii_lowercase().as_str(),
        "h264" | "hevc" | "h265" | "mpeg4" | "av1" | "vp9" | "mpeg2video"
    )
}

/// Returns whether an audio codec can be reliably stream-copied into an MP4 container.
pub fn is_mp4_compatible_audio(codec: &str) -> bool {
    matches!(
        codec.to_ascii_lowercase().as_str(),
        "aac" | "mp3" | "ac3" | "eac3" | "alac" | "opus" | "flac" | "mp2"
    )
}

/// Selects the optimal three-tier remuxing strategy for the given media streams and options.
pub fn choose_strategy(info: &MediaInfo, options: &ConvertOptions) -> RemuxStrategy {
    if let Some(incompatible_video) = info
        .video_codecs
        .iter()
        .find(|c| !is_mp4_compatible_video(c))
    {
        return if options.allow_transcode_fallback {
            RemuxStrategy::TranscodeH264 {
                video_codec: incompatible_video.clone(),
            }
        } else {
            RemuxStrategy::IncompatibleVideo {
                video_codec: incompatible_video.clone(),
            }
        };
    }

    if !options.strip_audio {
        if let Some(incompatible_audio) = info
            .audio_codecs
            .iter()
            .find(|c| !is_mp4_compatible_audio(c))
        {
            return RemuxStrategy::VideoCopyAudioAac {
                audio_codec: incompatible_audio.clone(),
            };
        }
    }

    RemuxStrategy::DirectRemux
}

/// Computes a safe output `.mp4` path that never collides with the input file itself.
pub fn resolve_output_path(
    input_path: &Path,
    output_dir: Option<&Path>,
    policy: OverwritePolicy,
) -> Result<PathBuf, String> {
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "無法取得來源檔案名稱".to_string())?;

    let target_dir = match output_dir {
        Some(dir) => dir.to_path_buf(),
        None => input_path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "無法取得來源資料夾路徑".to_string())?,
    };

    let base_candidate = target_dir.join(format!("{stem}.mp4"));
    let same_as_input = paths_refer_to_same_target(input_path, &base_candidate);

    match policy {
        OverwritePolicy::Overwrite if !same_as_input => Ok(base_candidate),
        OverwritePolicy::RenameIfExists | OverwritePolicy::Overwrite => {
            if !same_as_input && !base_candidate.exists() {
                return Ok(base_candidate);
            }
            let suffix_base = if same_as_input { "remux" } else { "" };
            for idx in 1..=9999 {
                let file_name = if suffix_base.is_empty() {
                    format!("{stem}_{idx}.mp4")
                } else if idx == 1 {
                    format!("{stem}_{suffix_base}.mp4")
                } else {
                    format!("{stem}_{suffix_base}_{idx}.mp4")
                };
                let candidate = target_dir.join(file_name);
                if !candidate.exists() && !paths_refer_to_same_target(input_path, &candidate) {
                    return Ok(candidate);
                }
            }
            Err("目標資料夾已有過多同名檔案，無法產生不重複檔名".to_string())
        }
    }
}

fn paths_refer_to_same_target(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    #[cfg(windows)]
    {
        if a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
        {
            return true;
        }
    }
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        return ca == cb;
    }
    false
}

/// Builds the complete FFmpeg CLI argument list for a single conversion job.
pub fn build_ffmpeg_args(
    input_path: &Path,
    output_path: &Path,
    strategy: &RemuxStrategy,
    options: &ConvertOptions,
    has_audio: bool,
) -> Result<Vec<OsString>, String> {
    if let RemuxStrategy::IncompatibleVideo { video_codec } = strategy {
        return Err(format!(
            "來源視訊編碼 ({video_codec}) 無法無損封裝為 MP4，請勾選「不相容時自動轉碼」"
        ));
    }

    let mut args: Vec<OsString> = Vec::with_capacity(24);
    args.push("-hide_banner".into());
    args.push("-y".into());
    args.push("-i".into());
    args.push(input_path.as_os_str().to_os_string());

    // Map primary video and optional audio while dropping incompatible data/timecode/subtitle tracks.
    args.push("-map".into());
    args.push("0:v:0?".into());
    if !options.strip_audio && has_audio {
        args.push("-map".into());
        args.push("0:a?".into());
    }
    args.push("-dn".into());
    args.push("-sn".into());

    if options.preserve_timestamps {
        args.push("-map_metadata".into());
        args.push("0".into());
    }

    match strategy {
        RemuxStrategy::DirectRemux => {
            args.push("-c:v".into());
            args.push("copy".into());
            if options.strip_audio {
                args.push("-an".into());
            } else if has_audio {
                args.push("-c:a".into());
                args.push("copy".into());
            }
        }
        RemuxStrategy::VideoCopyAudioAac { .. } => {
            args.push("-c:v".into());
            args.push("copy".into());
            if options.strip_audio {
                args.push("-an".into());
            } else if has_audio {
                args.push("-c:a".into());
                args.push("aac".into());
                args.push("-b:a".into());
                args.push("192k".into());
            }
        }
        RemuxStrategy::TranscodeH264 { .. } => {
            args.push("-c:v".into());
            args.push("libx264".into());
            args.push("-preset".into());
            args.push("medium".into());
            args.push("-crf".into());
            args.push("18".into());
            args.push("-pix_fmt".into());
            args.push("yuv420p".into());
            if options.strip_audio {
                args.push("-an".into());
            } else if has_audio {
                args.push("-c:a".into());
                args.push("aac".into());
                args.push("-b:a".into());
                args.push("192k".into());
            }
        }
        RemuxStrategy::IncompatibleVideo { .. } => unreachable!(),
    }

    if options.faststart {
        args.push("-movflags".into());
        args.push("+faststart".into());
    }

    args.push("-progress".into());
    args.push("pipe:1".into());
    args.push("-nostats".into());
    args.push(output_path.as_os_str().to_os_string());

    Ok(args)
}

/// Converts a single video file with real-time progress reporting and cancellation support.
pub fn convert_file<F>(
    ffmpeg_path: &Path,
    input_path: &Path,
    cached_info: Option<&MediaInfo>,
    options: &ConvertOptions,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<ConvertResult, ConvertError>
where
    F: FnMut(f32),
{
    if cancel_flag.load(Ordering::Relaxed) {
        return Err(ConvertError::Cancelled);
    }

    let owned_info;
    let info = match cached_info {
        Some(existing) => existing,
        None => {
            owned_info = probe_media(ffmpeg_path, input_path).map_err(ConvertError::Io)?;
            &owned_info
        }
    };

    let strategy = choose_strategy(info, options);
    if let RemuxStrategy::IncompatibleVideo { video_codec } = &strategy {
        return Err(ConvertError::Incompatible {
            reason: format!(
                "視訊編碼 ({video_codec}) 無法直接無損封裝進 MP4；請勾選「不相容時自動轉碼」"
            ),
        });
    }

    let output_path = resolve_output_path(
        input_path,
        options.output_dir.as_deref(),
        options.overwrite_policy,
    )
    .map_err(ConvertError::Io)?;

    if let Some(parent) = output_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| ConvertError::Io(format!("無法建立輸出資料夾: {e}")))?;
        }
    }

    let has_audio = !info.audio_codecs.is_empty();
    let args = build_ffmpeg_args(input_path, &output_path, &strategy, options, has_audio)
        .map_err(|reason| ConvertError::Incompatible { reason })?;

    let start = Instant::now();
    let mut child = new_hidden_command(ffmpeg_path)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ConvertError::Io(format!("無法啟動 FFmpeg: {e}")))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let (prog_tx, prog_rx) = crossbeam_channel::unbounded::<f32>();
    let duration_secs = info.duration_secs;

    let stdout_handle = thread::spawn(move || {
        if let Some(out) = stdout {
            let reader = BufReader::new(out);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(progress) = parse_progress_line(&line, duration_secs) {
                    let _ = prog_tx.send(progress);
                }
            }
        }
    });

    let stderr_handle = thread::spawn(move || {
        let mut ring: VecDeque<String> = VecDeque::with_capacity(30);
        if let Some(err) = stderr {
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    if ring.len() >= 30 {
                        ring.pop_front();
                    }
                    ring.push_back(trimmed.to_string());
                }
            }
        }
        ring.into_iter().collect::<Vec<_>>().join("\n")
    });

    let exit_status = loop {
        while let Ok(p) = prog_rx.try_recv() {
            on_progress(p);
        }

        if cancel_flag.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            let _ = fs::remove_file(&output_path);
            return Err(ConvertError::Cancelled);
        }

        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                let _ = fs::remove_file(&output_path);
                return Err(ConvertError::Io(format!("等待 FFmpeg 結束時失敗: {e}")));
            }
        }
    };

    let _ = stdout_handle.join();
    let stderr_log = stderr_handle.join().unwrap_or_default();

    while let Ok(p) = prog_rx.try_recv() {
        on_progress(p);
    }

    if !exit_status.success() {
        let _ = fs::remove_file(&output_path);
        return Err(ConvertError::FfmpegFailed {
            exit_code: exit_status.code(),
            stderr_tail: extract_error_summary(&stderr_log),
        });
    }

    on_progress(1.0);

    if options.preserve_timestamps {
        let _ = copy_modified_timestamp(input_path, &output_path);
    }

    let output_size = fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);

    Ok(ConvertResult {
        output_path,
        strategy,
        elapsed_secs: start.elapsed().as_secs_f64(),
        input_size: info.file_size_bytes,
        output_size,
    })
}

/// Parses a single line from FFmpeg `-progress pipe:1` into a normalized progress value `0.0..=1.0`.
pub fn parse_progress_line(line: &str, duration_secs: Option<f64>) -> Option<f32> {
    let trimmed = line.trim();
    if trimmed == "progress=end" {
        return Some(1.0);
    }

    let total = duration_secs?;
    if total <= 0.0 {
        return None;
    }

    if let Some(raw_us) = trimmed.strip_prefix("out_time_us=") {
        let us: f64 = raw_us.trim().parse().ok()?;
        if us >= 0.0 {
            return Some(((us / 1_000_000.0) / total).clamp(0.0, 0.99) as f32);
        }
    } else if let Some(raw_ms) = trimmed.strip_prefix("out_time_ms=") {
        // Note: FFmpeg historically outputs microseconds under the `out_time_ms` key.
        let us: f64 = raw_ms.trim().parse().ok()?;
        if us >= 0.0 {
            return Some(((us / 1_000_000.0) / total).clamp(0.0, 0.99) as f32);
        }
    } else if let Some(raw_hms) = trimmed.strip_prefix("out_time=") {
        let secs = parse_hms_duration(raw_hms.trim())?;
        return Some((secs / total).clamp(0.0, 0.99) as f32);
    }

    None
}

/// Extracts concise, actionable error lines from FFmpeg stderr output.
pub fn extract_error_summary(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let important: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| {
            let low = l.to_ascii_lowercase();
            low.contains("error")
                || low.contains("invalid")
                || low.contains("could not")
                || low.contains("unsupported")
                || low.contains("permission denied")
                || low.contains("no such file")
                || low.contains("no space left")
        })
        .collect();

    let chosen = if !important.is_empty() {
        &important[important.len().saturating_sub(3)..]
    } else {
        &lines[lines.len().saturating_sub(3)..]
    };

    chosen.join(" | ")
}

fn copy_modified_timestamp(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mtime = fs::metadata(src)?.modified()?;
    let file = fs::OpenOptions::new().write(true).open(dst)?;
    file.set_modified(mtime)
}

/// Opens a directory in the operating system's native file manager.
pub fn open_folder_in_file_manager(dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let status = Command::new("explorer").arg(dir).spawn();

    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(dir).spawn();

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let status = Command::new("xdg-open").arg(dir).spawn();

    status
        .map(|_| ())
        .map_err(|e| format!("無法開啟資料夾: {e}"))
}

/// Formats byte counts into readable units (KB / MB / GB).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_iphone_mov_probe_output() {
        let sample = r#"
Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'IMG_1234.MOV':
  Duration: 00:01:23.45, start: 0.000000, bitrate: 15234 kb/s
  Stream #0:0[0x1](und): Video: hevc (Main 10) (hvc1 / 0x31637668), yuv420p10le(tv), 3840x2160, 60 fps
  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, stereo, fltp, 128 kb/s
  Stream #0:2[0x3](und): Data: none (mebx / 0x7862656D), 0 kb/s
"#;
        let info = parse_ffmpeg_probe_output(sample, 100_000);
        assert!((info.duration_secs.unwrap() - 83.45).abs() < 0.01);
        assert_eq!(info.video_codecs, vec!["hevc"]);
        assert_eq!(info.audio_codecs, vec!["aac"]);
        assert!(info.has_extra_streams);
        assert_eq!(
            choose_strategy(&info, &ConvertOptions::default()),
            RemuxStrategy::DirectRemux
        );
    }

    #[test]
    fn selects_level2_for_h264_with_pcm_audio() {
        let sample = r#"
  Duration: 00:00:10.00, start: 0.000000
  Stream #0:0(eng): Video: h264 (High), yuv420p, 1920x1080
  Stream #0:1(eng): Audio: pcm_s16le (sowt / 0x74776F73), 48000 Hz, stereo
"#;
        let info = parse_ffmpeg_probe_output(sample, 50_000);
        let opts = ConvertOptions::default();
        assert_eq!(
            choose_strategy(&info, &opts),
            RemuxStrategy::VideoCopyAudioAac {
                audio_codec: "pcm_s16le".to_string()
            }
        );

        // Stripping audio restores Level 1 pure direct remux.
        let muted = ConvertOptions {
            strip_audio: true,
            ..Default::default()
        };
        assert_eq!(choose_strategy(&info, &muted), RemuxStrategy::DirectRemux);
    }

    #[test]
    fn selects_level3_or_incompatible_for_prores() {
        let sample = r#"
  Duration: 00:00:05.50, start: 0.000000
  Stream #0:0(eng): Video: prores (HQ) (apch / 0x68637061), yuv422p10le, 1920x1080
  Stream #0:1(eng): Audio: pcm_s24le, 48000 Hz, stereo
"#;
        let info = parse_ffmpeg_probe_output(sample, 200_000);
        assert_eq!(
            choose_strategy(&info, &ConvertOptions::default()),
            RemuxStrategy::IncompatibleVideo {
                video_codec: "prores".to_string()
            }
        );

        let fallback = ConvertOptions {
            allow_transcode_fallback: true,
            ..Default::default()
        };
        assert_eq!(
            choose_strategy(&info, &fallback),
            RemuxStrategy::TranscodeH264 {
                video_codec: "prores".to_string()
            }
        );
    }

    #[test]
    fn parses_progress_lines() {
        assert!((parse_progress_line("out_time_us=5000000", Some(10.0)).unwrap() - 0.5).abs() < 0.01);
        assert!((parse_progress_line("out_time=00:00:07.500000", Some(10.0)).unwrap() - 0.75).abs() < 0.01);
        assert_eq!(parse_progress_line("progress=end", Some(10.0)), Some(1.0));
        assert_eq!(parse_progress_line("bitrate=N/A", Some(10.0)), None);
    }

    #[test]
    fn builds_faststart_and_metadata_args() {
        let opts = ConvertOptions::default();
        let args = build_ffmpeg_args(
            Path::new("input.mov"),
            Path::new("output.mp4"),
            &RemuxStrategy::DirectRemux,
            &opts,
            true,
        )
        .unwrap();
        let strings: Vec<String> = args
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert!(strings.contains(&"-dn".to_string()));
        assert!(strings.contains(&"-movflags".to_string()));
        assert!(strings.contains(&"+faststart".to_string()));
        assert!(strings.contains(&"-map_metadata".to_string()));
        assert!(strings.contains(&"pipe:1".to_string()));
    }

    #[test]
    fn avoids_overwriting_same_mp4_input() {
        let dir = std::env::temp_dir().join("movtomp4_unit_test_same_path");
        let _ = fs::create_dir_all(&dir);
        let input = dir.join("clip.mp4");
        let resolved = resolve_output_path(&input, None, OverwritePolicy::Overwrite).unwrap();
        assert_ne!(resolved, input);
        assert!(resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains("clip_remux"));
        let _ = fs::remove_dir_all(&dir);
    }
}
