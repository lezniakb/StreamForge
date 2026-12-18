import { BookmarkPlus, Check, FolderOpen, Sparkles, Star, X } from "lucide-react";
import { useState } from "react";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import type { CustomEncodePreset, EncodeConfig, GpuCapabilities } from "../types";

interface Props {
  config: EncodeConfig;
  onChange: (next: EncodeConfig) => void;
  gpu: GpuCapabilities | null;
  compact?: boolean;
}

const PRESETS: { name: string; patch: Partial<EncodeConfig> }[] = [
  {
    name: "HEVC (H.265) Balanced",
    patch: {
      container: "mp4",
      videoCodec: "hevc",
      rateControl: "crf",
      crf: 24,
      preset: "medium",
      resolution: "original",
      fps: "original",
      audioCodec: "aac",
      audioBitrateKbps: 192,
      subtitleMode: "copy",
    },
  },
  {
    name: "H.264 Universal 1080p",
    patch: {
      container: "mp4",
      videoCodec: "h264",
      rateControl: "crf",
      crf: 21,
      preset: "medium",
      resolution: "1080p",
      fps: "original",
      audioCodec: "aac",
      audioBitrateKbps: 192,
      subtitleMode: "copy",
    },
  },
  {
    name: "AV1 Ultra-Compact",
    patch: {
      container: "mkv",
      videoCodec: "av1",
      rateControl: "crf",
      crf: 30,
      preset: "medium",
      resolution: "original",
      fps: "original",
      audioCodec: "opus",
      audioBitrateKbps: 128,
      subtitleMode: "copy",
    },
  },
  {
    name: "Lossless Remux (Copy)",
    patch: {
      container: "mkv",
      videoCodec: "copy",
      audioCodec: "copy",
      resolution: "original",
      fps: "original",
      subtitleMode: "copy",
    },
  },
  {
    name: "Audio Only (MP3 320k)",
    patch: {
      container: "mp3",
      videoCodec: "none",
      audioCodec: "mp3",
      audioBitrateKbps: 320,
      subtitleMode: "none",
    },
  },
];

function isPatchActive(config: EncodeConfig, patch: Partial<EncodeConfig>): boolean {
  return (Object.keys(patch) as (keyof EncodeConfig)[]).every(
    (k) => config[k] === patch[k]
  );
}

function isCustomPresetActive(config: EncodeConfig, preset: EncodeConfig): boolean {
  const keys: (keyof EncodeConfig)[] = [
    "container",
    "videoCodec",
    "hwAccel",
    "rateControl",
    "crf",
    "videoBitrateKbps",
    "preset",
    "tenBit",
    "resolution",
    "customWidth",
    "customHeight",
    "fps",
    "customFps",
    "audioCodec",
    "audioBitrateKbps",
    "audioChannels",
    "subtitleMode",
    "externalSubtitlePath",
    "preserveMetadata",
    "faststart",
    "deleteSourceAfter",
    "extraArgs",
  ];
  return keys.every((k) => config[k] === preset[k]);
}

