import { useState } from "react";
import { AlertTriangle, Search, Trash2, Copy, Wrench } from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";

export function ConsolePage() {
  const logs = useLauncherStore((s) => s.logs);
  const lastCrash = useLauncherStore((s) => s.lastCrash);
  const clearCrash = useLauncherStore((s) => s.clearCrash);
  const clearLogs = useLauncherStore((s) => s.clearLogs);
  const openInstallation = useLauncherStore((s) => s.openInstallation);
  const setAddFilter = useLauncherStore((s) => s.setAddFilter);
  const searchForInstallation = useLauncherStore((s) => s.searchForInstallation);
  const showToast = useLauncherStore((s) => s.showToast);

  const [levelFilter, setLevelFilter] = useState<"ALL" | "WARN" | "ERROR">("ALL");

  const visibleLogs = logs.filter((l) => {
    if (levelFilter === "ERROR") return l.level === "ERROR";
    if (levelFilter === "WARN") return l.level === "WARN" || l.level === "ERROR";
    return true;
  });

  const handleQuickFixMissingMod = async (profileId: string, query: string) => {
    setAddFilter({ addContentType: "mod", addSourceFilter: "all", addQuery: query });
    await openInstallation(profileId, "add-content");
    await searchForInstallation(query);
  };

  const handleCopyLogs = async () => {
    const text = logs.map((l) => `[${l.timestamp}] [${l.level}] ${l.line}`).join("\n");
    await navigator.clipboard.writeText(text);
    showToast("Logs copied to clipboard", "success");
  };

  return (
    <div className="h-full flex flex-col p-6 gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-extrabold text-white">
            Console & Smart Crash Analyzer
          </h1>
          <p className="text-xs text-slate-400">
            Real-time game log stream with automatic crash diagnosis and one-click missing dependency lookup
          </p>
        </div>

        <div className="flex items-center gap-2">
          {(["ALL", "WARN", "ERROR"] as const).map((lv) => (
            <button
              key={lv}
              onClick={() => setLevelFilter(lv)}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition ${
                levelFilter === lv
                  ? "bg-emerald-500 text-slate-950"
                  : "bg-slate-900 text-slate-400 border border-slate-800 hover:text-slate-200"
              }`}
            >
              {lv === "ALL" ? "All" : lv}
            </button>
          ))}

          <button
            onClick={handleCopyLogs}
            disabled={logs.length === 0}
            className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 disabled:opacity-40 cursor-pointer"
            title="Copy logs"
          >
            <Copy className="w-4 h-4" />
          </button>

          <button
            onClick={clearLogs}
            className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 cursor-pointer"
            title="Clear console"
          >
            <Trash2 className="w-4 h-4" />
          </button>
        </div>
      </div>

      {lastCrash && (
        <div className="rounded-2xl border border-rose-500/40 bg-rose-950/25 p-4 space-y-2.5">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-center gap-2.5 text-rose-300 font-bold text-sm">
              <AlertTriangle className="w-5 h-5 text-rose-400 shrink-0" />
              <span>Crash Diagnosis: {lastCrash.summary}</span>
            </div>
            <button
              onClick={clearCrash}
              className="text-xs text-slate-400 hover:text-white cursor-pointer"
            >
              Dismiss
            </button>
          </div>

          <pre className="text-xs text-slate-300 whitespace-pre-wrap bg-slate-950/70 rounded-xl p-3 border border-rose-500/20 font-mono max-h-36 overflow-y-auto">
            {lastCrash.detail}
          </pre>

          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            {lastCrash.suggestedModQuery && (
              <button
                onClick={() =>
                  handleQuickFixMissingMod(lastCrash.profileId, lastCrash.suggestedModQuery!)
                }
                className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer transition"
              >
                <Search className="w-3.5 h-3.5" />
                Search & Install "{lastCrash.suggestedModQuery}" Now
              </button>
            )}
            {lastCrash.suggestedAction && !lastCrash.suggestedModQuery && (
              <span className="inline-flex items-center gap-1.5 text-xs text-amber-300">
                <Wrench className="w-3.5 h-3.5" />
                Suggestion: {lastCrash.suggestedAction}
              </span>
            )}
          </div>
        </div>
      )}

      <div className="flex-1 min-h-[340px] rounded-2xl bg-[#07090e] border border-slate-800/90 p-4 font-mono text-xs overflow-y-auto space-y-1">
        {visibleLogs.length === 0 ? (
          <div className="h-full flex items-center justify-center text-slate-600">
            Waiting for game output. Click Play on any Installation to view live logs...
          </div>
        ) : (
          visibleLogs.map((entry, idx) => (
            <div
              key={idx}
              className={`leading-relaxed break-all ${
                entry.level === "ERROR"
                  ? "text-rose-400"
                  : entry.level === "WARN"
                  ? "text-amber-300"
                  : "text-slate-300"
              }`}
            >
              <span className="text-slate-600 mr-2">[{entry.timestamp}]</span>
              {entry.line}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
