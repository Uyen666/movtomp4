# movtomp4 — 跨平台智慧無損影音重封裝工具

[![Rust](https://img.shields.io/badge/Language-Rust%202021-orange.svg)](https://www.rust-lang.org/)
[![GUI](https://img.shields.io/badge/GUI-egui%2Feframe-blue.svg)](https://github.com/emilk/egui)
[![Engine](https://img.shields.io/badge/Engine-FFmpeg%20Smart%20Remux-green.svg)](https://ffmpeg.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#跨平台支援與適配性)

一款以 **Rust** 開發的極輕量、跨平台（Windows / macOS / Linux）影音容器重封裝工具，專為將相機、iPhone、OBS 與實驗室錄影產出的 `.mov` / `.mkv` / `.m4v` / `.ts` / `.mts` / `.flv` 檔案，以**無損優先、秒級完成**的方式交付為標準 `.mp4`。

* **雙模式交付**：提供原生桌面 GUI（`movtomp4`，約 **4.5 MB**）與無頭命令列工具（`movtomp4-cli`，約 **435 KB**）。
* **零畫質損失優先**：與一般萬能格式工具預設重新編碼不同，本工具優先採用 Stream Copy 重封裝，2 GB 影片僅需數秒且視訊位元組 100% 零失真。

---

## 💡 核心差異化亮點（v2.0）

### 1. 三段式智慧無損引擎（Smart Remux Engine）
加入影片後會自動呼叫 FFmpeg 分析視訊／音訊編碼與額外軌道（不需另外攜帶 `ffprobe`），在轉檔前即時顯示策略：

| 等級 | 觸發條件 | 處理方式 | 特色 |
| :--- | :--- | :--- | :--- |
| **L1 純無損秒轉** | 視訊（H.264/HEVC/AV1/MPEG-4 等）與音訊（AAC/MP3/ALAC/Opus 等）皆相容 MP4（或已勾選去音軌） | `-c:v copy -c:a copy -dn -sn` | **100% 無損、僅受磁碟讀寫速度限制**，自動濾除常導致失敗的 `tmcd` 時間碼／資料軌 |
| **L2 視訊無損 + 音訊轉 AAC** | 視訊相容 MP4，但音訊為相機／錄影常見的 `PCM (pcm_s16le / pcm_s24le)` 等非 MP4 標準編碼 | `-c:v copy -c:a aac -b:a 192k` | **視訊仍 100% 無損且秒轉**，徹底解決純 `-c copy` 遇 PCM 直接報錯的痛點 |
| **L3 相容轉碼 Fallback** | 視訊為 Apple ProRes / MJPEG 等無法直裝 MP4 的編碼 | 預設安全攔截並提示；勾選「自動轉 H.264」後採 `libx264 -crf 18 -pix_fmt yuv420p` | 不盲目重編碼，只在必要且使用者允許時以高品質模式相容轉換 |

### 2. 為實驗室與高頻影音工作流設計的細節
* **多檔批次佇列 + 整個資料夾拖曳**：一次拖曳數十個檔案或資料夾（也支援直接拖曳檔案到執行檔圖示上啟動 GUI），即時顯示每檔與整體進度條，並支援隨時**一鍵取消並自動清理半成品殘檔**。
* **保留原始拍攝日期與時間戳**：預設啟用 `-map_metadata 0` 並同步原檔修改時間（mtime），避免轉檔後影片日期全變成今天。
* **網頁 / 手機秒播最佳化**：預設加入 `-movflags +faststart`，將 MP4 索引（`moov`）移至檔頭。
* **一鍵去音軌（靜音）**：實驗室錄影常不需現場環境音，勾選即可 `-an` 去除音訊並直接走 L1 秒轉。
* **防誤覆蓋機制**：預設若目標已存在同名 `.mp4`，自動命名為 `_1.mp4`、`_2.mp4`；亦可手動切換直接覆寫（且永不允許覆蓋輸入原檔本身）。
* **零彈窗 + 真實錯誤詳情**：Windows 下子行程設定 `CREATE_NO_WINDOW` 絕不閃出黑窗，失敗時於 UI 直接呈現 FFmpeg 關鍵 stderr 原因。

---

## 🏗️ 專案架構

```
movtomp4/
├── src/
│   ├── lib.rs                # 核心共用程式庫 (零 GUI 依賴)
│   ├── ffmpeg.rs             # FFmpeg 跨平台定位、串流探測、三段式策略、-progress 進度與取消控制
│   ├── cli.rs                # 無頭批次 CLI 參數解析與執行器
│   ├── main.rs               # 桌面 GUI 入口 (movtomp4)
│   ├── app.rs                # egui 互動介面、多執行緒佇列與訊息通訊
│   ├── fonts.rs              # 跨平台執行期系統中文字型載入 (Windows / macOS / Linux)
│   └── bin/
│       └── movtomp4-cli.rs   # 獨立命令列入口 (movtomp4-cli，無 GUI 依賴)
├── Cargo.toml                # 僅依賴 eframe、rfd、crossbeam-channel
├── setup.iss                 # Inno Setup 相對路徑安裝包腳本 (支援非管理員安裝)
└── README.md
```

### FFmpeg 自動偵測順序
程式啟動時依下列優先順序尋找 `ffmpeg`（Windows 為 `ffmpeg.exe`）：
1. 使用者手動指定的路徑（GUI「指定 FFmpeg」或 CLI `--ffmpeg`）
2. 執行檔所在目錄（`current_exe()` 同層目錄，解決從桌面捷徑或其他工作目錄啟動找不到的問題）
3. 系統環境變數 `PATH`
4. 目前工作目錄（方便 `cargo run` 開發測試）

---

## 🚀 使用方式

### GUI 模式（`movtomp4`）
1. 確保已安裝 FFmpeg 至系統 `PATH`，或將 `ffmpeg.exe`（Windows）放置於 `movtomp4.exe` 同目錄。
2. 雙擊啟動 `movtomp4`，將單一／多個影片檔或整個資料夾拖入視窗（或點擊按鈕加入）。
3. 檢視每個檔案自動判定的編碼與 L1/L2/L3 策略徽章，調整輸出位置與選項。
4. 點擊 **「開始批次處理」**，完成後可一鍵開啟輸出資料夾。

### CLI 模式（`movtomp4-cli`）
適合串接實驗室 Python / PowerShell / Shell 自動化腳本：

```bash
# 批次無損轉換整個資料夾到指定輸出目錄
movtomp4-cli -o ./mp4_out ./raw_recordings/

# 移除音軌（靜音）並保留原始檔案修改時間
movtomp4-cli --strip-audio clip1.mov clip2.mkv

# 遇到 ProRes 等不相容編碼時自動轉為高品質 H.264 (CRF 18)
movtomp4-cli --transcode camera_prores.mov

# 查看完整選項
movtomp4-cli --help
```

---

## 🌐 跨平台支援與適配性

| 平台 | 支援狀態 | 字型與執行說明 |
| :--- | :--- | :--- |
| **Windows 10 / 11 (x64 / ARM64)** | 完整支援 | 執行期自動讀取 `%WINDIR%\Fonts` 系統中文字型（微軟正黑體／微軟雅黑等），不嵌入商業字型檔；安裝包支援一般使用者無管理員權限安裝。 |
| **macOS (Apple Silicon / Intel)** | 原生編譯支援 | 執行期自動載入系統 PingFang / Hiragino 中文字型；建議透過 `brew install ffmpeg` 安裝 FFmpeg。 |
| **Linux (x64 / ARM64)** | 原生編譯支援 | 執行期自動尋找 Noto CJK / WenQuanYi 字型；`movtomp4-cli` 無任何 GUI 依賴，可直接部署於無頭伺服器。 |

---

## 🛠️ 開發、測試與打包

### 前置需求
* [Rust Toolchain](https://www.rust-lang.org/tools/install)（建議 1.75+ stable）
* [FFmpeg](https://ffmpeg.org/download.html)（置於系統 `PATH` 或專案根目錄）

### 常用指令
```bash
# 執行單元測試
cargo test

# 啟動 GUI 開發模式
cargo run

# 執行 CLI 開發模式
cargo run --bin movtomp4-cli -- --help

# 編譯最佳化 Release 雙執行檔 (產出 target/release/movtomp4 與 movtomp4-cli)
cargo build --release
```

### 產出 Windows 安裝檔（Inno Setup）
1. 在專案根目錄執行 `cargo build --release`。
2. （選用）若欲製作內含 FFmpeg 的離線安裝包，將 `ffmpeg.exe` 放於專案根目錄（未放亦可正常編譯，將改用系統 `PATH` 的 FFmpeg）。
3. 使用 [Inno Setup](https://jrsoftware.org/isinfo.php) 開啟 [setup.iss](setup.iss) 編譯，安裝檔將輸出至 `dist/movtomp4_2.0.0_x64_setup.exe`。
