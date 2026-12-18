import {
  Cookie,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  Globe,
  KeyRound,
  Radar,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";
import type { AuthConfig, SniffedStream } from "../types";

const QUICK_SITES = [
  { name: "YouTube", url: "https://www.youtube.com" },
  { name: "Vimeo", url: "https://vimeo.com" },
  { name: "Twitch", url: "https://www.twitch.tv" },
  { name: "Dailymotion", url: "https://www.dailymotion.com" },
  { name: "Bilibili", url: "https://www.bilibili.com" },
];

export function BrowserSnifferTab() {
  const { browserState, openAddModal, settings, updateSettings, showToast } =
    useAppStore();
  const [urlInput, setUrlInput] = useState("https://www.youtube.com");
  const [syncing, setSyncing] = useState(false);

  const handleOpenBrowser = async (url?: string) => {
    const target = (url ?? urlInput).trim() || "https://www.youtube.com";
    try {
      await api.openBrowserWindow(target);
      showToast(
        "Built-in browser opened. Sign in and play any video — streams will appear here automatically!",
        "info"
      );
    } catch (err) {
      showToast(`Failed to open browser: ${err}`, "error");
    }
  };

  const handleSyncCookies = async () => {
    setSyncing(true);
    try {
      const count = await api.syncBrowserSession();
      showToast(
        `Synced ${count} cookies (including HttpOnly session cookies) from Built-in Browser!`,
        "success"
      );
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setSyncing(false);
    }
  };

  const handleDownloadCurrentPage = async () => {
    try {
      // Auto-sync cookies first so the latest login session is guaranteed fresh
      await api.syncBrowserSession().catch(() => {});
      const state = await api.getBrowserState();
      if (!state.currentUrl) {
        showToast("Open a page in the Built-in Browser first.", "error");
        return;
      }
      const webViewAuth: AuthConfig = {
        source: "webViewSession",
        browser: "firefox",
        browserProfile: null,
        cookieFile: null,
        headers: {},
      };
      openAddModal({
        initialUrl: state.currentUrl,
        initialAuth: webViewAuth,
      });
    } catch (err) {
      showToast(String(err), "error");
    }
  };

  const handleDownloadStream = async (stream: SniffedStream) => {
    await api.syncBrowserSession().catch(() => {});
    const streamAuth: AuthConfig = {
      source: browserState.hasCookieFile || browserState.isOpen ? "webViewSession" : "none",
      browser: "firefox",
      browserProfile: null,
      cookieFile: null,
      headers: stream.headers,
    };
    openAddModal({
      initialUrl: stream.url,
      initialTitle: stream.pageTitle,
      initialAuth: streamAuth,
    });
  };

  const handleDefaultBrowserChange = async (
    source: AuthConfig["source"],
    browser?: string,
    cookieFile?: string | null
  ) => {
    if (!settings) return;
    await updateSettings({
      ...settings,
      defaultAuth: {
        ...settings.defaultAuth,
        source,
        browser: browser ?? settings.defaultAuth.browser,
        cookieFile: cookieFile !== undefined ? cookieFile : settings.defaultAuth.cookieFile,
      },
    });
    showToast("Updated default login session source.", "success");
  };

  const handlePickDefaultCookieFile = async () => {
    const file = await api.pickFile("Select Netscape cookies.txt", ["txt"]);
    if (file) {
      await handleDefaultBrowserChange("cookieFile", undefined, file);
    }
  };

  return (
    <div className="h-full flex flex-col gap-3.5 overflow-hidden">
      {/* Top Grid: Built-in WebView2 Login Browser + Installed Browser Cookies */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-3.5 shrink-0">
        {/* Built-in WebView2 Login & Stream Sniffer */}
        <div className="sf-card p-4 space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Globe className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
              <h2 className="font-semibold text-[14px]">
                Built-in Login Browser & Stream Sniffer
              </h2>
            </div>
            <span
              className={`text-[11px] px-2 py-0.5 rounded-full font-medium ${
                browserState.isOpen
                  ? "bg-emerald-500/20 text-emerald-300"
                  : "bg-slate-500/20 text-slate-400"
              }`}
            >
              {browserState.isOpen ? "Browser Active" : "Closed"}
            </span>
          </div>

          <p className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
            Sign in to any site (courses, member portals, YouTube, Vimeo) inside the persistent
            WebView2 window. StreamForge extracts <strong>HttpOnly session cookies</strong> cleanly
            and sniffs <strong>HLS (.m3u8), DASH (.mpd), and MP4</strong> streams in real time.
          </p>

          <div className="flex gap-2">
            <input
              type="text"
              className="sf-input flex-1"
              placeholder="Enter website URL to log into…"
              value={urlInput}
              onChange={(e) => setUrlInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleOpenBrowser();
              }}
            />
            <button
              onClick={() => handleOpenBrowser()}
              className="sf-btn-primary flex items-center gap-1.5 shrink-0 text-[12.5px]"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              Open Browser
            </button>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {QUICK_SITES.map((s) => (
              <button
                key={s.name}
                onClick={() => {
                  setUrlInput(s.url);
                  handleOpenBrowser(s.url);
                }}
                className="text-[11.5px] px-2.5 py-1 rounded-md border hover:border-sky-400 cursor-pointer"
                style={{
                  background: "var(--sf-input-bg)",
                  borderColor: "var(--sf-border)",
                }}
              >
                {s.name}
              </button>
            ))}
          </div>

          <div
            className="pt-2 border-t flex flex-wrap items-center justify-between gap-2"
            style={{ borderColor: "var(--sf-border)" }}
          >
            <div className="flex items-center gap-2 text-[12px]">
              <Cookie className="w-4 h-4 text-amber-400" />
              <span>
                {browserState.cookieCount > 0
                  ? `${browserState.cookieCount} session cookies synced`
                  : browserState.hasCookieFile
                    ? "Saved WebView session ready"
                    : "Not synced yet"}
              </span>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                onClick={handleSyncCookies}
                disabled={syncing}
                className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${syncing ? "animate-spin" : ""}`} />
                Sync Cookies
              </button>
              <button
                onClick={handleDownloadCurrentPage}
                className="sf-btn-primary text-[12px] flex items-center gap-1.5"
              >
                <Download className="w-3.5 h-3.5" />
                Download Current Page
              </button>
            </div>
          </div>
        </div>

        {/* Installed Desktop Browser Cookie Import */}
        <div className="sf-card p-4 space-y-3">
          <div className="flex items-center gap-2">
            <KeyRound className="w-4 h-4" style={{ color: "var(--sf-accent)" }} />
            <h2 className="font-semibold text-[14px]">
              Use Installed Desktop Browser Session
            </h2>
          </div>

          <p className="text-[12px]" style={{ color: "var(--sf-text-muted)" }}>
            Prefer reusing your existing desktop browser login directly? Choose your default cookie
            source below. <strong>Firefox</strong> works seamlessly on Windows 11; for Chromium
            browsers with App-Bound Encryption, use the Built-in Login Browser on the left or a{" "}
            <code>cookies.txt</code> export.
          </p>

          {settings && (
            <div className="space-y-2.5">
              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-1">
                  <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
                    Default Session Source
                  </label>
                  <select
                    className="sf-select w-full"
                    value={settings.defaultAuth.source}
                    onChange={(e) =>
                      handleDefaultBrowserChange(e.target.value as AuthConfig["source"])
                    }
                  >
                    <option value="none">None (Public)</option>
                    <option value="webViewSession">Built-in WebView2 Session</option>
                    <option value="browserCookies">Installed Browser Cookies</option>
                    <option value="cookieFile">Netscape cookies.txt</option>
                  </select>
                </div>

                <div className="space-y-1">
                  <label className="text-[11.5px]" style={{ color: "var(--sf-text-muted)" }}>
                    Browser
                  </label>
                  <select
                    className="sf-select w-full"
                    value={settings.defaultAuth.browser}
                    disabled={settings.defaultAuth.source !== "browserCookies"}
                    onChange={(e) =>
                      handleDefaultBrowserChange("browserCookies", e.target.value)
                    }
                  >
                    <option value="firefox">Firefox</option>
                    <option value="edge">Microsoft Edge</option>
                    <option value="chrome">Google Chrome</option>
                    <option value="brave">Brave</option>
                    <option value="opera">Opera</option>
                    <option value="vivaldi">Vivaldi</option>
                  </select>
                </div>
              </div>

              {settings.defaultAuth.source === "cookieFile" && (
                <div className="flex gap-2">
                  <input
                    type="text"
                    className="sf-input flex-1 text-[12px]"
                    placeholder="Saved cookies.txt path…"
                    value={settings.defaultAuth.cookieFile ?? ""}
                    onChange={(e) =>
                      handleDefaultBrowserChange("cookieFile", undefined, e.target.value || null)
                    }
                  />
                  <button
                    type="button"
                    onClick={handlePickDefaultCookieFile}
                    className="sf-btn-secondary text-[12px] flex items-center gap-1.5 shrink-0"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    Browse
                  </button>
                </div>
              )}

              {browserState.currentUrl && (
                <div
                  className="text-[11.5px] px-2.5 py-1.5 rounded-md truncate border"
                  style={{
                    background: "var(--sf-input-bg)",
                    borderColor: "var(--sf-border)",
                    color: "var(--sf-text-muted)",
                  }}
                >
                  Active Browser Page: <strong style={{ color: "var(--sf-text)" }}>{browserState.currentUrl}</strong>
                </div>
              )}
            </div>
          )}
        </div>
      </div>

      {/* Live Sniffed Streams Feed */}
      <div className="flex-1 sf-card p-4 flex flex-col overflow-hidden gap-3">
        <div className="flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2">
            <Radar className="w-4 h-4 text-emerald-400" />
            <h3 className="font-semibold text-[14px]">
              Detected Video & Audio Streams ({browserState.streams.length})
            </h3>
          </div>
          {browserState.streams.length > 0 && (
            <button
              onClick={() => api.clearSniffedStreams()}
              className="sf-btn-secondary text-[12px] flex items-center gap-1.5"
            >
              <Trash2 className="w-3.5 h-3.5" />
              Clear List
            </button>
          )}
        </div>

        <div className="flex-1 overflow-y-auto space-y-2 pr-1">
          {browserState.streams.length === 0 ? (
            <div
              className="h-full min-h-[160px] flex flex-col items-center justify-center text-center gap-2 text-[12.5px]"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <Radar className="w-8 h-8 opacity-30" />
              <div>No media streams captured yet.</div>
              <div className="max-w-md text-[12px] opacity-80">
                Open the Built-in Login Browser above and start playing any video. StreamForge will
                automatically detect HLS (<code>.m3u8</code>), DASH (<code>.mpd</code>), MP4, WebM,
                and audio streams — just like VideoDownloadHelper & Ant Video Downloader.
              </div>
            </div>
          ) : (
            browserState.streams.map((s) => (
              <div
                key={s.id}
                className="p-3 rounded-lg border flex items-center justify-between gap-3 hover:border-sky-400/50 transition-colors"
                style={{
                  background: "var(--sf-input-bg)",
                  borderColor: "var(--sf-border)",
                }}
              >
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex items-center gap-2">
                    <span
                      className="text-[11px] font-bold px-2 py-0.5 rounded uppercase"
                      style={{
                        background: "var(--sf-accent-soft)",
                        color: "var(--sf-accent)",
                      }}
                    >
                      {s.mediaType}
                    </span>
                    <span className="font-semibold text-[13px] truncate">
                      {s.pageTitle}
                    </span>
                  </div>
                  <div
                    className="font-mono text-[11px] truncate"
                    style={{ color: "var(--sf-text-muted)" }}
                    title={s.url}
                  >
                    {s.url}
                  </div>
                </div>
                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    title="Copy Stream URL"
                    onClick={() => {
                      navigator.clipboard.writeText(s.url);
                      showToast("Copied stream URL.", "info");
                    }}
                    className="sf-btn-secondary p-1.5"
                  >
                    <Copy className="w-3.5 h-3.5" />
                  </button>
                  <button
                    onClick={() => handleDownloadStream(s)}
                    className="sf-btn-primary text-[12px] flex items-center gap-1.5 py-1.5 px-3"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Download
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
