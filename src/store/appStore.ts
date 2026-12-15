import { create } from "zustand";
import { api } from "../lib/tauri";
import type {
  ActiveTab,
  AppSettings,
  AuthConfig,
  BrowserState,
  DownloadTask,
  EncodeTask,
  EngineInstallProgress,
  EnginesStatus,
  GpuCapabilities,
  PostQueueAction,
  QueueSnapshot,
  SniffedStream,
} from "../types";

export interface AddModalPayload {
  initialUrl: string;
  initialAuth?: AuthConfig;
  initialTitle?: string;
}

interface StoreState {
  activeTab: ActiveTab;
  setActiveTab: (tab: ActiveTab) => void;

  settings: AppSettings | null;
  engines: EnginesStatus | null;
  gpu: GpuCapabilities | null;
  downloads: DownloadTask[];
  encodes: EncodeTask[];
  activeDownloads: number;
  activeEncodes: number;
  totalSpeedBps: number;

  browserState: BrowserState;
  engineProgress: Record<string, EngineInstallProgress>;
  postActionCountdown: PostQueueAction | null;

  addModal: AddModalPayload | null;
  openAddModal: (payload: AddModalPayload) => void;
  closeAddModal: () => void;

  // Pre-selected file to encode when jumping from Downloads -> Encoding tab
  pendingEncodeFile: string | null;
  sendToEncoder: (filePath: string) => void;
  clearPendingEncodeFile: () => void;

  toast: { message: string; kind: "info" | "success" | "error" } | null;
  showToast: (message: string, kind?: "info" | "success" | "error") => void;

  hydrate: () => Promise<void>;
  refreshEngines: () => Promise<void>;
  setEngines: (engines: EnginesStatus) => void;
  refreshGpu: (force?: boolean) => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<void>;
  applyQueueSnapshot: (snap: QueueSnapshot) => void;
  setGpu: (gpu: GpuCapabilities) => void;
  setSniffedStreams: (streams: SniffedStream[]) => void;
  setBrowserUrl: (url: string) => void;
  setBrowserCookies: (count: number) => void;
  setEngineProgress: (p: EngineInstallProgress) => void;
  setPostActionCountdown: (action: PostQueueAction | null) => void;
}

export const useAppStore = create<StoreState>((set, get) => ({
  activeTab: "downloads",
  setActiveTab: (tab) => set({ activeTab: tab }),

  settings: null,
  engines: null,
  gpu: null,
  downloads: [],
  encodes: [],
  activeDownloads: 0,
  activeEncodes: 0,
  totalSpeedBps: 0,

  browserState: {
    isOpen: false,
    currentUrl: null,
    cookieCount: 0,
    hasCookieFile: false,
    streams: [],
  },
  engineProgress: {},
  postActionCountdown: null,

  addModal: null,
  openAddModal: (payload) => set({ addModal: payload }),
  closeAddModal: () => set({ addModal: null }),

  pendingEncodeFile: null,
  sendToEncoder: (filePath) =>
    set({ pendingEncodeFile: filePath, activeTab: "encoding" }),
  clearPendingEncodeFile: () => set({ pendingEncodeFile: null }),

  toast: null,
  showToast: (message, kind = "info") => {
    set({ toast: { message, kind } });
    window.setTimeout(() => {
      if (get().toast?.message === message) {
        set({ toast: null });
      }
    }, 3800);
  },

  hydrate: async () => {
    try {
      const [settings, snap, engines, gpu, browserState] = await Promise.all([
        api.getSettings(),
        api.getQueueSnapshot(),
        api.checkEngines(),
        api.getGpuCapabilities(false),
        api.getBrowserState(),
      ]);
      set({
        settings,
        engines,
        gpu,
        browserState,
        downloads: snap.downloads,
        encodes: snap.encodes,
        activeDownloads: snap.activeDownloads,
        activeEncodes: snap.activeEncodes,
        totalSpeedBps: snap.totalSpeedBps,
      });
    } catch (err) {
      console.error("Hydrate error:", err);
    }
  },

  refreshEngines: async () => {
    const engines = await api.checkEngines();
    set({ engines });
  },

  setEngines: (engines) => set({ engines }),

  refreshGpu: async (force = true) => {
    const gpu = await api.getGpuCapabilities(force);
    set({ gpu });
  },

  updateSettings: async (next) => {
    const saved = await api.saveSettings(next);
    set({ settings: saved });
  },

  applyQueueSnapshot: (snap) =>
    set({
      downloads: snap.downloads,
      encodes: snap.encodes,
      activeDownloads: snap.activeDownloads,
      activeEncodes: snap.activeEncodes,
      totalSpeedBps: snap.totalSpeedBps,
    }),

  setGpu: (gpu) => set({ gpu }),

  setSniffedStreams: (streams) =>
    set((s) => ({
      browserState: { ...s.browserState, streams },
    })),

  setBrowserUrl: (url) =>
    set((s) => ({
      browserState: { ...s.browserState, isOpen: true, currentUrl: url },
    })),

  setBrowserCookies: (count) =>
    set((s) => ({
      browserState: {
        ...s.browserState,
        cookieCount: count,
        hasCookieFile: count > 0 || s.browserState.hasCookieFile,
      },
    })),

  setEngineProgress: (p) =>
    set((s) => ({
      engineProgress: { ...s.engineProgress, [p.engine]: p },
    })),

  setPostActionCountdown: (action) => set({ postActionCountdown: action }),
}));
