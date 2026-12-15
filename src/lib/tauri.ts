import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";
import type {
  AnalyzedMedia,
  AppSettings,
  AuthConfig,
  BrowserState,
  DownloadRequest,
  DownloadTask,
  EncodeConfig,
  EncodeRequest,
  EncodeTask,
  EnginesStatus,
  GpuCapabilities,
  MediaProbeResult,
  PostQueueAction,
  QueueSnapshot,
} from "../types";

export const api = {
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("save_settings", { settings }),
  getQueueSnapshot: () => invoke<QueueSnapshot>("get_queue_snapshot"),
  checkEngines: () => invoke<EnginesStatus>("check_engines"),
  installEngine: (engine: "yt-dlp" | "ffmpeg" | "aria2c") =>
    invoke<EnginesStatus>("install_engine", { engine }),
  getGpuCapabilities: (refresh = false) =>
    invoke<GpuCapabilities>("get_gpu_capabilities", { refresh }),

  analyzeMediaUrl: (url: string, auth: AuthConfig) =>
    invoke<AnalyzedMedia>("analyze_media_url", { url, auth }),
  addDownloads: (requests: DownloadRequest[]) =>
    invoke<DownloadTask[]>("add_downloads", { requests }),
  downloadAction: (
    taskId: string,
    action: "pause" | "resume" | "retry" | "cancel" | "remove" | "priority_up" | "priority_down"
  ) => invoke<void>("download_action", { taskId, action }),
  bulkDownloadAction: (action: "pause_all" | "resume_all" | "clear_completed") =>
    invoke<void>("bulk_download_action", { action }),

  probeLocalMedia: (path: string) =>
    invoke<MediaProbeResult>("probe_local_media", { path }),
  previewFfmpegCommand: (
    inputPath: string,
    outputPath: string,
    config: EncodeConfig
  ) => invoke<[string, string]>("preview_ffmpeg_command", { inputPath, outputPath, config }),
  addEncodeTask: (request: EncodeRequest) =>
    invoke<EncodeTask>("add_encode_task", { request }),
  encodeAction: (taskId: string, action: "cancel" | "retry" | "resume" | "remove") =>
    invoke<void>("encode_action", { taskId, action }),
  clearCompletedEncodes: () => invoke<void>("clear_completed_encodes"),

  openBrowserWindow: (url: string) => invoke<void>("open_browser_window", { url }),
  closeBrowserWindow: () => invoke<void>("close_browser_window"),
  syncBrowserSession: () => invoke<number>("sync_browser_session"),
  getBrowserState: () => invoke<BrowserState>("get_browser_state"),
  clearSniffedStreams: () => invoke<void>("clear_sniffed_streams"),

  triggerPowerAction: (action: PostQueueAction) =>
    invoke<void>("trigger_power_action", { action }),
  cancelPowerAction: () => invoke<void>("cancel_power_action"),

  pickFolder: async (defaultPath?: string): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath,
      title: "Select Download / Output Folder",
    });
    return typeof selected === "string" ? selected : null;
  },

  pickMediaFile: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title: "Select Video or Audio File",
      filters: [
        {
          name: "Media Files",
          extensions: [
            "mp4",
            "mkv",
            "webm",
            "mov",
            "avi",
            "flv",
            "ts",
            "m4v",
            "wmv",
            "mp3",
            "m4a",
            "flac",
            "opus",
            "wav",
          ],
        },
        { name: "All Files", extensions: ["*"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickFile: async (title: string, extensions: string[]): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      title,
      filters: [
        { name: title, extensions },
        { name: "All Files", extensions: ["*"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  openFile: (path: string) => openPath(path),
  revealInFolder: (path: string) => revealItemInDir(path),
};
