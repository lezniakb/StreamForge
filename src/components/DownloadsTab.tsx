import {
  ArrowUp,
  ChevronDown,
  ChevronUp,
  ClipboardPaste,
  Download,
  Film,
  FolderOpen,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { useMemo, useState } from "react";
import {
  extractDomain,
  formatBytes,
  formatEta,
  formatSpeed,
} from "../lib/format";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import type { DownloadStatus, DownloadTask } from "../types";

type FilterKind = "all" | "active" | "completed" | "errors";

function statusBadge(status: DownloadStatus) {
  switch (status) {
    case "downloading":
      return { text: "Downloading", cls: "bg-sky-500/20 text-sky-300 border-sky-500/30" };
    case "fetching":
      return { text: "Starting…", cls: "bg-indigo-500/20 text-indigo-300 border-indigo-500/30" };
    case "merging":
      return { text: "Merging", cls: "bg-violet-500/20 text-violet-300 border-violet-500/30" };
    case "queued":
      return { text: "Queued", cls: "bg-slate-500/20 text-slate-300 border-slate-500/30" };
    case "paused":
      return { text: "Paused", cls: "bg-amber-500/20 text-amber-300 border-amber-500/30" };
    case "completed":
      return { text: "Completed", cls: "bg-emerald-500/20 text-emerald-300 border-emerald-500/30" };
    case "error":
      return { text: "Error", cls: "bg-rose-500/20 text-rose-300 border-rose-500/30" };
    case "cancelled":
      return { text: "Cancelled", cls: "bg-zinc-500/20 text-zinc-400 border-zinc-500/30" };
  }
}

export function DownloadsTab() {
  const { downloads, openAddModal, sendToEncoder, showToast, engines, setActiveTab } =
    useAppStore();

  const [quickUrl, setQuickUrl] = useState("");
  const [filter, setFilter] = useState<FilterKind>("all");
  const [expandedLogs, setExpandedLogs] = useState<Record<string, boolean>>({});

  const filtered = useMemo(() => {
    const list = [...downloads].reverse();
    if (filter === "active") {
      return list.filter((d) =>
        ["queued", "fetching", "downloading", "merging", "paused"].includes(d.status)
      );
    }
    if (filter === "completed") {
      return list.filter((d) => d.status === "completed");
    }
    if (filter === "errors") {
      return list.filter((d) => d.status === "error" || d.status === "cancelled");
    }
    return list;
  }, [downloads, filter]);

  const handlePasteClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text?.trim()) {
        setQuickUrl(text.trim());
        openAddModal({ initialUrl: text.trim() });
      } else {
        showToast("Clipboard is empty.", "info");
      }
    } catch {
      showToast("Press Ctrl+V inside the link box to paste.", "info");
    }
  };

  const handleAnalyzeClick = () => {
    const trimmed = quickUrl.trim();
    if (!trimmed) {
      openAddModal({ initialUrl: "" });
      return;
    }
    openAddModal({ initialUrl: trimmed });
    setQuickUrl("");
  };

  const toggleLogs = (id: string) =>
    setExpandedLogs((prev) => ({ ...prev, [id]: !prev[id] }));

  return (
    <div className="h-full flex flex-col gap-3.5 overflow-hidden">
      {/* Missing engine notice */}
      {engines && (!engines.ytdlp.installed || !engines.ffmpeg.installed) && (
        <div className="px-4 py-2.5 rounded-lg bg-amber-500/15 border border-amber-500/40 flex items-center justify-between text-[12.5px]">
          <span>
            Core engines missing:{" "}
            <strong>
              {[!engines.ytdlp.installed && "yt-dlp", !engines.ffmpeg.installed && "ffmpeg"]
                .filter(Boolean)
                .join(", ")}
            </strong>
            . Install them with one click in Settings.
          </span>
          <button
            onClick={() => setActiveTab("settings")}
            className="sf-btn-primary text-[12px] py-1 px-3"
          >
            Open Engine Manager
          </button>
        </div>
      )}

      {/* Quick Paste Bar */}
      <div className="sf-card p-3 flex flex-col sm:flex-row items-stretch sm:items-center gap-2">
        <div className="relative flex-1 flex items-center">
          <input
            type="text"
            className="sf-input w-full pr-10 py-2 text-[13.5px]"
            placeholder="Paste any video or playlist link here (YouTube, Vimeo, HLS .m3u8, DASH .mpd, direct MP4, etc.)…"
            value={quickUrl}
            onChange={(e) => setQuickUrl(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") handleAnalyzeClick();
            }}
          />
          <button
            type="button"
            onClick={handlePasteClipboard}
            title="Paste link from clipboard"
            className="absolute right-2 p-1 rounded hover:bg-white/10 cursor-pointer"
            style={{ color: "var(--sf-text-muted)" }}
          >
            <ClipboardPaste className="w-4 h-4" />
          </button>
        </div>
        <button
          type="button"
          onClick={handleAnalyzeClick}
          className="sf-btn-primary flex items-center justify-center gap-2 px-4 py-2 shrink-0"
        >
          <Plus className="w-4 h-4" />
          <span>Add Download</span>
        </button>
      </div>

      {/* Queue Controls & Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1 p-1 rounded-lg sf-card">
          {(
            [
              ["all", `All (${downloads.length})`],
              [
                "active",
                `Active (${
                  downloads.filter((d) =>
                    ["queued", "fetching", "downloading", "merging", "paused"].includes(d.status)
                  ).length
                })`,
              ],
              [
                "completed",
                `Completed (${downloads.filter((d) => d.status === "completed").length})`,
              ],
              [
                "errors",
                `Errors (${
                  downloads.filter((d) => d.status === "error" || d.status === "cancelled").length
                })`,
              ],
            ] as [FilterKind, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => setFilter(id)}
              className="px-3 py-1 rounded-md text-[12px] font-medium transition-colors cursor-pointer"
              style={{
                background: filter === id ? "var(--sf-accent-soft)" : "transparent",
                color: filter === id ? "var(--sf-accent)" : "var(--sf-text-muted)",
              }}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-1.5">
          <button
            onClick={() => api.bulkDownloadAction("pause_all")}
            className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
          >
            <Pause className="w-3.5 h-3.5" />
            Pause All
          </button>
          <button
            onClick={() => api.bulkDownloadAction("resume_all")}
            className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
          >
            <Play className="w-3.5 h-3.5" />
            Resume All
          </button>
          <button
            onClick={() => api.bulkDownloadAction("clear_completed")}
            className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear Done
          </button>
        </div>
      </div>

      {/* Download List */}
      <div className="flex-1 overflow-y-auto space-y-2.5 pr-1">
        {filtered.length === 0 ? (
          <div className="h-full min-h-[260px] sf-card flex flex-col items-center justify-center text-center p-8 gap-3">
            <div
              className="w-14 h-14 rounded-2xl flex items-center justify-center"
              style={{ background: "var(--sf-accent-soft)" }}
            >
              <Download className="w-7 h-7" style={{ color: "var(--sf-accent)" }} />
            </div>
            <div className="font-semibold text-[15px]">No downloads in this view</div>
            <p
              className="text-[12.5px] max-w-md"
              style={{ color: "var(--sf-text-muted)" }}
            >
              Paste any video or playlist link above, or open the{" "}
              <strong>Browser & Sniffer</strong> tab to log into websites and capture
              protected video streams automatically.
            </p>
            <button
              onClick={handlePasteClipboard}
              className="sf-btn-primary text-[12.5px] flex items-center gap-1.5 mt-1"
            >
              <ClipboardPaste className="w-4 h-4" />
              Paste Link from Clipboard
            </button>
          </div>
        ) : (
          filtered.map((task) => (
            <DownloadCard
              key={task.id}
              task={task}
              logsOpen={Boolean(expandedLogs[task.id])}
              onToggleLogs={() => toggleLogs(task.id)}
              onSendToEncoder={sendToEncoder}
            />
          ))
        )}
      </div>
    </div>
  );
}

