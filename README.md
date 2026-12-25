<p align="center">
  <img src="assets/icon.png" alt="movtomp4 logo" width="96" />
</p>

<h1 align="center">movtomp4</h1>

<p align="center">
  <strong>4.5 MB Native Rust Lossless-First Video Remuxer (MOV / MKV / TS → MP4)</strong><br />
  極輕量 Rust 跨平台智慧無損影音重封裝工具 — 2 GB 影片秒轉、100% 原始畫質零失真
</p>

<p align="center">
  <a href="https://github.com/Uyen666/movtomp4/releases/latest"><img src="https://img.shields.io/github/v/release/Uyen666/movtomp4?color=2ea043&label=Download" alt="Latest Release" /></a>
  <a href="https://github.com/Uyen666/movtomp4/actions/workflows/ci.yml"><img src="https://github.com/Uyen666/movtomp4/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg" alt="Platforms" />
</p>

<p align="center">
  <a href="#-繁體中文">繁體中文</a> · <a href="#-english">English</a> · <a href="https://github.com/Uyen666/movtomp4/releases/latest"><strong>⬇ 下載最新版 / Download</strong></a>
</p>

<p align="center">
  <img src="assets/screenshot.png" alt="movtomp4 GUI screenshot showing 3-tier smart remux detection" width="760" />
</p>

---

## 🇹🇼 繁體中文

### 為什麼需要 movtomp4？

iPhone / Mac 錄的 `.mov` 傳到 Windows 或放進 PowerPoint 播不了？OBS 預設錄的 `.mkv` 進剪輯軟體不相容？實驗室攝影機錄影檔太大不想上傳雲端轉檔？

大多數通用格式轉檔工具（或線上網站）會**強制重新編碼**，不但跑好幾分鐘、讓 CPU 滿載，還會**二次壓縮劣化畫質**；而自己打 `ffmpeg -c copy` 又常因為相機的 `PCM` 音訊或 `tmcd` 時間碼軌道直接報錯。

`movtomp4` 專為「**無損秒轉與高頻交付**」而生：

| 比較項目 | 傳統萬能格式轉檔工具 | **movtomp4 v2.0** |
| :--- | :--- | :--- |
| **核心處理方式** | 預設重新編碼（耗時、有損畫質） | **三段式智慧無損引擎**（優先 Stream Copy，視訊 100% 零失真） |
| **軟體本體體積** | 150 MB ～ 1.5 GB（常捆綁 Electron） | GUI 僅 **~4.5 MB** / CLI 僅 **~435 KB**（純 Rust 原生） |
| **相機 PCM 音訊 / `tmcd` 軌** | 容易重壓整支影片或直接失敗 | 自動濾除資料軌；遇 PCM 僅轉音訊為 AAC，**視訊依然 100% 無損秒轉** |
| **拍攝日期與時間戳** | 轉完常全部變成今天 | 預設保留 Metadata 與原始修改時間（mtime） |
| **Windows 右鍵即轉** | 需開啟主程式慢慢選 | 安裝版支援**檔案總管右鍵一鍵秒轉 MP4**，免開主視窗 |
| **授權條款** | 部分僅限非商用 | **MIT 開源授權**，個人、學術實驗室與商業團隊皆可自由使用 |

### 三段式智慧無損引擎（Smart Remux Engine）

拖入影片後自動解析串流編碼（不需額外攜帶 `ffprobe`），在轉檔前即時標示處理等級：

1. **L1 純無損秒轉**：H.264 / HEVC / AV1 + AAC / MP3 等相容格式 → `-c:v copy -c:a copy -dn -sn`，速度僅受磁碟讀寫限制。
2. **L2 視訊無損 + 音訊轉 AAC**：視訊相容但音訊為 `PCM (pcm_s16le / pcm_s24le)` → `-c:v copy -c:a aac -b:a 192k`，畫面仍 100% 無損秒轉。
3. **L3 相容轉碼 Fallback（選配）**：遇到 Apple ProRes / MJPEG 等 MP4 無法直裝的視訊，預設安全阻擋並說明原因；勾選「不相容視訊自動轉 H.264」即改採高品質 `libx264 -crf 18 -pix_fmt yuv420p`。

### 下載與安裝

