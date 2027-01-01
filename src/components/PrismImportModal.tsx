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
import type { ExternalInstanceCandidate, PrismInstanceCandidate } from "../types";
import { ProfileIcon } from "./ProfileIcon";
import { useLauncherStore } from "../stores/launcherStore";

type LauncherSourceTab = "prism" | "modrinth" | "curseforge" | "official";

const SOURCE_TABS: { id: LauncherSourceTab; label: string; hint: string }[] = [
  {
    id: "prism",
    label: "Prism / MultiMC",
    hint: "Auto-scans %APPDATA%\\PrismLauncher & MultiMC instances",
  },
  {
    id: "modrinth",
    label: "Modrinth App",
    hint: "Auto-scans %APPDATA%\\ModrinthApp profiles (app.db & profile folders)",
  },
  {
    id: "curseforge",
    label: "CurseForge App",
    hint: "Auto-scans %USERPROFILE%\\curseforge\\minecraft\\Instances",
  },
  {
    id: "official",
    label: "Official Launcher",
    hint: "Auto-scans %APPDATA%\\.minecraft\\launcher_profiles.json",
  },
];

interface UnifiedCandidate {
  key: string;
  name: string;
  path: string;
  gameVersion: string;
  loader: string;
  iconDataUrl?: string | null;
  modCount: number;
  hasSaves?: boolean;
}

