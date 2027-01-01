import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  Play,
  Square,
  FolderOpen,
  Plus,
  Search,
  RefreshCw,
  ArrowUpCircle,
  Trash2,
  Download,
  CheckCircle2,
  Loader2,
  Link2,
  Sparkles,
  KeyRound,
  AlertTriangle,
  FolderPlus,
  DownloadCloud,
  Package,
  Copy,
  Share2,
  Clock,
  Camera,
  Globe,
  Compass,
  ListFilter,
  ShieldCheck,
  Wifi,
  WifiOff,
  Users,
  Archive,
  RotateCcw,
  MonitorUp,
} from "lucide-react";
import {
  useLauncherStore,
  type InstallationSubTab,
} from "../stores/launcherStore";
import { IconPicker, ProfileIcon } from "../components/ProfileIcon";
import { ContentDetailModal } from "../components/ContentDetailModal";
import { ConfigEditorPanel } from "../components/ConfigEditorPanel";
import { formatPlaytime } from "./InstallationsPage";
import type {
  ContentType,
  ModLoaderType,
  SavedServerEntry,
  ScreenshotEntry,
  ServerLiveStatus,
  UnifiedSearchItem,
  WorldBackupEntry,
  WorldSaveEntry,
} from "../types";

const SUB_TABS: { id: InstallationSubTab; label: string }[] = [
  { id: "mods", label: "Mods" },
  { id: "add-content", label: "+ Add Content" },
  { id: "resourcepacks", label: "Resource Packs" },
  { id: "shaders", label: "Shader Packs" },
  { id: "worlds", label: "Worlds & Servers" },
  { id: "configs", label: "Configs" },
  { id: "screenshots", label: "Screenshots" },
  { id: "instance-settings", label: "Version & Settings" },
  { id: "logs", label: "Minecraft Log" },
];

const ADD_CATEGORIES: { id: ContentType; label: string }[] = [
  { id: "mod", label: "Mods" },
  { id: "resourcepack", label: "Resource Packs" },
  { id: "shader", label: "Shader Packs" },
  { id: "datapack", label: "Worlds / Datapacks" },
];

const SOURCE_FILTERS: {
  id: "all" | "modrinth" | "curseforge" | "github";
  label: string;
}[] = [
  { id: "all", label: "All Sources (Modrinth + CF + GH)" },
  { id: "modrinth", label: "Modrinth" },
  { id: "curseforge", label: "CurseForge" },
  { id: "github", label: "GitHub" },
];