前往 [**GitHub Releases**](https://github.com/Uyen666/movtomp4/releases/latest) 下載對應版本：

* **Windows 推薦（開箱即用）**：
  * `movtomp4-v*-windows-x64-setup.exe`：內建 FFmpeg、**無須系統管理員權限**即可安裝，並可勾選「**檔案總管右鍵選單：Lossless Remux to MP4**」。
  * `movtomp4-v*-windows-x64-full.zip`：免安裝綠色版（內含 `ffmpeg.exe`）。
  * `movtomp4-v*-windows-x64-lite.zip`：極簡版（僅 ~4.5 MB，自動偵測系統 `PATH` 的 FFmpeg）。
* **macOS (Apple Silicon & Intel)**：下載 `macos-arm64.zip` 或 `macos-x64.zip`（請先執行 `brew install ffmpeg`）。
* **Linux (x64)**：下載 `linux-x64.tar.gz`（請確認系統已安裝 `ffmpeg`）。

> **Windows SmartScreen 提醒**：本工具為免費開源軟體，尚未購買商業程式碼簽章，首次執行可能出現 Windows Defender SmartScreen 提示。所有發佈檔皆由本倉庫公開的 [GitHub Actions](.github/workflows/release.yml) 自動建置並附帶 `SHA256SUMS.txt` 可供驗證。

### 主要功能一覽

* **支援輸入容器**：`.mov` / `.mkv` / `.m4v` / `.ts` / `.mts` / `.m2ts` / `.flv` / `.mp4`
* **多檔 & 整個資料夾拖曳佇列**：即時進度條、中途一鍵取消並清理半成品殘檔
* **實務選項**：保留原始拍攝日期與修改時間、`+faststart` 網頁／手機秒播最佳化、一鍵去音軌（`-an`）、同名自動加序號防誤覆蓋
* **雙語介面 & 主題**：依系統自動切換繁體中文／English，支援深／淺色主題
* **獨立無頭 CLI（`movtomp4-cli`）**：僅 ~435 KB，無 GUI 依賴，適合串接 Python / Shell / 實驗室分析腳本

```bash
# 批次無損封裝整個資料夾至指定目錄
movtomp4-cli -o ./mp4_out ./raw_recordings/

# 去音軌（靜音）輸出
movtomp4-cli --strip-audio clip1.mov clip2.mkv

# 遇到 ProRes 等不相容編碼時自動轉高品質 H.264
movtomp4-cli --transcode camera_prores.mov
```

---

## 🇺🇸 English

### Why movtomp4?

Most all-in-one converters silently **re-encode** your `.mov` or `.mkv` files — wasting minutes of CPU time and degrading video quality — while naive `ffmpeg -c copy` wrappers crash whenever camera recordings contain `PCM` audio or `tmcd` timecode tracks.

`movtomp4` is a **4.5 MB native Rust GUI + 435 KB headless CLI** built strictly for **lossless-first, instant container remuxing**:

* **3-Tier Smart Remux Engine**:
  * **L1 Pure Lossless Remux**: Copies H.264/HEVC/AV1 + AAC/MP3 streams bit-for-bit while automatically dropping incompatible `tmcd`/data/subtitle tracks (`-dn -sn`).
  * **L2 Lossless Video + AAC Audio**: Keeps your video stream 100% untouched while converting incompatible camera audio (`pcm_s16le`, `pcm_s24le`, etc.) to AAC 192k.
  * **L3 Optional H.264 Fallback**: Clearly warns on non-MP4 codecs (e.g., Apple ProRes) and only transcodes (`libx264 -crf 18 -pix_fmt yuv420p`) when explicitly enabled.
* **Batch Queue & Folder Drop**: Drag multiple videos or entire folders, inspect codecs before converting, track real-time progress, and cancel cleanly with automatic partial-file cleanup.
* **Creator & Lab Friendly**: Preserves container metadata & original file modified timestamps, enables `-movflags +faststart` by default, supports one-click audio stripping (`-an`), and prevents accidental overwrites.
* **Windows Explorer Right-Click Integration**: Optional per-user (no admin required) context menu entry to remux `.mov`/`.mkv` in one click without opening the GUI.
* **Cross-Platform & MIT Licensed**: Native Windows, macOS, and Linux support with automatic runtime CJK/English font & locale detection.

### Build from Source

Prerequisites: [Rust stable (1.75+)](https://www.rust-lang.org/tools/install) and [FFmpeg](https://ffmpeg.org/download.html).

```bash
# Run unit tests
cargo test

# Launch GUI
cargo run

# Run headless CLI
cargo run --bin movtomp4-cli -- --help

# Build optimized release binaries (movtomp4 + movtomp4-cli)
cargo build --release
```

### License & Third-Party Notices

* `movtomp4` is released under the [MIT License](LICENSE).
* See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for Rust crate licenses and FFmpeg bundling notices.
