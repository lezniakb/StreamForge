import {
  AlertCircle,
  Check,
  CheckSquare,
  Download,
  Film,
  FolderOpen,
  Globe,
  KeyRound,
  ListVideo,
  Loader2,
  ShieldAlert,
  Sparkles,
  Square,
  Subtitles,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatBytes, formatDuration, shortCodec } from "../lib/format";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import {
  DEFAULT_ENCODE_CONFIG,
  type AnalyzedMedia,
  type AuthConfig,
  type DownloadRequest,
  type EncodeConfig,
} from "../types";
import { EncodeConfigPanel } from "./EncodeConfigPanel";

const SMART_PRESETS = [
  {
    id: "best",
    label: "Best Available Quality",
    selector: "bv*+ba/b",
    hint: "Highest video + best audio",
  },
  {
    id: "2160p",
    label: "4K UHD (2160p)",
    selector: "bv*[height<=2160]+ba/b[height<=2160]/b",
    hint: "Up to 2160p",
  },
  {
    id: "1440p",
    label: "1440p QHD",
    selector: "bv*[height<=1440]+ba/b[height<=1440]/b",
    hint: "Up to 1440p",
  },
  {
    id: "1080p",
    label: "1080p Full HD",
    selector: "bv*[height<=1080]+ba/b[height<=1080]/b",
    hint: "Up to 1080p",
  },
  {
    id: "720p",
    label: "720p HD",
    selector: "bv*[height<=720]+ba/b[height<=720]/b",
    hint: "Up to 720p",
  },
  {
    id: "audio",
    label: "Best Audio Only",
    selector: "ba/b",
    hint: "Audio track only",
  },
];

