use crate::models::{
    AppSettings, DownloadStatus, DownloadTask, EncodeStatus, EncodeTask, GpuCapabilities,
    QueueSnapshot, SniffedStream,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{Mutex, Notify, RwLock};

/// Handle to signal a running child process to pause or cancel
#[derive(Clone)]
pub struct ProcessControl {
    #[allow(dead_code)]
    pub pid: u32,
    pub cancel_tx: tokio::sync::watch::Sender<ControlSignal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSignal {
    Running,
    Pause,
    Cancel,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub webview_cookies_path: PathBuf,
    pub settings: RwLock<AppSettings>,
    pub downloads: RwLock<Vec<DownloadTask>>,
    pub encodes: RwLock<Vec<EncodeTask>>,
    pub gpu: RwLock<GpuCapabilities>,
    pub sniffed_streams: RwLock<Vec<SniffedStream>>,
    pub browser_current_url: RwLock<Option<String>>,
    pub browser_cookie_count: RwLock<usize>,
    pub sniffer_port: RwLock<u16>,
    pub sniffer_token: String,
    pub active_download_procs: Mutex<HashMap<String, ProcessControl>>,
    pub active_encode_procs: Mutex<HashMap<String, ProcessControl>>,
    pub download_notify: Arc<Notify>,
    pub encode_notify: Arc<Notify>,
    pub post_action_triggered: Mutex<bool>,
}

impl AppState {
    pub fn new() -> Self {
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("StreamForge");
        let bin_dir = data_dir.join("bin");
        let webview_cookies_path = data_dir.join("webview_cookies.txt");

        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&bin_dir);

        let settings = Self::load_json::<AppSettings>(&data_dir.join("settings.json"))
            .unwrap_or_default();

        // Ensure default download directory exists
        let _ = std::fs::create_dir_all(&settings.download_dir);

        // Load persisted tasks, resetting any in-flight tasks from previous run to Paused/Queued safely
        let mut downloads =
            Self::load_json::<Vec<DownloadTask>>(&data_dir.join("downloads.json"))
                .unwrap_or_default();
        for task in &mut downloads {
            if matches!(
                task.status,
                DownloadStatus::Fetching | DownloadStatus::Downloading | DownloadStatus::Merging
            ) {
                task.status = DownloadStatus::Paused;
                task.speed_bps = 0;
                task.eta_seconds = None;
            }
        }

        let mut encodes =
            Self::load_json::<Vec<EncodeTask>>(&data_dir.join("encodes.json")).unwrap_or_default();
        for task in &mut encodes {
            if task.status == EncodeStatus::Encoding {
                task.status = EncodeStatus::Paused;
                task.fps = 0.0;
                task.eta_seconds = None;
            }
        }

        Self {
            data_dir,
            bin_dir,
            webview_cookies_path,
            settings: RwLock::new(settings),
            downloads: RwLock::new(downloads),
            encodes: RwLock::new(encodes),
            gpu: RwLock::new(GpuCapabilities::default()),
            sniffed_streams: RwLock::new(Vec::new()),
            browser_current_url: RwLock::new(None),
            browser_cookie_count: RwLock::new(0),
            sniffer_port: RwLock::new(0),
            sniffer_token: uuid::Uuid::new_v4().to_string(),
            active_download_procs: Mutex::new(HashMap::new()),
            active_encode_procs: Mutex::new(HashMap::new()),
            download_notify: Arc::new(Notify::new()),
            encode_notify: Arc::new(Notify::new()),
            post_action_triggered: Mutex::new(false),
        }
    }

    fn load_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> Option<T> {
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub async fn persist_settings(&self) {
        let settings = self.settings.read().await.clone();
        if let Ok(json) = serde_json::to_string_pretty(&settings) {
            let _ = tokio::fs::write(self.data_dir.join("settings.json"), json).await;
        }
    }

    pub async fn persist_downloads(&self) {
        let downloads = self.downloads.read().await.clone();
        if let Ok(json) = serde_json::to_string_pretty(&downloads) {
            let _ = tokio::fs::write(self.data_dir.join("downloads.json"), json).await;
        }
    }

    pub async fn persist_encodes(&self) {
        let encodes = self.encodes.read().await.clone();
        if let Ok(json) = serde_json::to_string_pretty(&encodes) {
            let _ = tokio::fs::write(self.data_dir.join("encodes.json"), json).await;
        }
    }

    pub async fn snapshot(&self) -> QueueSnapshot {
        let downloads = self.downloads.read().await.clone();
        let encodes = self.encodes.read().await.clone();
        let active_downloads = downloads
            .iter()
            .filter(|d| {
                matches!(
                    d.status,
                    DownloadStatus::Fetching | DownloadStatus::Downloading | DownloadStatus::Merging
                )
            })
            .count();
        let active_encodes = encodes
            .iter()
            .filter(|e| e.status == EncodeStatus::Encoding)
            .count();
        let total_speed_bps: u64 = downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .map(|d| d.speed_bps)
            .sum();

        QueueSnapshot {
            downloads,
            encodes,
            active_downloads,
            active_encodes,
            total_speed_bps,
        }
    }
}
