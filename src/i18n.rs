//! Bilingual UI localization (Traditional Chinese / English) with automatic OS locale detection.

use movtomp4::ffmpeg::{FfmpegSource, MediaInfo, RemuxStrategy};

/// Supported UI display languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    /// Traditional Chinese (zh-TW).
    ZhTw,
    /// English (en).
    En,
}

impl Lang {
    /// Detects the preferred language from the host operating system.
    pub fn detect_system() -> Self {
        #[cfg(windows)]
        {
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            let lang_id = unsafe { GetUserDefaultUILanguage() };
            // Primary language ID 0x04 = LANG_CHINESE (zh-TW, zh-CN, zh-HK, zh-SG, zh-MO).
            if (lang_id & 0x03FF) == 0x04 {
                return Self::ZhTw;
            }
            Self::En
        }

        #[cfg(not(windows))]
        {
            for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
                if let Ok(val) = std::env::var(key) {
                    if val.to_ascii_lowercase().starts_with("zh") {
                        return Self::ZhTw;
                    }
                    if !val.is_empty() {
                        return Self::En;
                    }
                }
            }
            Self::En
        }
    }

    /// Toggles between Traditional Chinese and English.
    pub fn toggled(self) -> Self {
        match self {
            Self::ZhTw => Self::En,
            Self::En => Self::ZhTw,
        }
    }

    /// Picks the localized string for the current language.
    pub fn t<'a>(self, zh: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::ZhTw => zh,
            Self::En => en,
        }
    }

    /// Formats the FFmpeg discovery origin label.
    pub fn ffmpeg_source(self, source: FfmpegSource) -> &'static str {
        match (self, source) {
            (Self::ZhTw, _) => source.label_zh(),
            (Self::En, FfmpegSource::NextToExecutable) => "Next to app",
            (Self::En, FfmpegSource::SystemPath) => "System PATH",
            (Self::En, FfmpegSource::WorkingDirectory) => "Working dir",
            (Self::En, FfmpegSource::Custom) => "Custom",
        }
    }

    /// Formats the three-tier strategy badge text.
    pub fn strategy_badge(self, strategy: &RemuxStrategy) -> String {
        match (self, strategy) {
            (Self::ZhTw, _) => strategy.badge_zh(),
            (Self::En, RemuxStrategy::DirectRemux) => "L1 Pure Lossless Remux".to_string(),
            (Self::En, RemuxStrategy::VideoCopyAudioAac { audio_codec }) => {
                format!("L2 Lossless Video + AAC Audio ({audio_codec})")
            }
            (Self::En, RemuxStrategy::TranscodeH264 { video_codec }) => {
                format!("L3 H.264 Fallback ({video_codec})")
            }
            (Self::En, RemuxStrategy::IncompatibleVideo { video_codec }) => {
                format!("Incompatible with MP4 ({video_codec}; enable auto-transcode)")
            }
        }
    }

    /// Formats detected media stream summary.
    pub fn codec_summary(self, info: &MediaInfo) -> String {
        match self {
            Self::ZhTw => info.codec_summary(),
            Self::En => {
                let v = if info.video_codecs.is_empty() {
                    "none".to_string()
                } else {
                    info.video_codecs.join("+")
                };
                let a = if info.audio_codecs.is_empty() {
                    "none".to_string()
                } else {
                    info.audio_codecs.join("+")
                };
                if info.has_extra_streams {
                    format!("Video: {v} | Audio: {a} (extra data/subtitle tracks auto-dropped)")
                } else {
                    format!("Video: {v} | Audio: {a}")
                }
            }
        }
    }
}