export function PrismImportModal({ onClose }: { onClose: () => void }) {
  const importFromPrismPaths = useLauncherStore((s) => s.importFromPrismPaths);
  const importExternalInstances = useLauncherStore((s) => s.importExternalInstances);
  const importModpackArchive = useLauncherStore((s) => s.importModpackArchive);
  const showToast = useLauncherStore((s) => s.showToast);

  const [sourceTab, setSourceTab] = useState<LauncherSourceTab>("prism");
  const [customRoot, setCustomRoot] = useState<string | null>(null);
  const [candidates, setCandidates] = useState<UnifiedCandidate[]>([]);
  const [selectedKeys, setSelectedKeys] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);

  const loadCandidates = async (tab: LauncherSourceTab, overrideRoot?: string | null) => {
    setLoading(true);
    setSelectedKeys({});
    try {
      if (tab === "prism") {
        const list = await invoke<PrismInstanceCandidate[]>("list_prism_instances", {
          customPath: overrideRoot ?? null,
        });
        const mapped: UnifiedCandidate[] = list.map((c) => ({
          key: c.path,
          name: c.name,
          path: c.path,
          gameVersion: c.gameVersion,
          loader: c.loader,
          iconDataUrl: c.iconDataUrl,
          modCount: c.modCount,
        }));
        setCandidates(mapped);
        if (mapped.length === 1) setSelectedKeys({ [mapped[0].key]: true });
      } else {
        const list = await invoke<ExternalInstanceCandidate[]>(
          "list_external_launcher_instances",
          {
            source: tab,
            customRoot: overrideRoot ?? null,
          }
        );
        const mapped: UnifiedCandidate[] = list.map((c) => ({
          key: c.id,
          name: c.name,
          path: c.path,
          gameVersion: c.gameVersion,
          loader: c.loader,
          iconDataUrl: c.iconDataUrl,
          modCount: c.modCount,
          hasSaves: c.hasSaves,
        }));
        setCandidates(mapped);
        if (mapped.length === 1) setSelectedKeys({ [mapped[0].key]: true });
      }
    } catch (err) {
      showToast(String(err), "error");
      setCandidates([]);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    setCustomRoot(null);
    loadCandidates(sourceTab, null);
  }, [sourceTab]);

  const handleBrowseFolder = async () => {
    const dir = await open({
      directory: true,
      multiple: false,
      title: `Select ${SOURCE_TABS.find((t) => t.id === sourceTab)?.label} folder`,
    });
    if (typeof dir === "string" && dir) {
      setCustomRoot(dir);
      await loadCandidates(sourceTab, dir);
    }
  };

  const handlePickArchive = async () => {
    const zipFile = await open({
      multiple: false,
      filters: [{ name: "Prism / Modpack Archive (.zip, .mrpack)", extensions: ["zip", "mrpack"] }],
    });
    if (typeof zipFile === "string" && zipFile) {
      onClose();
      await importModpackArchive(zipFile);
    }
  };

  const toggleKey = (key: string) => {
    setSelectedKeys((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const chosenList = Object.entries(selectedKeys)
    .filter(([, v]) => v)
    .map(([k]) => k);

  const handleImportSelected = async () => {
    if (chosenList.length === 0) return;
    setImporting(true);
    if (sourceTab === "prism") {
      await importFromPrismPaths(chosenList);
    } else {
      await importExternalInstances(sourceTab, chosenList, customRoot);
    }
    setImporting(false);
    onClose();
  };

  const activeMeta = SOURCE_TABS.find((t) => t.id === sourceTab)!;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="w-full max-w-2xl rounded-2xl bg-[#101521] border border-slate-700/80 p-6 shadow-2xl flex flex-col max-h-[88vh]">
        {/* Header */}
        <div className="flex items-start justify-between gap-3 pb-4 border-b border-slate-800">
          <div>
            <h3 className="text-lg font-extrabold text-white">
              Import from Other Launchers
            </h3>
            <p className="text-xs text-slate-400 mt-0.5">
              Bring in existing profiles, mods, configs, resource packs, and worlds in one click.
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Source Launcher Tabs */}
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-1.5 pt-3">
          {SOURCE_TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setSourceTab(t.id)}
              className={`px-3 py-2 rounded-xl text-xs font-bold border transition cursor-pointer ${
                sourceTab === t.id
                  ? "bg-emerald-500/15 border-emerald-500/50 text-emerald-300"
                  : "bg-slate-900/70 border-slate-800 text-slate-400 hover:text-slate-200"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        {/* Toolbar */}
        <div className="flex flex-wrap items-center justify-between gap-2 py-3">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleBrowseFolder}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
            >
              <FolderSearch className="w-3.5 h-3.5 text-cyan-400" />
              Browse Folder...
            </button>

            <button
              type="button"
              onClick={handlePickArchive}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
            >
              <FileArchive className="w-3.5 h-3.5 text-amber-400" />
              Import .mrpack / .zip...
            </button>
          </div>

          {candidates.length > 0 && (
            <button
              type="button"
              onClick={() => {
                const allSelected = chosenList.length === candidates.length;
                const next: Record<string, boolean> = {};
                if (!allSelected) {
                  candidates.forEach((c) => (next[c.key] = true));
                }
                setSelectedKeys(next);
              }}
              className="text-xs text-emerald-400 hover:text-emerald-300 font-semibold cursor-pointer"
            >
              {chosenList.length === candidates.length ? "Deselect All" : "Select All"}
            </button>
          )}
        </div>

        <div className="text-[11px] text-slate-500 pb-2 truncate">
          {customRoot ? `Custom folder: ${customRoot}` : activeMeta.hint}
        </div>

        {/* Instance List */}
        <div className="flex-1 overflow-y-auto space-y-2 pr-1 min-h-[220px]">
          {loading ? (
            <div className="py-16 flex flex-col items-center justify-center gap-2 text-slate-400">
              <Loader2 className="w-6 h-6 animate-spin text-emerald-400" />
              <span className="text-xs">Scanning {activeMeta.label} instances...</span>
            </div>
          ) : candidates.length === 0 ? (
            <div className="py-14 text-center rounded-xl border border-dashed border-slate-800 bg-slate-950/50 p-6 space-y-2">
              <div className="text-sm font-bold text-slate-300">
                No {activeMeta.label} instances detected automatically
              </div>
              <p className="text-xs text-slate-500">
                Click "Browse Folder..." to select your custom {activeMeta.label} installation
                directory.
              </p>
            </div>
          ) : (
            candidates.map((cand) => {
              const checked = Boolean(selectedKeys[cand.key]);
              return (
                <div
                  key={cand.key}
                  onClick={() => toggleKey(cand.key)}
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
                      <div className="text-xs text-slate-400 flex items-center gap-2 mt-0.5 flex-wrap">
                        <span className="uppercase font-bold text-emerald-400">{cand.loader}</span>
                        <span>•</span>
                        <span className="font-mono text-slate-200">{cand.gameVersion}</span>
                        <span>•</span>
                        <span>{cand.modCount} Mods</span>
                        {cand.hasSaves && (
                          <>
                            <span>•</span>
                            <span className="text-cyan-300">Has Worlds</span>
                          </>
                        )}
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