function DownloadCard({
  task,
  logsOpen,
  onToggleLogs,
  onSendToEncoder,
}: {
  task: DownloadTask;
  logsOpen: boolean;
  onToggleLogs: () => void;
  onSendToEncoder: (path: string) => void;
}) {
  const badge = statusBadge(task.status);
  const isRunning = ["fetching", "downloading", "merging"].includes(task.status);
  const isResumable = ["paused", "error", "cancelled"].includes(task.status);

  return (
    <div className="sf-card p-3.5 space-y-2.5 transition-all hover:border-sky-400/40">
      <div className="flex items-start gap-3">
        {/* Thumbnail */}
        <div className="w-28 h-16 rounded-lg overflow-hidden shrink-0 bg-black/30 flex items-center justify-center">
          {task.thumbnail ? (
            <img
              src={task.thumbnail}
              alt={task.title}
              className="w-full h-full object-cover"
            />
          ) : (
            <Download className="w-5 h-5 opacity-40" />
          )}
        </div>

        {/* Details */}
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex items-center justify-between gap-2">
            <h3 className="font-semibold text-[13.5px] truncate" title={task.title}>
              {task.title}
            </h3>
            <div className="flex items-center gap-1.5 shrink-0">
              {task.autoEncode && task.encodeConfig && (
                <span className="text-[11px] px-2 py-0.5 rounded-full bg-amber-500/15 text-amber-300 border border-amber-500/30 font-medium">
                  Auto → {task.encodeConfig.videoCodec.toUpperCase()}
                </span>
              )}
              <span
                className={`text-[11px] px-2 py-0.5 rounded-full border font-medium ${badge.cls}`}
              >
                {badge.text}
              </span>
            </div>
          </div>

          <div
            className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px]"
            style={{ color: "var(--sf-text-muted)" }}
          >
            <span>{extractDomain(task.url)}</span>
            <span>·</span>
            <span>{task.formatLabel}</span>
            {task.containerExt && (
              <>
                <span>·</span>
                <span className="uppercase">{task.containerExt}</span>
              </>
            )}
            {task.fragmentInfo && (
              <>
                <span>·</span>
                <span>{task.fragmentInfo}</span>
              </>
            )}
          </div>

          {/* Progress Bar */}
          <div className="pt-1 space-y-1">
            <div className="h-1.5 w-full rounded-full overflow-hidden bg-slate-500/20">
              <div
                className="h-full rounded-full transition-all duration-200"
                style={{
                  width: `${Math.min(100, Math.max(0, task.progress))}%`,
                  background:
                    task.status === "completed"
                      ? "#34d399"
                      : task.status === "error"
                        ? "#f43f5e"
                        : task.status === "paused"
                          ? "#f59e0b"
                          : "var(--sf-accent)",
                }}
              />
            </div>

            <div
              className="flex items-center justify-between text-[11.5px]"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <span>
                {task.progress.toFixed(1)}% · {formatBytes(task.downloadedBytes)}
                {task.totalBytes ? ` / ${formatBytes(task.totalBytes)}` : ""}
              </span>
              <span className="flex items-center gap-3">
                {task.status === "downloading" && (
                  <>
                    <strong style={{ color: "var(--sf-accent)" }}>
                      {formatSpeed(task.speedBps)}
                    </strong>
                    <span>ETA {formatEta(task.etaSeconds)}</span>
                  </>
                )}
              </span>
            </div>
          </div>

          {task.error && (
            <div className="text-[11.5px] text-rose-400 bg-rose-500/10 px-2.5 py-1.5 rounded-md break-all">
              {task.error}
            </div>
          )}
        </div>

        {/* Action Buttons */}
        <div className="flex items-center gap-1 shrink-0">
          {isRunning && (
            <button
              title="Pause"
              onClick={() => api.downloadAction(task.id, "pause")}
              className="sf-btn-secondary p-1.5"
            >
              <Pause className="w-3.5 h-3.5" />
            </button>
          )}
          {task.status === "queued" && (
            <>
              <button
                title="Move Priority Up"
                onClick={() => api.downloadAction(task.id, "priority_up")}
                className="sf-btn-secondary p-1.5"
              >
                <ArrowUp className="w-3.5 h-3.5" />
              </button>
              <button
                title="Pause"
                onClick={() => api.downloadAction(task.id, "pause")}
                className="sf-btn-secondary p-1.5"
              >
                <Pause className="w-3.5 h-3.5" />
              </button>
            </>
          )}
          {isResumable && (
            <button
              title={task.status === "paused" ? "Resume" : "Retry"}
              onClick={() =>
                api.downloadAction(
                  task.id,
                  task.status === "paused" ? "resume" : "retry"
                )
              }
              className="sf-btn-secondary p-1.5 text-sky-400"
            >
              {task.status === "paused" ? (
                <Play className="w-3.5 h-3.5" />
              ) : (
                <RotateCcw className="w-3.5 h-3.5" />
              )}
            </button>
          )}
          {task.status === "completed" && task.outputFile && (
            <>
              <button
                title="Play Video"
                onClick={() => api.openFile(task.outputFile!)}
                className="sf-btn-secondary p-1.5 text-emerald-400"
              >
                <Play className="w-3.5 h-3.5" />
              </button>
              <button
                title="Open Containing Folder"
                onClick={() => api.revealInFolder(task.outputFile!)}
                className="sf-btn-secondary p-1.5"
              >
                <FolderOpen className="w-3.5 h-3.5" />
              </button>
              <button
                title="Re-encode in Encoding Tab"
                onClick={() => onSendToEncoder(task.outputFile!)}
                className="sf-btn-secondary p-1.5 text-amber-400"
              >
                <Film className="w-3.5 h-3.5" />
              </button>
            </>
          )}
          {isRunning && (
            <button
              title="Cancel"
              onClick={() => api.downloadAction(task.id, "cancel")}
              className="sf-btn-secondary p-1.5 text-rose-400"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
          <button
            title="Toggle Live Logs"
            onClick={onToggleLogs}
            className="sf-btn-secondary p-1.5"
          >
            {logsOpen ? (
              <ChevronUp className="w-3.5 h-3.5" />
            ) : (
              <Terminal className="w-3.5 h-3.5" />
            )}
          </button>
          {!isRunning && (
            <button
              title="Remove from List"
              onClick={() => api.downloadAction(task.id, "remove")}
              className="sf-btn-secondary p-1.5 hover:text-rose-400"
            >
              <Trash2 className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Expandable Live Log */}
      {logsOpen && (
        <div
          className="rounded-lg p-2.5 font-mono text-[11px] max-h-36 overflow-y-auto select-text space-y-0.5"
          style={{ background: "var(--sf-input-bg)", color: "var(--sf-text-muted)" }}
        >
          {task.outputFile && (
            <div className="text-emerald-400">Saved to: {task.outputFile}</div>
          )}
          {task.logs.length === 0 ? (
            <div>No log output yet.</div>
          ) : (
            task.logs.map((line, i) => (
              <div key={i} className="break-all">
                {line}
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
