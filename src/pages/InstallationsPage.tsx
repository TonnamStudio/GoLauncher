import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Plus,
  FileArchive,
  Play,
  Square,
  FolderOpen,
  Search,
  LayoutGrid,
  List,
  PackagePlus,
  Trash2,
  Loader2,
  Boxes,
  Import,
  GripVertical,
  Copy,
  Share2,
  Clock,
  ArrowUpDown,
  Folder,
  MonitorUp,
  MoreHorizontal,
  X,
} from "lucide-react";
import { useLauncherStore } from "../stores/launcherStore";
import { IconPicker, ProfileIcon } from "../components/ProfileIcon";
import { PrismImportModal } from "../components/PrismImportModal";
import type { ModLoaderType } from "../types";

const LOADER_STYLE: Record<string, string> = {
  fabric: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  neoforge: "bg-orange-500/15 text-orange-300 border-orange-500/30",
  forge: "bg-red-500/15 text-red-300 border-red-500/30",
  quilt: "bg-purple-500/15 text-purple-300 border-purple-500/30",
  vanilla: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
};

const FALLBACK_VERSIONS = [
  "26.4.1",
  "26.4",
  "26.3",
  "26.2",
  "26.1.2",
  "1.21.11",
  "1.21.4",
  "1.21.1",
  "1.20.4",
  "1.20.1",
  "1.19.2",
  "1.18.2",
  "1.16.5",
  "1.12.2",
  "1.8.9",
];

const LOADERS: { id: ModLoaderType; label: string }[] = [
  { id: "fabric", label: "Fabric" },
  { id: "forge", label: "Forge" },
  { id: "neoforge", label: "NeoForge" },
  { id: "quilt", label: "Quilt" },
  { id: "vanilla", label: "Vanilla" },
];

type SortMode = "custom" | "recent" | "playtime" | "name" | "version";