export function EncodeConfigPanel({ config, onChange, gpu, compact = false }: Props) {
  const { settings, updateSettings, showToast } = useAppStore();
  const [creatingPreset, setCreatingPreset] = useState(false);
  const [presetName, setPresetName] = useState("");
  const [savingPreset, setSavingPreset] = useState(false);

  const customPresets = settings?.customEncodePresets ?? [];
  const activeCustomId =
    customPresets.find((cp) => isCustomPresetActive(config, cp.config))?.id ?? null;
  const activeBuiltInName = activeCustomId
    ? null
    : PRESETS.find((p) => isPatchActive(config, p.patch))?.name ?? null;

  const patch = (partial: Partial<EncodeConfig>) =>
    onChange({ ...config, ...partial });

  const handleSaveCustomPreset = async () => {
    const trimmed = presetName.trim();
    if (!trimmed || !settings) return;
    setSavingPreset(true);
    try {
      const existingIdx = customPresets.findIndex(
        (p) => p.name.toLowerCase() === trimmed.toLowerCase()
      );
      const nextList: CustomEncodePreset[] = [...customPresets];
      if (existingIdx >= 0) {
        nextList[existingIdx] = {
          ...nextList[existingIdx],
          name: trimmed,
          config: { ...config },
        };
      } else {
        nextList.push({
          id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
          name: trimmed,
          config: { ...config },
        });
      }
      await updateSettings({ ...settings, customEncodePresets: nextList });
      setPresetName("");
      setCreatingPreset(false);
      showToast(`Saved encoding preset "${trimmed}".`, "success");
    } catch (err) {
      showToast(`Failed to save preset: ${err}`, "error");
    } finally {
      setSavingPreset(false);
    }
  };

  const handleDeleteCustomPreset = async (id: string, name: string) => {
    if (!settings) return;
    const nextList = customPresets.filter((p) => p.id !== id);
    await updateSettings({ ...settings, customEncodePresets: nextList });
    showToast(`Deleted preset "${name}".`, "info");
  };

  const isAudioOnly =
    ["mp3", "m4a", "flac", "opus", "wav"].includes(config.container) ||
    config.videoCodec === "none";

  const pickSubtitle = async () => {
    const file = await api.pickFile("Select Subtitle File", [
      "srt",
      "ass",
      "ssa",
      "vtt",
    ]);
    if (file) {
      patch({ externalSubtitlePath: file });
    }
  };

  return (
    <div className="space-y-3">
      {/* Quick Presets + Custom Presets */}
      <div className="space-y-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <span
            className="text-[11.5px] font-medium flex items-center gap-1 mr-1"
            style={{ color: "var(--sf-text-muted)" }}
          >
            <Sparkles className="w-3.5 h-3.5" />
            Presets:
          </span>
          {PRESETS.map((p) => {
            const active = activeBuiltInName === p.name;
            return (
              <button
                key={p.name}
                type="button"
                onClick={() => patch(p.patch)}
                className={`text-[11.5px] px-2.5 py-1 rounded-md border transition-all cursor-pointer inline-flex items-center gap-1 hover:border-sky-400 ${
                  active ? "font-semibold" : "font-normal"
                }`}
                style={{
                  background: active ? "var(--sf-accent-soft)" : "var(--sf-surface)",
                  borderColor: active ? "var(--sf-accent)" : "var(--sf-border-strong)",
                  color: active ? "var(--sf-accent)" : "var(--sf-text)",
                  boxShadow: active ? "0 0 0 1px var(--sf-accent)" : undefined,
                }}
              >
                {active && <Check className="w-3 h-3 shrink-0" />}
                <span>{p.name}</span>
              </button>
            );
          })}

          {customPresets.map((cp) => {
            const active = activeCustomId === cp.id;
            return (
              <div
                key={cp.id}
                className="inline-flex items-center rounded-md border overflow-hidden transition-all hover:border-sky-400"
                style={{
                  background: active ? "var(--sf-accent-soft)" : "var(--sf-surface)",
                  borderColor: active ? "var(--sf-accent)" : "var(--sf-border-strong)",
                  boxShadow: active ? "0 0 0 1px var(--sf-accent)" : undefined,
                }}
              >
                <button
                  type="button"
                  onClick={() => onChange({ ...cp.config })}
                  className={`text-[11.5px] px-2.5 py-1 flex items-center gap-1 cursor-pointer ${
                    active ? "font-semibold" : "font-medium"
                  }`}
                  style={{ color: active ? "var(--sf-accent)" : "var(--sf-text)" }}
                  title={`Apply custom preset "${cp.name}"`}
                >
                  {active ? (
                    <Check className="w-3 h-3 shrink-0" />
                  ) : (
                    <Star className="w-3 h-3 shrink-0 opacity-75" />
                  )}
                  <span>{cp.name}</span>
                </button>
                <button
                  type="button"
                  onClick={() => handleDeleteCustomPreset(cp.id, cp.name)}
                  className="px-1.5 py-1 hover:bg-rose-500/20 hover:text-rose-400 cursor-pointer transition-colors"
                  style={{ color: "var(--sf-text-muted)" }}
                  title={`Delete preset "${cp.name}"`}
                >
                  <X className="w-3 h-3" />
                </button>
              </div>
            );
          })}

          {!creatingPreset && (
            <button
              type="button"
              onClick={() => setCreatingPreset(true)}
              className="text-[11.5px] px-2.5 py-1 rounded-md border border-dashed flex items-center gap-1 font-medium transition-colors cursor-pointer hover:border-sky-400"
              style={{
                borderColor: "var(--sf-border-strong)",
                color: "var(--sf-accent)",
              }}
            >
              <BookmarkPlus className="w-3.5 h-3.5" />
              <span>Save Current as Preset</span>
            </button>
          )}
        </div>

        {creatingPreset && (
          <div
            className="flex flex-wrap items-center gap-2 p-2.5 rounded-lg border"
            style={{
              background: "var(--sf-input-bg)",
              borderColor: "var(--sf-accent)",
            }}
          >
            <input
              type="text"
              autoFocus
              className="sf-input flex-1 min-w-[200px] text-[12px]"
              placeholder='Preset name (e.g. "HEVC 1080p60 Archival" or "Small Mobile MP4")…'
              value={presetName}
              onChange={(e) => setPresetName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  handleSaveCustomPreset();
                } else if (e.key === "Escape") {
                  setCreatingPreset(false);
                }
              }}
            />
            <button
              type="button"
              disabled={savingPreset || !presetName.trim()}
              onClick={handleSaveCustomPreset}
              className="sf-btn-primary text-[12px] py-1.5 px-3 flex items-center gap-1"
            >
              <Check className="w-3.5 h-3.5" />
              {savingPreset ? "Saving…" : "Save Preset"}
            </button>
            <button
              type="button"
              onClick={() => {
                setCreatingPreset(false);
                setPresetName("");
              }}
              className="sf-btn-secondary text-[12px] py-1.5 px-2.5"
            >
              Cancel
            </button>
          </div>
        )}
      </div>

      {/* Main Grid */}
      <div
        className={`grid gap-3 ${
          compact ? "grid-cols-2 md:grid-cols-3" : "grid-cols-2 lg:grid-cols-4"
        }`}
      >
        {/* Container */}
        <div className="space-y-1">
          <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
            Output Format / Container
          </label>
          <select
            className="sf-select w-full"
            value={config.container}
            onChange={(e) => {
              const c = e.target.value;
              const audioContainers = ["mp3", "m4a", "flac", "opus"];
              if (audioContainers.includes(c)) {
                patch({
                  container: c,
                  videoCodec: "none",
                  audioCodec: c === "m4a" ? "aac" : c,
                });
              } else {
                patch({
                  container: c,
                  videoCodec: config.videoCodec === "none" ? "hevc" : config.videoCodec,
                });
              }
            }}
          >
            <option value="mp4">MP4 (Universal)</option>
            <option value="mkv">MKV (Matroska)</option>
            <option value="webm">WebM</option>
            <option value="mov">MOV (QuickTime)</option>
            <option value="avi">AVI</option>
            <option value="mp3">MP3 (Audio Only)</option>
            <option value="m4a">M4A / AAC (Audio Only)</option>
            <option value="opus">Opus (Audio Only)</option>
            <option value="flac">FLAC (Lossless Audio)</option>
          </select>
        </div>

        {/* Video Codec */}
        <div className="space-y-1">
          <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
            Video Codec
          </label>
          <select
            className="sf-select w-full"
            value={config.videoCodec}
            disabled={["mp3", "m4a", "flac", "opus"].includes(config.container)}
            onChange={(e) => patch({ videoCodec: e.target.value })}
          >
            <option value="hevc">HEVC / H.265 (High Efficiency)</option>
            <option value="h264">H.264 / AVC (Max Compatibility)</option>
            <option value="av1">AV1 (Smallest Size)</option>
            <option value="vp9">VP9 (WebM)</option>
            <option value="prores">Apple ProRes (Editing)</option>
            <option value="copy">Copy Stream (No Re-Encode)</option>
            <option value="none">No Video (Audio Only)</option>
          </select>
        </div>

        {/* Hardware Acceleration */}
        {!isAudioOnly && config.videoCodec !== "copy" && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Hardware Acceleration
            </label>
            <select
              className="sf-select w-full"
              value={config.hwAccel}
              onChange={(e) => patch({ hwAccel: e.target.value })}
            >
              <option value="auto">
                Auto ({gpu?.recommendedBackend?.toUpperCase() || "CPU"})
              </option>
              <option value="nvenc" disabled={gpu ? !(gpu.nvencH264 || gpu.nvencHevc) : false}>
                NVIDIA NVENC {gpu && !(gpu.nvencH264 || gpu.nvencHevc) ? "(Unavailable)" : ""}
              </option>
              <option value="amf" disabled={gpu ? !(gpu.amfH264 || gpu.amfHevc) : false}>
                AMD AMF {gpu && !(gpu.amfH264 || gpu.amfHevc) ? "(Unavailable)" : ""}
              </option>
              <option value="qsv" disabled={gpu ? !(gpu.qsvH264 || gpu.qsvHevc) : false}>
                Intel QuickSync {gpu && !(gpu.qsvH264 || gpu.qsvHevc) ? "(Unavailable)" : ""}
              </option>
              <option value="cpu">CPU Software (Max Quality)</option>
            </select>
          </div>
        )}

        {/* Speed Preset */}
        {!isAudioOnly && config.videoCodec !== "copy" && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Encoding Speed Preset
            </label>
            <select
              className="sf-select w-full"
              value={config.preset}
              onChange={(e) => patch({ preset: e.target.value })}
            >
              <option value="ultrafast">Ultrafast (Fastest)</option>
              <option value="fast">Fast</option>
              <option value="medium">Medium (Balanced)</option>
              <option value="slow">Slow (Better Compression)</option>
              <option value="veryslow">Very Slow (Best Quality)</option>
            </select>
          </div>
        )}

        {/* Resolution */}
        {!isAudioOnly && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Resolution
            </label>
            <select
              className="sf-select w-full"
              value={config.resolution}
              onChange={(e) => patch({ resolution: e.target.value })}
            >
              <option value="original">Original Resolution</option>
              <option value="2160p">4K UHD (2160p)</option>
              <option value="1440p">1440p QHD</option>
              <option value="1080p">1080p Full HD</option>
              <option value="720p">720p HD</option>
              <option value="480p">480p SD</option>
              <option value="custom">Custom Dimensions…</option>
            </select>
          </div>
        )}

        {/* FPS */}
        {!isAudioOnly && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Frame Rate (FPS)
            </label>
            <select
              className="sf-select w-full"
              value={config.fps}
              onChange={(e) => patch({ fps: e.target.value })}
            >
              <option value="original">Original FPS</option>
              <option value="120">120 fps</option>
              <option value="60">60 fps</option>
              <option value="50">50 fps</option>
              <option value="30">30 fps</option>
              <option value="25">25 fps</option>
              <option value="24">24 fps (Cinema)</option>
              <option value="custom">Custom FPS…</option>
            </select>
          </div>
        )}

        {/* Audio Codec */}
        <div className="space-y-1">
          <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
            Audio Codec
          </label>
          <select
            className="sf-select w-full"
            value={config.audioCodec}
            onChange={(e) => patch({ audioCodec: e.target.value })}
          >
            <option value="aac">AAC (Universal)</option>
            <option value="opus">Opus (High Efficiency)</option>
            <option value="mp3">MP3</option>
            <option value="flac">FLAC (Lossless)</option>
            <option value="ac3">AC3 (Dolby Digital)</option>
            <option value="copy">Copy Original Audio</option>
            <option value="none">Strip Audio (Mute)</option>
          </select>
        </div>

        {/* Audio Quality / Bitrate */}
        {config.audioCodec !== "copy" &&
          config.audioCodec !== "none" &&
          config.audioCodec !== "flac" && (
            <div className="space-y-1">
              <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
                Audio Quality
              </label>
              <select
                className="sf-select w-full"
                value={config.audioBitrateKbps}
                onChange={(e) => patch({ audioBitrateKbps: Number(e.target.value) })}
              >
                <option value={64}>64 kbps (Voice)</option>
                <option value={96}>96 kbps (Compact)</option>
                <option value={128}>128 kbps (Standard)</option>
                <option value={192}>192 kbps (High)</option>
                <option value={256}>256 kbps (Very High)</option>
                <option value={320}>320 kbps (Max)</option>
              </select>
            </div>
          )}

        {/* Audio Channels */}
        {config.audioCodec !== "copy" && config.audioCodec !== "none" && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Audio Channels
            </label>
            <select
              className="sf-select w-full"
              value={config.audioChannels}
              onChange={(e) => patch({ audioChannels: e.target.value })}
            >
              <option value="original">Original Channels</option>
              <option value="2">Stereo (2.0)</option>
              <option value="1">Mono (1.0)</option>
              <option value="6">Surround (5.1)</option>
            </select>
          </div>
        )}

        {/* Subtitles */}
        {!isAudioOnly && (
          <div className="space-y-1">
            <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
              Subtitles
            </label>
            <select
              className="sf-select w-full"
              value={config.subtitleMode}
              onChange={(e) =>
                patch({
                  subtitleMode: e.target.value as EncodeConfig["subtitleMode"],
                })
              }
            >
              <option value="copy">Keep / Embed Original Subtitles</option>
              <option value="burn">Burn-in Subtitles (Hardsub)</option>
              <option value="attach">Attach External SRT/ASS Track</option>
              <option value="none">Strip All Subtitles</option>
            </select>
          </div>
        )}
      </div>

      {/* Custom Resolution / FPS inputs */}
      {!isAudioOnly && (config.resolution === "custom" || config.fps === "custom") && (
        <div className="flex flex-wrap gap-3 pt-1">
          {config.resolution === "custom" && (
            <>
              <div className="flex items-center gap-1.5">
                <span className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                  Width:
                </span>
                <input
                  type="number"
                  className="sf-input w-24"
                  placeholder="1920"
                  value={config.customWidth ?? ""}
                  onChange={(e) =>
                    patch({ customWidth: e.target.value ? Number(e.target.value) : null })
                  }
                />
              </div>
              <div className="flex items-center gap-1.5">
                <span className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                  Height:
                </span>
                <input
                  type="number"
                  className="sf-input w-24"
                  placeholder="1080"
                  value={config.customHeight ?? ""}
                  onChange={(e) =>
                    patch({ customHeight: e.target.value ? Number(e.target.value) : null })
                  }
                />
              </div>
            </>
          )}
          {config.fps === "custom" && (
            <div className="flex items-center gap-1.5">
              <span className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                Custom FPS:
              </span>
              <input
                type="number"
                step="0.01"
                className="sf-input w-24"
                placeholder="29.97"
                value={config.customFps ?? ""}
                onChange={(e) =>
                  patch({ customFps: e.target.value ? Number(e.target.value) : null })
                }
              />
            </div>
          )}
        </div>
      )}

      {/* External Subtitle Picker */}
      {!isAudioOnly && (config.subtitleMode === "burn" || config.subtitleMode === "attach") && (
        <div className="flex items-center gap-2">
          <input
            type="text"
            className="sf-input flex-1"
            placeholder={
              config.subtitleMode === "burn"
                ? "External .srt/.ass path (leave blank to burn internal subtitle)"
                : "Select external .srt / .ass / .vtt subtitle file…"
            }
            value={config.externalSubtitlePath ?? ""}
            onChange={(e) =>
              patch({ externalSubtitlePath: e.target.value || null })
            }
          />
          <button type="button" onClick={pickSubtitle} className="sf-btn-secondary flex items-center gap-1.5 text-[12px]">
            <FolderOpen className="w-3.5 h-3.5" />
            Browse
          </button>
        </div>
      )}

      {/* Video Quality / Rate Control */}
      {!isAudioOnly && config.videoCodec !== "copy" && (
        <div className="sf-card p-3 space-y-2">
          <div className="flex items-center justify-between flex-wrap gap-2">
            <div className="flex items-center gap-3 text-[12px]">
              <span className="font-medium" style={{ color: "var(--sf-text-muted)" }}>
                Rate Control:
              </span>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="radio"
                  checked={config.rateControl === "crf"}
                  onChange={() => patch({ rateControl: "crf" })}
                />
                Constant Quality (CRF / CQ)
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="radio"
                  checked={config.rateControl === "bitrate"}
                  onChange={() => patch({ rateControl: "bitrate" })}
                />
                Target Bitrate
              </label>
            </div>

            {config.rateControl === "crf" ? (
              <span className="text-[12px] font-semibold" style={{ color: "var(--sf-accent)" }}>
                CQ / CRF: {config.crf}{" "}
                <span className="font-normal opacity-75">
                  ({config.crf <= 18 ? "Near Lossless" : config.crf <= 24 ? "High Quality" : config.crf <= 30 ? "Balanced" : "Small File"})
                </span>
              </span>
            ) : (
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  className="sf-input w-24 text-right"
                  value={config.videoBitrateKbps}
                  onChange={(e) =>
                    patch({ videoBitrateKbps: Math.max(200, Number(e.target.value) || 4000) })
                  }
                />
                <span className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                  kbps
                </span>
              </div>
            )}
          </div>

          {config.rateControl === "crf" && (
            <input
              type="range"
              min={12}
              max={42}
              value={config.crf}
              onChange={(e) => patch({ crf: Number(e.target.value) })}
              className="w-full accent-sky-400 cursor-pointer"
            />
          )}
        </div>
      )}

      {/* Checkboxes + Extra Args */}
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[12px]">
        {!isAudioOnly && config.videoCodec !== "copy" && (
          <label className="flex items-center gap-1.5 cursor-pointer">
            <input
              type="checkbox"
              checked={config.tenBit}
              onChange={(e) => patch({ tenBit: e.target.checked })}
            />
            10-bit Color
          </label>
        )}
        <label className="flex items-center gap-1.5 cursor-pointer">
          <input
            type="checkbox"
            checked={config.preserveMetadata}
            onChange={(e) => patch({ preserveMetadata: e.target.checked })}
          />
          Keep Metadata & Chapters
        </label>
        {(config.container === "mp4" || config.container === "mov") && (
          <label className="flex items-center gap-1.5 cursor-pointer">
            <input
              type="checkbox"
              checked={config.faststart}
              onChange={(e) => patch({ faststart: e.target.checked })}
            />
            Web FastStart (+faststart)
          </label>
        )}
        <label className="flex items-center gap-1.5 cursor-pointer text-amber-400">
          <input
            type="checkbox"
            checked={config.deleteSourceAfter}
            onChange={(e) => patch({ deleteSourceAfter: e.target.checked })}
          />
          Delete original file after successful encode
        </label>
      </div>

      {!compact && (
        <div className="space-y-1">
          <label className="text-[11.5px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
            Extra FFmpeg Flags (Optional Power-User Arguments)
          </label>
          <input
            type="text"
            className="sf-input w-full font-mono text-[12px]"
            placeholder="e.g. -tune animation -af loudnorm"
            value={config.extraArgs}
            onChange={(e) => patch({ extraArgs: e.target.value })}
          />
        </div>
      )}
    </div>
  );
}
