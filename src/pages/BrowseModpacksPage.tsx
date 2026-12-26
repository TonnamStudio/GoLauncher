import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Search, Download, FileArchive, Loader2, Sparkles, Import } from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import { ModpackVersionModal } from "../components/ModpackVersionModal";
import { PrismImportModal } from "../components/PrismImportModal";
import type { ModLoaderType, UnifiedSearchItem } from "../types";

function formatDownloads(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

export function BrowseModpacksPage() {
  const modpackQuery = useLauncherStore((s) => s.modpackQuery);
  const modpackLoaderFilter = useLauncherStore((s) => s.modpackLoaderFilter);
  const modpackVersionFilter = useLauncherStore((s) => s.modpackVersionFilter);
  const modpackResults = useLauncherStore((s) => s.modpackResults);
  const modpackLoading = useLauncherStore((s) => s.modpackLoading);
  const installingIds = useLauncherStore((s) => s.installingIds);
  const mcVersions = useLauncherStore((s) => s.mcVersions);
  const setModpackFilter = useLauncherStore((s) => s.setModpackFilter);
  const searchModpacks = useLauncherStore((s) => s.searchModpacks);
  const importModpackArchive = useLauncherStore((s) => s.importModpackArchive);

  const [versionModalItem, setVersionModalItem] = useState<UnifiedSearchItem | null>(null);
  const [showPrismModal, setShowPrismModal] = useState(false);

  useEffect(() => {
    searchModpacks();
  }, [modpackLoaderFilter, modpackVersionFilter]);

  const handleImportFile = async () => {
    const picked = await open({
      multiple: false,
      filters: [{ name: "Modpack / Prism (.mrpack, .zip)", extensions: ["mrpack", "zip"] }],
    });
    if (typeof picked === "string" && picked) {
      await importModpackArchive(picked);
    }
  };

  return (
    <div className="h-full flex flex-col">
      <div className="shrink-0 border-b border-slate-800/90 bg-[#0d1119] px-6 py-4 space-y-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-extrabold text-white">Browse Modpacks</h1>
            <p className="text-xs text-slate-400">
              Discover modpacks across Modrinth and CurseForge, pick any version, and install as a new Installation
            </p>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={() => setShowPrismModal(true)}
              className="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-cyan-300 border border-slate-700 text-xs font-semibold cursor-pointer"
            >
              <Import className="w-4 h-4" />
              Import from Prism
            </button>

            <button
              onClick={handleImportFile}
              className="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
            >
              <FileArchive className="w-4 h-4 text-amber-400" />
              Import Local .mrpack / .zip
            </button>
          </div>
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            searchModpacks();
          }}
          className="flex flex-wrap items-center gap-2.5"
        >
          <div className="relative flex-1 min-w-[240px]">
            <Search className="w-4 h-4 text-slate-400 absolute left-3.5 top-1/2 -translate-y-1/2" />
            <input
              value={modpackQuery}
              onChange={(e) => setModpackFilter({ modpackQuery: e.target.value })}
              placeholder="Search modpacks (e.g. Cobblemon, Better MC, RLCraft, Fabulously Optimized)..."
              className="w-full bg-[#121723] border border-slate-800 rounded-xl pl-10 pr-4 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
            />
          </div>

          <select
            value={modpackVersionFilter}
            onChange={(e) => setModpackFilter({ modpackVersionFilter: e.target.value })}
            className="bg-[#121723] border border-slate-800 rounded-xl px-3 py-2 text-xs text-slate-200"
          >
            <option value="">All Versions</option>
            {mcVersions.slice(0, 35).map((v) => (
              <option key={v.id} value={v.id}>
                {v.id}
              </option>
            ))}
          </select>

          <select
            value={modpackLoaderFilter}
            onChange={(e) =>
              setModpackFilter({
                modpackLoaderFilter: e.target.value as "all" | ModLoaderType,
              })
            }
            className="bg-[#121723] border border-slate-800 rounded-xl px-3 py-2 text-xs text-slate-200"
          >
            <option value="all">All Loaders</option>
            <option value="fabric">Fabric</option>
            <option value="forge">Forge</option>
            <option value="neoforge">NeoForge</option>
            <option value="quilt">Quilt</option>
          </select>

          <button
            type="submit"
            className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
          >
            Search
          </button>
        </form>
      </div>

      <div className="flex-1 overflow-y-auto p-6">
        {modpackLoading ? (
          <div className="py-20 flex flex-col items-center justify-center gap-3 text-slate-400">
            <Loader2 className="w-8 h-8 animate-spin text-emerald-400" />
            <span className="text-xs">Fetching modpacks across Modrinth & CurseForge...</span>
          </div>
        ) : (
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3.5">
            {modpackResults.map((item) => {
              const busy = Boolean(installingIds[item.unifiedId]);
              return (
                <div
                  key={item.unifiedId}
                  className="rounded-xl border border-slate-800 bg-[#101521] hover:border-slate-700 p-4 flex items-center justify-between gap-4 transition"
                >
                  <div className="flex items-center gap-3.5 min-w-0">
                    {item.iconUrl ? (
                      <img
                        src={item.iconUrl}
                        alt={item.title}
                        className="w-14 h-14 rounded-xl object-cover bg-slate-900 border border-slate-800 shrink-0"
                      />
                    ) : (
                      <div className="w-14 h-14 rounded-xl bg-slate-900 border border-slate-800 flex items-center justify-center font-bold text-emerald-400 text-xl shrink-0">
                        M
                      </div>
                    )}

                    <div className="min-w-0 space-y-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <h3 className="font-bold text-sm text-white truncate">{item.title}</h3>
                        <span className="text-[11px] text-slate-400">by {item.author}</span>
                      </div>
                      <p className="text-xs text-slate-400 line-clamp-2">{item.description}</p>
                      <div className="flex items-center gap-1.5 flex-wrap pt-0.5">
                        {item.sources.map((s) => (
                          <span
                            key={`${s.source}:${s.projectId}`}
                            className={`text-[10px] font-bold px-2 py-0.5 rounded ${
                              s.source === "modrinth"
                                ? "bg-emerald-500/15 text-emerald-300"
                                : "bg-orange-500/15 text-orange-300"
                            }`}
                          >
                            {s.source}
                          </span>
                        ))}
                        {item.sources.length > 1 && (
                          <span className="inline-flex items-center gap-1 text-[10px] font-semibold px-2 py-0.5 rounded bg-cyan-500/15 text-cyan-300">
                            <Sparkles className="w-2.5 h-2.5" /> Unified
                          </span>
                        )}
                        <span className="text-[11px] text-slate-500">
                          • ⬇ {formatDownloads(item.totalDownloads)}
                        </span>
                      </div>
                    </div>
                  </div>

                  <button
                    disabled={busy}
                    onClick={() => setVersionModalItem(item)}
                    className="shrink-0 flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-bold text-xs cursor-pointer"
                  >
                    {busy ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        <span>Installing...</span>
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" />
                        <span>Select Version</span>
                      </>
                    )}
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {versionModalItem && (
        <ModpackVersionModal
          item={versionModalItem}
          initialMcVersion={modpackVersionFilter || undefined}
          initialLoader={modpackLoaderFilter}
          onClose={() => setVersionModalItem(null)}
        />
      )}

      {showPrismModal && <PrismImportModal onClose={() => setShowPrismModal(false)} />}
    </div>
  );
}
