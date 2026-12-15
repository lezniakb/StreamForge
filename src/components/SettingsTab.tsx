import {
  CheckCircle2,
  Cpu,
  DownloadCloud,
  FolderOpen,
  HardDrive,
  RefreshCw,
  Save,
  Wrench,
  XCircle,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import type { AppSettings, EngineBinaryInfo } from "../types";

export function SettingsTab() {
  const {
    settings,
    updateSettings,
    engines,
    refreshEngines,
    gpu,
    refreshGpu,
    engineProgress,
    showToast,
  } = useAppStore();

  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [installing, setInstalling] = useState<Record<string, boolean>>({});
  const [probingGpu, setProbingGpu] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [justSaved, setJustSaved] = useState(false);

  useEffect(() => {
    if (settings) setDraft(settings);
  }, [settings]);

  if (!draft) return null;

  const hasUnsavedChanges =
    settings != null && JSON.stringify(draft) !== JSON.stringify(settings);

  const handleSave = async () => {
    setSavingSettings(true);
    try {
      await updateSettings(draft);
      await refreshEngines();
      setJustSaved(true);
      showToast("Settings saved successfully!", "success");
      window.setTimeout(() => setJustSaved(false), 4000);
    } catch (err) {
      showToast(`Save failed: ${err}`, "error");
    } finally {
      setSavingSettings(false);
    }
  };

  const handleInstallEngine = async (name: "yt-dlp" | "ffmpeg" | "aria2c") => {
    setInstalling((p) => ({ ...p, [name]: true }));
    try {
      await api.installEngine(name);
      await refreshEngines();
      showToast(`${name} installed and updated successfully!`, "success");
    } catch (err) {
      showToast(`Install ${name} failed: ${err}`, "error");
    } finally {
      setInstalling((p) => ({ ...p, [name]: false }));
    }
  };

  const handleReprobeGpu = async () => {
    setProbingGpu(true);
    try {
      await refreshGpu(true);
      showToast("GPU encoder probe complete.", "success");
    } finally {
      setProbingGpu(false);
    }
  };

  const pickDownloadDir = async () => {
    const dir = await api.pickFolder(draft.downloadDir);
    if (dir) setDraft({ ...draft, downloadDir: dir });
  };

  const engineList: { key: "yt-dlp" | "ffmpeg" | "aria2c"; info?: EngineBinaryInfo; desc: string }[] =
    [
      {
        key: "yt-dlp",
        info: engines?.ytdlp,
        desc: "Universal video & format extractor supporting 1,000+ sites, HLS, DASH, and playlists",
      },
      {
        key: "ffmpeg",
        info: engines?.ffmpeg,
        desc: "Muxing, hardware-accelerated video re-encoding (HEVC/H.264/AV1), and ffprobe inspection",
      },
      {
        key: "aria2c",
        info: engines?.aria2c,
        desc: "16-connection parallel download accelerator for maximum line-rate download speed",
      },
    ];

  return (
    <div className="h-full overflow-y-auto pr-1 space-y-4">
      {/* Core Engines Manager */}
      <div className="sf-card p-4 space-y-3">
        <div className="flex items-center justify-between flex-wrap gap-2">
          <div className="flex items-center gap-2">
            <Wrench className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
            <div>
              <h2 className="font-semibold text-[15px]">
                Core Engines Manager (Auto-Managed Binaries)
              </h2>
              <div className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
                Checks <code>C:\Tools\...</code> first; downloads missing tools to{" "}
                <code>C:\Tools\...</code> (with automatic fallback to StreamForge{" "}
                <code>bin</code> on error).
              </div>
            </div>
          </div>
          <button
            onClick={() => refreshEngines()}
            className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh Status
          </button>
        </div>

        <div className="space-y-2.5">
          {engineList.map(({ key, info, desc }) => {
            const prog = engineProgress[key];
            const busy =
              Boolean(installing[key]) || (prog != null && prog.stage !== "done");
            return (
              <div
                key={key}
                className="p-3 rounded-lg border space-y-2"
                style={{
                  background: "var(--sf-input-bg)",
                  borderColor: "var(--sf-border)",
                }}
              >
                <div className="flex items-center justify-between gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      {info?.installed ? (
                        <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                      ) : (
                        <XCircle className="w-4 h-4 text-rose-400 shrink-0" />
                      )}
                      <span className="font-semibold text-[13.5px]">{key}</span>
                      {info?.source && info.source !== "missing" && (
                        <span
                          className="text-[10.5px] px-1.5 py-0.5 rounded uppercase font-semibold"
                          style={{
                            background: "var(--sf-accent-soft)",
                            color: "var(--sf-accent)",
                          }}
                        >
                          {info.source}
                        </span>
                      )}
                    </div>
                    <div className="text-[11.5px] mt-0.5" style={{ color: "var(--sf-text-muted)" }}>
                      {desc}
                    </div>
                    {info?.path && (
                      <div className="text-[11px] font-mono opacity-65 truncate mt-0.5">
                        {info.path} {info.version ? `· ${info.version}` : ""}
                      </div>
                    )}
                  </div>

                  <button
                    disabled={busy}
                    onClick={() => handleInstallEngine(key)}
                    className="sf-btn-primary text-[12px] flex items-center gap-1.5 shrink-0"
                  >
                    <DownloadCloud className="w-3.5 h-3.5" />
                    {busy ? "Installing…" : info?.installed ? "Update Latest" : "Install Now"}
                  </button>
                </div>

                {busy && prog && (
                  <div className="space-y-1">
                    <div className="h-1.5 w-full rounded-full overflow-hidden bg-slate-500/20">
                      <div
                        className="h-full rounded-full transition-all"
                        style={{
                          width: `${prog.progress}%`,
                          background: "var(--sf-accent)",
                        }}
                      />
                    </div>
                    <div className="text-[11px]" style={{ color: "var(--sf-text-muted)" }}>
                      {prog.message}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>

      {/* GPU Hardware Acceleration */}
      <div className="sf-card p-4 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Cpu className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
            <h2 className="font-semibold text-[15px]">
              GPU Hardware Encoding Capabilities
            </h2>
          </div>
          <button
            onClick={handleReprobeGpu}
            disabled={probingGpu}
            className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${probingGpu ? "animate-spin" : ""}`} />
            Re-Probe GPU
          </button>
        </div>

        {gpu && (
          <div className="space-y-2.5">
            <div className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
              Detected Adapters:{" "}
              <strong style={{ color: "var(--sf-text)" }}>
                {gpu.detectedGpus.length > 0 ? gpu.detectedGpus.join(" · ") : "None detected"}
              </strong>{" "}
              — Recommended backend:{" "}
              <strong className="uppercase" style={{ color: "var(--sf-accent)" }}>
                {gpu.recommendedBackend}
              </strong>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5 text-[12px]">
              {[
                {
                  vendor: "NVIDIA NVENC",
                  h264: gpu.nvencH264,
                  hevc: gpu.nvencHevc,
                  av1: gpu.nvencAv1,
                },
                {
                  vendor: "AMD AMF",
                  h264: gpu.amfH264,
                  hevc: gpu.amfHevc,
                  av1: gpu.amfAv1,
                },
                {
                  vendor: "Intel QuickSync (QSV)",
                  h264: gpu.qsvH264,
                  hevc: gpu.qsvHevc,
                  av1: gpu.qsvAv1,
                },
              ].map((v) => (
                <div
                  key={v.vendor}
                  className="p-2.5 rounded-lg border space-y-1.5"
                  style={{
                    background: "var(--sf-input-bg)",
                    borderColor: "var(--sf-border)",
                  }}
                >
                  <div className="font-semibold">{v.vendor}</div>
                  <div className="flex gap-1.5">
                    {[
                      ["H.264", v.h264],
                      ["HEVC", v.hevc],
                      ["AV1", v.av1],
                    ].map(([codec, ok]) => (
                      <span
                        key={codec as string}
                        className={`text-[11px] px-2 py-0.5 rounded font-medium ${
                          ok
                            ? "bg-emerald-500/20 text-emerald-300"
                            : "bg-slate-500/15 text-slate-500"
                        }`}
                      >
                        {codec as string}
                      </span>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Download Efficiency, Storage & System Preferences */}
      <div className="sf-card p-4 space-y-4">
        <div className="flex items-center gap-2">
          <HardDrive className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
          <h2 className="font-semibold text-[15px]">
            Download Performance, Folders & Windows 11 Behavior
          </h2>
        </div>

        <div className="space-y-1.5">
          <label className="text-[12px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
            Default Download Location
          </label>
          <div className="flex gap-2">
            <input
              type="text"
              className="sf-input flex-1"
              value={draft.downloadDir}
              onChange={(e) => setDraft({ ...draft, downloadDir: e.target.value })}
            />
            <button
              onClick={pickDownloadDir}
              className="sf-btn-secondary flex items-center gap-1.5 text-[12px]"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Browse
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
          <div className="space-y-1">
            <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
              Concurrent Downloads (1–8)
            </label>
            <input
              type="number"
              min={1}
              max={8}
              className="sf-input w-full"
              value={draft.maxConcurrentDownloads}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  maxConcurrentDownloads: Math.min(8, Math.max(1, Number(e.target.value) || 1)),
                })
              }
            />
          </div>
          <div className="space-y-1">
            <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
              Concurrent Encodes (1–4)
            </label>
            <input
              type="number"
              min={1}
              max={4}
              className="sf-input w-full"
              value={draft.maxConcurrentEncodes}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  maxConcurrentEncodes: Math.min(4, Math.max(1, Number(e.target.value) || 1)),
                })
              }
            />
          </div>
          <div className="space-y-1">
            <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
              Speed Limit (KB/s, 0 = Unlimited)
            </label>
            <input
              type="number"
              min={0}
              step={500}
              className="sf-input w-full"
              value={draft.speedLimitKbps}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  speedLimitKbps: Math.max(0, Number(e.target.value) || 0),
                })
              }
            />
          </div>
          <div className="space-y-1">
            <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
              HLS/DASH Concurrent Fragments
            </label>
            <input
              type="number"
              min={1}
              max={16}
              className="sf-input w-full"
              value={draft.concurrentFragments}
              onChange={(e) =>
                setDraft({
                  ...draft,
                  concurrentFragments: Math.min(16, Math.max(1, Number(e.target.value) || 4)),
                })
              }
            />
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
          <div className="space-y-2 text-[12.5px]">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.useAria2c}
                onChange={(e) => setDraft({ ...draft, useAria2c: e.target.checked })}
              />
              <span>
                Accelerate HTTP/HTTPS downloads with <strong>aria2c</strong> ({draft.aria2cConnections} connections)
              </span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.minimizeToTray}
                onChange={(e) => setDraft({ ...draft, minimizeToTray: e.target.checked })}
              />
              <span>Minimize to Windows System Tray when closing window</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.showNotifications}
                onChange={(e) => setDraft({ ...draft, showNotifications: e.target.checked })}
              />
              <span>Show Windows Toast Notifications on completion / errors</span>
            </label>
          </div>

          <div className="space-y-2 text-[12.5px]">
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.embedThumbnail}
                onChange={(e) => setDraft({ ...draft, embedThumbnail: e.target.checked })}
              />
              <span>Embed video thumbnail by default</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.embedMetadata}
                onChange={(e) => setDraft({ ...draft, embedMetadata: e.target.checked })}
              />
              <span>Embed metadata & chapters by default</span>
            </label>
            <label className="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={draft.downloadSubtitles}
                onChange={(e) => setDraft({ ...draft, downloadSubtitles: e.target.checked })}
              />
              <span>Download & embed subtitles by default ({draft.subtitleLangs})</span>
            </label>
          </div>
        </div>

        <div
          className="flex items-center justify-between gap-3 pt-3 border-t"
          style={{ borderColor: "var(--sf-border)" }}
        >
          <div className="text-[12.5px] font-medium">
            {justSaved ? (
              <span className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-emerald-500/20 text-emerald-400 border border-emerald-500/40">
                <CheckCircle2 className="w-4 h-4" />
                Settings saved successfully!
              </span>
            ) : hasUnsavedChanges ? (
              <span className="text-amber-400">You have unsaved changes</span>
            ) : (
              <span style={{ color: "var(--sf-text-muted)" }}>All changes saved</span>
            )}
          </div>
          <button
            disabled={savingSettings}
            onClick={handleSave}
            className="sf-btn-primary flex items-center gap-2 px-5"
          >
            {justSaved ? (
              <CheckCircle2 className="w-4 h-4" />
            ) : (
              <Save className="w-4 h-4" />
            )}
            <span>
              {savingSettings
                ? "Saving…"
                : justSaved
                  ? "Saved!"
                  : "Save Settings"}
            </span>
          </button>
        </div>
      </div>
    </div>
  );
}
