import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, Loader2, X, Calendar, Layers, Tag } from "lucide-react";
import type { ModpackVersionEntry, UnifiedSearchItem } from "../types";
import { ProfileIcon } from "./ProfileIcon";
import { useLauncherStore } from "../stores/launcherStore";

const CHANNEL_STYLE: Record<string, string> = {
  release: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  beta: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  alpha: "bg-rose-500/15 text-rose-300 border-rose-500/30",
};

export function ModpackVersionModal({
  item,
  initialMcVersion,
  initialLoader,
  onClose,
}: {
  item: UnifiedSearchItem;
  initialMcVersion?: string;
  initialLoader?: string;
  onClose: () => void;
}) {
  const installModpackSpecificVersion = useLauncherStore(
    (s) => s.installModpackSpecificVersion
  );
  const showToast = useLauncherStore((s) => s.showToast);

  const [activeSource, setActiveSource] = useState<string>(
    item.sources[0]?.source ?? "modrinth"
  );
  const [versions, setVersions] = useState<ModpackVersionEntry[]>([]);
  const [loading, setLoading] = useState(true);

  const [mcFilter, setMcFilter] = useState<string>(initialMcVersion || "all");
  const [loaderFilter, setLoaderFilter] = useState<string>(
    initialLoader && initialLoader !== "all" ? initialLoader : "all"
  );
  const [channelFilter, setChannelFilter] = useState<"all" | "release" | "beta" | "alpha">("all");
  const [selectedVersionId, setSelectedVersionId] = useState<string | null>(null);
  const [customName, setCustomName] = useState<string>(item.title);

  useEffect(() => {
    const srcMatch =
      item.sources.find((s) => s.source === activeSource) ?? item.sources[0];
    if (!srcMatch) return;

    let cancelled = false;
    setLoading(true);
    invoke<ModpackVersionEntry[]>("get_modpack_versions", {
      source: srcMatch.source,
      projectId: srcMatch.projectId,
    })
      .then((list) => {
        if (cancelled) return;
        setVersions(list);
        // Check if initialMcVersion exists in this modpack's versions; if not, reset to "all"
        if (
          initialMcVersion &&
          !list.some((v) => v.gameVersions.includes(initialMcVersion))
        ) {
          setMcFilter("all");
        }
        setLoading(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setVersions([]);
        setLoading(false);
        showToast(String(err), "error");
      });

    return () => {
      cancelled = true;
    };
  }, [activeSource, item]);

  // Distinct Minecraft versions available across this modpack
  const availableMcVersions = useMemo(() => {
    const set = new Set<string>();
    versions.forEach((v) => v.gameVersions.forEach((gv) => set.add(gv)));
    return Array.from(set);
  }, [versions]);

  // Distinct loaders available across this modpack
  const availableLoaders = useMemo(() => {
    const set = new Set<string>();
    versions.forEach((v) => v.loaders.forEach((ld) => set.add(ld.toLowerCase())));
    return Array.from(set);
  }, [versions]);

  const filteredVersions = useMemo(() => {
    return versions.filter((v) => {
      if (mcFilter !== "all" && !v.gameVersions.includes(mcFilter)) return false;
      if (
        loaderFilter !== "all" &&
        v.loaders.length > 0 &&
        !v.loaders.some((l) => l.toLowerCase() === loaderFilter)
      ) {
        return false;
      }
      if (channelFilter !== "all" && v.releaseType !== channelFilter) return false;
      return true;
    });
  }, [versions, mcFilter, loaderFilter, channelFilter]);

  useEffect(() => {
    if (
      filteredVersions.length > 0 &&
      !filteredVersions.some((v) => v.versionId === selectedVersionId)
    ) {
      setSelectedVersionId(filteredVersions[0].versionId);
    }
  }, [filteredVersions, selectedVersionId]);

  const selectedVersion = filteredVersions.find(
    (v) => v.versionId === selectedVersionId
  );

  const handleConfirmInstall = async (ver: ModpackVersionEntry) => {
    onClose();
    await installModpackSpecificVersion(item, ver, customName);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 select-none">
      <div className="w-full max-w-2xl rounded-2xl bg-[#101521] border border-slate-700/80 p-6 shadow-2xl flex flex-col max-h-[86vh]">
        {/* Header */}
        <div className="flex items-start justify-between gap-3 pb-4 border-b border-slate-800">
          <div className="flex items-center gap-3.5 min-w-0">
            <ProfileIcon
              icon={item.iconUrl || "builtin:modpack"}
              className="w-13 h-13"
            />
            <div className="min-w-0">
              <div className="text-[10px] font-bold uppercase tracking-wider text-emerald-400">
                Select Modpack Version
              </div>
              <h3 className="text-lg font-extrabold text-white truncate">
                {item.title}
              </h3>
              <p className="text-xs text-slate-400 truncate">
                by {item.author} • Choose the exact Modpack & Minecraft version to install
              </p>
            </div>
          </div>

          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Source Switcher + Filters */}
        <div className="flex flex-wrap items-center justify-between gap-2.5 py-3 border-b border-slate-800/80">
          <div className="flex items-center gap-2 flex-wrap">
            {item.sources.length > 1 && (
              <div className="flex items-center bg-slate-950 border border-slate-800 rounded-xl p-0.5">
                {item.sources.map((src) => (
                  <button
                    key={src.source}
                    type="button"
                    onClick={() => setActiveSource(src.source)}
                    className={`px-3 py-1 rounded-lg text-xs font-bold capitalize cursor-pointer transition ${
                      activeSource === src.source
                        ? "bg-emerald-500 text-slate-950"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {src.source}
                  </button>
                ))}
              </div>
            )}

            <select
              value={mcFilter}
              onChange={(e) => setMcFilter(e.target.value)}
              className="bg-slate-950 border border-slate-800 rounded-xl px-3 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-emerald-500"
            >
              <option value="all">All Minecraft Versions</option>
              {availableMcVersions.map((gv) => (
                <option key={gv} value={gv}>
                  Minecraft {gv}
                </option>
              ))}
            </select>

            {availableLoaders.length > 1 && (
              <select
                value={loaderFilter}
                onChange={(e) => setLoaderFilter(e.target.value)}
                className="bg-slate-950 border border-slate-800 rounded-xl px-3 py-1.5 text-xs text-slate-200 uppercase focus:outline-none focus:border-emerald-500"
              >
                <option value="all">All Loaders</option>
                {availableLoaders.map((ld) => (
                  <option key={ld} value={ld}>
                    {ld.toUpperCase()}
                  </option>
                ))}
              </select>
            )}
          </div>

          <div className="flex items-center gap-1">
            {(["all", "release", "beta", "alpha"] as const).map((ch) => (
              <button
                key={ch}
                type="button"
                onClick={() => setChannelFilter(ch)}
                className={`px-2.5 py-1 rounded-lg text-[11px] font-bold uppercase cursor-pointer transition ${
                  channelFilter === ch
                    ? "bg-slate-800 text-emerald-300 border border-emerald-500/40"
                    : "text-slate-500 hover:text-slate-300 border border-transparent"
                }`}
              >
                {ch}
              </button>
            ))}
          </div>
        </div>

        {/* Version List */}
        <div className="flex-1 overflow-y-auto py-3 space-y-2 pr-1 min-h-[240px]">
          {loading ? (
            <div className="py-16 flex flex-col items-center justify-center gap-2.5 text-slate-400">
              <Loader2 className="w-7 h-7 animate-spin text-emerald-400" />
              <span className="text-xs">Loading available modpack versions...</span>
            </div>
          ) : filteredVersions.length === 0 ? (
            <div className="py-14 text-center rounded-xl border border-dashed border-slate-800 bg-slate-950/50 text-xs text-slate-400">
              No versions match the selected filter. Try switching to "All Minecraft Versions".
            </div>
          ) : (
            filteredVersions.map((ver) => {
              const isSelected = ver.versionId === selectedVersionId;
              const badgeClass =
                CHANNEL_STYLE[ver.releaseType] ?? CHANNEL_STYLE.release;

              return (
                <div
                  key={ver.versionId}
                  onClick={() => setSelectedVersionId(ver.versionId)}
                  className={`rounded-xl px-4 py-3 border flex items-center justify-between gap-3 cursor-pointer transition ${
                    isSelected
                      ? "bg-emerald-950/30 border-emerald-500/60"
                      : "bg-slate-900/65 border-slate-800/90 hover:border-slate-700"
                  }`}
                >
                  <div className="min-w-0 space-y-1">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span
                        className={`text-[10px] font-extrabold uppercase px-2 py-0.5 rounded border ${badgeClass}`}
                      >
                        {ver.releaseType}
                      </span>
                      <span className="font-bold text-sm text-white truncate">
                        {ver.name}
                      </span>
                      {ver.versionNumber !== ver.name && (
                        <span className="text-xs font-mono text-slate-400">
                          ({ver.versionNumber})
                        </span>
                      )}
                    </div>

                    <div className="flex items-center gap-3 flex-wrap text-[11px] text-slate-400">
                      {ver.gameVersions.length > 0 && (
                        <span className="inline-flex items-center gap-1 text-slate-200 font-medium">
                          <Tag className="w-3 h-3 text-emerald-400" />
                          MC {ver.gameVersions.slice(0, 4).join(", ")}
                          {ver.gameVersions.length > 4 &&
                            ` +${ver.gameVersions.length - 4}`}
                        </span>
                      )}

                      {ver.loaders.length > 0 && (
                        <span className="inline-flex items-center gap-1 uppercase text-cyan-300 font-semibold">
                          <Layers className="w-3 h-3" />
                          {ver.loaders.join(", ")}
                        </span>
                      )}

                      {ver.publishedAt && (
                        <span className="inline-flex items-center gap-1 text-slate-500">
                          <Calendar className="w-3 h-3" />
                          {ver.publishedAt}
                        </span>
                      )}
                    </div>
                  </div>

                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handleConfirmInstall(ver);
                    }}
                    className={`shrink-0 flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl text-xs font-bold transition cursor-pointer ${
                      isSelected
                        ? "bg-emerald-500 hover:bg-emerald-400 text-slate-950"
                        : "bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700"
                    }`}
                  >
                    <Download className="w-3.5 h-3.5" />
                    <span>Install</span>
                  </button>
                </div>
              );
            })
          )}
        </div>

        {/* Footer with Custom Installation Name */}
        <div className="pt-3 border-t border-slate-800 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-center gap-2 flex-1">
            <span className="text-xs font-semibold text-slate-400 shrink-0">
              Installation Name:
            </span>
            <input
              value={customName}
              onChange={(e) => setCustomName(e.target.value)}
              placeholder={item.title}
              className="flex-1 bg-slate-950 border border-slate-800 rounded-xl px-3 py-1.5 text-xs text-white focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="flex items-center justify-end gap-2 shrink-0">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={!selectedVersion}
              onClick={() => selectedVersion && handleConfirmInstall(selectedVersion)}
              className="flex items-center gap-1.5 px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-40 text-xs font-bold text-slate-950 cursor-pointer"
            >
              <Download className="w-3.5 h-3.5" />
              <span>
                Install {selectedVersion ? selectedVersion.versionNumber : "Selected"}
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
