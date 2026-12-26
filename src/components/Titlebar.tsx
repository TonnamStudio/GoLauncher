import { getCurrentWindow } from "@tauri-apps/api/window";
import { ArrowDownCircle, Minus, Square, X } from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";

export function Titlebar() {
  const appWin = getCurrentWindow();
  const launcherVersion = useLauncherStore((s) => s.launcherVersion);
  const launcherUpdate = useLauncherStore((s) => s.launcherUpdate);
  const openUpdateModal = useLauncherStore((s) => s.openUpdateModal);

  return (
    <header
      data-tauri-drag-region
      className="h-9 shrink-0 bg-[#0a0d13] border-b border-slate-800/80 flex items-center justify-between px-3.5 select-none z-40"
    >
      <div data-tauri-drag-region className="flex items-center gap-2">
        <img
          src="/golauncher-icon.png"
          alt="GoLauncher"
          draggable={false}
          className="w-5 h-5 rounded-md object-contain pointer-events-none"
        />
        <span data-tauri-drag-region className="font-extrabold tracking-tight text-slate-100 text-xs">
          GoLauncher
        </span>
        <span
          data-tauri-drag-region
          className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 leading-none"
        >
          v{launcherVersion}
        </span>
      </div>

      <div className="flex items-center gap-1.5">
        {launcherUpdate?.hasUpdate && (
          <button
            onClick={openUpdateModal}
            className="flex items-center gap-1.5 px-2.5 py-1 mr-1 rounded-full bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-[11px] font-extrabold shadow-md shadow-emerald-500/20 transition cursor-pointer"
            title={`Click to update GoLauncher to v${launcherUpdate.latestVersion}`}
          >
            <ArrowDownCircle className="w-3.5 h-3.5" />
            <span>Update to v{launcherUpdate.latestVersion}</span>
          </button>
        )}

        <button
          onClick={() => appWin.minimize()}
          className="p-1.5 rounded text-slate-400 hover:text-slate-100 hover:bg-slate-800 transition cursor-pointer"
          aria-label="Minimize"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => appWin.toggleMaximize()}
          className="p-1.5 rounded text-slate-400 hover:text-slate-100 hover:bg-slate-800 transition cursor-pointer"
          aria-label="Maximize"
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          onClick={() => appWin.close()}
          className="p-1.5 rounded text-slate-400 hover:text-white hover:bg-rose-500/80 transition cursor-pointer"
          aria-label="Close"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