export function AddDownloadModal() {
  const {
    addModal,
    closeAddModal,
    settings,
    updateSettings,
    gpu,
    browserState,
    showToast,
    setActiveTab,
  } = useAppStore();

  const [urlsText, setUrlsText] = useState("");
  const [auth, setAuth] = useState<AuthConfig>(
    settings?.defaultAuth ?? {
      source: "none",
      browser: "firefox",
      browserProfile: null,
      cookieFile: null,
      headers: {},
    }
  );
  const [outputDir, setOutputDir] = useState(settings?.downloadDir ?? "");
  const [analyzing, setAnalyzing] = useState(false);
  const [analyzeError, setAnalyzeError] = useState<string | null>(null);
  const [media, setMedia] = useState<AnalyzedMedia | null>(null);

  const [selectedPreset, setSelectedPreset] = useState("best");
  const [customFormatId, setCustomFormatId] = useState<string | null>(null);
  const [showAllFormats, setShowAllFormats] = useState(false);
  const [containerExt, setContainerExt] = useState<string>("auto");

  // Playlist selection
  const [selectedEntryIds, setSelectedEntryIds] = useState<Set<string>>(new Set());

  // Metadata & Subtitles
  const [embedThumbnail, setEmbedThumbnail] = useState(settings?.embedThumbnail ?? true);
  const [embedMetadata, setEmbedMetadata] = useState(settings?.embedMetadata ?? true);
  const [embedChapters, setEmbedChapters] = useState(settings?.embedChapters ?? true);
  const [downloadSubs, setDownloadSubs] = useState(settings?.downloadSubtitles ?? false);
  const [embedSubs, setEmbedSubs] = useState(settings?.embedSubtitles ?? false);
  const [subLangs, setSubLangs] = useState(settings?.subtitleLangs ?? "en,en-US");
  const [subFormat, setSubFormat] = useState(settings?.subtitleFormat ?? "srt");

  // Post-download re-encode prompt!
  const [autoEncode, setAutoEncode] = useState(false);
  const [encodeConfig, setEncodeConfig] = useState<EncodeConfig>({
    ...DEFAULT_ENCODE_CONFIG,
    hwAccel: settings?.preferredHwAccel ?? "auto",
  });
  const [submitting, setSubmitting] = useState(false);

  const parsedUrls = useMemo(
    () =>
      urlsText
        .split(/\r?\n/)
        .map((u) => u.trim())
        .filter((u) => u.startsWith("http://") || u.startsWith("https://")),
    [urlsText]
  );

  const isBatchMode = parsedUrls.length > 1;

  useEffect(() => {
    if (!addModal) return;
    setUrlsText(addModal.initialUrl);
    setOutputDir(settings?.downloadDir ?? "");
    const nextAuth: AuthConfig = addModal.initialAuth
      ? {
          ...addModal.initialAuth,
          cookieFile:
            addModal.initialAuth.cookieFile ?? settings?.defaultAuth.cookieFile ?? null,
        }
      : settings?.defaultAuth ?? {
          source: "none",
          browser: "firefox",
          browserProfile: null,
          cookieFile: null,
          headers: {},
        };
    setAuth(nextAuth);
    setMedia(null);
    setAnalyzeError(null);
    setCustomFormatId(null);
    setSelectedPreset("best");
    setAutoEncode(false);
    setEncodeConfig({
      ...DEFAULT_ENCODE_CONFIG,
      hwAccel: settings?.preferredHwAccel ?? "auto",
    });

    const lines = addModal.initialUrl
      .split(/\r?\n/)
      .map((u) => u.trim())
      .filter((u) => u.startsWith("http://") || u.startsWith("https://"));
    if (lines.length === 1) {
      runAnalysis(lines[0], nextAuth);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [addModal]);

  if (!addModal) return null;

  async function runAnalysis(targetUrl: string, targetAuth: AuthConfig) {
    setAnalyzing(true);
    setAnalyzeError(null);
    setMedia(null);
    try {
      const res = await api.analyzeMediaUrl(targetUrl, targetAuth);
      setMedia(res);
      if (res.isPlaylist) {
        setSelectedEntryIds(new Set(res.entries.map((e) => e.id)));
      }
    } catch (err) {
      setAnalyzeError(String(err));
    } finally {
      setAnalyzing(false);
    }
  }

  const pickOutputDir = async () => {
    const dir = await api.pickFolder(outputDir || undefined);
    if (dir) setOutputDir(dir);
  };

  const persistAuthPreference = async (nextAuth: AuthConfig) => {
    if (!settings) return;
    // Always preserve any previously saved cookies.txt path even if user switches source temporarily
    const rememberedCookie =
      nextAuth.cookieFile?.trim() || settings.defaultAuth.cookieFile || null;
    await updateSettings({
      ...settings,
      defaultAuth: {
        ...settings.defaultAuth,
        source: nextAuth.source,
        browser: nextAuth.browser,
        browserProfile: nextAuth.browserProfile,
        cookieFile: rememberedCookie,
      },
    }).catch(() => {});
  };

  const pickCookieFile = async () => {
    const file = await api.pickFile("Select Netscape cookies.txt", ["txt"]);
    if (file) {
      const nextAuth: AuthConfig = { ...auth, source: "cookieFile", cookieFile: file };
      setAuth(nextAuth);
      await persistAuthPreference(nextAuth);
      showToast("Saved cookies.txt path for future downloads.", "success");
    }
  };

  const resolveFormatSelection = (): { selector: string; label: string } => {
    if (customFormatId && media) {
      const f = media.formats.find((x) => x.formatId === customFormatId);
      if (f) {
        const selector =
          f.hasVideo && !f.hasAudio ? `${f.formatId}+ba/b` : f.formatId;
        const label = `${f.resolution} ${f.ext.toUpperCase()} (${shortCodec(f.vcodec)})`;
        return { selector, label };
      }
    }
    const preset =
      SMART_PRESETS.find((p) => p.id === selectedPreset) ?? SMART_PRESETS[0];
    return { selector: preset.selector, label: preset.label };
  };

  const handleStartDownload = async () => {
    if (parsedUrls.length === 0) return;
    setSubmitting(true);
    try {
      const { selector, label } = resolveFormatSelection();
      const targetExt =
        containerExt === "auto"
          ? selectedPreset === "audio"
            ? "mp3"
            : null
          : containerExt;

      const baseOpts = {
        formatSelector: selector,
        formatLabel: label,
        containerExt: targetExt,
        outputDir: outputDir || settings?.downloadDir || "C:\\Downloads\\StreamForge",
        auth,
        embedThumbnail,
        embedMetadata,
        embedChapters,
        downloadSubtitles: downloadSubs,
        embedSubtitles: embedSubs,
        subtitleLangs: subLangs,
        subtitleFormat: subFormat,
        autoEncode,
        encodeConfig: autoEncode ? encodeConfig : null,
      };

      const requests: DownloadRequest[] = [];

      if (media?.isPlaylist) {
        for (const entry of media.entries) {
          if (selectedEntryIds.has(entry.id)) {
            requests.push({
              ...baseOpts,
              url: entry.url,
              title: entry.title,
              thumbnail: entry.thumbnail ?? media.thumbnail,
            });
          }
        }
      } else if (isBatchMode) {
        for (const u of parsedUrls) {
          requests.push({
            ...baseOpts,
            url: u,
            title: u,
            thumbnail: null,
          });
        }
      } else {
        requests.push({
          ...baseOpts,
          url: parsedUrls[0],
          title: media?.title || addModal.initialTitle || parsedUrls[0],
          thumbnail: media?.thumbnail ?? null,
        });
      }

      if (requests.length === 0) {
        showToast("Select at least one video to download.", "error");
        setSubmitting(false);
        return;
      }

      await api.addDownloads(requests);
      // Remember chosen cookies.txt path (and auth preference when using cookies) for future downloads
      if (auth.cookieFile?.trim() || auth.source === "cookieFile") {
        await persistAuthPreference(auth);
      }
      showToast(
        `Added ${requests.length} download${requests.length > 1 ? "s" : ""}${
          autoEncode ? ` with auto re-encode (${encodeConfig.videoCodec.toUpperCase()})` : ""
        }.`,
        "success"
      );
      closeAddModal();
    } catch (err) {
      showToast(`Failed to enqueue: ${err}`, "error");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-sm p-4">
      <div className="sf-card-elevated w-full max-w-4xl max-h-[90vh] flex flex-col overflow-hidden">
        {/* Header */}
        <div
          className="px-5 py-3.5 border-b flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--sf-border)" }}
        >
          <div className="flex items-center gap-2.5">
            <Download className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
            <h2 className="font-semibold text-[15px]">
              Add Video Download & Post-Download Options
            </h2>
            {isBatchMode && (
              <span
                className="text-[11px] px-2 py-0.5 rounded-full font-semibold"
                style={{
                  background: "var(--sf-accent-soft)",
                  color: "var(--sf-accent)",
                }}
              >
                Batch: {parsedUrls.length} links
              </span>
            )}
          </div>
          <button
            onClick={closeAddModal}
            className="w-7 h-7 rounded-md flex items-center justify-center hover:bg-white/10 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Scrollable Body */}
        <div className="p-5 overflow-y-auto space-y-4 flex-1">
          {/* URL Input & Re-Analyze */}
          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <label className="text-[12px] font-medium" style={{ color: "var(--sf-text-muted)" }}>
                Video or Playlist URL(s) — paste one or multiple links (one per line)
              </label>
              {!isBatchMode && parsedUrls.length === 1 && (
                <button
                  type="button"
                  disabled={analyzing}
                  onClick={() => runAnalysis(parsedUrls[0], auth)}
                  className="text-[12px] font-medium hover:underline cursor-pointer"
                  style={{ color: "var(--sf-accent)" }}
                >
                  {analyzing ? "Analyzing…" : "Re-Analyze Formats"}
                </button>
              )}
            </div>
            <textarea
              rows={isBatchMode ? 3 : 2}
              className="sf-input w-full font-mono text-[12px] resize-none"
              placeholder="https://..."
              value={urlsText}
              onChange={(e) => setUrlsText(e.target.value)}
            />
          </div>

          {/* Session / Login Authentication */}
          <div className="sf-card p-3 space-y-2">
            <div className="flex items-center gap-2 text-[12px] font-semibold">
              <KeyRound className="w-3.5 h-3.5" style={{ color: "var(--sf-accent)" }} />
              <span>Browser Login Session / Cookies</span>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
              <select
                className="sf-select"
                value={auth.source}
                onChange={(e) => {
                  const nextSource = e.target.value as AuthConfig["source"];
                  setAuth({
                    ...auth,
                    source: nextSource,
                    cookieFile:
                      nextSource === "cookieFile"
                        ? auth.cookieFile || settings?.defaultAuth.cookieFile || null
                        : auth.cookieFile,
                  });
                }}
              >
                <option value="none">No Login (Public Video)</option>
                <option value="webViewSession">
                  Built-in Browser Session ({browserState.cookieCount} cookies synced)
                </option>
                <option value="browserCookies">Installed Browser Cookies (Firefox/Chrome/Edge)</option>
                <option value="cookieFile">Netscape cookies.txt File</option>
              </select>

              {auth.source === "browserCookies" && (
                <>
                  <select
                    className="sf-select"
                    value={auth.browser}
                    onChange={(e) => setAuth({ ...auth, browser: e.target.value })}
                  >
                    <option value="firefox">Firefox (Most Reliable on Win11)</option>
                    <option value="edge">Microsoft Edge</option>
                    <option value="chrome">Google Chrome</option>
                    <option value="brave">Brave</option>
                    <option value="opera">Opera</option>
                    <option value="vivaldi">Vivaldi</option>
                  </select>
                  <input
                    type="text"
                    className="sf-input"
                    placeholder="Profile name (optional)"
                    value={auth.browserProfile ?? ""}
                    onChange={(e) =>
                      setAuth({ ...auth, browserProfile: e.target.value || null })
                    }
                  />
                </>
              )}

              {auth.source === "cookieFile" && (
                <div className="md:col-span-2 flex gap-2">
                  <input
                    type="text"
                    className="sf-input flex-1"
                    placeholder="Path to cookies.txt (remembered automatically)"
                    value={auth.cookieFile ?? ""}
                    onChange={(e) =>
                      setAuth({ ...auth, cookieFile: e.target.value || null })
                    }
                    onBlur={() => {
                      if (auth.cookieFile?.trim()) {
                        persistAuthPreference(auth);
                      }
                    }}
                  />
                  <button
                    type="button"
                    onClick={pickCookieFile}
                    className="sf-btn-secondary text-[12px]"
                  >
                    Browse
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Analysis Status / Preview */}
          {analyzing && (
            <div className="sf-card p-5 flex items-center justify-center gap-3 text-[13px]">
              <Loader2 className="w-5 h-5 animate-spin" style={{ color: "var(--sf-accent)" }} />
              <span>Detecting all available video formats, codecs, bitrates, and subtitles…</span>
            </div>
          )}

          {analyzeError && (() => {
            const lowerErr = analyzeError.toLowerCase();
            const isDrmError =
              lowerErr.includes("drm") ||
              lowerErr.includes("widevine") ||
              lowerErr.includes("playready") ||
              lowerErr.includes("encrypted");
            const isUnsupported = lowerErr.includes("unsupported url");

            return (
              <div
                className={`p-3.5 rounded-lg border text-[12.5px] flex items-start gap-2.5 ${
                  isDrmError
                    ? "bg-rose-500/15 border-rose-500/40"
                    : "bg-amber-500/15 border-amber-500/40"
                }`}
              >
                {isDrmError ? (
                  <ShieldAlert className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
                ) : (
                  <AlertCircle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                )}
                <div className="space-y-1.5 flex-1 min-w-0">
                  <div
                    className={`font-semibold ${
                      isDrmError ? "text-rose-300" : "text-amber-300"
                    }`}
                  >
                    {isDrmError
                      ? "DRM-Protected Stream Not Supported"
                      : isUnsupported
                        ? "Website Not Directly Supported by yt-dlp"
                        : "Metadata inspection warning (you can still download with Best Quality)"}
                  </div>
                  <div className="opacity-85 break-all">{analyzeError}</div>
                  {isDrmError && (
                    <div className="text-[12px] opacity-85">
                      StreamForge cannot bypass or decrypt DRM-protected content (Widevine /
                      PlayReady / FairPlay).
                    </div>
                  )}
                  {isUnsupported && !isDrmError && (
                    <div className="pt-1 space-y-2">
                      <div className="text-[12px] opacity-85">
                        If this site is <strong>not DRM-protected</strong> (e.g. an embedded HLS/MP4
                        player), open it in the Built-in Browser &amp; Stream Sniffer to capture the
                        video stream. Commercial streaming platforms that use{" "}
                        <strong>Widevine/PlayReady DRM</strong> (such as player.pl, Netflix,
                        Disney+, Max, Prime Video) cannot be downloaded.
                      </div>
                      {parsedUrls.length === 1 && (
                        <button
                          type="button"
                          onClick={async () => {
                            const target = parsedUrls[0];
                            closeAddModal();
                            setActiveTab("browser");
                            await api.openBrowserWindow(target).catch(() => {});
                          }}
                          className="sf-btn-secondary text-[12px] inline-flex items-center gap-1.5 py-1 px-2.5"
                        >
                          <Globe className="w-3.5 h-3.5" />
                          Open in Browser &amp; Sniffer
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </div>
            );
          })()}

          {media && !analyzing && (
            <div className="sf-card p-3.5 flex gap-3.5 items-center">
              {media.thumbnail && (
                <img
                  src={media.thumbnail}
                  alt={media.title}
                  className="w-36 h-20 object-cover rounded-lg shrink-0 bg-black/40"
                />
              )}
              <div className="min-w-0 flex-1 space-y-1">
                <div className="font-semibold text-[14px] line-clamp-2">{media.title}</div>
                <div
                  className="flex flex-wrap items-center gap-3 text-[12px]"
                  style={{ color: "var(--sf-text-muted)" }}
                >
                  {media.uploader && <span>{media.uploader}</span>}
                  {media.duration != null && <span>{formatDuration(media.duration)}</span>}
                  {media.extractor && (
                    <span
                      className="px-1.5 py-0.5 rounded text-[11px] font-medium"
                      style={{
                        background: "var(--sf-accent-soft)",
                        color: "var(--sf-accent)",
                      }}
                    >
                      {media.extractor}
                    </span>
                  )}
                  {media.isPlaylist ? (
                    <span className="font-semibold text-emerald-400">
                      Playlist · {media.entries.length} videos
                    </span>
                  ) : (
                    <span>{media.formats.length} streams recognized</span>
                  )}
                </div>
              </div>
            </div>
          )}

          {/* Playlist Selector */}
          {media?.isPlaylist && (
            <div className="sf-card p-3 space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-[12.5px] font-semibold flex items-center gap-1.5">
                  <ListVideo className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
                  Playlist Videos ({selectedEntryIds.size} / {media.entries.length} selected)
                </span>
                <div className="flex gap-2">
                  <button
                    type="button"
                    className="sf-btn-secondary text-[11.5px] py-1"
                    onClick={() =>
                      setSelectedEntryIds(new Set(media.entries.map((e) => e.id)))
                    }
                  >
                    Select All
                  </button>
                  <button
                    type="button"
                    className="sf-btn-secondary text-[11.5px] py-1"
                    onClick={() => setSelectedEntryIds(new Set())}
                  >
                    Deselect All
                  </button>
                </div>
              </div>
              <div className="max-h-44 overflow-y-auto space-y-1 pr-1">
                {media.entries.map((entry, idx) => {
                  const checked = selectedEntryIds.has(entry.id);
                  return (
                    <button
                      key={entry.id}
                      type="button"
                      onClick={() => {
                        const next = new Set(selectedEntryIds);
                        if (checked) next.delete(entry.id);
                        else next.add(entry.id);
                        setSelectedEntryIds(next);
                      }}
                      className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-left text-[12.5px] hover:bg-white/5 cursor-pointer"
                    >
                      <span className="flex items-center gap-2 min-w-0">
                        {checked ? (
                          <CheckSquare className="w-4 h-4 shrink-0 text-sky-400" />
                        ) : (
                          <Square className="w-4 h-4 shrink-0 opacity-50" />
                        )}
                        <span className="opacity-50 w-6 text-right shrink-0">
                          {idx + 1}.
                        </span>
                        <span className="truncate">{entry.title}</span>
                      </span>
                      <span className="text-[11.5px] opacity-60 shrink-0 ml-2">
                        {formatDuration(entry.duration)}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* Quality & Format Picker */}
          <div className="sf-card p-3.5 space-y-3">
            <div className="flex items-center justify-between flex-wrap gap-2">
              <span className="text-[13px] font-semibold">Format & Quality</span>
              <div className="flex items-center gap-2">
                <span className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                  Output Container:
                </span>
                <select
                  className="sf-select text-[12px]"
                  value={containerExt}
                  onChange={(e) => {
                    const next = e.target.value;
                    setContainerExt(next);
                    if (["mp3", "m4a", "opus", "flac"].includes(next)) {
                      setCustomFormatId(null);
                      setSelectedPreset("audio");
                    }
                  }}
                >
                  <option value="auto">Auto (Best Match)</option>
                  <option value="mp4">MP4</option>
                  <option value="mkv">MKV</option>
                  <option value="webm">WebM</option>
                  <option value="mov">MOV</option>
                  <option value="mp3">MP3 (Extract Audio)</option>
                  <option value="m4a">M4A (Extract Audio)</option>
                  <option value="opus">Opus (Extract Audio)</option>
                  <option value="flac">FLAC (Extract Audio)</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
              {SMART_PRESETS.map((p) => {
                const active = !customFormatId && selectedPreset === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => {
                      setCustomFormatId(null);
                      setSelectedPreset(p.id);
                    }}
                    className="p-2.5 rounded-lg border text-left transition-all cursor-pointer"
                    style={{
                      borderColor: active ? "var(--sf-accent)" : "var(--sf-border-strong)",
                      background: active ? "var(--sf-accent-soft)" : "var(--sf-surface)",
                    }}
                  >
                    <div className="text-[12.5px] font-semibold flex items-center justify-between">
                      <span>{p.label}</span>
                      {active && <Check className="w-3.5 h-3.5 text-sky-400" />}
                    </div>
                    <div className="text-[11px] opacity-65 mt-0.5">{p.hint}</div>
                  </button>
                );
              })}
            </div>

            {/* Complete Raw Formats Table */}
            {media && media.formats.length > 0 && (
              <div className="pt-1">
                <button
                  type="button"
                  onClick={() => setShowAllFormats((v) => !v)}
                  className="text-[12px] font-medium hover:underline cursor-pointer"
                  style={{ color: "var(--sf-accent)" }}
                >
                  {showAllFormats
                    ? "Hide all recognized streams"
                    : `Pick exact stream from all ${media.formats.length} recognized formats…`}
                </button>

                {showAllFormats && (
                  <div
                    className="mt-2 max-h-52 overflow-y-auto rounded-lg border text-[12px]"
                    style={{ borderColor: "var(--sf-border)" }}
                  >
                    <table className="w-full text-left border-collapse">
                      <thead
                        className="sticky top-0 text-[11px] uppercase"
                        style={{
                          background: "var(--sf-surface-elevated)",
                          color: "var(--sf-text-muted)",
                        }}
                      >
                        <tr>
                          <th className="py-1.5 px-2.5">ID</th>
                          <th className="py-1.5 px-2">Resolution</th>
                          <th className="py-1.5 px-2">FPS</th>
                          <th className="py-1.5 px-2">Ext</th>
                          <th className="py-1.5 px-2">Video / Audio</th>
                          <th className="py-1.5 px-2">Size</th>
                          <th className="py-1.5 px-2">Proto</th>
                        </tr>
                      </thead>
                      <tbody>
                        {media.formats.map((f) => {
                          const isSel = customFormatId === f.formatId;
                          return (
                            <tr
                              key={f.formatId}
                              onClick={() => setCustomFormatId(f.formatId)}
                              className="border-t cursor-pointer hover:bg-white/5"
                              style={{
                                borderColor: "var(--sf-border)",
                                background: isSel ? "var(--sf-accent-soft)" : undefined,
                              }}
                            >
                              <td className="py-1.5 px-2.5 font-mono text-[11px]">
                                {f.formatId}
                              </td>
                              <td className="py-1.5 px-2 font-medium">
                                {f.resolution}
                                {f.formatNote ? ` (${f.formatNote})` : ""}
                              </td>
                              <td className="py-1.5 px-2">
                                {f.fps ? `${Math.round(f.fps)}` : "—"}
                              </td>
                              <td className="py-1.5 px-2 uppercase">{f.ext}</td>
                              <td className="py-1.5 px-2">
                                {shortCodec(f.vcodec)} / {shortCodec(f.acodec)}
                              </td>
                              <td className="py-1.5 px-2">
                                {formatBytes(f.filesize)}
                              </td>
                              <td className="py-1.5 px-2 opacity-70">
                                {f.protocol ?? "https"}
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Save Location & Metadata/Subtitles */}
          <div className="sf-card p-3.5 space-y-3">
            <div className="space-y-1.5">
              <label className="text-[12px] font-semibold">Download Location</label>
              <div className="flex gap-2">
                <input
                  type="text"
                  className="sf-input flex-1"
                  value={outputDir}
                  onChange={(e) => setOutputDir(e.target.value)}
                />
                <button
                  type="button"
                  onClick={pickOutputDir}
                  className="sf-btn-secondary flex items-center gap-1.5 text-[12px]"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  Choose Folder
                </button>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-[12px]">
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={embedThumbnail}
                  onChange={(e) => setEmbedThumbnail(e.target.checked)}
                />
                Embed Thumbnail
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={embedMetadata}
                  onChange={(e) => setEmbedMetadata(e.target.checked)}
                />
                Embed Metadata
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={embedChapters}
                  onChange={(e) => setEmbedChapters(e.target.checked)}
                />
                Embed Chapters
              </label>
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={downloadSubs}
                  onChange={(e) => setDownloadSubs(e.target.checked)}
                />
                <Subtitles className="w-3.5 h-3.5" />
                Download Subtitles
              </label>
            </div>

            {downloadSubs && (
              <div className="grid grid-cols-1 md:grid-cols-3 gap-2 pt-1">
                <input
                  type="text"
                  className="sf-input"
                  placeholder="Languages e.g. en,pl,de"
                  value={subLangs}
                  onChange={(e) => setSubLangs(e.target.value)}
                />
                <select
                  className="sf-select"
                  value={subFormat}
                  onChange={(e) => setSubFormat(e.target.value)}
                >
                  <option value="srt">Convert to SRT</option>
                  <option value="ass">Convert to ASS</option>
                  <option value="vtt">Keep VTT</option>
                </select>
                <label className="flex items-center gap-1.5 text-[12px] cursor-pointer px-2">
                  <input
                    type="checkbox"
                    checked={embedSubs}
                    onChange={(e) => setEmbedSubs(e.target.checked)}
                  />
                  Embed subtitles into video file
                </label>
              </div>
            )}
          </div>

          {/* PROMINENT POST-DOWNLOAD RE-ENCODE QUESTION */}
          <div
            className="rounded-xl p-4 border-2 transition-all space-y-3"
            style={{
              borderColor: autoEncode ? "var(--sf-accent)" : "var(--sf-border-strong)",
              background: autoEncode ? "var(--sf-accent-soft)" : "var(--sf-surface)",
            }}
          >
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <div
                  className="w-8 h-8 rounded-lg flex items-center justify-center"
                  style={{
                    background: autoEncode
                      ? "var(--sf-accent)"
                      : "var(--sf-surface-hover)",
                    color: autoEncode ? "#09131c" : "var(--sf-text)",
                  }}
                >
                  <Film className="w-4 h-4" />
                </div>
                <div>
                  <div className="font-semibold text-[13.5px] flex items-center gap-1.5">
                    Re-encode automatically right after download finishes?
                    <Sparkles className="w-3.5 h-3.5 text-amber-400" />
                  </div>
                  <div className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
                    Automatically send the finished download to FFmpeg (e.g. convert to HEVC, resize resolution/FPS, adjust audio & subtitles)
                  </div>
                </div>
              </div>

              <label className="flex items-center gap-2 cursor-pointer shrink-0 font-semibold text-[12.5px]">
                <input
                  type="checkbox"
                  className="w-4 h-4 accent-sky-400"
                  checked={autoEncode}
                  onChange={(e) => setAutoEncode(e.target.checked)}
                />
                <span>{autoEncode ? "Yes, Auto-Encode" : "No"}</span>
              </label>
            </div>

            {autoEncode && (
              <div
                className="pt-3 border-t"
                style={{ borderColor: "var(--sf-border-strong)" }}
              >
                <EncodeConfigPanel
                  config={encodeConfig}
                  onChange={setEncodeConfig}
                  gpu={gpu}
                  compact
                />
              </div>
            )}
          </div>
        </div>

        {/* Footer */}
        <div
          className="px-5 py-3.5 border-t flex items-center justify-between shrink-0"
          style={{ borderColor: "var(--sf-border)" }}
        >
          <div className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
            {autoEncode
              ? `Pipeline: Download → Auto Re-Encode (${encodeConfig.videoCodec.toUpperCase()} / ${encodeConfig.container.toUpperCase()})`
              : "Direct download (no post-processing re-encode)"}
          </div>
          <div className="flex items-center gap-2">
            <button type="button" onClick={closeAddModal} className="sf-btn-secondary">
              Cancel
            </button>
            <button
              type="button"
              disabled={submitting || parsedUrls.length === 0}
              onClick={handleStartDownload}
              className="sf-btn-primary flex items-center gap-2"
            >
              {submitting ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Download className="w-4 h-4" />
              )}
              <span>
                {media?.isPlaylist
                  ? `Download ${selectedEntryIds.size} Video${selectedEntryIds.size === 1 ? "" : "s"}`
                  : isBatchMode
                    ? `Download ${parsedUrls.length} Links`
                    : autoEncode
                      ? "Download & Auto-Encode"
                      : "Start Download"}
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
