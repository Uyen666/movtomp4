# AGENTS.md — movtomp4 Development Guide

## Architecture Overview

`movtomp4` is a cross-platform Rust workspace with a shared headless core library and two binaries:

- `src/lib.rs` — Core library (zero GUI dependencies)
  - `src/ffmpeg.rs`: Cross-platform FFmpeg discovery (`Custom` -> `current_exe().parent()` -> `PATH` -> `cwd`), `ffmpeg -i` stream probing, 3-tier smart remux strategy selection (`DirectRemux` / `VideoCopyAudioAac` / `TranscodeH264` / `IncompatibleVideo`), safe output path collision avoidance, cancellable `-progress pipe:1` execution, and timestamp preservation.
  - `src/cli.rs`: Headless batch CLI parser and runner (including `--pause-on-error` for Windows Explorer context menu invocations).
- `src/main.rs` — Desktop GUI binary (`movtomp4`, `windows_subsystem = "windows"` in release)
  - `src/app.rs`: `eframe`/`egui` batch queue UI, background probing & conversion threads communicating over `crossbeam-channel` with explicit `ctx.request_repaint()`.
  - `src/fonts.rs`: Runtime OS CJK font loader (Windows `%WINDIR%\Fonts`, macOS `/System/Library/Fonts`, Linux Noto/WQY). Never use compile-time `include_bytes!` for proprietary OS fonts.
  - `src/i18n.rs`: Bilingual (`ZhTw` / `En`) localization with OS locale detection.
- `src/bin/movtomp4-cli.rs` — Standalone console CLI binary (`movtomp4-cli`, ~435 KB, no `eframe` dependency).
- `build.rs` — Embeds `assets/icon.ico` and file metadata into Windows `.exe` binaries via `winresource`.
- `setup.iss` — Relative-path Inno Setup installer script (per-user install supported via `PrivilegesRequired=lowest`, optional `HKCU` Explorer right-click menu).

## Engineering Invariants

1. **Cross-platform paths & builds**: Never hardcode user-specific absolute paths or OS-specific font paths at compile time.
2. **Windows child processes**: Always apply `CREATE_NO_WINDOW` (`0x0800_0000`) when spawning `ffmpeg` from Rust so GUI conversions never flash console windows.
3. **No deadlocks / no panics in worker threads**: Always drain both `stdout` and `stderr` pipes concurrently and handle `Result` values so UI never gets stuck in `is_converting = true`.
4. **Repository hygiene**: Never commit `target/`, `dist/`, `ffmpeg.exe`, or compiled binaries.

## Verification Commands

```bash
cargo test
cargo build --release
```

CI (`.github/workflows/ci.yml`) runs both commands on Windows, macOS, and Ubuntu. Tagging `v*` triggers `.github/workflows/release.yml` to build and publish Windows (Full/Lite/Setup), macOS (arm64/x64), and Linux artifacts with `SHA256SUMS.txt`.
