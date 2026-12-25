# Third-Party Notices

`movtomp4` itself is licensed under the **MIT License** (see [LICENSE](LICENSE)).

## Direct Rust Dependencies

- **eframe / egui** — Dual-licensed under MIT OR Apache-2.0 (<https://github.com/emilk/egui>)
- **rfd** — Licensed under MIT (<https://github.com/PolyMeilex/rfd>)
- **crossbeam-channel** — Dual-licensed under MIT OR Apache-2.0 (<https://github.com/crossbeam-rs/crossbeam>)
- **winresource** (Windows build-time only) — Licensed under MIT (<https://github.com/mxre/winres>)

## FFmpeg

`movtomp4` invokes an external `ffmpeg` executable as a separate OS process and does **not** statically or dynamically link FFmpeg libraries into the Rust binaries.

- **Lite packages** do not ship FFmpeg; users provide their own `ffmpeg` binary via `PATH` or manual selection.
- **Full / Installer packages** may bundle an unmodified upstream FFmpeg binary (such as Gyan.dev Windows Essentials builds), which is licensed under **GPL-3.0** (or **LGPL-2.1+**, depending on the build configuration).
  - FFmpeg project & source code: <https://ffmpeg.org/>
  - Gyan.dev FFmpeg builds & license details: <https://www.gyan.dev/ffmpeg/builds/>