export function formatPlaytime(seconds: number): string {
  if (!seconds || seconds < 30) return "0m";
  const hours = Math.floor(seconds / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (hours > 0) {
    return mins > 0 ? `${hours}h ${mins}m` : `${hours}h`;
  }
  return `${Math.max(1, mins)}m`;
}

export function InstallationsPage() {
  const profiles = useLauncherStore((s) => s.profiles);
  const openInstallation = useLauncherStore((s) => s.openInstallation);
  const createInstallation = useLauncherStore((s) => s.createInstallation);
  const deleteInstallation = useLauncherStore((s) => s.deleteInstallation);
  const duplicateInstallation = useLauncherStore((s) => s.duplicateInstallation);
  const exportInstallation = useLauncherStore((s) => s.exportInstallation);
  const reorderInstallations = useLauncherStore((s) => s.reorderInstallations);
  const setProfileGroup = useLauncherStore((s) => s.setProfileGroup);
  const createDesktopShortcut = useLauncherStore((s) => s.createDesktopShortcut);
  const launchInstallation = useLauncherStore((s) => s.launchInstallation);
  const stopRunningGame = useLauncherStore((s) => s.stopRunningGame);
  const openFolder = useLauncherStore((s) => s.openFolder);
  const importModpackArchive = useLauncherStore((s) => s.importModpackArchive);
  const launchingProfileId = useLauncherStore((s) => s.launchingProfileId);
  const runningProfileId = useLauncherStore((s) => s.runningProfileId);
  const mcVersions = useLauncherStore((s) => s.mcVersions);
  const includeSnapshots = useLauncherStore((s) => s.includeSnapshots);
  const setIncludeSnapshots = useLauncherStore((s) => s.setIncludeSnapshots);
  const settings = useLauncherStore((s) => s.settings);
  const showToast = useLauncherStore((s) => s.showToast);

  const [search, setSearch] = useState("");
  const [loaderFilter, setLoaderFilter] = useState<"all" | ModLoaderType>("all");
  const [groupFilter, setGroupFilter] = useState<string>("all");
  const [sortMode, setSortMode] = useState<SortMode>("custom");
  const [viewMode, setViewMode] = useState<"grid" | "list">("grid");
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [showPrismModal, setShowPrismModal] = useState(false);
  const [groupEditProfile, setGroupEditProfile] = useState<{
    id: string;
    name: string;
    current: string;
  } | null>(null);
  const [groupInput, setGroupInput] = useState("");
  const [openMenuId, setOpenMenuId] = useState<string | null>(null);

  useEffect(() => {
    if (!openMenuId) return;
    const onWindowClick = () => setOpenMenuId(null);
    window.addEventListener("click", onWindowClick);
    return () => window.removeEventListener("click", onWindowClick);
  }, [openMenuId]);

  const existingGroups = useMemo(() => {
    const set = new Set<string>();
    for (const p of profiles) {
      if (p.groupName && p.groupName.trim()) {
        set.add(p.groupName.trim());
      }
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [profiles]);

  const totalPlaytimeSeconds = useMemo(
    () => profiles.reduce((acc, p) => acc + (p.playtimeSeconds || 0), 0),
    [profiles]
  );

  // Pointer-based drag-to-reorder state (works 100% reliably inside Tauri WebView2 without conflicting with OS file drop!)
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const dragOrderRef = useRef<string[]>([]);

  useEffect(() => {
    if (!draggingId) return;
    const handlePointerUp = () => {
      const finalOrder = dragOrderRef.current;
      setDraggingId(null);
      if (finalOrder.length > 0) {
        reorderInstallations(finalOrder);
      }
    };
    window.addEventListener("pointerup", handlePointerUp);
    return () => window.removeEventListener("pointerup", handlePointerUp);
  }, [draggingId]);

  const startPointerDrag = (e: React.PointerEvent, id: string) => {
    e.stopPropagation();
    e.preventDefault();
    if (sortMode !== "custom") {
      setSortMode("custom");
    }
    dragOrderRef.current = profiles.map((p) => p.id);
    setDraggingId(id);
  };

  const hoverPointerTarget = (targetId: string) => {
    if (!draggingId || draggingId === targetId) return;
    const curIds = profiles.map((p) => p.id);
    const fromIdx = curIds.indexOf(draggingId);
    const toIdx = curIds.indexOf(targetId);
    if (fromIdx === -1 || toIdx === -1) return;

    const nextIds = [...curIds];
    const [moved] = nextIds.splice(fromIdx, 1);
    nextIds.splice(toIdx, 0, moved);
    dragOrderRef.current = nextIds;
    reorderInstallations(nextIds);
  };

  const handleExportDialog = async (profileId: string, profileName: string) => {
    const safeName = profileName.replace(/[^a-zA-Z0-9_\- ]/g, "").trim() || "modpack";
    const dest = await save({
      defaultPath: `${safeName}.mrpack`,
      filters: [
        { name: "Modrinth Modpack (.mrpack)", extensions: ["mrpack"] },
        { name: "Prism / MultiMC Instance (.zip)", extensions: ["zip"] },
      ],
    });
    if (dest) {
      await exportInstallation(profileId, dest);
    }
  };

  const versionList =
    mcVersions.length > 0 ? mcVersions.map((v) => v.id) : FALLBACK_VERSIONS;
  const latestReleaseVersion = versionList[0] || "26.4.1";

  // Create modal fields
  const [name, setName] = useState("");
  const [icon, setIcon] = useState("builtin:grass");
  const [mcVer, setMcVer] = useState(latestReleaseVersion);
  const [userPickedVersion, setUserPickedVersion] = useState(false);
  const [loader, setLoader] = useState<ModLoaderType>("fabric");
  const [loaderVer, setLoaderVer] = useState("");
  const [loaderVersions, setLoaderVersions] = useState<string[]>([]);
  const [memoryMb, setMemoryMb] = useState(4096);
  const [preDownload, setPreDownload] = useState(true);

  useEffect(() => {
    if (showCreateModal && !userPickedVersion && mcVersions.length > 0) {
      setMcVer(mcVersions[0].id);
    }
  }, [mcVersions, showCreateModal, userPickedVersion]);

  useEffect(() => {
    if (!showCreateModal || loader === "vanilla") {
      setLoaderVersions([]);
      setLoaderVer("");
      return;
    }
    let cancelled = false;
    invoke<string[]>("get_modloader_versions", {
      loader,
      gameVersion: mcVer,
    })
      .then((vers) => {
        if (!cancelled) {
          setLoaderVersions(vers);
          setLoaderVer(vers[0] ?? "");
        }
      })
      .catch(() => {
        if (!cancelled) setLoaderVersions([]);
      });
    return () => {
      cancelled = true;
    };
  }, [showCreateModal, loader, mcVer]);

  const handleOpenCreate = () => {
    setName("");
    setIcon("builtin:grass");
    setMcVer(latestReleaseVersion);
    setUserPickedVersion(false);
    setLoader("fabric");
    setLoaderVer("");
    setMemoryMb(settings?.defaultMemoryMb ?? 4096);
    setPreDownload(true);
    setShowCreateModal(true);
  };

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const finalName = name.trim() || `${loader.toUpperCase()} ${mcVer}`;
    setShowCreateModal(false);
    await createInstallation(
      finalName,
      mcVer,
      loader,
      loaderVer || null,
      icon,
      memoryMb,
      preDownload
    );
  };

  const handleImportPack = async () => {
    const picked = await open({
      multiple: false,
      filters: [{ name: "Modpack / Prism Archive (.mrpack, .zip)", extensions: ["mrpack", "zip"] }],
    });
    if (typeof picked === "string" && picked) {
      await importModpackArchive(picked);
    }
  };

  const displayedProfiles = useMemo(() => {
    const filtered = profiles.filter((p) => {
      if (loaderFilter !== "all" && p.loader !== loaderFilter) return false;
      if (groupFilter === "__ungrouped__" && p.groupName && p.groupName.trim()) return false;
      if (
        groupFilter !== "all" &&
        groupFilter !== "__ungrouped__" &&
        (p.groupName || "").trim() !== groupFilter
      ) {
        return false;
      }
      if (
        search.trim() &&
        !p.name.toLowerCase().includes(search.toLowerCase()) &&
        !p.gameVersion.toLowerCase().includes(search.toLowerCase()) &&
        !(p.groupName || "").toLowerCase().includes(search.toLowerCase())
      ) {
        return false;
      }
      return true;
    });

    const sorted = [...filtered];
    switch (sortMode) {
      case "name":
        sorted.sort((a, b) => a.name.localeCompare(b.name));
        break;
      case "playtime":
        sorted.sort((a, b) => (b.playtimeSeconds || 0) - (a.playtimeSeconds || 0));
        break;
      case "recent":
        sorted.sort((a, b) =>
          (b.lastPlayed || b.createdAt).localeCompare(a.lastPlayed || a.createdAt)
        );
        break;
      case "version":
        sorted.sort((a, b) =>
          b.gameVersion.localeCompare(a.gameVersion, undefined, { numeric: true })
        );
        break;
      case "custom":
      default:
        // Keep `profiles` order (which is sorted by `sort_order ASC`)
        break;
    }
    return sorted;
  }, [profiles, loaderFilter, groupFilter, search, sortMode]);

  return (
    <div className="h-full flex flex-col">
      {/* Top Toolbar */}
      <div className="shrink-0 border-b border-slate-800/90 bg-[#0d1119] px-6 py-4 space-y-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2.5 flex-wrap">
              <h1 className="text-xl font-extrabold text-white tracking-tight">
                Installations
              </h1>
              <span className="inline-flex items-center gap-1.5 text-[11px] font-bold px-2.5 py-0.5 rounded-full bg-slate-900 border border-slate-800 text-emerald-300">
                <Clock className="w-3 h-3" />
                Total Playtime: {formatPlaytime(totalPlaytimeSeconds)}
              </span>
            </div>
            <p className="text-xs text-slate-400">
              Drag the grip handle (⠿) to reorder, organize into groups, or create Desktop shortcuts
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => setShowPrismModal(true)}
              className="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-cyan-300 border border-slate-700 text-xs font-semibold transition cursor-pointer"
              title="Import from Prism Launcher, Modrinth App, CurseForge App, or Official Launcher"
            >
              <Import className="w-4 h-4 text-cyan-400" />
              Import Launcher
            </button>

            <button
              onClick={handleImportPack}
              className="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold transition cursor-pointer"
            >
              <FileArchive className="w-4 h-4 text-amber-400" />
              Import .mrpack / .zip
            </button>

            <button
              onClick={handleOpenCreate}
              className="flex items-center gap-2 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs shadow-lg shadow-emerald-500/20 transition cursor-pointer"
            >
              <Plus className="w-4 h-4 stroke-[2.5]" />
              Create Installation
            </button>
          </div>
        </div>

        {/* Search, Loader Filter, Sort Dropdown & Grid/List Switch */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 flex-1 min-w-[220px] max-w-sm relative">
            <Search className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search installations or versions..."
              className="w-full bg-[#121723] border border-slate-800 rounded-xl pl-9 pr-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            {(["all", "fabric", "forge", "neoforge", "quilt", "vanilla"] as const).map((lf) => (
              <button
                key={lf}
                onClick={() => setLoaderFilter(lf)}
                className={`px-2.5 py-1 rounded-lg text-xs font-semibold capitalize transition cursor-pointer ${
                  loaderFilter === lf
                    ? "bg-slate-800 text-emerald-300 border border-emerald-500/40"
                    : "text-slate-400 hover:text-slate-200 border border-transparent"
                }`}
              >
                {lf === "all" ? "All" : lf}
              </button>
            ))}

            <div className="h-4 w-px bg-slate-800 mx-0.5" />

            {/* Sort Selector */}
            <div className="flex items-center gap-1.5 bg-[#121723] border border-slate-800 rounded-xl px-2.5 py-1">
              <ArrowUpDown className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
              <select
                value={sortMode}
                onChange={(e) => setSortMode(e.target.value as SortMode)}
                className="bg-transparent text-xs font-semibold text-slate-200 focus:outline-none cursor-pointer"
                title="Sort Installations"
              >
                <option value="custom" className="bg-slate-900">
                  Custom Order (Drag)
                </option>
                <option value="recent" className="bg-slate-900">
                  Last Played
                </option>
                <option value="playtime" className="bg-slate-900">
                  Most Played
                </option>
                <option value="name" className="bg-slate-900">
                  Name (A - Z)
                </option>
                <option value="version" className="bg-slate-900">
                  MC Version
                </option>
              </select>
            </div>

            <div className="flex items-center bg-[#121723] border border-slate-800 rounded-lg p-0.5">
              <button
                onClick={() => setViewMode("grid")}
                className={`p-1.5 rounded-md cursor-pointer ${
                  viewMode === "grid"
                    ? "bg-slate-800 text-emerald-400"
                    : "text-slate-500 hover:text-slate-300"
                }`}
                title="Grid View (CurseForge style)"
              >
                <LayoutGrid className="w-3.5 h-3.5" />
              </button>
              <button
                onClick={() => setViewMode("list")}
                className={`p-1.5 rounded-md cursor-pointer ${
                  viewMode === "list"
                    ? "bg-slate-800 text-emerald-400"
                    : "text-slate-500 hover:text-slate-300"
                }`}
                title="List View (Prism Launcher style)"
              >
                <List className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>

        {/* Instance Groups / Folders Filter Bar */}
        {existingGroups.length > 0 && (
          <div className="flex items-center gap-1.5 flex-wrap pt-0.5">
            <Folder className="w-3.5 h-3.5 text-slate-500 mr-1" />
            <button
              type="button"
              onClick={() => setGroupFilter("all")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-bold transition cursor-pointer ${
                groupFilter === "all"
                  ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                  : "bg-slate-900/70 text-slate-400 border border-slate-800 hover:text-slate-200"
              }`}
            >
              All Groups ({profiles.length})
            </button>
            {existingGroups.map((g) => {
              const count = profiles.filter((p) => (p.groupName || "").trim() === g).length;
              return (
                <button
                  key={g}
                  type="button"
                  onClick={() => setGroupFilter(g)}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-bold transition cursor-pointer ${
                    groupFilter === g
                      ? "bg-cyan-500/20 text-cyan-300 border border-cyan-500/40"
                      : "bg-slate-900/70 text-slate-400 border border-slate-800 hover:text-slate-200"
                  }`}
                >
                  {g} ({count})
                </button>
              );
            })}
            <button
              type="button"
              onClick={() => setGroupFilter("__ungrouped__")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-bold transition cursor-pointer ${
                groupFilter === "__ungrouped__"
                  ? "bg-slate-700 text-white border border-slate-600"
                  : "bg-slate-900/70 text-slate-500 border border-slate-800 hover:text-slate-300"
              }`}
            >
              Ungrouped
            </button>
          </div>
        )}
      </div>

      {/* Main Installations Area */}
      <div className="flex-1 overflow-y-auto p-6">
        {displayedProfiles.length === 0 ? (
          <div className="h-full min-h-[340px] rounded-2xl border border-dashed border-slate-800 bg-[#0d111a]/60 flex flex-col items-center justify-center p-10 text-center space-y-4">
            <div className="w-14 h-14 rounded-2xl bg-slate-900 border border-slate-800 flex items-center justify-center">
              <Boxes className="w-7 h-7 text-emerald-400" />
            </div>
            <div className="space-y-1 max-w-md">
              <h2 className="text-base font-bold text-slate-100">
                {profiles.length === 0
                  ? "No Installations Yet"
                  : "No Installations Match Your Filter"}
              </h2>
              <p className="text-xs text-slate-400 leading-relaxed">
                Create a new installation for Minecraft {latestReleaseVersion} (or any version), or
                import your existing instances directly from Prism Launcher.
              </p>
            </div>
            {profiles.length === 0 && (
              <div className="flex flex-wrap items-center justify-center gap-2.5">
                <button
                  onClick={handleOpenCreate}
                  className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  <Plus className="w-4 h-4" />
                  Create First Installation
                </button>
                <button
                  onClick={() => setShowPrismModal(true)}
                  className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-cyan-300 border border-slate-700 font-semibold text-xs cursor-pointer"
                >
                  <Import className="w-4 h-4" />
                  Import from Prism Launcher
                </button>
                <button
                  onClick={handleImportPack}
                  className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 font-semibold text-xs cursor-pointer"
                >
                  <FileArchive className="w-4 h-4 text-amber-400" />
                  Import .mrpack / .zip
                </button>
              </div>
            )}
          </div>
        ) : viewMode === "grid" ? (
          /* CurseForge-style Card Grid with Drag Handle, Duplicate, Export, Playtime & Stop */
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 2xl:grid-cols-4 gap-4">
            {displayedProfiles.map((p) => {
              const isLaunching = launchingProfileId === p.id;
              const isRunning = runningProfileId === p.id;
              const isDragged = draggingId === p.id;

              return (
                <div
                  key={p.id}
                  onPointerEnter={() => hoverPointerTarget(p.id)}
                  onClick={() => !draggingId && openInstallation(p.id, "mods")}
                  className={`group rounded-2xl border p-4 flex flex-col justify-between gap-4 transition cursor-pointer shadow-sm ${
                    isDragged
                      ? "border-emerald-400 bg-emerald-950/30 scale-[0.99] ring-2 ring-emerald-500/40"
                      : "border-slate-800/90 bg-[#101521] hover:border-emerald-500/50 hover:bg-[#121826]"
                  }`}
                >
                  <div className="flex items-start gap-3">
                    {/* Drag-to-Reorder Handle */}
                    <button
                      type="button"
                      onPointerDown={(e) => startPointerDrag(e, p.id)}
                      onClick={(e) => e.stopPropagation()}
                      className="mt-1 p-1 -ml-1.5 rounded text-slate-600 hover:text-emerald-400 cursor-grab active:cursor-grabbing shrink-0"
                      title="Drag to reorder installation"
                    >
                      <GripVertical className="w-4 h-4" />
                    </button>

                    <ProfileIcon icon={p.icon} className="w-12 h-12" textClassName="text-2xl" />

                    <div className="min-w-0 flex-1">
                      <h3 className="font-bold text-sm text-white truncate group-hover:text-emerald-300 transition">
                        {p.name}
                      </h3>
                      <div className="flex items-center gap-1.5 flex-wrap mt-1.5">
                        <span
                          className={`text-[10px] uppercase font-bold px-2 py-0.5 rounded border ${
                            LOADER_STYLE[p.loader] ?? LOADER_STYLE.vanilla
                          }`}
                        >
                          {p.loader}
                        </span>
                        <span className="text-[11px] font-semibold text-slate-300 bg-slate-900 px-2 py-0.5 rounded border border-slate-800">
                          {p.gameVersion}
                        </span>
                        {p.groupName && (
                          <span className="text-[10px] font-bold text-cyan-300 bg-cyan-500/10 px-2 py-0.5 rounded border border-cyan-500/30 truncate max-w-[100px]">
                            {p.groupName}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-2 text-[11px] text-slate-500 mt-1.5">
                        <span>{p.modCount} Mods</span>
                        <span>•</span>
                        <span className="inline-flex items-center gap-1">
                          <Clock className="w-3 h-3 text-slate-500" />
                          {formatPlaytime(p.playtimeSeconds)}
                        </span>
                      </div>
                    </div>
                  </div>

                  {/* Card Footer Actions */}
                  <div
                    className="flex items-center justify-between gap-2 pt-2 border-t border-slate-800/80"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <div className="flex items-center gap-1 min-w-0">
                      <button
                        onClick={() => openInstallation(p.id, "add-content")}
                        className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-slate-800/90 hover:bg-slate-700 text-slate-200 text-xs font-semibold transition cursor-pointer shrink-0"
                        title="Add mods to this installation"
                      >
                        <PackagePlus className="w-3.5 h-3.5 text-emerald-400" />
                        <span>Mods</span>
                      </button>

                      <button
                        onClick={() => openFolder(p.id)}
                        className="p-1.5 rounded-lg text-slate-400 hover:text-slate-100 hover:bg-slate-800 transition cursor-pointer shrink-0"
                        title="Open installation folder"
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>

                      <div className="relative">
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setOpenMenuId((cur) => (cur === p.id ? null : p.id));
                          }}
                          className={`p-1.5 rounded-lg transition cursor-pointer shrink-0 ${
                            openMenuId === p.id
                              ? "bg-slate-700 text-white"
                              : "text-slate-400 hover:text-slate-100 hover:bg-slate-800"
                          }`}
                          title="More actions"
                        >
                          <MoreHorizontal className="w-4 h-4" />
                        </button>

                        {openMenuId === p.id && (
                          <div
                            onClick={(e) => e.stopPropagation()}
                            className="absolute bottom-9 left-0 z-40 w-48 rounded-xl bg-[#131926] border border-slate-700/90 shadow-2xl p-1.5 space-y-0.5"
                          >
                            <button
                              type="button"
                              onClick={() => {
                                setOpenMenuId(null);
                                setGroupEditProfile({
                                  id: p.id,
                                  name: p.name,
                                  current: p.groupName || "",
                                });
                                setGroupInput(p.groupName || "");
                              }}
                              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-medium text-slate-200 hover:bg-slate-800 cursor-pointer text-left"
                            >
                              <Folder className="w-3.5 h-3.5 text-cyan-400 shrink-0" />
                              <span>Set Group / Folder</span>
                            </button>

                            <button
                              type="button"
                              onClick={() => {
                                setOpenMenuId(null);
                                createDesktopShortcut(p.id);
                              }}
                              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-medium text-slate-200 hover:bg-slate-800 cursor-pointer text-left"
                            >
                              <MonitorUp className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                              <span>Desktop Shortcut</span>
                            </button>

                            <button
                              type="button"
                              onClick={() => {
                                setOpenMenuId(null);
                                duplicateInstallation(p.id);
                              }}
                              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-medium text-slate-200 hover:bg-slate-800 cursor-pointer text-left"
                            >
                              <Copy className="w-3.5 h-3.5 text-cyan-300 shrink-0" />
                              <span>Duplicate</span>
                            </button>

                            <button
                              type="button"
                              onClick={() => {
                                setOpenMenuId(null);
                                handleExportDialog(p.id, p.name);
                              }}
                              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-medium text-slate-200 hover:bg-slate-800 cursor-pointer text-left"
                            >
                              <Share2 className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                              <span>Export Pack</span>
                            </button>

                            <div className="my-1 border-t border-slate-800" />

                            <button
                              type="button"
                              onClick={() => {
                                setOpenMenuId(null);
                                deleteInstallation(p.id);
                              }}
                              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-xs font-semibold text-rose-400 hover:bg-rose-500/15 cursor-pointer text-left"
                            >
                              <Trash2 className="w-3.5 h-3.5 shrink-0" />
                              <span>Delete</span>
                            </button>
                          </div>
                        )}
                      </div>
                    </div>

                    {isRunning ? (
                      <button
                        onClick={() => stopRunningGame(p.id)}
                        className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-rose-500 hover:bg-rose-400 text-white font-bold text-xs transition cursor-pointer shrink-0"
                        title="Force Stop Minecraft"
                      >
                        <Square className="w-3 h-3 fill-current" />
                        <span>Stop</span>
                      </button>
                    ) : (
                      <button
                        disabled={isLaunching}
                        onClick={() => launchInstallation(p.id)}
                        className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-bold text-xs transition cursor-pointer shrink-0"
                      >
                        {isLaunching ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <Play className="w-3.5 h-3.5 fill-current" />
                        )}
                        <span>Play</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          /* Prism Launcher-style Compact List Table with Drag Reorder */
          <div className="rounded-xl border border-slate-800 overflow-hidden bg-[#0f141f]">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-slate-800 text-[11px] uppercase text-slate-400 bg-slate-900/70">
                  <th className="py-2.5 pl-3 pr-1 w-8"></th>
                  <th className="py-2.5 px-3">Installation</th>
                  <th className="py-2.5 px-3">Minecraft</th>
                  <th className="py-2.5 px-3">Modloader</th>
                  <th className="py-2.5 px-3">Mods</th>
                  <th className="py-2.5 px-3">Playtime</th>
                  <th className="py-2.5 px-4 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70 text-xs">
                {displayedProfiles.map((p) => {
                  const isLaunching = launchingProfileId === p.id;
                  const isRunning = runningProfileId === p.id;
                  const isDragged = draggingId === p.id;

                  return (
                    <tr
                      key={p.id}
                      onPointerEnter={() => hoverPointerTarget(p.id)}
                      onClick={() => !draggingId && openInstallation(p.id, "mods")}
                      className={`cursor-pointer transition ${
                        isDragged ? "bg-emerald-950/35" : "hover:bg-slate-800/50"
                      }`}
                    >
                      <td
                        className="py-2.5 pl-3 pr-1"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <button
                          type="button"
                          onPointerDown={(e) => startPointerDrag(e, p.id)}
                          className="p-1 text-slate-600 hover:text-emerald-400 cursor-grab active:cursor-grabbing"
                          title="Drag to reorder"
                        >
                          <GripVertical className="w-4 h-4" />
                        </button>
                      </td>
                      <td className="py-2.5 px-3 font-bold text-slate-100 flex items-center gap-2.5">
                        <ProfileIcon icon={p.icon} className="w-8 h-8" textClassName="text-base" />
                        <span>{p.name}</span>
                      </td>
                      <td className="py-2.5 px-3 text-slate-300 font-mono">{p.gameVersion}</td>
                      <td className="py-2.5 px-3">
                        <span
                          className={`text-[10px] uppercase font-bold px-2 py-0.5 rounded border ${
                            LOADER_STYLE[p.loader] ?? LOADER_STYLE.vanilla
                          }`}
                        >
                          {p.loader} {p.loaderVersion ? `(${p.loaderVersion})` : ""}
                        </span>
                      </td>
                      <td className="py-2.5 px-3 text-slate-300">{p.modCount}</td>
                      <td className="py-2.5 px-3 text-slate-400">
                        {formatPlaytime(p.playtimeSeconds)}
                      </td>
                      <td
                        className="py-2.5 px-4 text-right"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <div className="inline-flex items-center gap-1">
                          <button
                            onClick={() => duplicateInstallation(p.id)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-cyan-300 hover:bg-slate-800 cursor-pointer"
                            title="Duplicate"
                          >
                            <Copy className="w-3.5 h-3.5" />
                          </button>
                          <button
                            onClick={() => handleExportDialog(p.id, p.name)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-amber-300 hover:bg-slate-800 cursor-pointer"
                            title="Export"
                          >
                            <Share2 className="w-3.5 h-3.5" />
                          </button>
                          <button
                            onClick={() => openFolder(p.id)}
                            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800 cursor-pointer"
                            title="Open Folder"
                          >
                            <FolderOpen className="w-3.5 h-3.5" />
                          </button>
                          {isRunning ? (
                            <button
                              onClick={() => stopRunningGame(p.id)}
                              className="px-3 py-1 rounded-lg bg-rose-500 hover:bg-rose-400 text-white font-bold inline-flex items-center gap-1 cursor-pointer"
                            >
                              <Square className="w-3 h-3 fill-current" />
                              Stop
                            </button>
                          ) : (
                            <button
                              disabled={isLaunching}
                              onClick={() => launchInstallation(p.id)}
                              className="px-3 py-1 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold inline-flex items-center gap-1 cursor-pointer"
                            >
                              {isLaunching ? (
                                <Loader2 className="w-3 h-3 animate-spin" />
                              ) : (
                                <Play className="w-3 h-3 fill-current" />
                              )}
                              Play
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Prism Launcher Import Modal */}
      {showPrismModal && <PrismImportModal onClose={() => setShowPrismModal(false)} />}

      {/* Assign Instance Group Modal */}
      {groupEditProfile && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="w-full max-w-md rounded-2xl bg-[#101521] border border-slate-700/80 p-5 shadow-2xl space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-sm font-extrabold text-white">Assign Instance Group</h3>
                <p className="text-xs text-slate-400 truncate">{groupEditProfile.name}</p>
              </div>
              <button
                type="button"
                onClick={() => setGroupEditProfile(null)}
                className="p-1 text-slate-400 hover:text-white cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <input
              type="text"
              autoFocus
              value={groupInput}
              onChange={(e) => setGroupInput(e.target.value)}
              placeholder="e.g. SMP, Modpacks, PvP, Testing (leave empty to ungroup)"
              className="w-full px-3 py-2 rounded-xl bg-slate-950 border border-slate-800 text-xs text-white focus:outline-none focus:border-emerald-500"
            />

            <div className="flex flex-wrap gap-1.5">
              {Array.from(new Set([...existingGroups, "SMP", "Modpacks", "PvP", "Testing"])).map(
                (preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setGroupInput(preset)}
                    className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border cursor-pointer ${
                      groupInput.trim() === preset
                        ? "bg-cyan-500/20 border-cyan-500/50 text-cyan-300"
                        : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {preset}
                  </button>
                )
              )}
            </div>

            <div className="flex items-center justify-between pt-2 border-t border-slate-800">
              <button
                type="button"
                onClick={async () => {
                  await setProfileGroup(groupEditProfile.id, null);
                  setGroupEditProfile(null);
                }}
                className="text-xs font-semibold text-rose-400 hover:text-rose-300 cursor-pointer"
              >
                Remove Group
              </button>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setGroupEditProfile(null)}
                  className="px-3.5 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    await setProfileGroup(groupEditProfile.id, groupInput.trim() || null);
                    setGroupEditProfile(null);
                  }}
                  className="px-4 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  Save Group
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Create Installation Modal */}
      {showCreateModal && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <form
            onSubmit={handleCreateSubmit}
            className="w-full max-w-lg rounded-2xl bg-[#101521] border border-slate-700/80 p-6 shadow-2xl space-y-4"
          >
            <h3 className="text-lg font-extrabold text-white">Create New Installation</h3>

            <div>
              <label className="block text-xs font-semibold text-slate-300 mb-1.5">
                Installation Icon (Blocks, Custom Image, or Emoji)
              </label>
              <IconPicker
                value={icon}
                onChange={setIcon}
                onError={(msg) => showToast(msg, "error")}
              />
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-300 mb-1">
                Installation Name
              </label>
              <input
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={`e.g. Modded Survival ${mcVer}`}
                className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-sm text-white focus:outline-none focus:border-emerald-500"
              />
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-xs font-semibold text-slate-300">Minecraft Version</label>
                  <label className="flex items-center gap-1 text-[10px] text-slate-400 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={includeSnapshots}
                      onChange={(e) => setIncludeSnapshots(e.target.checked)}
                      className="accent-emerald-500"
                    />
                    Snapshots
                  </label>
                </div>
                <select
                  value={mcVer}
                  onChange={(e) => {
                    setUserPickedVersion(true);
                    setMcVer(e.target.value);
                  }}
                  className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
                >
                  {versionList.map((v) => (
                    <option key={v} value={v}>
                      {v}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1">
                  Memory ({(memoryMb / 1024).toFixed(1)} GB)
                </label>
                <input
                  type="range"
                  min={2048}
                  max={settings?.totalSystemMemoryMb ?? 16384}
                  step={512}
                  value={memoryMb}
                  onChange={(e) => setMemoryMb(Number(e.target.value))}
                  className="w-full accent-emerald-500 mt-2.5"
                />
              </div>
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-300 mb-1.5">
                Modloader
              </label>
              <div className="grid grid-cols-5 gap-1.5">
                {LOADERS.map((ld) => (
                  <button
                    key={ld.id}
                    type="button"
                    onClick={() => setLoader(ld.id)}
                    className={`py-2 px-2 rounded-xl border text-xs font-bold text-center transition cursor-pointer ${
                      loader === ld.id
                        ? "bg-emerald-500/20 border-emerald-500 text-emerald-300"
                        : "bg-slate-950 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {ld.label}
                  </button>
                ))}
              </div>
            </div>

            {loader !== "vanilla" && (
              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1">
                  {loader.toUpperCase()} Version
                </label>
                <select
                  value={loaderVer}
                  onChange={(e) => setLoaderVer(e.target.value)}
                  className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-slate-200 focus:outline-none focus:border-emerald-500"
                >
                  <option value="">Latest Recommended (Auto)</option>
                  {loaderVersions.slice(0, 50).map((lv) => (
                    <option key={lv} value={lv}>
                      {lv}
                    </option>
                  ))}
                </select>
              </div>
            )}

            <label className="flex items-center gap-2 text-xs text-slate-300 pt-1 cursor-pointer">
              <input
                type="checkbox"
                checked={preDownload}
                onChange={(e) => setPreDownload(e.target.checked)}
                className="accent-emerald-500 w-4 h-4"
              />
              <span>Download game & modloader files immediately upon creation</span>
            </label>

            <div className="flex items-center justify-end gap-2.5 pt-2">
              <button
                type="button"
                onClick={() => setShowCreateModal(false)}
                className="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs font-semibold text-slate-300 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-xs font-bold text-slate-950 cursor-pointer"
              >
                Create Installation
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
