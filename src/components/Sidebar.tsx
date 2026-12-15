import {
  Download,
  Film,
  Gauge,
  Globe,
  Power,
  Settings,
} from "lucide-react";
import { useAppStore } from "../store/appStore";
import type { ActiveTab, PostQueueAction } from "../types";

export function Sidebar() {
  const {
    activeTab,
    setActiveTab,
    downloads,
    encodes,
    browserState,
    engines,
    settings,
    updateSettings,
  } = useAppStore();

  const activeDlCount = downloads.filter((d) =>
    ["queued", "fetching", "downloading", "merging"].includes(d.status)
  ).length;

  const activeEncCount = encodes.filter((e) =>
    ["queued", "encoding"].includes(e.status)
  ).length;

  const missingCoreEngine =
    engines != null && (!engines.ytdlp.installed || !engines.ffmpeg.installed);

  const navItems: {
    id: ActiveTab;
    label: string;
    icon: typeof Download;
    badge?: number;
    warn?: boolean;
  }[] = [
    { id: "downloads", label: "Downloads", icon: Download, badge: activeDlCount },
    { id: "encoding", label: "Encoding", icon: Film, badge: activeEncCount },
    {
      id: "browser",
      label: "Browser & Sniffer",
      icon: Globe,
      badge: browserState.streams.length,
    },
    {
      id: "settings",
      label: "Settings & Engines",
      icon: Settings,
      warn: missingCoreEngine,
    },
  ];

  const handlePostActionChange = async (action: PostQueueAction) => {
    if (!settings) return;
    await updateSettings({ ...settings, postQueueAction: action });
  };

  return (
    <aside
      className="w-56 shrink-0 flex flex-col justify-between p-2.5 border-r select-none"
      style={{ borderColor: "var(--sf-border)" }}
    >
      <nav className="space-y-1">
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveTab(item.id)}
              className="w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-[13px] font-medium transition-all relative cursor-pointer"
              style={{
                background: isActive ? "var(--sf-accent-soft)" : "transparent",
                color: isActive ? "var(--sf-accent)" : "var(--sf-text)",
              }}
            >
              {isActive && (
                <span
                  className="absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full"
                  style={{ background: "var(--sf-accent)" }}
                />
              )}
              <span className="flex items-center gap-2.5">
                <Icon className="w-4 h-4" />
                <span>{item.label}</span>
              </span>
              {item.badge != null && item.badge > 0 && (
                <span
                  className="text-[11px] px-1.5 py-0.5 rounded-full font-semibold min-w-[20px] text-center"
                  style={{
                    background: isActive
                      ? "var(--sf-accent)"
                      : "var(--sf-surface-hover)",
                    color: isActive ? "#09131c" : "var(--sf-text-muted)",
                  }}
                >
                  {item.badge}
                </span>
              )}
              {item.warn && (
                <span
                  className="w-2 h-2 rounded-full bg-amber-400"
                  title="Core engine needs installation"
                />
              )}
            </button>
          );
        })}
      </nav>

      {/* Bottom Power & Speed Quick Controls */}
      <div className="space-y-2.5">
        {settings && (
          <div className="sf-card p-2.5 space-y-2">
            <div
              className="flex items-center justify-between text-[11.5px]"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <span className="flex items-center gap-1.5">
                <Gauge className="w-3.5 h-3.5" />
                Speed Limit
              </span>
              <span className="font-semibold" style={{ color: "var(--sf-text)" }}>
                {settings.speedLimitKbps > 0
                  ? `${settings.speedLimitKbps} KB/s`
                  : "Unlimited"}
              </span>
            </div>
            <div
              className="flex items-center justify-between text-[11.5px]"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <span>Slots (DL / Enc)</span>
              <span className="font-semibold" style={{ color: "var(--sf-text)" }}>
                {settings.maxConcurrentDownloads} / {settings.maxConcurrentEncodes}
              </span>
            </div>
          </div>
        )}

        {settings && (
          <div className="sf-card p-2.5 space-y-1.5">
            <label
              className="flex items-center gap-1.5 text-[11.5px] font-medium"
              style={{ color: "var(--sf-text-muted)" }}
            >
              <Power className="w-3.5 h-3.5" />
              When All Jobs Finish
            </label>
            <select
              className="sf-select w-full text-[12px]"
              value={settings.postQueueAction}
              onChange={(e) =>
                handlePostActionChange(e.target.value as PostQueueAction)
              }
            >
              <option value="none">Do Nothing</option>
              <option value="sleep">Put PC to Sleep</option>
              <option value="hibernate">Hibernate Windows</option>
              <option value="shutdown">Shut Down Windows</option>
            </select>
          </div>
        )}
      </div>
    </aside>
  );
}
