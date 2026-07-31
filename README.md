# Lossless MOV to MP4 Converter (無損 MOV 轉 MP4 工具)

[![Rust](https://img.shields.io/badge/Language-Rust-orange.svg)](https://www.rust-lang.org/)
[![GUI Framework](https://img.shields.io/badge/GUI-egui%2Feframe-blue.svg)](https://github.com/emilk/egui)
[![FFmpeg](https://img.shields.io/badge/Engine-FFmpeg-green.svg)](https://ffmpeg.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-lightgrey.svg)](https://www.microsoft.com/windows)

一個基於 **Rust** 與 **egui / eframe** 開發的輕量化 Windows GUI 應用程式。專為將 QuickTime (`.mov`) 影片檔案快速、無損地重封裝（Remux）為標準 MP4 (`.mp4`) 格式而設計。

---

## 💡 技術原理與核心特色

與傳統需要重新編碼（Re-encoding）的轉檔工具不同，本工具採用 FFmpeg 的 **`-c copy` (Stream Copy / 重封裝)** 模式：

* **⚡ 極速處理**：僅更換影片容器格式（Container Format），不重新編碼畫質與音訊，轉檔速度僅取決於硬體磁碟 I/O。
* **💎 零畫質損失**：完全保留原始影音軌數據，100% 無損轉換。
* **🎯 拖曳直覺操作**：支援直接將 `.mov` / `.MOV` 檔案拖入視窗，或透過檔案選擇器載入。
* **📁 彈性輸出位置**：預設儲存於原檔同資料夾，亦支援自訂目標資料夾。
* **⚡ 異步響應式 UI**：基於 `crossbeam-channel` 進行多執行緒通訊，轉檔過程介面順暢不凍結。
* **🔤 繁體中文支援**：內建微軟正黑體 (`msjh.ttc`) 渲染，介面文字清晰不缺字。
* **🖥️ 靜音視窗體驗**：發布版本隱藏背景 CMD 控制台視窗，提供純粹的桌面應用程式體驗。

---

## 🏗️ 專案架構 (Architecture)

本專案採用經典的 **事件驅動 + 多執行緒訊息傳遞（Message Passing）** 架構：

```
┌───────────────────────────────────────────────────────────┐
│                    GUI Thread (egui)                      │
│                                                           │
│  - 繪製 UI 介面 (主視窗、拖曳區、按鈕、狀態列)                 │
│  - 處理使用者互動 (檔案選擇、輸出路徑變更、發起轉檔)              │
│  - 接收來自 Worker Thread 的 AppMsg 訊息並更新 UI             │
└──────────────────────────────▲────────────────────────────┘
                               │
               crossbeam-channel (AppMsg)
                               │
┌──────────────────────────────┴────────────────────────────┐
│                  Worker Threads (Background)              │
│                                                           │
│  1. FFmpeg 環境檢查執行緒:                                  │
│     - 啟動時檢查 .\\ffmpeg.exe 是否存在                       │
│     - 發送 FfmpegReady 訊息回傳狀態                          │
│                                                           │
│  2. FFmpeg 轉檔執行緒:                                      │
│     - 調用 Command::new(".\\ffmpeg.exe")                   │
│     - 執行命令: ffmpeg -y -i <input> -c copy <output>     │
│     - 發送 ConversionDone 訊息通知轉檔結果                    │
└───────────────────────────────────────────────────────────┘
```

### 主要技術選型 (Tech Stack)

| 元件 / 函式庫 | 用途說明 |
| :--- | :--- |
| **Rust 2021** | 核心開發語言，提供記憶體安全與高效能執行 |
| **`eframe` / `egui` (0.27)** | 跨平台即時模式 (Immediate Mode) GUI 框架 |
| **`rfd` (0.14)** | 原生檔案與資料夾對話框選取 (Rusty File Dialogs) |
| **`crossbeam-channel` (0.5)** | 高效能多生產者多消費者 (MPMC) 訊息傳送通道 |
| **FFmpeg Binary** | 底層影音串流重封裝處理引擎 (`-c copy`) |
| **Inno Setup** | Windows 安裝包打包工具配置 (`setup.iss`) |

---

## 📂 專案結構 (Project Structure)

```
movtomp4/
├── src/
│   └── main.rs          # 主程式與 GUI / 轉檔邏輯
├── Cargo.toml           # Rust 專案與依賴套件設定
├── setup.iss            # Inno Setup 打包安裝檔腳本
├── ffmpeg.exe           # FFmpeg Windows 可執行檔 (執行必要)
└── README.md            # 專案說明文件
```

---

## 🚀 使用說明 (Usage)

### 1. 下載與執行
* 解開程式壓縮檔後，請確保 **`movtomp4.exe`** 與 **`ffmpeg.exe`** 位於 **同一個資料夾** 下。
* 雙擊 `movtomp4.exe` 即可啟動。

### 2. 轉檔步驟
1. **選擇檔案**：
   * 將 `.mov` 影片檔案直接 **拖曳** 至程式視窗內，或點擊 **「或點擊這裡手動選擇檔案」** 選取 MOV 檔案。
2. **選擇輸出路徑（可選）**：
   * 預設輸出路徑為「與來源檔案相同資料夾」。
   * 如需更換，點擊 **「更換位置」** 選取目標資料夾；亦可隨時點擊 **「重設預設」** 復原。
3. **開始轉檔**：
   * 點擊 **「開始轉檔！」** 按鈕，程式將在背景呼叫 FFmpeg 進行無損轉換。
   * 轉檔完成後狀態欄位將顯示儲存路徑與成功提示。

---

## 🛠️ 開發與編譯 (Development & Build)

### 前置需求
* [Rust Toolchain](https://www.rust-lang.org/tools/install) (推薦 latest stable)
* Windows 系統 (內建 `C:/Windows/Fonts/msjh.ttc` 微軟正黑體)
* [FFmpeg.exe](https://ffmpeg.org/download.html) 可執行檔

### 1. 執行開發測試
在專案根目錄下運行：
```bash
cargo run
```

### 2. 編譯 Release 版本
執行以下命令編譯發行版本（會自動套用 `windows_subsystem = "windows"` 隱藏控制台視窗）：
```bash
cargo build --release
```
編譯完成的可執行檔將位於 `target/release/movtomp4.exe`。

### 3. 部署打包
發布時請將下列檔案放置於同一目錄：
* `movtomp4.exe`
* `ffmpeg.exe`

若欲產出 Windows 安裝檔 (`movtomp4_installer.exe`)，可使用 [Inno Setup](https://jrsoftware.org/isinfo.php) 開啟專案根目錄下的 `setup.iss` 進行編譯打包。

---

## 📝 授權與注意事項

* 本工具僅作為 FFmpeg 指令介面的 GUI 包裝器，使用 FFmpeg 進行影音重封裝作業。
* 轉檔時請確保輸入檔案包含有效的 H.264/HEVC 與 AAC 等 MP4 容器支援之編碼格式。
