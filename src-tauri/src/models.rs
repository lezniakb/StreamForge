use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PostQueueAction {
    None,
    Sleep,
    Hibernate,
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AuthSource {
    None,
    BrowserCookies,
    WebViewSession,
    CookieFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthConfig {
    pub source: AuthSource,
    /// Browser name for yt-dlp --cookies-from-browser: firefox, chrome, edge, brave, opera, vivaldi
    pub browser: String,
    /// Optional profile name (e.g. "Default", "Profile 1")
    pub browser_profile: Option<String>,
    /// Path to a Netscape cookies.txt file
    pub cookie_file: Option<String>,
    /// Optional custom headers captured from browser sniffer (Referer, User-Agent, etc.)
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            source: AuthSource::None,
            browser: "firefox".to_string(),
            browser_profile: None,
            cookie_file: None,
            headers: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub max_concurrent_downloads: usize,
    pub max_concurrent_encodes: usize,
    /// Speed limit in KB/s; 0 means unlimited
    pub speed_limit_kbps: u64,
    pub use_aria2c: bool,
    pub aria2c_connections: u32,
    pub concurrent_fragments: u32,
    pub theme: ThemeMode,
    pub minimize_to_tray: bool,
    pub show_notifications: bool,
    pub post_queue_action: PostQueueAction,
    pub default_auth: AuthConfig,
    /// Default metadata/subtitle preferences
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub download_subtitles: bool,
    pub embed_subtitles: bool,
    pub subtitle_langs: String,
    pub subtitle_format: String,
    /// Optional custom overrides for tool binaries
    pub custom_ytdlp_path: Option<String>,
    pub custom_ffmpeg_path: Option<String>,
    pub custom_aria2c_path: Option<String>,
    /// Default preferred hardware acceleration ("auto", "nvenc", "amf", "qsv", "cpu")
    pub preferred_hw_accel: String,
    /// User-created custom encoding presets
    #[serde(default)]
    pub custom_encode_presets: Vec<CustomEncodePreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomEncodePreset {
    pub id: String,
    pub name: String,
    pub config: EncodeConfig,
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_dir = dirs::video_dir()
            .or_else(dirs::download_dir)
            .unwrap_or_else(|| std::path::PathBuf::from("C:\\Downloads"))
            .join("StreamForge");

        Self {
            download_dir: default_dir.to_string_lossy().to_string(),
            max_concurrent_downloads: 3,
            max_concurrent_encodes: 1,
            speed_limit_kbps: 0,
            use_aria2c: true,
            aria2c_connections: 16,
            concurrent_fragments: 8,
            theme: ThemeMode::Dark,
            minimize_to_tray: true,
            show_notifications: true,
            post_queue_action: PostQueueAction::None,
            default_auth: AuthConfig::default(),
            embed_thumbnail: true,
            embed_metadata: true,
            embed_chapters: true,
            download_subtitles: false,
            embed_subtitles: false,
            subtitle_langs: "en,en-US".to_string(),
            subtitle_format: "srt".to_string(),
            custom_ytdlp_path: None,
            custom_ffmpeg_path: None,
            custom_aria2c_path: None,
            preferred_hw_accel: "auto".to_string(),
            custom_encode_presets: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineBinaryInfo {
    pub name: String,
    pub installed: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub source: String, // "managed", "system", "custom", "missing"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnginesStatus {
    pub ytdlp: EngineBinaryInfo,
    pub ffmpeg: EngineBinaryInfo,
    pub ffprobe: EngineBinaryInfo,
    pub aria2c: EngineBinaryInfo,
    pub bin_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuCapabilities {
    pub nvenc_h264: bool,
    pub nvenc_hevc: bool,
    pub nvenc_av1: bool,
    pub amf_h264: bool,
    pub amf_hevc: bool,
    pub amf_av1: bool,
    pub qsv_h264: bool,
    pub qsv_hevc: bool,
    pub qsv_av1: bool,
    pub detected_gpus: Vec<String>,
    pub recommended_backend: String, // "nvenc", "amf", "qsv", "cpu"
}

impl Default for GpuCapabilities {
    fn default() -> Self {
        Self {
            nvenc_h264: false,
            nvenc_hevc: false,
            nvenc_av1: false,
            amf_h264: false,
            amf_hevc: false,
            amf_av1: false,
            qsv_h264: false,
            qsv_hevc: false,
            qsv_av1: false,
            detected_gpus: vec![],
            recommended_backend: "cpu".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vcodec: String,
    pub acodec: String,
    pub filesize: Option<u64>,
    pub tbr: Option<f64>,
    pub protocol: Option<String>,
    pub format_note: Option<String>,
    pub has_video: bool,
    pub has_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub lang: String,
    pub name: String,
    pub is_auto: bool,
    pub exts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub uploader: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzedMedia {
    pub url: String,
    pub is_playlist: bool,
    pub title: String,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub extractor: Option<String>,
    pub formats: Vec<MediaFormat>,
    pub subtitles: Vec<SubtitleTrack>,
    pub entries: Vec<PlaylistEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeConfig {
    /// Output container: mp4, mkv, webm, mov, avi, mp3, m4a, flac, opus
    pub container: String,
    /// Video codec: hevc, h264, av1, vp9, prores, copy, none
    pub video_codec: String,
    /// Hardware acceleration: auto, nvenc, amf, qsv, cpu
    pub hw_accel: String,
    /// Rate control mode: "crf" or "bitrate"
    pub rate_control: String,
    /// Constant quality value (0-51, e.g. 23 for H.264, 26 for HEVC)
    pub crf: u32,
    /// Target video bitrate in kbps when rate_control == "bitrate"
    pub video_bitrate_kbps: u32,
    /// Encoder speed preset: ultrafast, fast, medium, slow, veryslow
    pub preset: String,
    /// 10-bit pixel format (yuv420p10le / p010le)
    pub ten_bit: bool,
    /// Resolution: "original", "2160p", "1440p", "1080p", "720p", "480p", "custom"
    pub resolution: String,
    pub custom_width: Option<u32>,
    pub custom_height: Option<u32>,
    /// FPS: "original", "120", "60", "50", "30", "25", "24", "custom"
    pub fps: String,
    pub custom_fps: Option<f64>,
    /// Audio codec: aac, opus, mp3, flac, ac3, copy, none
    pub audio_codec: String,
    /// Audio bitrate in kbps: 64, 96, 128, 192, 256, 320
    pub audio_bitrate_kbps: u32,
    /// Audio channels: "original", "2", "1", "6"
    pub audio_channels: String,
    /// Subtitle mode: "copy", "none", "burn", "attach"
    pub subtitle_mode: String,
    /// Optional external subtitle path for burn or attach
    pub external_subtitle_path: Option<String>,
    pub preserve_metadata: bool,
    pub faststart: bool,
    pub delete_source_after: bool,
    /// Optional extra raw ffmpeg arguments
    pub extra_args: String,
}

impl Default for EncodeConfig {
    fn default() -> Self {
        Self {
            container: "mp4".to_string(),
            video_codec: "hevc".to_string(),
            hw_accel: "auto".to_string(),
            rate_control: "crf".to_string(),
            crf: 24,
            video_bitrate_kbps: 6000,
            preset: "medium".to_string(),
            ten_bit: false,
            resolution: "original".to_string(),
            custom_width: None,
            custom_height: None,
            fps: "original".to_string(),
            custom_fps: None,
            audio_codec: "aac".to_string(),
            audio_bitrate_kbps: 192,
            audio_channels: "original".to_string(),
            subtitle_mode: "copy".to_string(),
            external_subtitle_path: None,
            preserve_metadata: true,
            faststart: true,
            delete_source_after: false,
            extra_args: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    Queued,
    Fetching,
    Downloading,
    Merging,
    Paused,
    Completed,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub url: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub format_selector: String,
    pub format_label: String,
    pub container_ext: Option<String>,
    pub output_dir: String,
    pub auth: AuthConfig,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub download_subtitles: bool,
    pub embed_subtitles: bool,
    pub subtitle_langs: String,
    pub subtitle_format: String,
    pub auto_encode: bool,
    pub encode_config: Option<EncodeConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub format_selector: String,
    pub format_label: String,
    pub container_ext: Option<String>,
    pub output_dir: String,
    pub output_file: Option<String>,
    pub status: DownloadStatus,
    pub progress: f64,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub fragment_info: Option<String>,
    pub error: Option<String>,
    pub logs: Vec<String>,
    pub auth: AuthConfig,
    pub embed_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    pub download_subtitles: bool,
    pub embed_subtitles: bool,
    pub subtitle_langs: String,
    pub subtitle_format: String,
    pub auto_encode: bool,
    pub encode_config: Option<EncodeConfig>,
    pub linked_encode_id: Option<String>,
    pub created_at: String,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EncodeStatus {
    Queued,
    Encoding,
    Paused,
    Completed,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeRequest {
    pub input_path: String,
    pub output_dir: Option<String>,
    pub output_filename: Option<String>,
    pub config: EncodeConfig,
    pub source_download_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeTask {
    pub id: String,
    pub title: String,
    pub input_path: String,
    pub output_path: String,
    pub config: EncodeConfig,
    pub resolved_encoder: String,
    pub status: EncodeStatus,
    pub progress: f64,
    pub duration_seconds: Option<f64>,
    pub current_time_seconds: f64,
    pub fps: f64,
    pub speed: String,
    pub bitrate: String,
    pub eta_seconds: Option<u64>,
    pub input_size: Option<u64>,
    pub output_size: Option<u64>,
    pub error: Option<String>,
    pub logs: Vec<String>,
    pub source_download_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeStreamInfo {
    pub index: u32,
    pub codec_type: String,
    pub codec_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub bitrate: Option<u64>,
    pub channels: Option<u32>,
    pub sample_rate: Option<String>,
    pub language: Option<String>,
    pub title: Option<String>,
    pub pix_fmt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbeResult {
    pub path: String,
    pub filename: String,
    pub format_name: String,
    pub duration_seconds: f64,
    pub size_bytes: u64,
    pub bitrate: u64,
    pub streams: Vec<ProbeStreamInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SniffedStream {
    pub id: String,
    pub url: String,
    pub page_url: String,
    pub page_title: String,
    pub media_type: String, // "HLS", "DASH", "MP4", "WebM", "Video", "Audio"
    pub mime_type: Option<String>,
    pub headers: HashMap<String, String>,
    pub detected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInstallProgress {
    pub engine: String,
    pub stage: String,
    pub progress: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub downloads: Vec<DownloadTask>,
    pub encodes: Vec<EncodeTask>,
    pub active_downloads: usize,
    pub active_encodes: usize,
    pub total_speed_bps: u64,
}
