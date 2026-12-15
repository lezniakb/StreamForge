export type ThemeMode = "system" | "dark" | "light";
export type PostQueueAction = "none" | "sleep" | "hibernate" | "shutdown";
export type AuthSource = "none" | "browserCookies" | "webViewSession" | "cookieFile";

export interface AuthConfig {
  source: AuthSource;
  browser: string;
  browserProfile: string | null;
  cookieFile: string | null;
  headers: Record<string, string>;
}

export interface AppSettings {
  downloadDir: string;
  maxConcurrentDownloads: number;
  maxConcurrentEncodes: number;
  speedLimitKbps: number;
  useAria2c: boolean;
  aria2cConnections: number;
  concurrentFragments: number;
  theme: ThemeMode;
  minimizeToTray: boolean;
  showNotifications: boolean;
  postQueueAction: PostQueueAction;
  defaultAuth: AuthConfig;
  embedThumbnail: boolean;
  embedMetadata: boolean;
  embedChapters: boolean;
  downloadSubtitles: boolean;
  embedSubtitles: boolean;
  subtitleLangs: string;
  subtitleFormat: string;
  customYtdlpPath: string | null;
  customFfmpegPath: string | null;
  customAria2cPath: string | null;
  preferredHwAccel: string;
  customEncodePresets: CustomEncodePreset[];
}

export interface CustomEncodePreset {
  id: string;
  name: string;
  config: EncodeConfig;
}

export interface EngineBinaryInfo {
  name: string;
  installed: boolean;
  path: string | null;
  version: string | null;
  source: string;
}

export interface EnginesStatus {
  ytdlp: EngineBinaryInfo;
  ffmpeg: EngineBinaryInfo;
  ffprobe: EngineBinaryInfo;
  aria2c: EngineBinaryInfo;
  binDir: string;
}

export interface GpuCapabilities {
  nvencH264: boolean;
  nvencHevc: boolean;
  nvencAv1: boolean;
  amfH264: boolean;
  amfHevc: boolean;
  amfAv1: boolean;
  qsvH264: boolean;
  qsvHevc: boolean;
  qsvAv1: boolean;
  detectedGpus: string[];
  recommendedBackend: string;
}

export interface MediaFormat {
  formatId: string;
  ext: string;
  resolution: string;
  width: number | null;
  height: number | null;
  fps: number | null;
  vcodec: string;
  acodec: string;
  filesize: number | null;
  tbr: number | null;
  protocol: string | null;
  formatNote: string | null;
  hasVideo: boolean;
  hasAudio: boolean;
}

export interface SubtitleTrack {
  lang: string;
  name: string;
  isAuto: boolean;
  exts: string[];
}

export interface PlaylistEntry {
  id: string;
  title: string;
  url: string;
  duration: number | null;
  thumbnail: string | null;
  uploader: string | null;
}

export interface AnalyzedMedia {
  url: string;
  isPlaylist: boolean;
  title: string;
  uploader: string | null;
  duration: number | null;
  thumbnail: string | null;
  extractor: string | null;
  formats: MediaFormat[];
  subtitles: SubtitleTrack[];
  entries: PlaylistEntry[];
}

export interface EncodeConfig {
  container: string;
  videoCodec: string;
  hwAccel: string;
  rateControl: "crf" | "bitrate";
  crf: number;
  videoBitrateKbps: number;
  preset: string;
  tenBit: boolean;
  resolution: string;
  customWidth: number | null;
  customHeight: number | null;
  fps: string;
  customFps: number | null;
  audioCodec: string;
  audioBitrateKbps: number;
  audioChannels: string;
  subtitleMode: "copy" | "none" | "burn" | "attach";
  externalSubtitlePath: string | null;
  preserveMetadata: boolean;
  faststart: boolean;
  deleteSourceAfter: boolean;
  extraArgs: string;
}

export type DownloadStatus =
  | "queued"
  | "fetching"
  | "downloading"
  | "merging"
  | "paused"
  | "completed"
  | "error"
  | "cancelled";

export interface DownloadRequest {
  url: string;
  title: string;
  thumbnail: string | null;
  formatSelector: string;
  formatLabel: string;
  containerExt: string | null;
  outputDir: string;
  auth: AuthConfig;
  embedThumbnail: boolean;
  embedMetadata: boolean;
  embedChapters: boolean;
  downloadSubtitles: boolean;
  embedSubtitles: boolean;
  subtitleLangs: string;
  subtitleFormat: string;
  autoEncode: boolean;
  encodeConfig: EncodeConfig | null;
}

export interface DownloadTask extends DownloadRequest {
  id: string;
  outputFile: string | null;
  status: DownloadStatus;
  progress: number;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  etaSeconds: number | null;
  fragmentInfo: string | null;
  error: string | null;
  logs: string[];
  linkedEncodeId: string | null;
  createdAt: string;
  priority: number;
}

export type EncodeStatus =
  | "queued"
  | "encoding"
  | "paused"
  | "completed"
  | "error"
  | "cancelled";

export interface EncodeRequest {
  inputPath: string;
  outputDir: string | null;
  outputFilename: string | null;
  config: EncodeConfig;
  sourceDownloadId: string | null;
}

export interface EncodeTask {
  id: string;
  title: string;
  inputPath: string;
  outputPath: string;
  config: EncodeConfig;
  resolvedEncoder: string;
  status: EncodeStatus;
  progress: number;
  durationSeconds: number | null;
  currentTimeSeconds: number;
  fps: number;
  speed: string;
  bitrate: string;
  etaSeconds: number | null;
  inputSize: number | null;
  outputSize: number | null;
  error: string | null;
  logs: string[];
  sourceDownloadId: string | null;
  createdAt: string;
}

export interface ProbeStreamInfo {
  index: number;
  codecType: string;
  codecName: string;
  width: number | null;
  height: number | null;
  fps: number | null;
  bitrate: number | null;
  channels: number | null;
  sampleRate: string | null;
  language: string | null;
  title: string | null;
  pixFmt: string | null;
}

export interface MediaProbeResult {
  path: string;
  filename: string;
  formatName: string;
  durationSeconds: number;
  sizeBytes: number;
  bitrate: number;
  streams: ProbeStreamInfo[];
}

export interface SniffedStream {
  id: string;
  url: string;
  pageUrl: string;
  pageTitle: string;
  mediaType: string;
  mimeType: string | null;
  headers: Record<string, string>;
  detectedAt: string;
}

export interface EngineInstallProgress {
  engine: string;
  stage: string;
  progress: number;
  message: string;
}

export interface QueueSnapshot {
  downloads: DownloadTask[];
  encodes: EncodeTask[];
  activeDownloads: number;
  activeEncodes: number;
  totalSpeedBps: number;
}

export interface BrowserState {
  isOpen: boolean;
  currentUrl: string | null;
  cookieCount: number;
  hasCookieFile: boolean;
  streams: SniffedStream[];
}

export type ActiveTab = "downloads" | "encoding" | "browser" | "settings";

export const DEFAULT_ENCODE_CONFIG: EncodeConfig = {
  container: "mp4",
  videoCodec: "hevc",
  hwAccel: "auto",
  rateControl: "crf",
  crf: 24,
  videoBitrateKbps: 6000,
  preset: "medium",
  tenBit: false,
  resolution: "original",
  customWidth: null,
  customHeight: null,
  fps: "original",
  customFps: null,
  audioCodec: "aac",
  audioBitrateKbps: 192,
  audioChannels: "original",
  subtitleMode: "copy",
  externalSubtitlePath: null,
  preserveMetadata: true,
  faststart: true,
  deleteSourceAfter: false,
  extraArgs: "",
};
