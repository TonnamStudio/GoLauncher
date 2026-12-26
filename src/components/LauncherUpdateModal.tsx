import { ArrowRight, Download, ExternalLink, Loader2, Sparkles, X } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useLauncherStore } from "../stores/launcherStore";

export function LauncherUpdateModal() {
  const updateModalOpen = useLauncherStore((s) => s.updateModalOpen);
  const closeUpdateModal = useLauncherStore((s) => s.closeUpdateModal);
  const launcherUpdate = useLauncherStore((s) => s.launcherUpdate);
  const launcherVersion = useLauncherStore((s) => s.launcherVersion);
  const installingLauncherUpdate = useLauncherStore((s) => s.installingLauncherUpdate);
  const installLauncherUpdate = useLauncherStore((s) => s.installLauncherUpdate);
  const activeDownload = useLauncherStore((s) => s.activeDownload);

  if (!updateModalOpen || !launcherUpdate || !launcherUpdate.hasUpdate) {
    return null;
  }

  const isSelfUpdateTask = activeDownload?.taskId === "launcher-self-update";
  const pct = isSelfUpdateTask ? Math.min(100, Math.max(4, activeDownload.percent)) : 12;
  const speed = isSelfUpdateTask ? activeDownload.speedMbps : 0;

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-4 select-none">
      <div className="w-full max-w-md rounded-2xl bg-[#0e1420] border border-emerald-500/40 shadow-2xl shadow-emerald-950/60 p-6 space-y-5 relative overflow-hidden">
        <div className="absolute -top-24 -right-24 w-56 h-56 rounded-full bg-emerald-500/15 blur-3xl pointer-events-none" />

        {/* Header */}
        <div className="flex items-start justify-between gap-3 relative">
          <div className="flex items-center gap-3.5">
            <img
              src="/golauncher-icon.png"
              alt="GoLauncher"
              draggable={false}
              className="w-13 h-13 rounded-2xl object-contain shadow-xl shadow-emerald-500/20 shrink-0"
            />
            <div>
              <div className="inline-flex items-center gap-1 text-[10px] font-bold uppercase tracking-wider text-emerald-400">
                <Sparkles className="w-3 h-3" />
                <span>New Update Ready</span>
              </div>
              <h3 className="text-base font-extrabold text-white mt-0.5">
                {launcherUpdate.releaseTitle || `GoLauncher ${launcherUpdate.latestVersion}`}
              </h3>
              <div className="flex items-center gap-1.5 text-xs font-mono mt-1">
                <span className="px-2 py-0.5 rounded bg-slate-800 text-slate-400">
                  v{launcherVersion}
                </span>
                <ArrowRight className="w-3.5 h-3.5 text-emerald-400" />
                <span className="px-2 py-0.5 rounded bg-emerald-500/20 text-emerald-300 font-bold border border-emerald-500/35">
                  v{launcherUpdate.latestVersion}
                </span>
              </div>
            </div>
          </div>

          {!installingLauncherUpdate && (
            <button
              onClick={closeUpdateModal}
              className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 transition cursor-pointer"
              title="Close"
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>

        {/* Release Notes */}
        {launcherUpdate.releaseNotes && (
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[11px] text-slate-400">
              <span className="font-bold uppercase tracking-wider text-slate-400">
                What's New
              </span>
              {launcherUpdate.publishedAt && <span>{launcherUpdate.publishedAt}</span>}
            </div>
            <pre className="text-xs text-slate-200 whitespace-pre-wrap font-sans bg-slate-950/90 border border-slate-800 rounded-xl p-3.5 max-h-44 overflow-y-auto leading-relaxed">
              {launcherUpdate.releaseNotes}
            </pre>
          </div>
        )}

        {/* Live Self-Update Download Progress */}
        {installingLauncherUpdate && (
          <div className="rounded-xl bg-slate-950/90 border border-emerald-500/30 p-3.5 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="text-emerald-300 font-semibold flex items-center gap-2">
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
                <span>Downloading & preparing auto-restart...</span>
              </span>
              <span className="font-mono font-bold text-emerald-400">{Math.round(pct)}%</span>
            </div>
            <div className="w-full h-2 bg-slate-900 rounded-full overflow-hidden">
              <div
                className="h-full bg-gradient-to-r from-emerald-500 to-cyan-400 transition-all duration-200"
                style={{ width: `${pct}%` }}
              />
            </div>
            {speed > 0.05 && (
              <div className="text-[11px] font-mono text-cyan-300 text-right">
                {speed.toFixed(1)} MB/s
              </div>
            )}
          </div>
        )}

        {/* Action Buttons */}
        <div className="flex items-center justify-end gap-2.5 pt-1">
          {!installingLauncherUpdate && (
            <button
              type="button"
              onClick={closeUpdateModal}
              className="px-4 py-2.5 rounded-xl bg-slate-800/90 hover:bg-slate-700 text-slate-300 text-xs font-semibold cursor-pointer transition"
            >
              Later
            </button>
          )}

          {launcherUpdate.downloadUrl ? (
            <button
              type="button"
              disabled={installingLauncherUpdate}
              onClick={installLauncherUpdate}
              className="flex-1 flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-60 text-slate-950 font-extrabold text-xs shadow-lg shadow-emerald-500/25 cursor-pointer transition"
            >
              {installingLauncherUpdate ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  <span>Updating GoLauncher...</span>
                </>
              ) : (
                <>
                  <Download className="w-4 h-4" />
                  <span>Update & Restart Now (v{launcherUpdate.latestVersion})</span>
                </>
              )}
            </button>
          ) : (
            <button
              type="button"
              onClick={() => openUrl(launcherUpdate.htmlUrl)}
              className="flex-1 flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-extrabold text-xs cursor-pointer transition"
            >
              <ExternalLink className="w-4 h-4" />
              <span>Download from GitHub</span>
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
