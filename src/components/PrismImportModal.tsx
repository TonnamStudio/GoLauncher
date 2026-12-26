import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  FolderSearch,
  FileArchive,
  CheckSquare,
  Square,
  Loader2,
  X,
  Download,
} from "lucide-react";
import type { PrismInstanceCandidate } from "../types";
import { ProfileIcon } from "./ProfileIcon";
import { useLauncherStore } from "../stores/launcherStore";

export function PrismImportModal({ onClose }: { onClose: () => void }) {
  const importFromPrismPaths = useLauncherStore((s) => s.importFromPrismPaths);
  const importModpackArchive = useLauncherStore((s) => s.importModpackArchive);
  const showToast = useLauncherStore((s) => s.showToast);

  const [candidates, setCandidates] = useState<PrismInstanceCandidate[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);

  const loadCandidates = async (customPath?: string) => {
    setLoading(true);
    try {
      const list = await invoke<PrismInstanceCandidate[]>("list_prism_instances", {
        customPath: customPath ?? null,
      });
      setCandidates(list);
      const nextSel: Record<string, boolean> = {};
      if (list.length === 1) {
        nextSel[list[0].path] = true;
      }
      setSelectedPaths(nextSel);
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadCandidates();
  }, []);

  const handleBrowsePrismFolder = async () => {
    const dir = await open({
      directory: true,
      multiple: false,
      title: "Select PrismLauncher folder or instances directory",
    });
    if (typeof dir === "string" && dir) {
      await loadCandidates(dir);
    }
  };

  const handlePickPrismZip = async () => {
    const zipFile = await open({
      multiple: false,
      filters: [{ name: "Prism / Modpack Archive (.zip, .mrpack)", extensions: ["zip", "mrpack"] }],
    });
    if (typeof zipFile === "string" && zipFile) {
      onClose();
      await importModpackArchive(zipFile);
    }
  };

  const togglePath = (path: string) => {
    setSelectedPaths((prev) => ({ ...prev, [path]: !prev[path] }));
  };

  const chosenList = Object.entries(selectedPaths)
    .filter(([, v]) => v)
    .map(([k]) => k);

  const handleImportSelected = async () => {
    if (chosenList.length === 0) return;
    setImporting(true);
    await importFromPrismPaths(chosenList);
    setImporting(false);
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-2xl rounded-2xl bg-[#101521] border border-slate-700/80 p-6 shadow-2xl flex flex-col max-h-[85vh]">
        {/* Header */}
        <div className="flex items-start justify-between gap-3 pb-4 border-b border-slate-800">
          <div>
            <h3 className="text-lg font-extrabold text-white">
              Import from Prism Launcher / MultiMC
            </h3>
            <p className="text-xs text-slate-400 mt-0.5">
              Select detected Prism Launcher instances below, browse a custom folder, or import an
              exported Prism <code className="text-slate-300">.zip</code> archive.
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Toolbar */}
        <div className="flex flex-wrap items-center justify-between gap-2 py-3">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleBrowsePrismFolder}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
            >
              <FolderSearch className="w-3.5 h-3.5 text-cyan-400" />
              Browse Prism Folder...
            </button>

            <button
              type="button"
              onClick={handlePickPrismZip}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
            >
              <FileArchive className="w-3.5 h-3.5 text-amber-400" />
              Import Prism .zip Archive...
            </button>
          </div>

          {candidates.length > 0 && (
            <button
              type="button"
              onClick={() => {
                const allSelected = chosenList.length === candidates.length;
                const next: Record<string, boolean> = {};
                if (!allSelected) {
                  candidates.forEach((c) => (next[c.path] = true));
                }
                setSelectedPaths(next);
              }}
              className="text-xs text-emerald-400 hover:text-emerald-300 font-semibold cursor-pointer"
            >
              {chosenList.length === candidates.length ? "Deselect All" : "Select All"}
            </button>
          )}
        </div>

        {/* Instance List */}
        <div className="flex-1 overflow-y-auto space-y-2 pr-1 min-h-[220px]">
          {loading ? (
            <div className="py-16 flex flex-col items-center justify-center gap-2 text-slate-400">
              <Loader2 className="w-6 h-6 animate-spin text-emerald-400" />
              <span className="text-xs">Scanning Prism Launcher instances...</span>
            </div>
          ) : candidates.length === 0 ? (
            <div className="py-14 text-center rounded-xl border border-dashed border-slate-800 bg-slate-950/50 p-6 space-y-2">
              <div className="text-sm font-bold text-slate-300">
                No Prism Launcher instances detected automatically
              </div>
              <p className="text-xs text-slate-500">
                Click "Browse Prism Folder..." to select your PrismLauncher directory or "Import
                Prism .zip Archive..." to import an exported pack.
              </p>
            </div>
          ) : (
            candidates.map((cand) => {
              const checked = Boolean(selectedPaths[cand.path]);
              return (
                <div
                  key={cand.path}
                  onClick={() => togglePath(cand.path)}
                  className={`rounded-xl p-3 border flex items-center justify-between gap-3 cursor-pointer transition ${
                    checked
                      ? "bg-emerald-950/30 border-emerald-500/60"
                      : "bg-slate-900/70 border-slate-800 hover:border-slate-700"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    {checked ? (
                      <CheckSquare className="w-4 h-4 text-emerald-400 shrink-0" />
                    ) : (
                      <Square className="w-4 h-4 text-slate-600 shrink-0" />
                    )}

                    <ProfileIcon
                      icon={cand.iconDataUrl || "builtin:grass"}
                      className="w-10 h-10"
                      textClassName="text-lg"
                    />

                    <div className="min-w-0">
                      <div className="font-bold text-sm text-white truncate">{cand.name}</div>
                      <div className="text-xs text-slate-400 flex items-center gap-2 mt-0.5">
                        <span className="uppercase font-bold text-emerald-400">{cand.loader}</span>
                        <span>•</span>
                        <span className="font-mono text-slate-200">{cand.gameVersion}</span>
                        <span>•</span>
                        <span>{cand.modCount} Mods</span>
                      </div>
                    </div>
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between pt-4 mt-3 border-t border-slate-800">
          <span className="text-xs text-slate-400">
            {chosenList.length} instance(s) selected
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={chosenList.length === 0 || importing}
              onClick={handleImportSelected}
              className="flex items-center gap-1.5 px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 cursor-pointer"
            >
              {importing ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>Importing...</span>
                </>
              ) : (
                <>
                  <Download className="w-3.5 h-3.5" />
                  <span>Import Selected ({chosenList.length})</span>
                </>
              )}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
