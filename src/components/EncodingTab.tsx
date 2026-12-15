import {
  Cpu,
  FileVideo,
  Film,
  FolderOpen,
  Play,
  RotateCcw,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { formatBytes, formatDuration, formatEta } from "../lib/format";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import {
  DEFAULT_ENCODE_CONFIG,
  type EncodeConfig,
  type EncodeStatus,
  type EncodeTask,
  type MediaProbeResult,
} from "../types";
import { EncodeConfigPanel } from "./EncodeConfigPanel";

function encodeBadge(status: EncodeStatus) {
  switch (status) {
    case "encoding":
      return { text: "Encoding", cls: "bg-amber-500/20 text-amber-300 border-amber-500/30" };
    case "queued":
      return { text: "Queued", cls: "bg-slate-500/20 text-slate-300 border-slate-500/30" };
    case "paused":
      return { text: "Paused", cls: "bg-sky-500/20 text-sky-300 border-sky-500/30" };
    case "completed":
      return { text: "Completed", cls: "bg-emerald-500/20 text-emerald-300 border-emerald-500/30" };
    case "error":
      return { text: "Error", cls: "bg-rose-500/20 text-rose-300 border-rose-500/30" };
    case "cancelled":
      return { text: "Cancelled", cls: "bg-zinc-500/20 text-zinc-400 border-zinc-500/30" };
  }
}

export function EncodingTab() {
  const {
    encodes,
    downloads,
    gpu,
    settings,
    pendingEncodeFile,
    clearPendingEncodeFile,
    showToast,
  } = useAppStore();

  const [inputPath, setInputPath] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [outputFilename, setOutputFilename] = useState("");
  const [probe, setProbe] = useState<MediaProbeResult | null>(null);
  const [probing, setProbing] = useState(false);
  const [config, setConfig] = useState<EncodeConfig>({
    ...DEFAULT_ENCODE_CONFIG,
    hwAccel: settings?.preferredHwAccel ?? "auto",
  });
  const [previewCmd, setPreviewCmd] = useState("");
  const [resolvedEnc, setResolvedEnc] = useState("hevc");
  const [expandedLogs, setExpandedLogs] = useState<Record<string, boolean>>({});
  const [submitting, setSubmitting] = useState(false);

  const completedDownloads = downloads.filter(
    (d) => d.status === "completed" && d.outputFile
  );

  // If user jumped here from Downloads tab -> "Re-encode"
  useEffect(() => {
    if (pendingEncodeFile) {
      selectInputFile(pendingEncodeFile);
      clearPendingEncodeFile();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pendingEncodeFile]);

  // Live FFmpeg command preview
  useEffect(() => {
    let active = true;
    const outPreview = outputFilename.trim()
      ? `${outputDir || "."}\\${outputFilename.trim()}`
      : `output.${config.container}`;
    api
      .previewFfmpegCommand(inputPath || "input.mp4", outPreview, config)
      .then(([cmd, enc]) => {
        if (active) {
          setPreviewCmd(cmd);
          setResolvedEnc(enc);
        }
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [inputPath, outputDir, outputFilename, config, gpu]);

  async function selectInputFile(path: string) {
    setInputPath(path);
    setProbe(null);
    if (!path.trim()) return;
    setProbing(true);
    try {
      const info = await api.probeLocalMedia(path);
      setProbe(info);
    } catch (err) {
      showToast(`Probe warning: ${err}`, "info");
    } finally {
      setProbing(false);
    }
  }

  const pickFile = async () => {
    const file = await api.pickMediaFile();
    if (file) selectInputFile(file);
  };

  const pickOutputFolder = async () => {
    const dir = await api.pickFolder(outputDir || settings?.downloadDir);
    if (dir) setOutputDir(dir);
  };

  const handleEnqueueEncode = async () => {
    if (!inputPath.trim()) {
      showToast("Select a source video file first.", "error");
      return;
    }
    setSubmitting(true);
    try {
      await api.addEncodeTask({
        inputPath: inputPath.trim(),
        outputDir: outputDir.trim() || null,
        outputFilename: outputFilename.trim() || null,
        config,
        sourceDownloadId: null,
      });
      showToast("Added job to the Encoding Queue.", "success");
    } catch (err) {
      showToast(`Failed to start encode: ${err}`, "error");
    } finally {
      setSubmitting(false);
    }
  };

  const videoStream = probe?.streams.find((s) => s.codecType === "video");
  const audioStreams = probe?.streams.filter((s) => s.codecType === "audio") ?? [];
  const subStreams = probe?.streams.filter((s) => s.codecType === "subtitle") ?? [];

  return (
    <div className="h-full overflow-y-auto pr-1 space-y-4">
      {/* Studio Card: Configure New Encode */}
      <div className="sf-card p-4 space-y-4">
        <div className="flex items-center justify-between flex-wrap gap-2">
          <div className="flex items-center gap-2">
            <Film className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
            <h2 className="font-semibold text-[15px]">FFmpeg Video Encoder Studio</h2>
          </div>
          <div className="flex items-center gap-2 text-[12px]">
            <Cpu className="w-3.5 h-3.5 text-emerald-400" />
            <span style={{ color: "var(--sf-text-muted)" }}>Active Encoder:</span>
            <span
              className="px-2 py-0.5 rounded font-mono text-[11.5px] font-semibold"
              style={{
                background: "var(--sf-accent-soft)",
                color: "var(--sf-accent)",
              }}
            >
              {resolvedEnc}
            </span>
          </div>
        </div>

        {/* Source File Picker */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-2.5">
          <div className="lg:col-span-2 flex gap-2">
            <input
              type="text"
              className="sf-input flex-1"
              placeholder="Choose a downloaded or local video file to re-encode…"
              value={inputPath}
              onChange={(e) => setInputPath(e.target.value)}
              onBlur={() => {
                if (inputPath && (!probe || probe.path !== inputPath)) {
                  selectInputFile(inputPath);
                }
              }}
            />
            <button
              type="button"
              onClick={pickFile}
              className="sf-btn-secondary flex items-center gap-1.5 shrink-0"
            >
              <FileVideo className="w-4 h-4" />
              Browse Video
            </button>
          </div>

          <select
            className="sf-select"
            value=""
            onChange={(e) => {
              if (e.target.value) selectInputFile(e.target.value);
            }}
          >
            <option value="">
              Pick from Completed Downloads ({completedDownloads.length})…
            </option>
            {completedDownloads.map((d) => (
              <option key={d.id} value={d.outputFile!}>
                {d.title}
              </option>
            ))}
          </select>
        </div>

        {/* FFprobe Inspector Strip */}
        {probing && (
          <div className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
            Inspecting media streams with ffprobe…
          </div>
        )}
        {probe && (
          <div
            className="rounded-lg p-3 border grid grid-cols-2 md:grid-cols-5 gap-2.5 text-[12px]"
            style={{
              background: "var(--sf-input-bg)",
              borderColor: "var(--sf-border)",
            }}
          >
            <div>
              <div className="text-[11px] opacity-60">Video Stream</div>
              <div className="font-semibold">
                {videoStream
                  ? `${videoStream.codecName.toUpperCase()} · ${videoStream.width ?? "?"}×${videoStream.height ?? "?"}`
                  : "Audio Only"}
              </div>
              {videoStream?.fps && (
                <div className="text-[11px] opacity-70">
                  {videoStream.fps} fps · {videoStream.pixFmt ?? ""}
                </div>
              )}
            </div>
            <div>
              <div className="text-[11px] opacity-60">Duration</div>
              <div className="font-semibold">
                {formatDuration(probe.durationSeconds)}
              </div>
            </div>
            <div>
              <div className="text-[11px] opacity-60">File Size</div>
              <div className="font-semibold">{formatBytes(probe.sizeBytes)}</div>
            </div>
            <div>
              <div className="text-[11px] opacity-60">Audio Tracks</div>
              <div className="font-semibold">
                {audioStreams.length > 0
                  ? audioStreams
                      .map((a) => `${a.codecName.toUpperCase()} (${a.channels ?? "?"}ch)`)
                      .join(", ")
                  : "None"}
              </div>
            </div>
            <div>
              <div className="text-[11px] opacity-60">Subtitles</div>
              <div className="font-semibold">
                {subStreams.length > 0
                  ? `${subStreams.length} track(s)`
                  : "None embedded"}
              </div>
            </div>
          </div>
        )}

        {/* Encoding Options */}
        <EncodeConfigPanel config={config} onChange={setConfig} gpu={gpu} />

        {/* Output Destination */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
          <div className="flex gap-2">
            <input
              type="text"
              className="sf-input flex-1"
              placeholder="Output folder (default: same folder as source)"
              value={outputDir}
              onChange={(e) => setOutputDir(e.target.value)}
            />
            <button
              type="button"
              onClick={pickOutputFolder}
              className="sf-btn-secondary flex items-center gap-1.5 text-[12px]"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Folder
            </button>
          </div>
          <input
            type="text"
            className="sf-input"
            placeholder={`Custom output filename (optional, e.g. movie_hevc.${config.container})`}
            value={outputFilename}
            onChange={(e) => setOutputFilename(e.target.value)}
          />
        </div>

        {/* Live Command Preview + Start Button */}
        <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-3 pt-1">
          <div
            className="flex-1 rounded-lg px-3 py-2 font-mono text-[11px] overflow-x-auto whitespace-nowrap select-text border"
            style={{
              background: "var(--sf-input-bg)",
              borderColor: "var(--sf-border)",
              color: "var(--sf-text-muted)",
            }}
            title={previewCmd}
          >
            {previewCmd || "ffmpeg ..."}
          </div>
          <button
            type="button"
            disabled={submitting || !inputPath.trim()}
            onClick={handleEnqueueEncode}
            className="sf-btn-primary flex items-center justify-center gap-2 px-5 py-2.5 shrink-0"
          >
            <Play className="w-4 h-4" />
            <span>Add to Encoding Queue</span>
          </button>
        </div>
      </div>

      {/* Dedicated Encoding Queue */}
      <div className="space-y-2.5">
        <div className="flex items-center justify-between">
          <h3 className="font-semibold text-[14px]">
            Encoding Queue ({encodes.length})
          </h3>
          {encodes.length > 0 && (
            <button
              onClick={() => api.clearCompletedEncodes()}
              className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Clear Completed
            </button>
          )}
        </div>

        {encodes.length === 0 ? (
          <div
            className="sf-card p-6 text-center text-[12.5px]"
            style={{ color: "var(--sf-text-muted)" }}
          >
            No encoding jobs yet. Select a file above or enable{" "}
            <strong>Auto Re-Encode</strong> when adding a video download.
          </div>
        ) : (
          [...encodes].reverse().map((task) => (
            <EncodeTaskCard
              key={task.id}
              task={task}
              logsOpen={Boolean(expandedLogs[task.id])}
              onToggleLogs={() =>
                setExpandedLogs((p) => ({ ...p, [task.id]: !p[task.id] }))
              }
            />
          ))
        )}
      </div>
    </div>
  );
}

function EncodeTaskCard({
  task,
  logsOpen,
  onToggleLogs,
}: {
  task: EncodeTask;
  logsOpen: boolean;
  onToggleLogs: () => void;
}) {
  const badge = encodeBadge(task.status);
  const savedPct =
    task.inputSize && task.outputSize && task.inputSize > 0
      ? Math.round((1 - task.outputSize / task.inputSize) * 100)
      : null;

  return (
    <div className="sf-card p-3.5 space-y-2">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="font-semibold text-[13.5px] truncate">
              {task.title}
            </span>
            <span
              className="text-[11px] px-1.5 py-0.5 rounded font-mono"
              style={{
                background: "var(--sf-accent-soft)",
                color: "var(--sf-accent)",
              }}
            >
              {task.resolvedEncoder} → .{task.config.container}
            </span>
            {task.sourceDownloadId && (
              <span className="text-[11px] px-1.5 py-0.5 rounded bg-indigo-500/15 text-indigo-300">
                Auto from Download
              </span>
            )}
            <span
              className={`text-[11px] px-2 py-0.5 rounded-full border font-medium ${badge.cls}`}
            >
              {badge.text}
            </span>
          </div>

          <div
            className="text-[11.5px] truncate"
            style={{ color: "var(--sf-text-muted)" }}
            title={task.outputPath}
          >
            Output: {task.outputPath}
          </div>

          {/* Progress */}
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
                        : "#f59e0b",
                }}
              />
            </div>

            <div
              className="flex flex-wrap items-center justify-between gap-2 text-[11.5px]"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <span>
                {task.progress.toFixed(1)}% ·{" "}
                {formatDuration(task.currentTimeSeconds)} /{" "}
                {formatDuration(task.durationSeconds)}
              </span>

              {task.status === "encoding" && (
                <span className="flex items-center gap-3">
                  <strong className="text-amber-400">
                    {task.fps > 0 ? `${Math.round(task.fps)} fps` : "…"} · {task.speed}
                  </strong>
                  <span>{task.bitrate}</span>
                  <span>ETA {formatEta(task.etaSeconds)}</span>
                </span>
              )}

              {task.status === "completed" && task.outputSize != null && (
                <span className="text-emerald-400 font-medium">
                  {formatBytes(task.inputSize)} → {formatBytes(task.outputSize)}
                  {savedPct != null && savedPct > 0 ? ` (${savedPct}% smaller)` : ""}
                </span>
              )}
            </div>
          </div>

          {task.error && (
            <div className="text-[11.5px] text-rose-400 bg-rose-500/10 px-2.5 py-1.5 rounded-md break-all">
              {task.error}
            </div>
          )}
        </div>

        {/* Actions */}
        <div className="flex items-center gap-1 shrink-0">
          {task.status === "encoding" && (
            <button
              title="Cancel Encode"
              onClick={() => api.encodeAction(task.id, "cancel")}
              className="sf-btn-secondary p-1.5 text-rose-400"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
          {["error", "cancelled", "paused"].includes(task.status) && (
            <button
              title="Retry Encode"
              onClick={() => api.encodeAction(task.id, "retry")}
              className="sf-btn-secondary p-1.5 text-sky-400"
            >
              <RotateCcw className="w-3.5 h-3.5" />
            </button>
          )}
          {task.status === "completed" && (
            <>
              <button
                title="Play Encoded File"
                onClick={() => api.openFile(task.outputPath)}
                className="sf-btn-secondary p-1.5 text-emerald-400"
              >
                <Play className="w-3.5 h-3.5" />
              </button>
              <button
                title="Open Folder"
                onClick={() => api.revealInFolder(task.outputPath)}
                className="sf-btn-secondary p-1.5"
              >
                <FolderOpen className="w-3.5 h-3.5" />
              </button>
            </>
          )}
          <button
            title="FFmpeg Logs"
            onClick={onToggleLogs}
            className="sf-btn-secondary p-1.5"
          >
            <Terminal className="w-3.5 h-3.5" />
          </button>
          {task.status !== "encoding" && (
            <button
              title="Remove"
              onClick={() => api.encodeAction(task.id, "remove")}
              className="sf-btn-secondary p-1.5 hover:text-rose-400"
            >
              <Trash2 className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>

      {logsOpen && (
        <div
          className="rounded-lg p-2.5 font-mono text-[11px] max-h-36 overflow-y-auto select-text space-y-0.5"
          style={{ background: "var(--sf-input-bg)", color: "var(--sf-text-muted)" }}
        >
          {task.logs.length === 0 ? (
            <div>No FFmpeg error/stderr output.</div>
          ) : (
            task.logs.map((l, i) => (
              <div key={i} className="break-all">
                {l}
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
