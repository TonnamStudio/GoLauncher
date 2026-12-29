import { useState } from "react";
import { AlertTriangle, Play, Search, ShieldAlert, Slash, X } from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";

export function ModConflictModal() {
  const preflightModal = useLauncherStore((s) => s.preflightModal);
  const dismissPreflightModal = useLauncherStore((s) => s.dismissPreflightModal);
  const launchInstallation = useLauncherStore((s) => s.launchInstallation);
  const openInstallation = useLauncherStore((s) => s.openInstallation);
  const searchForInstallation = useLauncherStore((s) => s.searchForInstallation);
  const toggleInstalledItem = useLauncherStore((s) => s.toggleInstalledItem);
  const runModPreflightScan = useLauncherStore((s) => s.runModPreflightScan);

  const [busyId, setBusyId] = useState<string | null>(null);

  if (!preflightModal) return null;

  const { profileId, quickPlay, report } = preflightModal;

  const handleDisableMod = async (itemId: string) => {
    setBusyId(itemId);
    try {
      await openInstallation(profileId, "mods");
      await toggleInstalledItem(itemId, false);
      const updated = await runModPreflightScan(profileId, true);
      if (updated && updated.issues.length === 0) {
        dismissPreflightModal();
      }
    } finally {
      setBusyId(null);
    }
  };

  const handleSearchDep = async (query: string) => {
    dismissPreflightModal();
    await openInstallation(profileId, "add-content");
    await searchForInstallation(query);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-4 select-none">
      <div className="w-full max-w-2xl rounded-2xl bg-[#0e1420] border border-rose-500/45 shadow-2xl p-6 space-y-5 max-h-[85vh] flex flex-col">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="w-11 h-11 rounded-2xl bg-rose-500/15 border border-rose-500/40 flex items-center justify-center shrink-0">
              <ShieldAlert className="w-6 h-6 text-rose-400" />
            </div>
            <div>
              <h3 className="text-base font-extrabold text-white">
                Pre-Launch Mod Check Found {report.issues.length} Issue(s)
              </h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Scanned {report.scannedJars} mod JAR(s) before starting Minecraft ({report.errorCount} error(s), {report.warningCount} warning(s)). Fix below to prevent a crash!
              </p>
            </div>
          </div>

          <button
            onClick={dismissPreflightModal}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto space-y-2.5 pr-1">
          {report.issues.map((issue, idx) => {
            const isError = issue.severity === "error";
            return (
              <div
                key={`${issue.modId}-${issue.targetModId}-${idx}`}
                className={`rounded-xl border p-3.5 space-y-2 ${
                  isError
                    ? "bg-rose-950/30 border-rose-500/40"
                    : "bg-amber-950/25 border-amber-500/35"
                }`}
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span
                        className={`text-[10px] font-extrabold uppercase px-2 py-0.5 rounded ${
                          issue.kind === "conflict"
                            ? "bg-rose-500/25 text-rose-300"
                            : issue.kind === "missing_dependency"
                            ? "bg-amber-500/25 text-amber-300"
                            : "bg-cyan-500/20 text-cyan-300"
                        }`}
                      >
                        {issue.kind === "conflict"
                          ? "Mod Conflict"
                          : issue.kind === "missing_dependency"
                          ? "Missing Dependency"
                          : "Loader Mismatch"}
                      </span>
                      <span className="text-xs font-bold text-white">{issue.modName}</span>
                      <span className="text-[10px] font-mono text-slate-500 truncate max-w-[200px]">
                        ({issue.fileName})
                      </span>
                    </div>
                    <p className="text-xs text-slate-200 mt-1">{issue.detail}</p>
                  </div>
                </div>

                <div className="flex items-center gap-2 flex-wrap">
                  {issue.suggestedQuery && (
                    <button
                      type="button"
                      onClick={() => handleSearchDep(issue.suggestedQuery!)}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-extrabold text-[11px] cursor-pointer"
                    >
                      <Search className="w-3 h-3" />
                      <span>Install "{issue.suggestedQuery}"</span>
                    </button>
                  )}

                  {issue.installedItemId && (
                    <button
                      type="button"
                      disabled={busyId === issue.installedItemId}
                      onClick={() => handleDisableMod(issue.installedItemId!)}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500/20 hover:bg-rose-500 text-rose-200 hover:text-white border border-rose-500/40 font-bold text-[11px] cursor-pointer transition"
                    >
                      <Slash className="w-3 h-3" />
                      <span>
                        {busyId === issue.installedItemId
                          ? "Disabling..."
                          : `Disable ${issue.modName}`}
                      </span>
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>

        <div className="flex items-center justify-between gap-3 pt-2 border-t border-slate-800">
          <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
            <AlertTriangle className="w-3.5 h-3.5 text-amber-400 shrink-0" />
            <span>You can still launch if you use custom dependency overrides.</span>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={dismissPreflightModal}
              className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 text-xs font-bold cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => {
                dismissPreflightModal();
                launchInstallation(profileId, quickPlay, true);
              }}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 font-extrabold text-xs cursor-pointer"
            >
              <Play className="w-3.5 h-3.5 fill-current" />
              <span>Launch Anyway</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
