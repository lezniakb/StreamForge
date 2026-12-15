import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Cpu,
  Download,
  Minus,
  Moon,
  Square,
  Sun,
  X,
  Zap,
} from "lucide-react";
import { formatSpeed } from "../lib/format";
import { useAppStore } from "../store/appStore";

export function TitleBar() {
  const { settings, updateSettings, activeDownloads, activeEncodes, totalSpeedBps, gpu } =
    useAppStore();

  const isDark = settings?.theme !== "light";

  const toggleTheme = async () => {
    if (!settings) return;
    await updateSettings({
      ...settings,
      theme: isDark ? "light" : "dark",
    });
  };

  const win = getCurrentWindow();

  const gpuLabel =
    gpu?.recommendedBackend === "nvenc"
      ? "NVIDIA NVENC"
      : gpu?.recommendedBackend === "amf"
        ? "AMD AMF"
        : gpu?.recommendedBackend === "qsv"
          ? "Intel QSV"
          : "CPU Mode";

  return (
    <header
      data-tauri-drag-region
      className="h-10 flex items-center justify-between px-3 border-b select-none shrink-0"
      style={{ borderColor: "var(--sf-border)" }}
    >
      {/* Left: Brand */}
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <div
          className="w-6 h-6 rounded-md flex items-center justify-center shadow-sm"
          style={{
            background: "linear-gradient(135deg, #0ea5e9, #2563eb)",
          }}
        >
          <Download className="w-3.5 h-3.5 text-white" strokeWidth={2.5} />
        </div>
        <span
          data-tauri-drag-region
          className="font-semibold text-[13px] tracking-tight"
        >
          StreamForge
        </span>
        <span
          className="text-[11px] px-1.5 py-0.5 rounded font-medium"
          style={{
            background: "var(--sf-accent-soft)",
            color: "var(--sf-accent)",
          }}
        >
          Win11
        </span>
      </div>

      {/* Center: Live Telemetry */}
      <div
        data-tauri-drag-region
        className="flex items-center gap-3 text-[12px]"
        style={{ color: "var(--sf-text-muted)" }}
      >
        {(activeDownloads > 0 || totalSpeedBps > 0) && (
          <div
            className="flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11.5px] font-medium"
            style={{
              background: "var(--sf-accent-soft)",
              color: "var(--sf-accent)",
            }}
          >
            <Zap className="w-3 h-3" />
            <span>{formatSpeed(totalSpeedBps)}</span>
            <span className="opacity-70">· {activeDownloads} active</span>
          </div>
        )}
        {activeEncodes > 0 && (
          <div className="flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11.5px] font-medium bg-amber-500/15 text-amber-400">
            <Cpu className="w-3 h-3 animate-pulse" />
            <span>{activeEncodes} encoding</span>
          </div>
        )}
        <div
          className="hidden sm:flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[11px] border"
          style={{ borderColor: "var(--sf-border)" }}
          title={gpu?.detectedGpus?.join(", ") || "GPU Hardware Acceleration"}
        >
          <span
            className={`w-1.5 h-1.5 rounded-full ${
              gpu && gpu.recommendedBackend !== "cpu"
                ? "bg-emerald-400"
                : "bg-slate-400"
            }`}
          />
          <span>{gpuLabel}</span>
        </div>
      </div>

      {/* Right: Theme + Native Window Controls */}
      <div className="flex items-center gap-1">
        <button
          onClick={toggleTheme}
          title={isDark ? "Switch to Light theme" : "Switch to Dark theme"}
          className="w-8 h-7 rounded-md flex items-center justify-center transition-colors hover:bg-white/10 cursor-pointer"
          style={{ color: "var(--sf-text-muted)" }}
        >
          {isDark ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
        </button>

        <button
          onClick={() => win.minimize()}
          title="Minimize"
          className="w-9 h-7 rounded-md flex items-center justify-center transition-colors hover:bg-white/10 cursor-pointer"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => win.toggleMaximize()}
          title="Maximize / Restore"
          className="w-9 h-7 rounded-md flex items-center justify-center transition-colors hover:bg-white/10 cursor-pointer"
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          onClick={() => win.close()}
          title={settings?.minimizeToTray ? "Minimize to Tray" : "Close"}
          className="w-9 h-7 rounded-md flex items-center justify-center transition-colors hover:bg-red-500 hover:text-white cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
