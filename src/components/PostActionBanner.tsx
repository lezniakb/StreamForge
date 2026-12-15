import { Power, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/appStore";

export function PostActionBanner() {
  const { postActionCountdown, setPostActionCountdown } = useAppStore();
  const [secondsLeft, setSecondsLeft] = useState(30);

  useEffect(() => {
    if (!postActionCountdown || postActionCountdown === "none") return;
    setSecondsLeft(30);
    const id = window.setInterval(() => {
      setSecondsLeft((prev) => {
        if (prev <= 1) {
          window.clearInterval(id);
          api.triggerPowerAction(postActionCountdown).catch(console.error);
          setPostActionCountdown(null);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [postActionCountdown, setPostActionCountdown]);

  if (!postActionCountdown || postActionCountdown === "none") return null;

  const cancel = async () => {
    setPostActionCountdown(null);
    await api.cancelPowerAction().catch(() => {});
  };

  const label =
    postActionCountdown === "shutdown"
      ? "Shutting down Windows"
      : postActionCountdown === "hibernate"
        ? "Hibernating Windows"
        : "Putting Windows to sleep";

  return (
    <div className="mx-4 mt-2 px-4 py-2.5 rounded-lg bg-amber-500/20 border border-amber-400/50 flex items-center justify-between gap-3">
      <div className="flex items-center gap-2.5 text-[13px] font-medium text-amber-200">
        <Power className="w-4 h-4 text-amber-400 animate-pulse" />
        <span>
          All downloads & encodings finished! <strong>{label}</strong> in{" "}
          <strong>{secondsLeft}s</strong>…
        </span>
      </div>
      <button
        onClick={cancel}
        className="px-3 py-1 rounded-md bg-amber-500 text-slate-950 font-semibold text-[12px] flex items-center gap-1 cursor-pointer hover:bg-amber-400"
      >
        <X className="w-3.5 h-3.5" />
        Cancel
      </button>
    </div>
  );
}
