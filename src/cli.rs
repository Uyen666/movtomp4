//! Command-line argument parsing and headless batch conversion runner.

use crate::ffmpeg::{
    collect_video_files, convert_file, discover_ffmpeg, format_bytes, probe_media, ConvertOptions,
    OverwritePolicy,
};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// Parsed CLI options for headless execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    /// Input files or directories to process.
    pub inputs: Vec<PathBuf>,
    /// Optional explicit FFmpeg executable path.
    pub ffmpeg_path: Option<PathBuf>,
    /// Conversion options shared with the GUI.
    pub options: ConvertOptions,
    /// Pause for Enter before exiting when any file fails (useful for OS context menus).
    pub pause_on_error: bool,
}

/// Parse outcome for the dedicated `movtomp4-cli` executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliParseOutcome {
    /// Run headless batch conversion.
    Run(CliArgs),
    /// Print help/version text and exit with code 0.
    PrintAndExit(String),
    /// Print usage error and exit with non-zero code.
    ErrorExit(String),
}

/// Returns CLI usage text.
pub fn help_text() -> String {
    format!(
        "movtomp4-cli v{} - 跨平台智慧無損影音重封裝工具 (MOV/MKV → MP4)\n\n\
用法:\n  \
  movtomp4-cli [選項] <檔案或資料夾...>\n\n\
選項:\n  \
  -o, --output <DIR>        指定輸出資料夾 (預設為原檔同目錄)\n  \
      --ffmpeg <PATH>       手動指定 ffmpeg 執行檔路徑\n  \
      --strip-audio         移除音軌 (靜音輸出)\n  \
      --no-faststart        關閉 MP4 +faststart 串流最佳化\n  \
      --no-preserve-time    不保留原始 Metadata 與檔案修改時間\n  \
      --transcode           視訊編碼不相容 MP4 時自動轉碼為高品質 H.264 (CRF 18)\n  \
      --overwrite           若目標同名 .mp4 已存在直接覆寫 (預設自動加序號避開)\n  \
      --pause-on-error      若有檔案失敗時暫停等待按 Enter (供右鍵選單呼叫用)\n  \
  -h, --help                顯示此說明\n  \
  -V, --version             顯示版本號\n",
        env!("CARGO_PKG_VERSION")
    )
}

/// Parses command-line arguments (excluding `argv[0]`) for `movtomp4-cli`.
pub fn parse_cli_binary_args<I>(args: I) -> CliParseOutcome
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let mut inputs = Vec::new();
    let mut ffmpeg_path = None;
    let mut options = ConvertOptions::default();
    let mut pause_on_error = false;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return CliParseOutcome::PrintAndExit(help_text()),
            "-V" | "--version" => {
                return CliParseOutcome::PrintAndExit(format!(
                    "movtomp4-cli {}",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            "-c" | "--cli" => {}
            "--strip-audio" => options.strip_audio = true,
            "--no-faststart" => options.faststart = false,
            "--no-preserve-time" => options.preserve_timestamps = false,
            "--transcode" => options.allow_transcode_fallback = true,
            "--overwrite" => options.overwrite_policy = OverwritePolicy::Overwrite,
            "--pause-on-error" => pause_on_error = true,
            "-o" | "--output" => match iter.next() {
                Some(dir) => options.output_dir = Some(PathBuf::from(dir)),
                None => {
                    return CliParseOutcome::ErrorExit(
                        "參數 --output 需要指定輸出資料夾路徑".to_string(),
                    )
                }
            },
            "--ffmpeg" => match iter.next() {
                Some(path) => ffmpeg_path = Some(PathBuf::from(path)),
                None => {
                    return CliParseOutcome::ErrorExit(
                        "參數 --ffmpeg 需要指定執行檔路徑".to_string(),
                    )
                }
            },
            other if other.starts_with('-') => {
                return CliParseOutcome::ErrorExit(format!(
                    "未知的參數: {other}\n請使用 --help 查看支援選項。"
                ));
            }
            path_str => inputs.push(PathBuf::from(path_str)),
        }
    }

    if inputs.is_empty() {
        return CliParseOutcome::ErrorExit(
            "需要至少一個影片檔案或資料夾路徑。\n請使用 --help 查看用法。".to_string(),
        );
    }

    CliParseOutcome::Run(CliArgs {
        inputs,
        ffmpeg_path,
        options,
        pause_on_error,
    })
}

