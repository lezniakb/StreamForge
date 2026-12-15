import { listen } from "@tauri-apps/api/event";
import { AlertCircle, CheckCircle2, Info } from "lucide-react";
import { useEffect } from "react";
import { AddDownloadModal } from "./components/AddDownloadModal";
import { BrowserSnifferTab } from "./components/BrowserSnifferTab";
import { DownloadsTab } from "./components/DownloadsTab";
import { EncodingTab } from "./components/EncodingTab";
import { PostActionBanner } from "./components/PostActionBanner";
import { SettingsTab } from "./components/SettingsTab";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { useAppStore } from "./store/appStore";
import type {
  EngineInstallProgress,
  EnginesStatus,
  GpuCapabilities,
  PostQueueAction,
  QueueSnapshot,
  SniffedStream,
} from "./types";

export default function App() {
  const {
    activeTab,
    settings,
    toast,
    hydrate,
    applyQueueSnapshot,
    setGpu,
    setEngines,
    setSniffedStreams,
    setBrowserUrl,
    setBrowserCookies,
    setEngineProgress,
    setPostActionCountdown,
  } = useAppStore();

  // Apply Dark/Light theme class on document root
  useEffect(() => {
    const mode = settings?.theme ?? "dark";
    const root = document.documentElement;
    if (mode === "light") {
      root.classList.remove("dark");
    } else if (mode === "dark") {
      root.classList.add("dark");
    } else {
      const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      root.classList.toggle("dark", prefersDark);
    }
  }, [settings?.theme]);

  // Initial hydrate & live Rust backend event subscriptions
  useEffect(() => {
    hydrate();

    const unsubs: Promise<() => void>[] = [
      listen<QueueSnapshot>("queue-updated", (e) => applyQueueSnapshot(e.payload)),
      listen<GpuCapabilities>("gpu-capabilities-updated", (e) => setGpu(e.payload)),
      listen<EnginesStatus>("engines-status-updated", (e) => setEngines(e.payload)),
      listen<SniffedStream[]>("sniffed-streams-updated", (e) => setSniffedStreams(e.payload)),
      listen<string>("browser-url-changed", (e) => setBrowserUrl(e.payload)),
      listen<number>("webview-cookies-synced", (e) => setBrowserCookies(e.payload)),
      listen<EngineInstallProgress>("engine-install-progress", (e) =>
        setEngineProgress(e.payload)
      ),
      listen<PostQueueAction>("post-queue-countdown", (e) =>
        setPostActionCountdown(e.payload)
      ),
    ];

    return () => {
      unsubs.forEach((p) => p.then((fn) => fn()));
    };
  }, [
    hydrate,
    applyQueueSnapshot,
    setGpu,
    setEngines,
    setSniffedStreams,
    setBrowserUrl,
    setBrowserCookies,
    setEngineProgress,
    setPostActionCountdown,
  ]);

  return (
    <div className="sf-app-shell h-screen w-screen flex flex-col overflow-hidden">
      <TitleBar />
      <PostActionBanner />

      <div className="flex-1 flex overflow-hidden">
        <Sidebar />
        <main className="flex-1 p-4 overflow-hidden">
          {activeTab === "downloads" && <DownloadsTab />}
          {activeTab === "encoding" && <EncodingTab />}
          {activeTab === "browser" && <BrowserSnifferTab />}
          {activeTab === "settings" && <SettingsTab />}
        </main>
      </div>

      <AddDownloadModal />

      {/* High-Contrast Fluent Toast */}
      {toast && (
        <div
          className={`fixed bottom-5 right-5 z-50 px-4 py-3 rounded-xl text-[13px] font-semibold shadow-2xl border flex items-center gap-2.5 ${
            toast.kind === "success"
              ? "bg-emerald-600 border-emerald-400 text-white"
              : toast.kind === "error"
                ? "bg-rose-600 border-rose-400 text-white"
                : "bg-slate-800 border-sky-400/60 text-white"
          }`}
        >
          {toast.kind === "success" ? (
            <CheckCircle2 className="w-4 h-4 shrink-0" />
          ) : toast.kind === "error" ? (
            <AlertCircle className="w-4 h-4 shrink-0" />
          ) : (
            <Info className="w-4 h-4 shrink-0 text-sky-300" />
          )}
          <span>{toast.message}</span>
        </div>
      )}
    </div>
  );
}
