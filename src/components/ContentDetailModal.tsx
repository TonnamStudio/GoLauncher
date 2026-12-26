import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Download,
  ExternalLink,
  Loader2,
  X,
  Calendar,
  Layers,
  Tag,
  Images,
  FileText,
} from "lucide-react";
import type {
  GameProfile,
  ModpackVersionEntry,
  ProjectDetailsInfo,
  UnifiedSearchItem,
} from "../types";
import { useLauncherStore } from "../stores/launcherStore";

const CHANNEL_STYLE: Record<string, string> = {
  release: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  beta: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  alpha: "bg-rose-500/15 text-rose-300 border-rose-500/30",
};

export function ContentDetailModal({
  item,
  profile,
  initialView = "overview",
  onClose,
}: {
  item: UnifiedSearchItem;
  profile: GameProfile;
  initialView?: "overview" | "versions";
  onClose: () => void;
}) {
  const installSpecificContentVersion = useLauncherStore(
    (s) => s.installSpecificContentVersion
  );
  const showToast = useLauncherStore((s) => s.showToast);

  const [activeSource, setActiveSource] = useState<string>(
    item.sources[0]?.source ?? "modrinth"
  );
  const [tab, setTab] = useState<"overview" | "versions">(initialView);

  const [details, setDetails] = useState<ProjectDetailsInfo | null>(null);
  const [versions, setVersions] = useState<ModpackVersionEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [installingVerId, setInstallingVerId] = useState<string | null>(null);

  const [matchProfileOnly, setMatchProfileOnly] = useState(true);
  const [channelFilter, setChannelFilter] = useState<"all" | "release" | "beta" | "alpha">("all");
  const [zoomImageUrl, setZoomImageUrl] = useState<string | null>(null);

  const currentMatch =
    item.sources.find((s) => s.source === activeSource) ?? item.sources[0];

  useEffect(() => {
    if (!currentMatch) return;
    let cancelled = false;
    setLoading(true);

    Promise.all([
      invoke<ProjectDetailsInfo>("get_project_details", {
        source: currentMatch.source,
        projectId: currentMatch.projectId,
      }).catch(() => null),
      invoke<ModpackVersionEntry[]>("get_modpack_versions", {
        source: currentMatch.source,
        projectId: currentMatch.projectId,
      }).catch(() => []),
    ]).then(([det, vers]) => {
      if (cancelled) return;
      setDetails(det);
      setVersions(vers);
      // If strict filter hides all versions (e.g. resource packs / shaders tagged for older sub-version), auto-uncheck
      const hasExact = vers.some((v) =>
        v.gameVersions.includes(profile.gameVersion)
      );
      setMatchProfileOnly(hasExact);
      setLoading(false);
    });

    return () => {
      cancelled = true;
    };
  }, [activeSource, item.unifiedId]);

  const filteredVersions = useMemo(() => {
    return versions.filter((v) => {
      if (matchProfileOnly) {
        if (
          v.gameVersions.length > 0 &&
          !v.gameVersions.includes(profile.gameVersion)
        ) {
          return false;
        }
        if (
          item.contentType === "mod" &&
          profile.loader !== "vanilla" &&
          v.loaders.length > 0
        ) {
          const allowedLoaders =
            profile.loader === "quilt" ? ["quilt", "fabric"] : [profile.loader];
          if (
            !v.loaders.some((l) => allowedLoaders.includes(l.toLowerCase()))
          ) {
            return false;
          }
        }
      }
      if (channelFilter !== "all" && v.releaseType !== channelFilter) {
        return false;
      }
      return true;
    });
  }, [versions, matchProfileOnly, channelFilter, profile, item.contentType]);

  const handleInstallVersion = async (ver: ModpackVersionEntry) => {
    if (!currentMatch) return;
    setInstallingVerId(ver.versionId);
    try {
      await installSpecificContentVersion(item, currentMatch.projectId, ver);
      onClose();
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      setInstallingVerId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 select-none">
      <div className="w-full max-w-3xl rounded-2xl bg-[#101521] border border-slate-700/80 p-6 shadow-2xl flex flex-col max-h-[88vh]">
        {/* Header */}
        <div className="flex items-start justify-between gap-4 pb-4 border-b border-slate-800">
          <div className="flex items-center gap-3.5 min-w-0">
            {item.iconUrl ? (
              <img
                src={item.iconUrl}
                alt={item.title}
                className="w-14 h-14 rounded-xl object-cover bg-slate-900 border border-slate-800 shrink-0"
              />
            ) : (
              <div className="w-14 h-14 rounded-xl bg-slate-900 border border-slate-800 flex items-center justify-center font-bold text-emerald-400 text-xl shrink-0">
                {item.title.slice(0, 1)}
              </div>
            )}

            <div className="min-w-0">
              <div className="flex items-center gap-2 flex-wrap">
                <h3 className="text-lg font-extrabold text-white truncate">
                  {item.title}
                </h3>
                <span className="text-xs text-slate-400">by {item.author}</span>
              </div>
              <p className="text-xs text-slate-400 line-clamp-2 mt-0.5">
                {item.description}
              </p>

              <div className="flex items-center gap-2 mt-2 flex-wrap">
                {item.sources.length > 1 && (
                  <div className="flex items-center bg-slate-950 border border-slate-800 rounded-lg p-0.5">
                    {item.sources.map((src) => (
                      <button
                        key={src.source}
                        type="button"
                        onClick={() => setActiveSource(src.source)}
                        className={`px-2.5 py-0.5 rounded-md text-[11px] font-bold capitalize cursor-pointer transition ${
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

                {details?.webUrl && (
                  <button
                    type="button"
                    onClick={() => openUrl(details.webUrl!)}
                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-[11px] font-semibold text-cyan-300 cursor-pointer"
                  >
                    <ExternalLink className="w-3 h-3" />
                    Open in Browser
                  </button>
                )}
              </div>
            </div>
          </div>

          <button
            onClick={onClose}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Sub-Tabs */}
        <div className="flex items-center justify-between border-b border-slate-800 pt-2">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setTab("overview")}
              className={`flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold border-b-2 cursor-pointer transition ${
                tab === "overview"
                  ? "border-emerald-400 text-emerald-300"
                  : "border-transparent text-slate-400 hover:text-slate-200"
              }`}
            >
              <Images className="w-3.5 h-3.5" />
              Overview & Gallery
              {details && details.gallery.length > 0 && (
                <span className="text-[10px] px-1.5 py-0.2 rounded bg-slate-800 text-slate-300">
                  {details.gallery.length}
                </span>
              )}
            </button>

            <button
              type="button"
              onClick={() => setTab("versions")}
              className={`flex items-center gap-1.5 px-3.5 py-2 text-xs font-bold border-b-2 cursor-pointer transition ${
                tab === "versions"
                  ? "border-emerald-400 text-emerald-300"
                  : "border-transparent text-slate-400 hover:text-slate-200"
              }`}
            >
              <FileText className="w-3.5 h-3.5" />
              Select Version ({versions.length})
            </button>
          </div>

          <span className="text-[11px] text-slate-400 hidden sm:inline">
            Target:{" "}
            <strong className="text-emerald-300 uppercase">
              {profile.loader} {profile.gameVersion}
            </strong>
          </span>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto py-4 pr-1 space-y-4 min-h-[260px]">
          {loading ? (
            <div className="py-20 flex flex-col items-center justify-center gap-2.5 text-slate-400">
              <Loader2 className="w-7 h-7 animate-spin text-emerald-400" />
              <span className="text-xs">Loading project details & versions...</span>
            </div>
          ) : tab === "overview" ? (
            <div className="space-y-5">
              {/* Gallery Grid */}
              {details && details.gallery.length > 0 && (
                <div className="space-y-2">
                  <div className="text-xs font-bold uppercase tracking-wider text-slate-400">
                    Screenshots Gallery
                  </div>
                  <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5">
                    {details.gallery.map((img, idx) => (
                      <button
                        key={idx}
                        type="button"
                        onClick={() => setZoomImageUrl(img.url)}
                        className="group relative aspect-video rounded-xl overflow-hidden bg-slate-900 border border-slate-800 hover:border-emerald-500/60 cursor-pointer"
                      >
                        <img
                          src={img.url}
                          alt={img.title || `Screenshot ${idx + 1}`}
                          className="w-full h-full object-cover group-hover:scale-105 transition duration-200"
                        />
                      </button>
                    ))}
                  </div>
                </div>
              )}

              {/* Categories */}
              {details && details.categories.length > 0 && (
                <div className="flex items-center gap-1.5 flex-wrap">
                  {details.categories.map((cat) => (
                    <span
                      key={cat}
                      className="text-[11px] font-semibold px-2.5 py-0.5 rounded-full bg-slate-800/90 text-slate-300 border border-slate-700 capitalize"
                    >
                      {cat}
                    </span>
                  ))}
                </div>
              )}

              {/* Description / Body */}
              <div className="rounded-xl bg-slate-950/80 border border-slate-800/90 p-4 text-xs text-slate-300 leading-relaxed whitespace-pre-wrap break-words font-sans max-h-80 overflow-y-auto">
                {details?.body || item.description}
              </div>
            </div>
          ) : (
            /* Versions Picker Tab */
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 pb-1">
                <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={matchProfileOnly}
                    onChange={(e) => setMatchProfileOnly(e.target.checked)}
                    className="accent-emerald-500"
                  />
                  <span>
                    Only show versions for{" "}
                    <strong className="text-emerald-300 uppercase">
                      {profile.loader} {profile.gameVersion}
                    </strong>
                  </span>
                </label>

                <div className="flex items-center gap-1">
                  {(["all", "release", "beta", "alpha"] as const).map((ch) => (
                    <button
                      key={ch}
                      type="button"
                      onClick={() => setChannelFilter(ch)}
                      className={`px-2.5 py-1 rounded-lg text-[11px] font-bold uppercase cursor-pointer transition ${
                        channelFilter === ch
                          ? "bg-slate-800 text-emerald-300 border border-emerald-500/40"
                          : "text-slate-500 hover:text-slate-300"
                      }`}
                    >
                      {ch}
                    </button>
                  ))}
                </div>
              </div>

              {filteredVersions.length === 0 ? (
                <div className="py-12 text-center rounded-xl border border-dashed border-slate-800 text-xs text-slate-400">
                  No versions match this filter. Try unchecking the strict version filter above.
                </div>
              ) : (
                <div className="space-y-2">
                  {filteredVersions.map((ver) => {
                    const badgeClass =
                      CHANNEL_STYLE[ver.releaseType] ?? CHANNEL_STYLE.release;
                    const busy = installingVerId === ver.versionId;

                    return (
                      <div
                        key={ver.versionId}
                        className="rounded-xl px-4 py-3 border border-slate-800/90 bg-slate-900/65 hover:border-slate-700 flex items-center justify-between gap-3 transition"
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
                                MC {ver.gameVersions.slice(0, 5).join(", ")}
                                {ver.gameVersions.length > 5 &&
                                  ` +${ver.gameVersions.length - 5}`}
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
                          disabled={installingVerId !== null}
                          onClick={() => handleInstallVersion(ver)}
                          className="shrink-0 flex items-center gap-1.5 px-4 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-45 text-slate-950 text-xs font-bold cursor-pointer transition"
                        >
                          {busy ? (
                            <>
                              <Loader2 className="w-3.5 h-3.5 animate-spin" />
                              <span>Installing...</span>
                            </>
                          ) : (
                            <>
                              <Download className="w-3.5 h-3.5" />
                              <span>Install</span>
                            </>
                          )}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="pt-3 border-t border-slate-800 flex items-center justify-between">
          <button
            type="button"
            onClick={() => setTab(tab === "overview" ? "versions" : "overview")}
            className="text-xs font-bold text-emerald-400 hover:text-emerald-300 cursor-pointer"
          >
            {tab === "overview"
              ? `Browse All ${versions.length} Versions →`
              : "← Back to Overview & Gallery"}
          </button>

          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
          >
            Close
          </button>
        </div>
      </div>

      {/* Lightbox Image Zoom */}
      {zoomImageUrl && (
        <div
          onClick={() => setZoomImageUrl(null)}
          className="fixed inset-0 z-60 bg-black/90 flex items-center justify-center p-6 cursor-zoom-out"
        >
          <img
            src={zoomImageUrl}
            alt="Gallery Preview"
            className="max-w-full max-h-full rounded-2xl border border-slate-700 shadow-2xl"
          />
        </div>
      )}
    </div>
  );
}
