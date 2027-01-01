import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  AlertTriangle,
  Search,
  Trash2,
  Copy,
  Wrench,
  Share2,
  Loader2,
  ExternalLink,
  ShieldOff,
  Check,
} from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import type { MclogsUploadResult } from "../types";

export function ConsolePage() {
  const logs = useLauncherStore((s) => s.logs);
  const lastCrash = useLauncherStore((s) => s.lastCrash);
  const clearCrash = useLauncherStore((s) => s.clearCrash);
  const clearLogs = useLauncherStore((s) => s.clearLogs);
  const openInstallation = useLauncherStore((s) => s.openInstallation);
  const setAddFilter = useLauncherStore((s) => s.setAddFilter);
  const searchForInstallation = useLauncherStore((s) => s.searchForInstallation);
  const disableCulpritModAndRelaunch = useLauncherStore(
    (s) => s.disableCulpritModAndRelaunch
  );
  const showToast = useLauncherStore((s) => s.showToast);

  const [levelFilter, setLevelFilter] = useState<"ALL" | "WARN" | "ERROR">("ALL");
  const [uploadingLog, setUploadingLog] = useState(false);
  const [uploadedLog, setUploadedLog] = useState<MclogsUploadResult | null>(null);
  const [disablingCulprit, setDisablingCulprit] = useState(false);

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

  const buildLogText = () => {
    if (logs.length > 0) {
      return logs.map((l) => `[${l.timestamp}] [${l.level}] ${l.line}`).join("\n");
    }
    if (lastCrash) {
      return `${lastCrash.summary}\n\n${lastCrash.detail}`;
    }
    return "";
  };

  const handleCopyLogs = async () => {
    const text = buildLogText();
    if (!text) return;
    await navigator.clipboard.writeText(text);
    showToast("Logs copied to clipboard", "success");
  };

  const handleShareMclogs = async () => {
    const text = buildLogText();
    if (!text.trim()) return;
    setUploadingLog(true);
    try {
      const res = await invoke<MclogsUploadResult>("upload_log_to_mclogs", {
        content: text,
      });
      setUploadedLog(res);
      await navigator.clipboard.writeText(res.url).catch(() => {});
      showToast(`Uploaded to mclo.gs — link copied (${res.url})`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setUploadingLog(false);
    }
  };

  const handleDisableCulprit = async () => {
    if (!lastCrash?.culpritModHint) return;
    setDisablingCulprit(true);
    try {
      await disableCulpritModAndRelaunch(lastCrash.profileId, lastCrash.culpritModHint);
    } finally {
      setDisablingCulprit(false);
    }
  };

  return (
    <div className="h-full flex flex-col p-6 gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-extrabold text-white">
            Console & Smart Crash Analyzer
          </h1>
          <p className="text-xs text-slate-400">
            Real-time game log stream with automatic crash diagnosis, 1-click mclo.gs sharing, and culprit mod disabler
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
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
            onClick={handleShareMclogs}
            disabled={uploadingLog || (logs.length === 0 && !lastCrash)}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-cyan-500/15 hover:bg-cyan-500/25 border border-cyan-500/40 text-cyan-300 text-xs font-bold disabled:opacity-40 cursor-pointer transition"
            title="Upload sanitized logs to mclo.gs (tokens & usernames redacted automatically)"
          >
            {uploadingLog ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Share2 className="w-3.5 h-3.5" />
            )}
            <span>Share mclo.gs</span>
          </button>

          <button
            onClick={handleCopyLogs}
            disabled={logs.length === 0 && !lastCrash}
            className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 disabled:opacity-40 cursor-pointer"
            title="Copy logs"
          >
            <Copy className="w-4 h-4" />
          </button>

          <button
            onClick={() => {
              clearLogs();
              setUploadedLog(null);
            }}
            className="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 cursor-pointer"
            title="Clear console"
          >
            <Trash2 className="w-4 h-4" />
          </button>
        </div>
      </div>

      {uploadedLog && (
        <div className="rounded-xl border border-cyan-500/35 bg-cyan-950/25 px-4 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
          <div className="flex items-center gap-2 text-cyan-200 min-w-0">
            <Check className="w-4 h-4 text-emerald-400 shrink-0" />
            <span>Sanitized log shared (access tokens & local paths redacted):</span>
            <code className="font-mono font-bold text-white truncate">{uploadedLog.url}</code>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={async () => {
                await navigator.clipboard.writeText(uploadedLog.url);
                showToast("Link copied!", "success");
              }}
              className="px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-slate-200 font-semibold cursor-pointer"
            >
              Copy URL
            </button>
            <button
              onClick={() => openUrl(uploadedLog.url)}
              className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-bold cursor-pointer"
            >
              <ExternalLink className="w-3 h-3" />
              Open
            </button>
          </div>
        </div>
      )}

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

            {lastCrash.culpritModHint && (
              <button
                disabled={disablingCulprit}
                onClick={handleDisableCulprit}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-amber-500 hover:bg-amber-400 disabled:opacity-50 text-slate-950 font-extrabold text-xs cursor-pointer transition"
              >
                {disablingCulprit ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <ShieldOff className="w-3.5 h-3.5" />
                )}
                Disable "{lastCrash.culpritModHint}" & Relaunch
              </button>
            )}

            <button
              disabled={uploadingLog}
              onClick={handleShareMclogs}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-cyan-300 font-bold text-xs cursor-pointer transition"
            >
              {uploadingLog ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Share2 className="w-3.5 h-3.5" />
              )}
              Upload Crash to mclo.gs
            </button>

            {lastCrash.suggestedAction && !lastCrash.suggestedModQuery && !lastCrash.culpritModHint && (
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