fn maybe_pause(pause_on_error: bool) {
    if pause_on_error {
        eprintln!("按 Enter 鍵關閉視窗... (Press Enter to close...)");
        let mut dummy = String::new();
        let _ = std::io::stdin().read_line(&mut dummy);
    }
}

/// Executes headless batch conversion and returns a process exit code (`0` on full success).
pub fn run_cli(args: CliArgs) -> i32 {
    let Some(ffmpeg_loc) = discover_ffmpeg(args.ffmpeg_path.as_deref()) else {
        eprintln!(
            "[錯誤] 找不到 FFmpeg！請將 ffmpeg 放在程式同目錄、加入系統 PATH，或使用 --ffmpeg 指定路徑。"
        );
        maybe_pause(args.pause_on_error);
        return 2;
    };

    let files = collect_video_files(&args.inputs);
    if files.is_empty() {
        eprintln!("[錯誤] 在指定路徑中找不到支援的影片檔案 (.mov/.mkv/.m4v/.ts/.mts/.flv/.mp4)。");
        maybe_pause(args.pause_on_error);
        return 1;
    }

    println!(
        "FFmpeg: {} ({})",
        ffmpeg_loc.path.display(),
        ffmpeg_loc.source.label_zh()
    );
    println!("待處理檔案數: {}", files.len());

    let cancel_flag = AtomicBool::new(false);
    let mut succeeded = 0usize;
    let mut failed = 0usize;

    for (idx, file) in files.iter().enumerate() {
        println!("\n[{}/{}] {}", idx + 1, files.len(), file.display());
        let info = match probe_media(&ffmpeg_loc.path, file) {
            Ok(info) => {
                println!("  串流: {}", info.codec_summary());
                Some(info)
            }
            Err(e) => {
                eprintln!("  [失敗] 探測失敗: {e}");
                failed += 1;
                continue;
            }
        };

        let mut last_pct: i32 = -1;
        match convert_file(
            &ffmpeg_loc.path,
            file,
            info.as_ref(),
            &args.options,
            &cancel_flag,
            |progress| {
                let pct = (progress * 100.0).round() as i32;
                if pct > last_pct && (pct >= last_pct + 10 || pct == 100) {
                    last_pct = pct;
                    print!("\r  進度: {:3}%", pct);
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                }
            },
        ) {
            Ok(res) => {
                println!();
                println!(
                    "  [完成] {} | 耗時 {:.2}s | {} -> {} | 輸出: {}",
                    res.strategy.badge_zh(),
                    res.elapsed_secs,
                    format_bytes(res.input_size),
                    format_bytes(res.output_size),
                    res.output_path.display()
                );
                succeeded += 1;
            }
            Err(e) => {
                println!();
                eprintln!("  [失敗] {e}");
                failed += 1;
            }
        }
    }

    println!("\n完成摘要: 成功 {succeeded} 個，失敗 {failed} 個。");
    if failed == 0 {
        0
    } else {
        maybe_pause(args.pause_on_error);
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags_and_paths() {
        match parse_cli_binary_args(vec![
            "--strip-audio".to_string(),
            "--transcode".to_string(),
            "-o".to_string(),
            "out_dir".to_string(),
            "a.mov".to_string(),
        ]) {
            CliParseOutcome::Run(cli) => {
                assert_eq!(cli.inputs, vec![PathBuf::from("a.mov")]);
                assert!(cli.options.strip_audio);
                assert!(cli.options.allow_transcode_fallback);
                assert_eq!(cli.options.output_dir, Some(PathBuf::from("out_dir")));
            }
            other => panic!("unexpected outcome: {other:?}"),
        }
    }

    #[test]
    fn rejects_empty_or_unknown_flag() {
        assert!(matches!(
            parse_cli_binary_args(Vec::<String>::new()),
            CliParseOutcome::ErrorExit(_)
        ));
        assert!(matches!(
            parse_cli_binary_args(vec!["--bad-flag".to_string()]),
            CliParseOutcome::ErrorExit(_)
        ));
    }
}