function formatDownloads(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

function formatProviderLabel(source: string): string {
  switch (source.toLowerCase()) {
    case "modrinth":
      return "Modrinth";
    case "curseforge":
      return "CurseForge";
    case "github":
      return "GitHub";
    default:
      return "Unknown";
  }
}

export function InstallationDetailPage() {
  const profiles = useLauncherStore((s) => s.profiles);
  const openInstallationId = useLauncherStore((s) => s.openInstallationId);
  const installationTab = useLauncherStore((s) => s.installationTab);
  const setInstallationTab = useLauncherStore((s) => s.setInstallationTab);
  const closeInstallation = useLauncherStore((s) => s.closeInstallation);
  const launchInstallation = useLauncherStore((s) => s.launchInstallation);
  const runModPreflightScan = useLauncherStore((s) => s.runModPreflightScan);
  const stopRunningGame = useLauncherStore((s) => s.stopRunningGame);
  const prepareInstallationFiles = useLauncherStore((s) => s.prepareInstallationFiles);
  const duplicateInstallation = useLauncherStore((s) => s.duplicateInstallation);
  const exportInstallation = useLauncherStore((s) => s.exportInstallation);
  const setProfileAutoBackup = useLauncherStore((s) => s.setProfileAutoBackup);
  const createDesktopShortcut = useLauncherStore((s) => s.createDesktopShortcut);
  const launchingProfileId = useLauncherStore((s) => s.launchingProfileId);
  const runningProfileId = useLauncherStore((s) => s.runningProfileId);
  const openFolder = useLauncherStore((s) => s.openFolder);
  const updateInstallation = useLauncherStore((s) => s.updateInstallation);
  const deleteInstallation = useLauncherStore((s) => s.deleteInstallation);
  const showToast = useLauncherStore((s) => s.showToast);

  const installedItems = useLauncherStore((s) => s.installedItems);
  const checkingUpdates = useLauncherStore((s) => s.checkingUpdates);
  const toggleInstalledItem = useLauncherStore((s) => s.toggleInstalledItem);
  const deleteInstalledItem = useLauncherStore((s) => s.deleteInstalledItem);
  const importFilesToInstallation = useLauncherStore((s) => s.importFilesToInstallation);
  const checkForUpdates = useLauncherStore((s) => s.checkForUpdates);
  const updateAllContent = useLauncherStore((s) => s.updateAllContent);

  const addQuery = useLauncherStore((s) => s.addQuery);
  const addContentType = useLauncherStore((s) => s.addContentType);
  const addSourceFilter = useLauncherStore((s) => s.addSourceFilter);
  const strictVersionFilter = useLauncherStore((s) => s.strictVersionFilter);
  const addResults = useLauncherStore((s) => s.addResults);
  const addLoading = useLauncherStore((s) => s.addLoading);
  const installingIds = useLauncherStore((s) => s.installingIds);
  const setAddFilter = useLauncherStore((s) => s.setAddFilter);
  const searchForInstallation = useLauncherStore((s) => s.searchForInstallation);
  const installToOpenInstallation = useLauncherStore((s) => s.installToOpenInstallation);
  const installDirectUrlToOpenInstallation = useLauncherStore(
    (s) => s.installDirectUrlToOpenInstallation
  );

  const settings = useLauncherStore((s) => s.settings);
  const mcVersions = useLauncherStore((s) => s.mcVersions);
  const logs = useLauncherStore((s) => s.logs);
  const lastCrash = useLauncherStore((s) => s.lastCrash);
  const clearCrash = useLauncherStore((s) => s.clearCrash);
  const setActiveSection = useLauncherStore((s) => s.setActiveSection);

  const profile = profiles.find((p) => p.id === openInstallationId);

  const [localFilter, setLocalFilter] = useState("");
  const [directUrl, setDirectUrl] = useState("");
  const [chosenSrcMap, setChosenSrcMap] = useState<Record<string, string>>({});

  // Detail & Version Picker Modal state for Mods / Shaders / Resource Packs
  const [detailModalState, setDetailModalState] = useState<{
    item: UnifiedSearchItem;
    initialView: "overview" | "versions";
  } | null>(null);

  // Worlds, World Backups, Servers (with Live Status Ping) & Screenshots state
  const [worlds, setWorlds] = useState<WorldSaveEntry[]>([]);
  const [worldBackups, setWorldBackups] = useState<WorldBackupEntry[]>([]);
  const [busyWorldKey, setBusyWorldKey] = useState<string | null>(null);
  const [servers, setServers] = useState<SavedServerEntry[]>([]);
  const [serverStatuses, setServerStatuses] = useState<Record<string, ServerLiveStatus>>({});
  const [pingingServers, setPingingServers] = useState(false);
  const [scanningMods, setScanningMods] = useState(false);
  const [newSrvName, setNewSrvName] = useState("");
  const [newSrvAddr, setNewSrvAddr] = useState("");
  const [screenshots, setScreenshots] = useState<ScreenshotEntry[]>([]);
  const [zoomScreenshot, setZoomScreenshot] = useState<ScreenshotEntry | null>(null);

  const refreshServerStatuses = async (serverList: SavedServerEntry[]) => {
    if (serverList.length === 0) {
      setServerStatuses({});
      return;
    }
    setPingingServers(true);
    try {
      const results = await invoke<ServerLiveStatus[]>("ping_minecraft_servers", {
        addresses: serverList.map((s) => s.address),
      });
      const map: Record<string, ServerLiveStatus> = {};
      for (const r of results) {
        map[r.address.toLowerCase()] = r;
      }
      setServerStatuses(map);
    } catch {
      // ignore ping errors
    } finally {
      setPingingServers(false);
    }
  };

  // Instance Settings Form state
  const [cfgName, setCfgName] = useState("");
  const [cfgIcon, setCfgIcon] = useState("builtin:grass");
  const [cfgMcVer, setCfgMcVer] = useState("26.4.1");
  const [cfgLoader, setCfgLoader] = useState<ModLoaderType>("fabric");
  const [cfgLoaderVer, setCfgLoaderVer] = useState("");
  const [cfgLoaderVers, setCfgLoaderVers] = useState<string[]>([]);
  const [cfgMemory, setCfgMemory] = useState(4096);
  const [cfgJvmArgs, setCfgJvmArgs] = useState("");
  const [cfgJavaPath, setCfgJavaPath] = useState("");

  useEffect(() => {
    if (!profile) return;
    setCfgName(profile.name);
    setCfgIcon(profile.icon || "builtin:grass");
    setCfgMcVer(profile.gameVersion);
    setCfgLoader(profile.loader);
    setCfgLoaderVer(profile.loaderVersion || "");
    setCfgMemory(profile.memoryMb);
    setCfgJvmArgs(profile.jvmArgs || "");
    setCfgJavaPath(profile.javaPath || "");
  }, [profile?.id]);

  const reloadWorldsAndBackups = async (pid: string) => {
    invoke<WorldSaveEntry[]>("list_profile_worlds", { profileId: pid })
      .then(setWorlds)
      .catch(() => setWorlds([]));
    invoke<WorldBackupEntry[]>("list_world_backups", { profileId: pid })
      .then(setWorldBackups)
      .catch(() => setWorldBackups([]));
  };

  useEffect(() => {
    if (!profile) return;
    if (installationTab === "worlds") {
      reloadWorldsAndBackups(profile.id);
      invoke<SavedServerEntry[]>("list_profile_servers", { profileId: profile.id })
        .then((list) => {
          setServers(list);
          refreshServerStatuses(list);
        })
        .catch(() => setServers([]));
    } else if (installationTab === "screenshots") {
      invoke<ScreenshotEntry[]>("list_profile_screenshots", { profileId: profile.id })
        .then(setScreenshots)
        .catch(() => setScreenshots([]));
    }
  }, [installationTab, profile?.id]);

  useEffect(() => {
    if (installationTab !== "instance-settings" || cfgLoader === "vanilla") {
      setCfgLoaderVers([]);
      return;
    }
    let cancelled = false;
    invoke<string[]>("get_modloader_versions", {
      loader: cfgLoader,
      gameVersion: cfgMcVer,
    })
      .then((list) => {
        if (!cancelled) setCfgLoaderVers(list);
      })
      .catch(() => {
        if (!cancelled) setCfgLoaderVers([]);
      });
    return () => {
      cancelled = true;
    };
  }, [installationTab, cfgLoader, cfgMcVer]);

  useEffect(() => {
    if (installationTab === "add-content" && profile) {
      searchForInstallation();
    }
  }, [
    installationTab,
    addContentType,
    addSourceFilter,
    strictVersionFilter,
    profile?.id,
    profile?.gameVersion,
    profile?.loader,
  ]);

  if (!profile) {
    return null;
  }

  const isLaunching = launchingProfileId === profile.id;
  const isRunning = runningProfileId === profile.id;
  const updatableCount = installedItems.filter((i) => i.hasUpdate).length;
  const hasCurseforgeKey = Boolean(settings?.curseforgeApiKey?.trim());

  const versionOptions =
    mcVersions.length > 0
      ? mcVersions.map((v) => v.id)
      : [
          profile.gameVersion,
          "26.4.1",
          "26.4",
          "26.3",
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

  const handleExportCurrent = async () => {
    const safeName = profile.name.replace(/[^a-zA-Z0-9_\- ]/g, "").trim() || "modpack";
    const dest = await save({
      defaultPath: `${safeName}.mrpack`,
      filters: [
        { name: "Modrinth Modpack (.mrpack)", extensions: ["mrpack"] },
        { name: "Prism / MultiMC Instance (.zip)", extensions: ["zip"] },
      ],
    });
    if (dest) {
      await exportInstallation(profile.id, dest);
    }
  };

  const handleBrowseLocal = async (targetType: ContentType) => {
    const exts = targetType === "mod" ? ["jar"] : ["zip"];
    const picked = await open({
      multiple: true,
      filters: [{ name: `${targetType} files`, extensions: exts }],
    });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    await importFilesToInstallation(paths, targetType);
  };

  const isItemInstalled = (item: UnifiedSearchItem) => {
    return installedItems.some(
      (inst) =>
        item.sources.some(
          (s) => s.source === inst.source && s.projectId === inst.sourceProjectId
        ) || inst.name.toLowerCase() === item.title.toLowerCase()
    );
  };

  const renderInstalledCategoryView = (
    types: ContentType[],
    subfolder: string,
    addType: ContentType,
    addLabel: string
  ) => {
    const list = installedItems.filter(
      (it) =>
        types.includes(it.contentType) &&
        (!localFilter.trim() ||
          it.name.toLowerCase().includes(localFilter.toLowerCase()) ||
          it.fileName.toLowerCase().includes(localFilter.toLowerCase()) ||
          it.versionName.toLowerCase().includes(localFilter.toLowerCase()))
    );

    return (
      <div className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative w-full sm:w-72">
            <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              value={localFilter}
              onChange={(e) => setLocalFilter(e.target.value)}
              placeholder="Filter installed items..."
              className="w-full bg-[#111623] border border-slate-800 rounded-xl pl-8 pr-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
            />
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => handleBrowseLocal(addType)}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
            >
              <FolderPlus className="w-3.5 h-3.5 text-amber-400" />
              Add Local File
            </button>

            <button
              onClick={() => openFolder(profile.id, subfolder)}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5 text-cyan-400" />
              Open {subfolder}
            </button>

            {addType === "mod" && (
              <button
                onClick={async () => {
                  setScanningMods(true);
                  await runModPreflightScan(profile.id, true);
                  setScanningMods(false);
                }}
                disabled={scanningMods || list.length === 0}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-40 text-emerald-300 border border-emerald-500/30 text-xs font-semibold cursor-pointer"
                title="Scan installed mod JARs for conflicts, missing dependencies, and loader mismatches"
              >
                {scanningMods ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <ShieldCheck className="w-3.5 h-3.5" />
                )}
                Scan Conflicts
              </button>
            )}

            <button
              onClick={checkForUpdates}
              disabled={checkingUpdates || list.length === 0}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-40 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdates ? "animate-spin" : ""}`} />
              Check Updates
            </button>

            {updatableCount > 0 && (
              <button
                onClick={updateAllContent}
                disabled={checkingUpdates}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold text-xs cursor-pointer"
              >
                <ArrowUpCircle className="w-3.5 h-3.5" />
                Update All ({updatableCount})
              </button>
            )}

            <button
              onClick={() => setInstallationTab("add-content", addType)}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5 stroke-[2.5]" />
              {addLabel}
            </button>
          </div>
        </div>

        {list.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-10 text-center space-y-3">
            <div className="text-sm font-bold text-slate-200">
              No items installed in this category for "{profile.name}"
            </div>
            <p className="text-xs text-slate-400">
              Click "{addLabel}" to search Modrinth, CurseForge & GitHub, or drag & drop files onto
              this window.
            </p>
            <button
              onClick={() => setInstallationTab("add-content", addType)}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              {addLabel}
            </button>
          </div>
        ) : (
          <div className="rounded-xl border border-slate-800 overflow-hidden bg-[#0f141f]">
            <table className="w-full text-left border-collapse">
              <thead>
                <tr className="border-b border-slate-800 text-[11px] uppercase text-slate-400 bg-slate-900/80">
                  <th className="py-2.5 pl-4 pr-2 w-10"></th>
                  <th className="py-2.5 px-3">Name</th>
                  <th className="py-2.5 px-3">Version</th>
                  <th className="py-2.5 px-3">Last Modified</th>
                  <th className="py-2.5 px-3">Provider</th>
                  <th className="py-2.5 px-3.5 text-right w-14"></th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70 text-xs">
                {list.map((item) => {
                  const provider = formatProviderLabel(item.source);
                  return (
                    <tr
                      key={item.id}
                      className={`hover:bg-slate-800/45 transition ${
                        !item.enabled ? "opacity-50" : ""
                      }`}
                    >
                      <td className="py-2 pl-4 pr-2">
                        <input
                          type="checkbox"
                          checked={item.enabled}
                          onChange={() => toggleInstalledItem(item.id, !item.enabled)}
                          className="w-4 h-4 rounded accent-emerald-500 cursor-pointer"
                        />
                      </td>

                      <td className="py-2 px-3">
                        <div className="flex items-center gap-3">
                          {item.iconUrl ? (
                            <img
                              src={item.iconUrl}
                              alt={item.name}
                              className="w-9 h-9 rounded-md object-contain bg-slate-900/90 border border-slate-800 shrink-0"
                            />
                          ) : (
                            <div className="w-9 h-9 rounded-md bg-slate-900 border border-slate-800 flex items-center justify-center text-slate-500 shrink-0">
                              <Package className="w-4 h-4" />
                            </div>
                          )}

                          <div className="min-w-0">
                            <div
                              className="font-semibold text-[13px] text-slate-100 truncate max-w-[300px]"
                              title={item.fileName}
                            >
                              {item.name}
                            </div>
                            {item.hasUpdate && (
                              <span className="text-[10px] font-bold text-amber-300">
                                Update available: {item.latestVersionName}
                              </span>
                            )}
                          </div>
                        </div>
                      </td>

                      <td className="py-2 px-3 text-slate-300 font-mono text-xs truncate max-w-[180px]">
                        {item.versionName}
                      </td>

                      <td className="py-2 px-3 text-slate-400 whitespace-nowrap">
                        {item.modifiedAt || "-"}
                      </td>

                      <td className="py-2 px-3">
                        <span
                          className={`text-xs font-medium ${
                            provider === "Modrinth"
                              ? "text-emerald-300"
                              : provider === "CurseForge"
                              ? "text-orange-300"
                              : provider === "GitHub"
                              ? "text-cyan-300"
                              : "text-slate-400"
                          }`}
                        >
                          {provider}
                        </span>
                      </td>

                      <td className="py-2 px-3.5 text-right">
                        <button
                          onClick={() => deleteInstalledItem(item.id)}
                          className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 cursor-pointer"
                          title="Remove from installation"
                        >
                          <Trash2 className="w-4 h-4" />
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    );
  };

  return (
    <div className="h-full flex flex-col">
      {/* Sticky Installation Header */}
      <div className="shrink-0 bg-[#0d1119] border-b border-slate-800/90 px-6 pt-4">
        <div className="flex flex-wrap items-center justify-between gap-4 pb-4">
          <div className="flex items-center gap-3.5 min-w-0">
            <button
              onClick={closeInstallation}
              className="p-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 hover:text-white transition cursor-pointer"
              title="Back to Installations"
            >
              <ArrowLeft className="w-4 h-4" />
            </button>

            <ProfileIcon icon={profile.icon} className="w-12 h-12" textClassName="text-2xl" />

            <div className="min-w-0">
              <h1 className="text-lg font-extrabold text-white truncate">{profile.name}</h1>
              <div className="flex items-center gap-2 text-xs text-slate-400 mt-0.5 flex-wrap">
                <span className="uppercase font-bold text-emerald-400">{profile.loader}</span>
                {profile.loaderVersion && (
                  <span className="text-slate-500">({profile.loaderVersion})</span>
                )}
                <span>•</span>
                <span className="text-slate-200 font-semibold">
                  Minecraft {profile.gameVersion}
                </span>
                <span>•</span>
                <span>{profile.modCount} Mods</span>
                <span>•</span>
                <span className="inline-flex items-center gap-1 text-slate-300">
                  <Clock className="w-3 h-3 text-emerald-400" />
                  Played {formatPlaytime(profile.playtimeSeconds)}
                </span>
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              onClick={() => createDesktopShortcut(profile.id)}
              className="p-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 hover:text-emerald-300 cursor-pointer"
              title="Create Windows Desktop Shortcut"
            >
              <MonitorUp className="w-4 h-4" />
            </button>

            <button
              onClick={() => duplicateInstallation(profile.id)}
              className="p-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 hover:text-cyan-300 cursor-pointer"
              title="Duplicate Installation"
            >
              <Copy className="w-4 h-4" />
            </button>

            <button
              onClick={handleExportCurrent}
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-slate-300 hover:text-amber-300 border border-slate-800 text-xs font-semibold cursor-pointer"
              title="Export Installation as .mrpack or Prism .zip"
            >
              <Share2 className="w-3.5 h-3.5 text-amber-400" />
              Export
            </button>

            <button
              onClick={() => prepareInstallationFiles(profile.id)}
              className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-900 hover:bg-slate-800 text-slate-300 border border-slate-800 text-xs font-semibold transition cursor-pointer"
              title="Download or verify game, Java & modloader files"
            >
              <DownloadCloud className="w-4 h-4 text-cyan-400" />
              Verify
            </button>

            <button
              onClick={() => setInstallationTab("add-content", "mod")}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-emerald-300 border border-emerald-500/30 text-xs font-bold transition cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              Add Content
            </button>

            <button
              onClick={() => openFolder(profile.id)}
              className="p-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-300 cursor-pointer"
              title="Open installation folder"
            >
              <FolderOpen className="w-4 h-4" />
            </button>

            {isRunning ? (
              <button
                onClick={() => stopRunningGame(profile.id)}
                className="flex items-center gap-2 px-6 py-2 rounded-xl bg-rose-500 hover:bg-rose-400 text-white font-extrabold text-xs shadow-lg shadow-rose-500/20 transition cursor-pointer"
              >
                <Square className="w-3.5 h-3.5 fill-current" />
                <span>Stop Game</span>
              </button>
            ) : (
              <button
                disabled={isLaunching}
                onClick={() => launchInstallation(profile.id)}
                className="flex items-center gap-2 px-6 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-extrabold text-xs shadow-lg shadow-emerald-500/20 transition cursor-pointer"
              >
                {isLaunching ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span>Launching...</span>
                  </>
                ) : (
                  <>
                    <Play className="w-4 h-4 fill-current" />
                    <span>Play</span>
                  </>
                )}
              </button>
            )}
          </div>
        </div>

        {/* Sub-Tabs */}
        <div className="flex items-center gap-1 overflow-x-auto">
          {SUB_TABS.map((t) => {
            const active = installationTab === t.id;
            const isAdd = t.id === "add-content";
            return (
              <button
                key={t.id}
                onClick={() => setInstallationTab(t.id)}
                className={`px-3.5 py-2.5 text-xs font-bold border-b-2 whitespace-nowrap transition cursor-pointer ${
                  active
                    ? "border-emerald-400 text-emerald-300"
                    : isAdd
                    ? "border-transparent text-cyan-300 hover:text-cyan-200"
                    : "border-transparent text-slate-400 hover:text-slate-200"
                }`}
              >
                {t.id === "mods" ? `Mods (${profile.modCount})` : t.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Sub-Tab Body */}
      <div className="flex-1 overflow-y-auto p-6">
        {installationTab === "mods" &&
          renderInstalledCategoryView(["mod"], "mods", "mod", "Add Mods")}

        {installationTab === "resourcepacks" &&
          renderInstalledCategoryView(
            ["resourcepack"],
            "resourcepacks",
            "resourcepack",
            "Add Resource Packs"
          )}

        {installationTab === "shaders" &&
          renderInstalledCategoryView(["shader"], "shaderpacks", "shader", "Add Shaders")}

        {/* WORLDS, SERVERS QUICK JOIN & DATAPACKS TAB */}
        {installationTab === "worlds" && (
          <div className="space-y-7">
            {/* 1. Multiplayer Servers — Live Status Ping & 1-Click Quick Join */}
            <section className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                    <Globe className="w-4 h-4 text-cyan-400" />
                    Multiplayer Servers — Live Status &amp; 1-Click Join
                  </h2>
                  <p className="text-xs text-slate-400">
                    Synced with Minecraft's <code className="text-slate-300">servers.dat</code>.
                    View live player count, ping, MOTD &amp; icon — click Join to launch directly into the server!
                  </p>
                </div>

                {servers.length > 0 && (
                  <button
                    type="button"
                    disabled={pingingServers}
                    onClick={() => refreshServerStatuses(servers)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 disabled:opacity-50 border border-slate-700 text-xs font-bold text-cyan-300 cursor-pointer"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 ${pingingServers ? "animate-spin" : ""}`} />
                    <span>{pingingServers ? "Pinging..." : "Refresh Status"}</span>
                  </button>
                )}
              </div>

              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  if (!newSrvAddr.trim()) return;
                  try {
                    const next = await invoke<SavedServerEntry[]>("add_profile_server", {
                      profileId: profile.id,
                      name: newSrvName,
                      address: newSrvAddr,
                    });
                    setServers(next);
                    setNewSrvName("");
                    setNewSrvAddr("");
                    showToast("Server added & synced to servers.dat!", "success");
                    refreshServerStatuses(next);
                  } catch (err) {
                    showToast(String(err), "error");
                  }
                }}
                className="flex flex-wrap items-center gap-2"
              >
                <input
                  value={newSrvName}
                  onChange={(e) => setNewSrvName(e.target.value)}
                  placeholder="Server Name (e.g. Survival SMP)"
                  className="w-48 bg-[#101522] border border-slate-800 rounded-xl px-3 py-1.5 text-xs text-white focus:outline-none focus:border-emerald-500"
                />
                <input
                  value={newSrvAddr}
                  onChange={(e) => setNewSrvAddr(e.target.value)}
                  placeholder="Server Address (e.g. play.hypixel.net or 127.0.0.1:25565)"
                  className="flex-1 min-w-[220px] bg-[#101522] border border-slate-800 rounded-xl px-3 py-1.5 text-xs text-white focus:outline-none focus:border-emerald-500"
                />
                <button
                  type="submit"
                  className="px-4 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-bold text-cyan-300 cursor-pointer"
                >
                  + Add Server
                </button>
              </form>

              {servers.length > 0 && (
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
                  {servers.map((srv) => {
                    const live = serverStatuses[srv.address.toLowerCase()];
                    const pingColor =
                      live?.latencyMs == null
                        ? "text-slate-400"
                        : live.latencyMs <= 70
                        ? "text-emerald-400"
                        : live.latencyMs <= 160
                        ? "text-amber-300"
                        : "text-rose-400";

                    return (
                      <div
                        key={srv.address}
                        className="rounded-xl border border-slate-800 bg-[#101521] p-3.5 flex flex-col justify-between gap-2.5"
                      >
                        <div className="flex items-start justify-between gap-3">
                          <div className="flex items-start gap-3 min-w-0">
                            {live?.faviconDataUrl ? (
                              <img
                                src={live.faviconDataUrl}
                                alt={srv.name}
                                style={{ imageRendering: "pixelated" }}
                                className="w-12 h-12 rounded-xl border border-slate-700 bg-slate-950 shrink-0"
                              />
                            ) : (
                              <div className="w-12 h-12 rounded-xl border border-slate-800 bg-slate-900 flex items-center justify-center shrink-0">
                                <Globe className="w-5 h-5 text-cyan-400" />
                              </div>
                            )}

                            <div className="min-w-0">
                              <div className="flex items-center gap-2 flex-wrap">
                                <span className="font-bold text-sm text-white truncate">
                                  {srv.name}
                                </span>
                                {live ? (
                                  live.online ? (
                                    <span className="inline-flex items-center gap-1 text-[10px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/35">
                                      <Wifi className="w-2.5 h-2.5" />
                                      Online
                                    </span>
                                  ) : (
                                    <span className="inline-flex items-center gap-1 text-[10px] font-bold px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-300 border border-rose-500/35">
                                      <WifiOff className="w-2.5 h-2.5" />
                                      Offline
                                    </span>
                                  )
                                ) : pingingServers ? (
                                  <span className="text-[10px] text-slate-500">Pinging...</span>
                                ) : null}
                              </div>

                              <div className="text-[11px] font-mono text-slate-400 truncate mt-0.5">
                                {srv.address}
                              </div>

                              {live?.online && live.motdClean && (
                                <div
                                  className="text-[11px] text-slate-300 line-clamp-1 mt-1"
                                  title={live.motdClean}
                                >
                                  {live.motdClean}
                                </div>
                              )}
                            </div>
                          </div>

                          <button
                            onClick={async () => {
                              const next = await invoke<SavedServerEntry[]>(
                                "remove_profile_server",
                                {
                                  profileId: profile.id,
                                  address: srv.address,
                                }
                              );
                              setServers(next);
                            }}
                            className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 cursor-pointer shrink-0"
                            title="Remove server"
                          >
                            <Trash2 className="w-4 h-4" />
                          </button>
                        </div>

                        <div className="flex items-center justify-between gap-2 pt-2 border-t border-slate-800/80">
                          <div className="flex items-center gap-3 text-[11px] min-w-0 flex-wrap">
                            {live?.online ? (
                              <>
                                {live.playersOnline != null && (
                                  <span className="inline-flex items-center gap-1 text-slate-200 font-semibold">
                                    <Users className="w-3 h-3 text-emerald-400" />
                                    {live.playersOnline.toLocaleString()}
                                    {live.playersMax != null
                                      ? ` / ${live.playersMax.toLocaleString()}`
                                      : ""}
                                  </span>
                                )}
                                {live.latencyMs != null && (
                                  <span className={`font-mono font-bold ${pingColor}`}>
                                    {live.latencyMs} ms
                                  </span>
                                )}
                                {live.versionName && (
                                  <span className="text-[10px] px-1.5 py-0.5 rounded bg-slate-800 text-slate-300 truncate max-w-[140px]">
                                    {live.versionName}
                                  </span>
                                )}
                              </>
                            ) : (
                              <span className="text-[11px] text-slate-500 truncate">
                                {live?.error || "Click Refresh Status to ping"}
                              </span>
                            )}
                          </div>

                          <button
                            disabled={isLaunching}
                            onClick={() =>
                              launchInstallation(profile.id, {
                                kind: "server",
                                value: srv.address,
                              })
                            }
                            className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-extrabold text-xs cursor-pointer shrink-0"
                          >
                            <Play className="w-3 h-3 fill-current" />
                            Join
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {/* 2. Singleplayer World Saves Quick Play + Backup Manager */}
            <section className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                    <Compass className="w-4 h-4 text-emerald-400" />
                    Singleplayer Worlds ({worlds.length})
                  </h2>
                  <p className="text-xs text-slate-400">
                    Quick Play directly into any world, create instant .zip backups, or enable pre-launch auto-backups
                  </p>
                </div>

                <div className="flex items-center gap-2 flex-wrap">
                  <button
                    type="button"
                    onClick={() =>
                      setProfileAutoBackup(profile.id, !(profile.autoBackupWorlds ?? false))
                    }
                    className={`flex items-center gap-2 px-3 py-1.5 rounded-xl border text-xs font-bold cursor-pointer transition ${
                      profile.autoBackupWorlds
                        ? "bg-emerald-500/15 border-emerald-500/45 text-emerald-300"
                        : "bg-slate-900 border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                    title="Automatically create a safety .zip backup of your recent worlds right before Minecraft launches"
                  >
                    <Archive className="w-3.5 h-3.5" />
                    <span>
                      Auto-Backup Before Launch: {profile.autoBackupWorlds ? "ON" : "OFF"}
                    </span>
                  </button>

                  <button
                    onClick={() => openFolder(profile.id, "saves")}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-cyan-400" />
                    Open saves
                  </button>
                </div>
              </div>

              {worlds.length === 0 ? (
                <div className="rounded-xl border border-dashed border-slate-800 bg-[#0d121c] p-6 text-center text-xs text-slate-400">
                  No singleplayer worlds saved in this installation yet.
                </div>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {worlds.map((w) => {
                    const sizeMb = w.sizeBytes
                      ? `${(w.sizeBytes / (1024 * 1024)).toFixed(1)} MB`
                      : null;
                    const busy = busyWorldKey === w.folderName;
                    return (
                      <div
                        key={w.folderName}
                        className="rounded-xl border border-slate-800 bg-[#101521] p-3.5 flex flex-col gap-3"
                      >
                        <div className="flex items-center justify-between gap-3">
                          <div className="flex items-center gap-3 min-w-0">
                            <ProfileIcon
                              icon={w.iconDataUrl || "builtin:grass"}
                              className="w-11 h-11"
                            />
                            <div className="min-w-0">
                              <div className="font-bold text-sm text-white truncate">
                                {w.displayName}
                              </div>
                              <div className="text-[11px] text-slate-400 truncate">
                                {w.folderName}
                                {sizeMb ? ` • ${sizeMb}` : ""} • {w.modifiedAt}
                              </div>
                            </div>
                          </div>

                          <button
                            disabled={isLaunching}
                            onClick={() =>
                              launchInstallation(profile.id, {
                                kind: "world",
                                value: w.folderName,
                              })
                            }
                            className="shrink-0 flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                          >
                            <Play className="w-3 h-3 fill-current" />
                            Play World
                          </button>
                        </div>

                        <div className="flex items-center justify-end gap-1.5 pt-2 border-t border-slate-800/80">
                          <button
                            disabled={busy}
                            onClick={async () => {
                              setBusyWorldKey(w.folderName);
                              try {
                                const bk = await invoke<WorldBackupEntry>(
                                  "backup_profile_world",
                                  { profileId: profile.id, worldFolder: w.folderName }
                                );
                                await reloadWorldsAndBackups(profile.id);
                                showToast(`Backed up "${w.displayName}" (${bk.fileName})`, "success");
                              } catch (err) {
                                showToast(String(err), "error");
                              } finally {
                                setBusyWorldKey(null);
                              }
                            }}
                            className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-emerald-300 text-[11px] font-semibold cursor-pointer disabled:opacity-40"
                          >
                            {busy ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <Archive className="w-3 h-3" />
                            )}
                            Backup (.zip)
                          </button>

                          <button
                            disabled={busy}
                            onClick={async () => {
                              setBusyWorldKey(w.folderName);
                              try {
                                const copyName = await invoke<string>("duplicate_profile_world", {
                                  profileId: profile.id,
                                  worldFolder: w.folderName,
                                });
                                await reloadWorldsAndBackups(profile.id);
                                showToast(`Duplicated world as "${copyName}"`, "success");
                              } catch (err) {
                                showToast(String(err), "error");
                              } finally {
                                setBusyWorldKey(null);
                              }
                            }}
                            className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-slate-800 hover:bg-slate-700 text-cyan-300 text-[11px] font-semibold cursor-pointer disabled:opacity-40"
                          >
                            <Copy className="w-3 h-3" />
                            Duplicate
                          </button>

                          <button
                            disabled={busy}
                            onClick={async () => {
                              if (!confirm(`Delete world "${w.displayName}" permanently?`)) return;
                              setBusyWorldKey(w.folderName);
                              try {
                                await invoke("delete_profile_world", {
                                  profileId: profile.id,
                                  worldFolder: w.folderName,
                                });
                                await reloadWorldsAndBackups(profile.id);
                                showToast(`Deleted world "${w.displayName}"`, "info");
                              } catch (err) {
                                showToast(String(err), "error");
                              } finally {
                                setBusyWorldKey(null);
                              }
                            }}
                            className="p-1.5 rounded-lg bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-300 cursor-pointer disabled:opacity-40"
                            title="Delete World"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              {/* Saved World Backups (.zip) */}
              {worldBackups.length > 0 && (
                <div className="rounded-xl border border-slate-800 bg-[#0d121c] p-4 space-y-2.5 mt-2">
                  <div className="flex items-center justify-between">
                    <h3 className="text-xs font-extrabold text-slate-200 flex items-center gap-1.5">
                      <Archive className="w-3.5 h-3.5 text-amber-400" />
                      World Backups ({worldBackups.length})
                    </h3>
                    <button
                      onClick={() => openFolder(profile.id, "world-backups")}
                      className="text-[11px] font-semibold text-cyan-400 hover:text-cyan-300 cursor-pointer"
                    >
                      Open Backups Folder
                    </button>
                  </div>

                  <div className="space-y-1.5 max-h-56 overflow-y-auto pr-1">
                    {worldBackups.map((bk) => (
                      <div
                        key={bk.fileName}
                        className="rounded-lg bg-slate-900/80 border border-slate-800 px-3 py-2 flex items-center justify-between gap-2 text-xs"
                      >
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="font-bold text-slate-200 truncate">
                              {bk.worldFolder}
                            </span>
                            <span
                              className={`text-[9px] uppercase font-bold px-1.5 py-0.5 rounded ${
                                bk.isAuto
                                  ? "bg-cyan-500/15 text-cyan-300"
                                  : "bg-emerald-500/15 text-emerald-300"
                              }`}
                            >
                              {bk.isAuto ? "Auto" : "Manual"}
                            </span>
                          </div>
                          <div className="text-[10px] text-slate-500 truncate">
                            {bk.fileName} • {(bk.sizeBytes / (1024 * 1024)).toFixed(2)} MB •{" "}
                            {bk.createdAt}
                          </div>
                        </div>

                        <div className="flex items-center gap-1.5 shrink-0">
                          <button
                            onClick={async () => {
                              try {
                                const restored = await invoke<string>("restore_world_backup", {
                                  profileId: profile.id,
                                  backupFileName: bk.fileName,
                                });
                                await reloadWorldsAndBackups(profile.id);
                                showToast(
                                  `Restored world "${restored}" (previous save auto-snapshotted)`,
                                  "success"
                                );
                              } catch (err) {
                                showToast(String(err), "error");
                              }
                            }}
                            className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/35 text-amber-300 text-[11px] font-bold cursor-pointer"
                          >
                            <RotateCcw className="w-3 h-3" />
                            Restore
                          </button>

                          <button
                            onClick={async () => {
                              await invoke("delete_world_backup", {
                                profileId: profile.id,
                                backupFileName: bk.fileName,
                              });
                              await reloadWorldsAndBackups(profile.id);
                            }}
                            className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 cursor-pointer"
                            title="Delete backup"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </section>

            {/* 3. Installed Datapacks / Downloaded Worlds */}
            <section className="space-y-3 pt-2 border-t border-slate-800/80">
              <h2 className="text-sm font-extrabold text-white">
                Installed Datapacks & Downloaded Maps
              </h2>
              {renderInstalledCategoryView(
                ["world", "datapack"],
                "saves",
                "datapack",
                "Browse Worlds / Datapacks"
              )}
            </section>
          </div>
        )}

        {/* IN-APP MOD CONFIG EDITOR TAB */}
        {installationTab === "configs" && <ConfigEditorPanel profileId={profile.id} />}

        {/* SCREENSHOTS GALLERY TAB */}
        {installationTab === "screenshots" && (
          <div className="space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-sm font-extrabold text-white flex items-center gap-2">
                  <Camera className="w-4 h-4 text-emerald-400" />
                  In-Game Screenshots ({screenshots.length})
                </h2>
                <p className="text-xs text-slate-400">
                  Press <code className="text-slate-300">F2</code> in Minecraft to capture
                  screenshots. Click any image to view fullscreen.
                </p>
              </div>

              <button
                onClick={() => openFolder(profile.id, "screenshots")}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs font-semibold text-slate-200 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5 text-cyan-400" />
                Open Screenshots Folder
              </button>
            </div>

            {screenshots.length === 0 ? (
              <div className="rounded-2xl border border-dashed border-slate-800 bg-[#0d121c] p-14 text-center space-y-2">
                <Camera className="w-8 h-8 text-slate-600 mx-auto" />
                <div className="text-sm font-bold text-slate-300">No Screenshots Yet</div>
                <p className="text-xs text-slate-500">
                  Screenshots taken with F2 inside "{profile.name}" will appear here automatically.
                </p>
              </div>
            ) : (
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                {screenshots.map((shot) => (
                  <div
                    key={shot.fileName}
                    className="group rounded-xl overflow-hidden border border-slate-800 bg-[#101521] flex flex-col"
                  >
                    <button
                      type="button"
                      onClick={() => setZoomScreenshot(shot)}
                      className="aspect-video w-full overflow-hidden bg-slate-950 cursor-zoom-in"
                    >
                      <img
                        src={shot.dataUrl}
                        alt={shot.fileName}
                        className="w-full h-full object-cover group-hover:scale-105 transition duration-200"
                      />
                    </button>
                    <div className="px-3 py-2 flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="text-xs font-bold text-slate-200 truncate">
                          {shot.fileName}
                        </div>
                        <div className="text-[10px] text-slate-500">
                          {shot.modifiedAt} • {shot.sizeKb} KB
                        </div>
                      </div>
                      <button
                        onClick={async () => {
                          await invoke("delete_profile_screenshot", {
                            profileId: profile.id,
                            fileName: shot.fileName,
                          });
                          setScreenshots((prev) =>
                            prev.filter((s) => s.fileName !== shot.fileName)
                          );
                        }}
                        className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 cursor-pointer"
                        title="Delete screenshot"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* IN-INSTALLATION UNIFIED CONTENT BROWSER (with Click-for-Details & Version Picker!) */}
        {installationTab === "add-content" && (
          <div className="space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-1.5 flex-wrap">
                {ADD_CATEGORIES.map((cat) => (
                  <button
                    key={cat.id}
                    onClick={() => setAddFilter({ addContentType: cat.id })}
                    className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer transition ${
                      addContentType === cat.id
                        ? "bg-emerald-500 text-slate-950"
                        : "bg-slate-900 text-slate-400 hover:text-slate-200 border border-slate-800"
                    }`}
                  >
                    {cat.label}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-3">
                <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={strictVersionFilter}
                    onChange={(e) => setAddFilter({ strictVersionFilter: e.target.checked })}
                    className="accent-emerald-500"
                  />
                  <span>
                    Compatible with{" "}
                    <strong className="text-emerald-300 uppercase">
                      {profile.loader} {profile.gameVersion}
                    </strong>{" "}
                    only
                  </span>
                </label>

                {!hasCurseforgeKey && (
                  <button
                    onClick={() => setActiveSection("settings")}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-amber-500/10 border border-amber-500/30 text-amber-300 text-[11px] cursor-pointer"
                  >
                    <KeyRound className="w-3 h-3" />
                    Set CurseForge Key
                  </button>
                )}
              </div>
            </div>

            {/* Search Input & Source Filter */}
            <div className="flex flex-col lg:flex-row gap-2.5">
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  searchForInstallation();
                }}
                className="flex-1 flex items-center gap-2"
              >
                <div className="relative flex-1">
                  <Search className="w-4 h-4 text-slate-400 absolute left-3.5 top-1/2 -translate-y-1/2" />
                  <input
                    value={addQuery}
                    onChange={(e) => setAddFilter({ addQuery: e.target.value })}
                    placeholder={`Search ${addContentType}s across Modrinth, CurseForge & GitHub for "${profile.name}"...`}
                    className="w-full bg-[#101522] border border-slate-700/80 rounded-xl pl-10 pr-4 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
                  />
                </div>
                <button
                  type="submit"
                  className="px-5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  Search
                </button>
              </form>

              <div className="flex items-center gap-1.5 flex-wrap">
                {SOURCE_FILTERS.map((sf) => (
                  <button
                    key={sf.id}
                    onClick={() => setAddFilter({ addSourceFilter: sf.id })}
                    className={`px-2.5 py-2 rounded-xl text-xs font-semibold border cursor-pointer ${
                      addSourceFilter === sf.id
                        ? "bg-slate-800 border-emerald-500/60 text-emerald-300"
                        : "bg-[#101522] border-slate-800 text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {sf.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Direct GitHub / URL Bar */}
            <div className="rounded-xl bg-[#10141f] border border-slate-800 p-2.5 flex flex-col sm:flex-row items-center gap-2">
              <span className="flex items-center gap-1.5 text-xs text-slate-300 font-semibold shrink-0">
                <Link2 className="w-3.5 h-3.5 text-cyan-400" />
                Direct URL / GitHub:
              </span>
              <input
                value={directUrl}
                onChange={(e) => setDirectUrl(e.target.value)}
                placeholder="Paste https://github.com/owner/repo or a direct .jar / .zip URL"
                className="flex-1 w-full bg-slate-950 border border-slate-800 rounded-lg px-3 py-1.5 text-xs text-slate-200 focus:outline-none focus:border-cyan-500"
              />
              <button
                disabled={!directUrl.trim()}
                onClick={async () => {
                  await installDirectUrlToOpenInstallation(directUrl, addContentType);
                  setDirectUrl("");
                }}
                className="px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 disabled:opacity-40 text-cyan-300 border border-cyan-500/30 text-xs font-semibold cursor-pointer shrink-0"
              >
                Install URL
              </button>
            </div>

            {/* Results */}
            {addLoading ? (
              <div className="py-16 flex flex-col items-center justify-center gap-2.5 text-slate-400">
                <Loader2 className="w-7 h-7 animate-spin text-emerald-400" />
                <span className="text-xs">Searching and merging results across all platforms...</span>
              </div>
            ) : addResults.length === 0 ? (
              <div className="py-14 text-center rounded-2xl border border-slate-800 bg-[#0e131d] text-xs text-slate-400">
                No matching content found for {profile.loader.toUpperCase()} {profile.gameVersion}
              </div>
            ) : (
              <div className="space-y-2.5">
                {addResults.map((item) => {
                  const installed = isItemInstalled(item);
                  const busy = Boolean(installingIds[item.unifiedId]);
                  const chosenSrc =
                    chosenSrcMap[item.unifiedId] ?? item.sources[0]?.source ?? "modrinth";
                  const supportsModal = chosenSrc === "modrinth" || chosenSrc === "curseforge";

                  return (
                    <div
                      key={item.unifiedId}
                      onClick={() =>
                        supportsModal &&
                        setDetailModalState({ item, initialView: "overview" })
                      }
                      className="group rounded-xl border border-slate-800/90 bg-[#101521] hover:border-emerald-500/40 px-4 py-3 flex items-center justify-between gap-4 transition cursor-pointer"
                    >
                      <div className="flex items-center gap-3.5 min-w-0">
                        {item.iconUrl ? (
                          <img
                            src={item.iconUrl}
                            alt={item.title}
                            className="w-12 h-12 rounded-xl object-cover bg-slate-900 border border-slate-800 shrink-0"
                          />
                        ) : (
                          <div className="w-12 h-12 rounded-xl bg-slate-900 border border-slate-800 flex items-center justify-center font-bold text-emerald-400 text-lg shrink-0">
                            {item.title.slice(0, 1)}
                          </div>
                        )}

                        <div className="min-w-0 space-y-1">
                          <div className="flex items-center gap-2 flex-wrap">
                            <span className="font-bold text-sm text-white group-hover:text-emerald-300 transition truncate">
                              {item.title}
                            </span>
                            <span className="text-[11px] text-slate-400">by {item.author}</span>
                            <span className="text-[11px] text-slate-500">
                              • ⬇ {formatDownloads(item.totalDownloads)}
                            </span>
                          </div>
                          <p className="text-xs text-slate-400 line-clamp-1">
                            {item.description}
                          </p>
                          <div className="flex items-center gap-1.5 flex-wrap">
                            {item.sources.map((s) => (
                              <span
                                key={`${s.source}:${s.projectId}`}
                                className={`text-[10px] font-bold px-2 py-0.5 rounded border ${
                                  s.source === "modrinth"
                                    ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                                    : s.source === "curseforge"
                                    ? "bg-orange-500/15 text-orange-300 border-orange-500/30"
                                    : "bg-slate-800 text-slate-200 border-slate-700"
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
                          </div>
                        </div>
                      </div>

                      <div
                        className="flex items-center gap-2 shrink-0"
                        onClick={(e) => e.stopPropagation()}
                      >
                        {item.sources.length > 1 && !installed && (
                          <select
                            value={chosenSrc}
                            onChange={(e) =>
                              setChosenSrcMap((m) => ({
                                ...m,
                                [item.unifiedId]: e.target.value,
                              }))
                            }
                            className="bg-slate-900 border border-slate-700 rounded-lg px-2 py-1.5 text-[11px] text-slate-200"
                          >
                            {item.sources.map((s) => (
                              <option key={s.source} value={s.source}>
                                {s.source}
                              </option>
                            ))}
                          </select>
                        )}

                        {supportsModal && (
                          <button
                            type="button"
                            onClick={() =>
                              setDetailModalState({ item, initialView: "versions" })
                            }
                            className="flex items-center gap-1 px-2.5 py-1.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-200 border border-slate-700 text-xs font-semibold cursor-pointer"
                            title="Choose specific version or view screenshots"
                          >
                            <ListFilter className="w-3.5 h-3.5 text-cyan-400" />
                            <span>Versions</span>
                          </button>
                        )}

                        {installed ? (
                          <span className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 text-xs font-bold">
                            <CheckCircle2 className="w-3.5 h-3.5" />
                            Installed
                          </span>
                        ) : (
                          <button
                            disabled={busy}
                            onClick={() => installToOpenInstallation(item, chosenSrc)}
                            className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 font-bold text-xs cursor-pointer transition"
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
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* PER-INSTALLATION VERSION & SETTINGS TAB */}
        {installationTab === "instance-settings" && (
          <div className="max-w-2xl space-y-5">
            <div className="rounded-2xl border border-slate-800 bg-[#101521] p-6 space-y-4">
              <h2 className="text-base font-bold text-white">
                Installation Settings (Icon, Version, Modloader & Java Override)
              </h2>

              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1.5">
                  Installation Icon
                </label>
                <IconPicker
                  value={cfgIcon}
                  onChange={setCfgIcon}
                  onError={(msg) => showToast(msg, "error")}
                />
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Installation Name
                  </label>
                  <input
                    value={cfgName}
                    onChange={(e) => setCfgName(e.target.value)}
                    className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3.5 py-2 text-xs text-white"
                  />
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Minecraft Version
                  </label>
                  <select
                    value={cfgMcVer}
                    onChange={(e) => setCfgMcVer(e.target.value)}
                    className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-white"
                  >
                    {versionOptions.map((v) => (
                      <option key={v} value={v}>
                        {v}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-semibold text-slate-300 mb-1">
                    Modloader
                  </label>
                  <select
                    value={cfgLoader}
                    onChange={(e) => setCfgLoader(e.target.value as ModLoaderType)}
                    className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-white uppercase"
                  >
                    <option value="fabric">Fabric</option>
                    <option value="forge">Forge</option>
                    <option value="neoforge">NeoForge</option>
                    <option value="quilt">Quilt</option>
                    <option value="vanilla">Vanilla</option>
                  </select>
                </div>

                {cfgLoader !== "vanilla" && (
                  <div>
                    <label className="block text-xs font-semibold text-slate-300 mb-1">
                      {cfgLoader.toUpperCase()} Version
                    </label>
                    <select
                      value={cfgLoaderVer}
                      onChange={(e) => setCfgLoaderVer(e.target.value)}
                      className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs text-white"
                    >
                      <option value="">Latest Recommended</option>
                      {cfgLoaderVers.slice(0, 50).map((lv) => (
                        <option key={lv} value={lv}>
                          {lv}
                        </option>
                      ))}
                    </select>
                  </div>
                )}
              </div>

              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1">
                  Memory Allocation ({(cfgMemory / 1024).toFixed(1)} GB)
                </label>
                <input
                  type="range"
                  min={2048}
                  max={settings?.totalSystemMemoryMb ?? 16384}
                  step={512}
                  value={cfgMemory}
                  onChange={(e) => setCfgMemory(Number(e.target.value))}
                  className="w-full accent-emerald-500"
                />
              </div>

              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1">
                  Custom Java Executable Path (leave empty for Auto-Java 8/17/21/25)
                </label>
                <div className="flex gap-2">
                  <input
                    value={cfgJavaPath}
                    onChange={(e) => setCfgJavaPath(e.target.value)}
                    placeholder="Auto-detect / Auto-download Adoptium Java"
                    className="flex-1 bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs font-mono text-slate-300"
                  />
                  <button
                    type="button"
                    onClick={async () => {
                      const picked = await open({
                        multiple: false,
                        filters: [{ name: "java.exe", extensions: ["exe"] }],
                      });
                      if (typeof picked === "string" && picked) {
                        setCfgJavaPath(picked);
                      }
                    }}
                    className="px-3 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-xs text-slate-200 cursor-pointer"
                  >
                    Browse...
                  </button>
                </div>
              </div>

              <div>
                <label className="block text-xs font-semibold text-slate-300 mb-1">
                  Custom JVM Arguments (leave empty to use global launcher defaults)
                </label>
                <input
                  value={cfgJvmArgs}
                  onChange={(e) => setCfgJvmArgs(e.target.value)}
                  placeholder={settings?.customJvmArgs ?? "-XX:+UseG1GC"}
                  className="w-full bg-slate-950 border border-slate-800 rounded-xl px-3 py-2 text-xs font-mono text-slate-300"
                />
              </div>

              <div className="flex items-center justify-between pt-3 border-t border-slate-800">
                <button
                  type="button"
                  onClick={() => deleteInstallation(profile.id)}
                  className="px-4 py-2 rounded-xl bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/30 text-xs font-bold cursor-pointer"
                >
                  Delete Installation
                </button>

                <button
                  type="button"
                  onClick={() =>
                    updateInstallation(
                      profile.id,
                      cfgName.trim() || profile.name,
                      cfgMcVer,
                      cfgLoader,
                      cfgLoaderVer || null,
                      cfgIcon,
                      cfgMemory,
                      cfgJvmArgs.trim() || null,
                      cfgJavaPath.trim() || null
                    )
                  }
                  className="px-6 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                >
                  Save Changes
                </button>
              </div>
            </div>
          </div>
        )}

        {/* PER-INSTALLATION MINECRAFT LOG & SMART CRASH FIXER */}
        {installationTab === "logs" && (
          <div className="space-y-4">
            {lastCrash && lastCrash.profileId === profile.id && (
              <div className="rounded-2xl border border-rose-500/40 bg-rose-950/25 p-4 space-y-2.5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2 text-rose-300 font-bold text-sm">
                    <AlertTriangle className="w-4 h-4 text-rose-400" />
                    <span>{lastCrash.summary}</span>
                  </div>
                  <button
                    onClick={clearCrash}
                    className="text-xs text-slate-400 hover:text-white cursor-pointer"
                  >
                    Dismiss
                  </button>
                </div>
                <pre className="text-xs font-mono text-slate-300 bg-slate-950/80 p-3 rounded-xl overflow-x-auto">
                  {lastCrash.detail}
                </pre>
                {lastCrash.suggestedModQuery && (
                  <button
                    onClick={async () => {
                      setAddFilter({
                        addContentType: "mod",
                        addQuery: lastCrash.suggestedModQuery!,
                      });
                      setInstallationTab("add-content", "mod");
                      await searchForInstallation(lastCrash.suggestedModQuery!);
                    }}
                    className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs cursor-pointer"
                  >
                    + Search & Install "{lastCrash.suggestedModQuery}" Now
                  </button>
                )}
              </div>
            )}

            <div className="h-[440px] rounded-2xl bg-[#07090e] border border-slate-800 p-4 font-mono text-xs overflow-y-auto space-y-1">
              {logs.length === 0 ? (
                <div className="h-full flex items-center justify-center text-slate-600">
                  Press Play to stream live Minecraft logs for "{profile.name}"
                </div>
              ) : (
                logs.map((entry, i) => (
                  <div
                    key={i}
                    className={`break-all ${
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
        )}
      </div>

      {/* Mod / Shader / Resource Pack Detail & Version Selector Modal */}
      {detailModalState && (
        <ContentDetailModal
          item={detailModalState.item}
          profile={profile}
          initialView={detailModalState.initialView}
          onClose={() => setDetailModalState(null)}
        />
      )}

      {/* Fullscreen Screenshot Lightbox */}
      {zoomScreenshot && (
        <div
          onClick={() => setZoomScreenshot(null)}
          className="fixed inset-0 z-50 bg-black/90 backdrop-blur-sm flex flex-col items-center justify-center p-6 cursor-zoom-out"
        >
          <img
            src={zoomScreenshot.dataUrl}
            alt={zoomScreenshot.fileName}
            className="max-w-full max-h-[82vh] rounded-2xl border border-slate-700 shadow-2xl"
          />
          <div className="mt-3 text-xs text-slate-300 font-semibold">
            {zoomScreenshot.fileName} • {zoomScreenshot.modifiedAt}
          </div>
        </div>
      )}
    </div>
  );
}
