import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type {
  CloudInstallationEntry,
  ContentType,
  CrashReportAdvice,
  DownloadProgressEvent,
  GameLogEvent,
  GameProfile,
  GoogleDriveStatus,
  InstalledContent,
  JavaRuntimeStatus,
  LauncherSettings,
  LauncherUpdateInfo,
  MinecraftVersionEntry,
  ModLoaderType,
  ModPreflightReport,
  ModpackVersionEntry,
  PerformanceHardwareProfile,
  PlayerAccount,
  QuickPlayTarget,
  UnifiedSearchItem,
} from "../types";

export type NavSection =
  | "installations"
  | "modpacks"
  | "skins"
  | "music"
  | "cloud-sync"
  | "console"
  | "settings";

export type InstallationSubTab =
  | "mods"
  | "add-content"
  | "resourcepacks"
  | "shaders"
  | "worlds"
  | "configs"
  | "screenshots"
  | "instance-settings"
  | "logs";

export interface LoadingModalState {
  profileId: string | null;
  mode: "install" | "launch";
  minimized: boolean;
}

interface LauncherStore {
  isBooting: boolean;
  bootStage: string;

  activeSection: NavSection;
  profiles: GameProfile[];
  openInstallationId: string | null;
  installationTab: InstallationSubTab;

  accounts: PlayerAccount[];
  settings: LauncherSettings | null;
  hardwareProfile: PerformanceHardwareProfile | null;
  mcVersions: MinecraftVersionEntry[];
  includeSnapshots: boolean;
  javaStatuses: JavaRuntimeStatus[];

  installedItems: InstalledContent[];
  checkingUpdates: boolean;

  // Launcher Self-Update (GitHub Releases & Repo Manifest)
  launcherVersion: string;
  launcherUpdate: LauncherUpdateInfo | null;
  checkingLauncherUpdate: boolean;
  installingLauncherUpdate: boolean;
  updateModalOpen: boolean;

  // Google Drive Cloud Sync (GoSync)
  googleDriveStatus: GoogleDriveStatus | null;
  cloudInstallations: CloudInstallationEntry[];
  cloudLoading: boolean;
  cloudSigningIn: boolean;
  cloudBusyId: string | null;
  cloudError: string | null;

  // In-Installation "+ Add Content" Unified Browser state
  addQuery: string;
  addContentType: ContentType;
  addSourceFilter: "all" | "modrinth" | "curseforge" | "github";
  strictVersionFilter: boolean;
  addResults: UnifiedSearchItem[];
  addLoading: boolean;
  installingIds: Record<string, boolean>;

  // Standalone "Browse Modpacks" section state
  modpackQuery: string;
  modpackLoaderFilter: "all" | ModLoaderType;
  modpackVersionFilter: string;
  modpackResults: UnifiedSearchItem[];
  modpackLoading: boolean;

  // Runtime & Dedicated Loading Screen state
  isSigningInMicrosoft: boolean;
  activeDownload: DownloadProgressEvent | null;
  loadingModal: LoadingModalState | null;
  launchingProfileId: string | null;
  runningProfileId: string | null;
  logs: GameLogEvent[];
  lastCrash: CrashReportAdvice | null;
  preflightModal: {
    profileId: string;
    quickPlay?: QuickPlayTarget;
    report: ModPreflightReport;
  } | null;
  toast: { message: string; type: "success" | "error" | "info" } | null;

  // Navigation & Modal actions
  setActiveSection: (section: NavSection) => void;
  openInstallation: (id: string, initialTab?: InstallationSubTab) => Promise<void>;
  closeInstallation: () => void;
  setInstallationTab: (tab: InstallationSubTab, addType?: ContentType) => void;
  minimizeLoadingModal: () => void;
  restoreLoadingModal: () => void;

  showToast: (message: string, type?: "success" | "error" | "info") => void;
  clearCrash: () => void;
  clearLogs: () => void;
  initApp: () => Promise<void>;
  setIncludeSnapshots: (include: boolean) => Promise<void>;

  // Installation CRUD, Pre-Download & Launch
  createInstallation: (
    name: string,
    gameVersion: string,
    loader: ModLoaderType,
    loaderVersion: string | null,
    icon: string,
    memoryMb: number,
    preDownloadNow?: boolean
  ) => Promise<GameProfile | null>;
  prepareInstallationFiles: (profileId: string) => Promise<void>;
  updateInstallation: (
    id: string,
    name: string,
    gameVersion: string,
    loader: ModLoaderType,
    loaderVersion: string | null,
    icon: string | null,
    memoryMb: number,
    jvmArgs: string | null,
    javaPath: string | null
  ) => Promise<void>;
  deleteInstallation: (id: string) => Promise<void>;
  duplicateInstallation: (id: string) => Promise<void>;
  exportInstallation: (id: string, destPath: string) => Promise<void>;
  reorderInstallations: (orderedIds: string[]) => Promise<void>;
  setProfileGroup: (id: string, groupName: string | null) => Promise<void>;
  setProfileAutoBackup: (id: string, enabled: boolean) => Promise<void>;
  createDesktopShortcut: (id: string) => Promise<void>;
  importExternalInstances: (
    source: string,
    selectedIds: string[],
    customRoot?: string | null
  ) => Promise<void>;
  disableCulpritModAndRelaunch: (profileId: string, modHint: string) => Promise<void>;
  openFolder: (profileId: string, subfolder?: string) => Promise<void>;
  runModPreflightScan: (
    profileId: string,
    openModalIfIssues?: boolean
  ) => Promise<ModPreflightReport | null>;
  dismissPreflightModal: () => void;
  launchInstallation: (
    profileId: string,
    quickPlay?: QuickPlayTarget,
    skipPreflight?: boolean
  ) => Promise<void>;
  stopRunningGame: (profileId: string) => Promise<void>;

  // In-Installation "+ Add Content" Browser
  setAddFilter: (
    patch: Partial<{
      addQuery: string;
      addContentType: ContentType;
      addSourceFilter: "all" | "modrinth" | "curseforge" | "github";
      strictVersionFilter: boolean;
    }>
  ) => void;
  searchForInstallation: (overrideQuery?: string) => Promise<void>;
  installToOpenInstallation: (
    item: UnifiedSearchItem,
    preferredSource?: string
  ) => Promise<void>;
  installSpecificContentVersion: (
    item: UnifiedSearchItem,
    projectId: string,
    version: ModpackVersionEntry
  ) => Promise<void>;
  installDirectUrlToOpenInstallation: (
    urlOrRepo: string,
    contentType: ContentType
  ) => Promise<void>;

  // Modpack & Prism Importer
  setModpackFilter: (
    patch: Partial<{
      modpackQuery: string;
      modpackLoaderFilter: "all" | ModLoaderType;
      modpackVersionFilter: string;
    }>
  ) => void;
  searchModpacks: () => Promise<void>;
  installModpackFromHub: (item: UnifiedSearchItem, preferredSource?: string) => Promise<void>;
  installModpackSpecificVersion: (
    item: UnifiedSearchItem,
    version: ModpackVersionEntry,
    customName?: string
  ) => Promise<void>;
  importModpackArchive: (filePath: string) => Promise<void>;
  importFromPrismPaths: (instancePaths: string[]) => Promise<void>;

  // Installed content management inside open Installation
  refreshInstalledContent: () => Promise<void>;
  toggleInstalledItem: (itemId: string, enabled: boolean) => Promise<void>;
  deleteInstalledItem: (itemId: string) => Promise<void>;
  importFilesToInstallation: (paths: string[], contentType?: ContentType) => Promise<void>;
  checkForUpdates: () => Promise<void>;
  updateAllContent: () => Promise<void>;

  // Accounts & Settings
  signInWithMicrosoft: () => Promise<void>;
  createOfflinePlayer: (username: string) => Promise<void>;
  switchAccount: (id: string) => Promise<void>;
  deleteAccount: (id: string) => Promise<void>;
  reloadAccounts: () => Promise<void>;
  updateSettings: (next: LauncherSettings, silent?: boolean) => Promise<void>;
  togglePerformanceMode: (enabled: boolean) => Promise<void>;
  loadHardwareProfile: () => Promise<void>;
  refreshJavaStatuses: () => Promise<void>;
  installJava: (major: number) => Promise<void>;
  installGraalvm: (major: number) => Promise<void>;
  checkLauncherUpdate: (silent?: boolean, customRepo?: string) => Promise<void>;
  installLauncherUpdate: () => Promise<void>;
  openUpdateModal: () => void;
  closeUpdateModal: () => void;
  syncDiscordPresence: () => void;

  // Google Drive Cloud Sync actions
  loadGoogleDriveStatus: () => Promise<void>;
  saveGoogleDriveConfig: (clientId: string, clientSecret: string) => Promise<void>;
  importGoogleOAuthJson: (jsonPath: string) => Promise<void>;
  connectLocalGoogleDriveFolder: (folderPath: string) => Promise<void>;
  signInGoogleDrive: () => Promise<void>;
  signOutGoogleDrive: () => Promise<void>;
  refreshCloudInstallations: (silent?: boolean) => Promise<void>;
  uploadInstallationToDrive: (profileId: string, includeWorlds: boolean) => Promise<void>;
  downloadInstallationFromDrive: (fileId: string) => Promise<void>;
  deleteCloudInstallation: (fileId: string) => Promise<void>;
}

let listenersBound = false;

export const useLauncherStore = create<LauncherStore>((set, get) => ({
  isBooting: true,
  bootStage: "Initializing GoLauncher 1.3.0...",

  activeSection: "installations",
  profiles: [],
  openInstallationId: null,
  installationTab: "mods",

  accounts: [],
  settings: null,
  hardwareProfile: null,
  mcVersions: [],
  includeSnapshots: false,
  javaStatuses: [],

  installedItems: [],
  checkingUpdates: false,

  launcherVersion: "1.3.0",
  launcherUpdate: null,
  checkingLauncherUpdate: false,
  installingLauncherUpdate: false,
  updateModalOpen: false,

  googleDriveStatus: null,
  cloudInstallations: [],
  cloudLoading: false,
  cloudSigningIn: false,
  cloudBusyId: null,
  cloudError: null,

  addQuery: "",
  addContentType: "mod",
  addSourceFilter: "all",
  strictVersionFilter: true,
  addResults: [],
  addLoading: false,
  installingIds: {},

  modpackQuery: "",
  modpackLoaderFilter: "all",
  modpackVersionFilter: "",
  modpackResults: [],
  modpackLoading: false,

  isSigningInMicrosoft: false,
  activeDownload: null,
  loadingModal: null,
  launchingProfileId: null,
  runningProfileId: null,
  logs: [],
  lastCrash: null,
  preflightModal: null,
  toast: null,

  setActiveSection: (section) => {
    set({ activeSection: section });
    get().syncDiscordPresence();
  },

  openInstallation: async (id, initialTab = "mods") => {
    set({
      activeSection: "installations",
      openInstallationId: id,
      installationTab: initialTab,
      installedItems: [],
    });
    get().syncDiscordPresence();
    await get().refreshInstalledContent();
    if (initialTab === "add-content") {
      await get().searchForInstallation();
    }
  },

  closeInstallation: () => {
    set({ openInstallationId: null });
    get().syncDiscordPresence();
  },

  setInstallationTab: (tab, addType) => {
    set((s) => ({
      installationTab: tab,
      addContentType: addType ?? s.addContentType,
    }));
    get().syncDiscordPresence();
  },

  minimizeLoadingModal: () => {
    set((s) =>
      s.loadingModal ? { loadingModal: { ...s.loadingModal, minimized: true } } : {}
    );
  },

  restoreLoadingModal: () => {
    set((s) =>
      s.loadingModal
        ? { loadingModal: { ...s.loadingModal, minimized: false } }
        : s.activeDownload
        ? { loadingModal: { profileId: s.openInstallationId, mode: "install", minimized: false } }
        : {}
    );
  },

  showToast: (message, type = "info") => {
    set({ toast: { message, type } });
    setTimeout(() => {
      if (get().toast?.message === message) {
        set({ toast: null });
      }
    }, 4500);
  },

  clearCrash: () => set({ lastCrash: null }),
  clearLogs: () => set({ logs: [] }),

  setIncludeSnapshots: async (include) => {
    set({ includeSnapshots: include });
    try {
      const mcVersions = await invoke<MinecraftVersionEntry[]>("get_minecraft_versions", {
        includeSnapshots: include,
      });
      set({ mcVersions });
    } catch {
      // ignore
    }
  },

  initApp: async () => {
    set({ isBooting: true, bootStage: "Loading installations & accounts..." });

    if (!listenersBound) {
      listenersBound = true;

      listen<DownloadProgressEvent>("download-progress", (ev) => {
        const payload = ev.payload;
        if (payload.finished && !payload.error) {
          set({ activeDownload: payload });
          setTimeout(() => {
            if (
              get().activeDownload?.taskId === payload.taskId &&
              get().activeDownload?.finished
            ) {
              set({ activeDownload: null });
            }
          }, 1500);
        } else {
          set({ activeDownload: payload });
        }
      });

      listen<GameLogEvent>("game-log", (ev) => {
        set((s) => ({
          logs:
            s.logs.length > 600
              ? [...s.logs.slice(-500), ev.payload]
              : [...s.logs, ev.payload],
        }));
      });

      listen<GameLogEvent[]>("game-log-batch", (ev) => {
        const batch = ev.payload;
        if (!batch || batch.length === 0) return;
        set((s) => {
          const combined = [...s.logs, ...batch];
          return {
            logs: combined.length > 600 ? combined.slice(-500) : combined,
          };
        });
      });

      listen<{ profileId: string; status: string; exitCode?: number }>("game-status", (ev) => {
        if (ev.payload.status === "running") {
          set({
            runningProfileId: ev.payload.profileId,
            launchingProfileId: null,
            loadingModal: null,
          });
        } else {
          set({ runningProfileId: null, launchingProfileId: null });
          // Refresh profiles so accumulated playtime updates immediately!
          invoke<GameProfile[]>("list_profiles")
            .then((profiles) => set({ profiles }))
            .catch(() => {});
        }
      });

      listen<CrashReportAdvice>("game-crash", (ev) => {
        const crashedId = ev.payload.profileId;
        set({ loadingModal: null, launchingProfileId: null });
        if (get().openInstallationId === crashedId) {
          set({ lastCrash: ev.payload, installationTab: "logs" });
        } else {
          set({ lastCrash: ev.payload, activeSection: "console" });
        }
      });

      try {
        await getCurrentWebview().onDragDropEvent(async (event) => {
          if (event.payload.type === "drop" && event.payload.paths.length > 0) {
            const valid = event.payload.paths.filter((p) => {
              const low = p.toLowerCase();
              return low.endsWith(".jar") || low.endsWith(".zip") || low.endsWith(".mrpack");
            });
            if (valid.length === 0) return;

            const openId = get().openInstallationId;
            if (openId && get().activeSection === "installations") {
              await get().importFilesToInstallation(valid);
            } else if (valid[0].toLowerCase().endsWith(".mrpack")) {
              await get().importModpackArchive(valid[0]);
            } else {
              get().showToast(
                "Open an Installation first to drop .jar / .zip files, or drop a .mrpack to create a new Installation.",
                "info"
              );
            }
          }
        });
      } catch {
        // ignore outside webview
      }
    }

    try {
      // Fast critical DB queries (<10ms); Java probing & Mojang manifest run non-blocking in background!
      const [settings, profiles, accounts] = await Promise.all([
        invoke<LauncherSettings>("get_settings"),
        invoke<GameProfile[]>("list_profiles"),
        invoke<PlayerAccount[]>("list_accounts"),
      ]);

      set({ settings, profiles, accounts, isBooting: false });
      get().syncDiscordPresence();

      invoke<JavaRuntimeStatus[]>("get_java_statuses")
        .then((javaStatuses) => set({ javaStatuses }))
        .catch(() => {});

      invoke<MinecraftVersionEntry[]>("get_minecraft_versions", { includeSnapshots: false })
        .then((mcVersions) => set({ mcVersions }))
        .catch(() => {});

      invoke<string>("get_launcher_version")
        .then((v) => set({ launcherVersion: v }))
        .catch(() => {});

      invoke<PerformanceHardwareProfile>("get_performance_hardware_info")
        .then((hardwareProfile) => set({ hardwareProfile }))
        .catch(() => {});

      get().checkLauncherUpdate(true);

      // If launched via Windows Desktop Shortcut (`--launch-profile <id>`), auto-launch that installation!
      invoke<string | null>("consume_startup_launch_profile")
        .then((targetId) => {
          if (targetId && profiles.some((p) => p.id === targetId)) {
            get().launchInstallation(targetId);
          }
        })
        .catch(() => {});
    } catch (err) {
      set({ isBooting: false });
      get().showToast(`Failed to initialize launcher: ${String(err)}`, "error");
    }
  },

  createInstallation: async (
    name,
    gameVersion,
    loader,
    loaderVersion,
    icon,
    memoryMb,
    preDownloadNow = true
  ) => {
    try {
      const created = await invoke<GameProfile>("create_profile", {
        name,
        gameVersion,
        loader,
        loaderVersion,
        presetTag: null,
        icon,
        memoryMb,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().openInstallation(created.id, "mods");

      if (preDownloadNow) {
        await get().prepareInstallationFiles(created.id);
      } else {
        get().showToast(`Created installation "${created.name}"`, "success");
      }
      return created;
    } catch (err) {
      get().showToast(String(err), "error");
      return null;
    }
  },

  prepareInstallationFiles: async (profileId) => {
    set({
      loadingModal: { profileId, mode: "install", minimized: false },
    });
    try {
      await invoke("prepare_installation", { profileId });
      set({ loadingModal: null });
      get().showToast("Installation files downloaded and ready to play!", "success");
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Download failed: ${String(err)}`, "error");
    }
  },

  updateInstallation: async (
    id,
    name,
    gameVersion,
    loader,
    loaderVersion,
    icon,
    memoryMb,
    jvmArgs,
    javaPath
  ) => {
    try {
      await invoke<GameProfile>("update_profile", {
        id,
        name,
        gameVersion,
        loader,
        loaderVersion,
        icon,
        memoryMb,
        jvmArgs,
        javaPath,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      get().showToast("Installation settings saved", "success");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  deleteInstallation: async (id) => {
    try {
      await invoke("delete_profile", { id });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set((s) => ({
        profiles,
        openInstallationId: s.openInstallationId === id ? null : s.openInstallationId,
      }));
      get().showToast("Installation deleted", "info");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  duplicateInstallation: async (id) => {
    try {
      const cloned = await invoke<GameProfile>("duplicate_profile", {
        profileId: id,
        customName: null,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      get().showToast(`Duplicated as "${cloned.name}"!`, "success");
    } catch (err) {
      get().showToast(`Duplicate failed: ${String(err)}`, "error");
    }
  },

  exportInstallation: async (id, destPath) => {
    try {
      get().showToast("Exporting installation archive...", "info");
      await invoke("export_profile_archive", {
        profileId: id,
        destPath,
      });
      get().showToast("Installation exported successfully!", "success");
    } catch (err) {
      get().showToast(`Export failed: ${String(err)}`, "error");
    }
  },

  setProfileGroup: async (id, groupName) => {
    try {
      await invoke<GameProfile>("set_profile_group", {
        profileId: id,
        groupName,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      get().showToast(
        groupName ? `Moved to group "${groupName}"` : "Removed from group",
        "success"
      );
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  setProfileAutoBackup: async (id, enabled) => {
    try {
      await invoke<GameProfile>("set_profile_auto_backup", {
        profileId: id,
        enabled,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      get().showToast(
        enabled
          ? "Auto-Backup Worlds before launch enabled"
          : "Auto-Backup Worlds disabled",
        "info"
      );
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  createDesktopShortcut: async (id) => {
    try {
      const linkPath = await invoke<string>("create_desktop_shortcut", {
        profileId: id,
      });
      get().showToast(`Desktop shortcut created: ${linkPath.split("\\").pop()}`, "success");
    } catch (err) {
      get().showToast(`Shortcut failed: ${String(err)}`, "error");
    }
  },

  importExternalInstances: async (source, selectedIds, customRoot = null) => {
    if (selectedIds.length === 0) return;
    set({
      loadingModal: { profileId: null, mode: "install", minimized: false },
    });
    try {
      const imported = await invoke<GameProfile[]>("import_external_launcher_instances", {
        source,
        selectedIds,
        customRoot,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, loadingModal: null });
      get().showToast(`Imported ${imported.length} installation(s) successfully!`, "success");
      if (imported.length === 1) {
        await get().openInstallation(imported[0].id, "mods");
      }
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Import failed: ${String(err)}`, "error");
    }
  },

  disableCulpritModAndRelaunch: async (profileId, modHint) => {
    try {
      const disabledName = await invoke<string>("disable_culprit_mod", {
        profileId,
        modHint,
      });
      set({ lastCrash: null });
      get().showToast(`Disabled "${disabledName}" — relaunching...`, "success");
      if (get().openInstallationId === profileId) {
        await get().refreshInstalledContent();
      }
      await get().launchInstallation(profileId);
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  reorderInstallations: async (orderedIds) => {
    // Optimistically update local order first for zero-lag drag & drop
    const current = get().profiles;
    const byId = new Map(current.map((p) => [p.id, p]));
    const reordered: GameProfile[] = [];
    orderedIds.forEach((id, idx) => {
      const found = byId.get(id);
      if (found) {
        reordered.push({ ...found, sortOrder: idx });
        byId.delete(id);
      }
    });
    byId.forEach((rest) => reordered.push(rest));
    set({ profiles: reordered });

    try {
      await invoke("reorder_installations", { orderedIds });
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  openFolder: async (profileId, subfolder) => {
    await invoke("open_profile_folder", {
      profileId,
      subfolder: subfolder ?? null,
    });
  },

  runModPreflightScan: async (profileId, openModalIfIssues = true) => {
    try {
      const report = await invoke<ModPreflightReport>("check_profile_mod_conflicts", {
        profileId,
      });
      if (report.issues.length > 0) {
        if (openModalIfIssues) {
          set({ preflightModal: { profileId, report } });
        }
      } else if (openModalIfIssues) {
        get().showToast(
          `Mod check passed! Scanned ${report.scannedJars} mod(s) with zero conflicts or missing dependencies.`,
          "success"
        );
      }
      return report;
    } catch (err) {
      get().showToast(`Mod scan failed: ${String(err)}`, "error");
      return null;
    }
  },

  dismissPreflightModal: () => set({ preflightModal: null }),

  launchInstallation: async (profileId, quickPlay, skipPreflight = false) => {
    if (!skipPreflight) {
      try {
        const report = await invoke<ModPreflightReport>("check_profile_mod_conflicts", {
          profileId,
        });
        if (report.errorCount > 0) {
          set({ preflightModal: { profileId, quickPlay, report } });
          return;
        }
      } catch {
        // Non-blocking: proceed with launch if scan fails
      }
    }

    set({
      launchingProfileId: profileId,
      loadingModal: { profileId, mode: "launch", minimized: false },
      lastCrash: null,
      logs: [],
    });
    try {
      await invoke("launch_game", {
        profileId,
        quickPlay: quickPlay ?? null,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, loadingModal: null });
      get().showToast("Minecraft started!", "success");
    } catch (err) {
      set({ launchingProfileId: null, loadingModal: null });
      get().showToast(`Launch failed: ${String(err)}`, "error");
    }
  },

  stopRunningGame: async (profileId) => {
    try {
      await invoke("kill_running_game", { profileId });
      set({ runningProfileId: null, launchingProfileId: null });
      get().showToast("Stopped Minecraft process", "info");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  setAddFilter: (patch) => set((s) => ({ ...s, ...patch })),

  searchForInstallation: async (overrideQuery) => {
    const state = get();
    const profile = state.profiles.find((p) => p.id === state.openInstallationId);
    if (!profile) return;

    const query = overrideQuery !== undefined ? overrideQuery : state.addQuery;
    if (overrideQuery !== undefined) {
      set({ addQuery: overrideQuery });
    }

    set({ addLoading: true });
    try {
      const results = await invoke<UnifiedSearchItem[]>("search_hub", {
        query,
        contentType: state.addContentType,
        gameVersion: state.strictVersionFilter ? profile.gameVersion : null,
        loader:
          state.strictVersionFilter && state.addContentType === "mod"
            ? profile.loader
            : null,
        sourceFilter: state.addSourceFilter,
      });
      set({ addResults: results, addLoading: false });
    } catch (err) {
      set({ addLoading: false });
      get().showToast(`Search failed: ${String(err)}`, "error");
    }
  },

  installToOpenInstallation: async (item, preferredSource) => {
    const pid = get().openInstallationId;
    if (!pid) return;

    const chosen =
      item.sources.find((s) => s.source === preferredSource) ?? item.sources[0];
    if (!chosen) return;

    const fallbacks: [string, string][] = item.sources
      .filter((s) => s.source !== chosen.source)
      .map((s) => [s.source, s.projectId]);

    set((s) => ({
      installingIds: { ...s.installingIds, [item.unifiedId]: true },
    }));

    try {
      await invoke<InstalledContent[]>("install_hub_item", {
        profileId: pid,
        source: chosen.source,
        projectId: chosen.projectId,
        fallbackSources: fallbacks,
        contentType: item.contentType,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().refreshInstalledContent();
      get().showToast(`Installed "${item.title}"`, "success");
    } catch (err) {
      get().showToast(`Install failed: ${String(err)}`, "error");
    } finally {
      set((s) => {
        const next = { ...s.installingIds };
        delete next[item.unifiedId];
        return { installingIds: next };
      });
    }
  },

  installSpecificContentVersion: async (item, projectId, version) => {
    const pid = get().openInstallationId;
    if (!pid) return;

    set((s) => ({
      installingIds: { ...s.installingIds, [item.unifiedId]: true },
    }));

    try {
      await invoke<InstalledContent>("install_specific_content_file", {
        profileId: pid,
        contentType: item.contentType,
        source: version.source,
        projectId,
        versionId: version.versionId,
        versionName: version.versionNumber,
        title: item.title,
        fileName: version.fileName,
        downloadUrl: version.downloadUrl,
        sha512: version.sha512 ?? null,
        iconUrl: item.iconUrl ?? null,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().refreshInstalledContent();
      get().showToast(
        `Installed "${item.title}" (${version.versionNumber})!`,
        "success"
      );
    } finally {
      set((s) => {
        const next = { ...s.installingIds };
        delete next[item.unifiedId];
        return { installingIds: next };
      });
    }
  },

  installDirectUrlToOpenInstallation: async (urlOrRepo, contentType) => {
    const pid = get().openInstallationId;
    if (!pid || !urlOrRepo.trim()) return;
    try {
      await invoke<InstalledContent[]>("install_hub_item", {
        profileId: pid,
        source: "github",
        projectId: urlOrRepo.trim(),
        fallbackSources: [],
        contentType,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().refreshInstalledContent();
      get().showToast("Installed from URL / GitHub!", "success");
    } catch (err) {
      get().showToast(`URL install failed: ${String(err)}`, "error");
    }
  },

  setModpackFilter: (patch) => set((s) => ({ ...s, ...patch })),

  searchModpacks: async () => {
    const state = get();
    set({ modpackLoading: true });
    try {
      const results = await invoke<UnifiedSearchItem[]>("search_hub", {
        query: state.modpackQuery,
        contentType: "modpack",
        gameVersion: state.modpackVersionFilter || null,
        loader: state.modpackLoaderFilter === "all" ? null : state.modpackLoaderFilter,
        sourceFilter: "all",
      });
      set({ modpackResults: results, modpackLoading: false });
    } catch (err) {
      set({ modpackLoading: false });
      get().showToast(`Modpack search failed: ${String(err)}`, "error");
    }
  },

  installModpackSpecificVersion: async (item, version, customName) => {
    set((s) => ({
      installingIds: { ...s.installingIds, [item.unifiedId]: true },
      loadingModal: { profileId: null, mode: "install", minimized: false },
    }));

    try {
      const created = await invoke<GameProfile>("install_specific_modpack_version", {
        title: item.title,
        fileName: version.fileName,
        downloadUrl: version.downloadUrl,
        sha512: version.sha512 ?? null,
        iconUrl: item.iconUrl ?? null,
        customName: customName?.trim() || null,
      });

      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, activeSection: "installations", loadingModal: null });
      await get().openInstallation(created.id, "mods");
      get().showToast(
        `Installed "${created.name}" (${created.gameVersion})!`,
        "success"
      );
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Modpack install failed: ${String(err)}`, "error");
    } finally {
      set((s) => {
        const next = { ...s.installingIds };
        delete next[item.unifiedId];
        return { installingIds: next };
      });
    }
  },

  installModpackFromHub: async (item, preferredSource) => {
    const chosen =
      item.sources.find((s) => s.source === preferredSource) ?? item.sources[0];
    if (!chosen) return;

    const fallbacks: [string, string][] = item.sources
      .filter((s) => s.source !== chosen.source)
      .map((s) => [s.source, s.projectId]);

    set((s) => ({
      installingIds: { ...s.installingIds, [item.unifiedId]: true },
      loadingModal: { profileId: null, mode: "install", minimized: false },
    }));

    try {
      const state = get();
      const created = await invoke<GameProfile>("install_modpack_hub_item", {
        source: chosen.source,
        projectId: chosen.projectId,
        fallbackSources: fallbacks,
        gameVersion: state.modpackVersionFilter || null,
        loader: state.modpackLoaderFilter === "all" ? null : state.modpackLoaderFilter,
        iconUrl: item.iconUrl ?? null,
      });

      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, activeSection: "installations", loadingModal: null });
      await get().openInstallation(created.id, "mods");
      get().showToast(`Installed Modpack "${created.name}" (${created.gameVersion})!`, "success");
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Modpack install failed: ${String(err)}`, "error");
    } finally {
      set((s) => {
        const next = { ...s.installingIds };
        delete next[item.unifiedId];
        return { installingIds: next };
      });
    }
  },

  importFromPrismPaths: async (instancePaths) => {
    if (instancePaths.length === 0) return;
    set({ loadingModal: { profileId: null, mode: "install", minimized: false } });
    try {
      const imported = await invoke<GameProfile[]>("import_prism_instances", {
        instancePaths,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, activeSection: "installations", loadingModal: null });
      if (imported[0]) {
        await get().openInstallation(imported[0].id, "mods");
      }
      get().showToast(`Imported ${imported.length} Prism Launcher instance(s)!`, "success");
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Prism import failed: ${String(err)}`, "error");
    }
  },

  importModpackArchive: async (filePath) => {
    set({ loadingModal: { profileId: null, mode: "install", minimized: false } });
    try {
      const created = await invoke<GameProfile>("import_modpack_file", {
        filePath,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, loadingModal: null });
      await get().openInstallation(created.id, "mods");
      get().showToast(`Imported "${created.name}"!`, "success");
    } catch (err) {
      set({ loadingModal: null });
      get().showToast(`Modpack import failed: ${String(err)}`, "error");
    }
  },

  refreshInstalledContent: async () => {
    const pid = get().openInstallationId;
    if (!pid) return;
    try {
      const items = await invoke<InstalledContent[]>("list_profile_content", {
        profileId: pid,
      });
      set({ installedItems: items });
    } catch {
      // ignore
    }
  },

  toggleInstalledItem: async (itemId, enabled) => {
    const pid = get().openInstallationId;
    if (!pid) return;
    try {
      await invoke("toggle_profile_content", {
        profileId: pid,
        itemId,
        enabled,
      });
      await get().refreshInstalledContent();
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  deleteInstalledItem: async (itemId) => {
    const pid = get().openInstallationId;
    if (!pid) return;
    try {
      await invoke("delete_profile_content", {
        profileId: pid,
        itemId,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().refreshInstalledContent();
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  importFilesToInstallation: async (paths, contentType) => {
    const pid = get().openInstallationId;
    if (!pid || paths.length === 0) return;
    try {
      get().showToast(`Importing ${paths.length} file(s)...`, "info");
      await invoke("import_files_to_profile", {
        profileId: pid,
        filePaths: paths,
        contentType: contentType ?? null,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles });
      await get().refreshInstalledContent();
      get().showToast("Files imported successfully!", "success");
    } catch (err) {
      get().showToast(`Import failed: ${String(err)}`, "error");
    }
  },

  checkForUpdates: async () => {
    const pid = get().openInstallationId;
    if (!pid) return;
    set({ checkingUpdates: true });
    try {
      const checked = await invoke<InstalledContent[]>("check_updates", {
        profileId: pid,
      });
      const count = checked.filter((i) => i.hasUpdate).length;
      set({ installedItems: checked, checkingUpdates: false });
      get().showToast(
        count > 0 ? `${count} update(s) available` : "All installed content is up to date",
        count > 0 ? "info" : "success"
      );
    } catch (err) {
      set({ checkingUpdates: false });
      get().showToast(String(err), "error");
    }
  },

  updateAllContent: async () => {
    const pid = get().openInstallationId;
    if (!pid) return;
    set({ checkingUpdates: true });
    try {
      const updatedCount = await invoke<number>("update_all_content", {
        profileId: pid,
      });
      await get().refreshInstalledContent();
      set({ checkingUpdates: false });
      get().showToast(`Updated ${updatedCount} item(s)!`, "success");
    } catch (err) {
      set({ checkingUpdates: false });
      get().showToast(String(err), "error");
    }
  },

  signInWithMicrosoft: async () => {
    if (get().isSigningInMicrosoft) return;
    set({ isSigningInMicrosoft: true });
    try {
      const acc = await invoke<PlayerAccount>("login_microsoft_interactive");
      await get().reloadAccounts();
      get().showToast(`Signed in as "${acc.username}"!`, "success");
    } catch (err) {
      const msg = String(err);
      if (!msg.toLowerCase().includes("window closed")) {
        get().showToast(msg, "error");
      }
    } finally {
      set({ isSigningInMicrosoft: false });
    }
  },

  createOfflinePlayer: async (username) => {
    try {
      await invoke("add_offline_account", { username });
      await get().reloadAccounts();
      get().showToast(`Switched to offline account "${username}"`, "success");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  switchAccount: async (id) => {
    await invoke("set_active_account", { id });
    await get().reloadAccounts();
  },

  deleteAccount: async (id) => {
    await invoke("remove_account", { id });
    await get().reloadAccounts();
  },

  reloadAccounts: async () => {
    const accounts = await invoke<PlayerAccount[]>("list_accounts");
    set({ accounts });
  },

  updateSettings: async (next, silent = false) => {
    try {
      await invoke("save_settings", { settings: next });
      set({ settings: next });
      if (!silent) {
        get().showToast("Settings saved!", "success");
      }
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  togglePerformanceMode: async (enabled) => {
    const current = get().settings;
    if (!current) return;
    const next: LauncherSettings = { ...current, performanceMode: enabled };
    set({ settings: next });
    try {
      await invoke("save_settings", { settings: next });
      get().showToast(
        enabled
          ? "Performance Mode ON — OS, JVM, GPU & FPS optimizations active on launch!"
          : "Performance Mode OFF — Standard launch settings restored",
        enabled ? "success" : "info"
      );
    } catch (err) {
      set({ settings: current });
      get().showToast(String(err), "error");
    }
  },

  loadHardwareProfile: async () => {
    try {
      const hardwareProfile = await invoke<PerformanceHardwareProfile>(
        "get_performance_hardware_info"
      );
      set({ hardwareProfile });
    } catch {
      // ignore
    }
  },

  refreshJavaStatuses: async () => {
    const javaStatuses = await invoke<JavaRuntimeStatus[]>("get_java_statuses");
    set({ javaStatuses });
  },

  installJava: async (major) => {
    try {
      await invoke("install_java_version", { major });
      await get().refreshJavaStatuses();
      get().showToast(`Java ${major} installed!`, "success");
    } catch (err) {
      get().showToast(`Java ${major} install failed: ${String(err)}`, "error");
    }
  },

  installGraalvm: async (major) => {
    try {
      await invoke("install_graalvm_version", { major });
      await get().refreshJavaStatuses();
      get().showToast(
        `Oracle GraalVM ${major} Enterprise JIT installed & active!`,
        "success"
      );
    } catch (err) {
      get().showToast(`GraalVM ${major} install failed: ${String(err)}`, "error");
    }
  },

  openUpdateModal: () => set({ updateModalOpen: true }),
  closeUpdateModal: () => set({ updateModalOpen: false }),

  syncDiscordPresence: () => {
    const s = get();
    let details = "In GoLauncher";
    let statusLine = `Browsing Installations (${s.profiles.length} profiles)`;
    let iconUrl: string | null = null;

    if (s.activeSection === "installations") {
      const openProf = s.profiles.find((p) => p.id === s.openInstallationId);
      if (openProf) {
        iconUrl = openProf.icon ?? null;
        const loaderTag = openProf.loader.toUpperCase();
        switch (s.installationTab) {
          case "mods":
            details = `Managing ${openProf.name}`;
            statusLine = `Configuring Mods (${openProf.modCount}) • MC ${openProf.gameVersion} (${loaderTag})`;
            break;
          case "add-content":
            details = `Browsing Mods & Add-ons`;
            statusLine = `For ${openProf.name} • MC ${openProf.gameVersion} (${loaderTag})`;
            break;
          case "resourcepacks":
            details = `Managing ${openProf.name}`;
            statusLine = `Customizing Resource Packs • MC ${openProf.gameVersion}`;
            break;
          case "shaders":
            details = `Managing ${openProf.name}`;
            statusLine = `Configuring Shaders • MC ${openProf.gameVersion}`;
            break;
          case "worlds":
            details = `Managing ${openProf.name}`;
            statusLine = `Worlds & Multiplayer Servers • MC ${openProf.gameVersion}`;
            break;
          case "screenshots":
            details = `Managing ${openProf.name}`;
            statusLine = `Viewing Screenshots • MC ${openProf.gameVersion}`;
            break;
          case "instance-settings":
            details = `Tuning ${openProf.name}`;
            statusLine = `RAM & Java Options • MC ${openProf.gameVersion}`;
            break;
          case "logs":
            details = `Inspecting ${openProf.name}`;
            statusLine = `Viewing Instance Logs`;
            break;
        }
      }
    } else if (s.activeSection === "modpacks") {
      details = "Browsing Modpacks";
      statusLine = s.modpackQuery.trim()
        ? `Searching "${s.modpackQuery.trim()}" on Modrinth & CurseForge`
        : "Exploring Modrinth & CurseForge Hub";
    } else if (s.activeSection === "skins") {
      details = "In GoLauncher";
      statusLine = "Customizing 3D Skin & Capes";
    } else if (s.activeSection === "cloud-sync") {
      details = "In GoLauncher";
      statusLine = "Syncing Installations with Google Drive";
    } else if (s.activeSection === "console") {
      details = "In GoLauncher";
      statusLine = "Inspecting Live Console & Crash Analyzer";
    } else if (s.activeSection === "settings") {
      details = "In GoLauncher";
      statusLine = "Configuring Options & Player Accounts";
    }

    invoke("update_discord_presence", {
      details,
      statusLine,
      iconUrl,
    }).catch(() => {});
  },

  checkLauncherUpdate: async (silent = false, customRepo) => {
    if (get().checkingLauncherUpdate) return;
    set({ checkingLauncherUpdate: true });
    try {
      const info = await invoke<LauncherUpdateInfo>("check_launcher_update", {
        repo: customRepo?.trim() || null,
      });
      set({
        launcherUpdate: info,
        launcherVersion: info.currentVersion || get().launcherVersion,
        checkingLauncherUpdate: false,
        updateModalOpen: info.hasUpdate ? true : get().updateModalOpen,
      });
      if (info.hasUpdate) {
        get().showToast(
          `GoLauncher v${info.latestVersion} is ready to install!`,
          "info"
        );
      } else if (!silent) {
        get().showToast(
          `GoLauncher v${info.currentVersion} is up to date!`,
          "success"
        );
      }
    } catch (err) {
      set({ checkingLauncherUpdate: false });
      if (!silent) {
        get().showToast(`Update check failed: ${String(err)}`, "error");
      }
    }
  },

  installLauncherUpdate: async () => {
    const info = get().launcherUpdate;
    if (!info || !info.downloadUrl || !info.assetName) {
      get().showToast(
        "No Windows installer (.exe / .msi) attached to this GitHub Release yet.",
        "error"
      );
      return;
    }
    if (get().installingLauncherUpdate) return;
    set({ installingLauncherUpdate: true });
    try {
      get().showToast(`Downloading ${info.assetName}...`, "info");
      await invoke("install_launcher_update", {
        downloadUrl: info.downloadUrl,
        assetName: info.assetName,
      });
    } catch (err) {
      set({ installingLauncherUpdate: false });
      get().showToast(`Auto-update failed: ${String(err)}`, "error");
    }
  },

  loadGoogleDriveStatus: async () => {
    try {
      const status = await invoke<GoogleDriveStatus>("get_google_drive_status");
      set({ googleDriveStatus: status });
      if (status.connected) {
        get().refreshCloudInstallations(true);
      }
    } catch {
      // ignore initial check errors
    }
  },

  saveGoogleDriveConfig: async (clientId, clientSecret) => {
    try {
      const status = await invoke<GoogleDriveStatus>("save_google_drive_oauth_config", {
        clientId,
        clientSecret,
      });
      set({ googleDriveStatus: status });
      get().showToast("Google Drive OAuth settings saved!", "success");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  importGoogleOAuthJson: async (jsonPath) => {
    try {
      const status = await invoke<GoogleDriveStatus>("import_google_oauth_json", {
        jsonPath,
      });
      set({ googleDriveStatus: status });
      get().showToast("Imported Google OAuth JSON! Now click Sign in with Google Drive.", "success");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  connectLocalGoogleDriveFolder: async (folderPath) => {
    try {
      const status = await invoke<GoogleDriveStatus>("set_local_google_drive_folder", {
        folderPath,
      });
      set({ googleDriveStatus: status });
      if (status.connected) {
        get().showToast("Connected to Google Drive Sync folder!", "success");
        await get().refreshCloudInstallations(true);
      }
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  signInGoogleDrive: async () => {
    if (get().cloudSigningIn) return;
    set({ cloudSigningIn: true });
    try {
      const status = await invoke<GoogleDriveStatus>("sign_in_google_drive");
      set({ googleDriveStatus: status, cloudSigningIn: false });
      get().showToast(`Connected Google Drive (${status.email || "Signed in"})!`, "success");
      await get().refreshCloudInstallations(true);
    } catch (err) {
      set({ cloudSigningIn: false });
      get().showToast(String(err), "error");
    }
  },

  signOutGoogleDrive: async () => {
    try {
      const status = await invoke<GoogleDriveStatus>("sign_out_google_drive");
      set({ googleDriveStatus: status, cloudInstallations: [] });
      get().showToast("Disconnected from Google Drive", "info");
    } catch (err) {
      get().showToast(String(err), "error");
    }
  },

  refreshCloudInstallations: async (silent = false) => {
    set({ cloudLoading: true, cloudError: null });
    try {
      const list = await invoke<CloudInstallationEntry[]>("list_cloud_installations");
      set({ cloudInstallations: list, cloudLoading: false, cloudError: null });
      if (!silent) {
        get().showToast(`Synced ${list.length} installation(s) from Google Drive`, "success");
      }
    } catch (err) {
      const msg = String(err);
      set({ cloudLoading: false, cloudError: msg });
      if (!silent) {
        get().showToast(`Cloud sync error: ${msg}`, "error");
      }
    }
  },

  uploadInstallationToDrive: async (profileId, includeWorlds) => {
    set({ cloudBusyId: profileId, cloudError: null });
    try {
      const entry = await invoke<CloudInstallationEntry>("upload_installation_to_google_drive", {
        profileId,
        includeWorlds,
      });
      set((s) => ({
        cloudBusyId: null,
        cloudError: null,
        activeDownload: null,
        cloudInstallations: [
          entry,
          ...s.cloudInstallations.filter((c) => c.syncUuid !== entry.syncUuid && c.fileId !== entry.fileId),
        ],
      }));
      get().showToast(`Uploaded "${entry.profileName}" to Google Drive!`, "success");
    } catch (err) {
      const msg = String(err);
      set({ cloudBusyId: null, cloudError: msg, activeDownload: null });
      get().showToast(`Upload failed: ${msg}`, "error");
    }
  },

  downloadInstallationFromDrive: async (fileId) => {
    set({ cloudBusyId: fileId, cloudError: null });
    try {
      const profile = await invoke<GameProfile>("download_installation_from_google_drive", {
        fileId,
      });
      const profiles = await invoke<GameProfile[]>("list_profiles");
      set({ profiles, cloudBusyId: null, cloudError: null, activeDownload: null });
      get().showToast(`Downloaded "${profile.name}" from Google Drive!`, "success");
    } catch (err) {
      const msg = String(err);
      set({ cloudBusyId: null, cloudError: msg, activeDownload: null });
      get().showToast(`Download failed: ${msg}`, "error");
    }
  },

  deleteCloudInstallation: async (fileId) => {
    set({ cloudBusyId: fileId });
    try {
      await invoke("delete_cloud_installation", { fileId });
      set((s) => ({
        cloudBusyId: null,
        cloudInstallations: s.cloudInstallations.filter((c) => c.fileId !== fileId),
      }));
      get().showToast("Deleted cloud backup from Google Drive", "info");
    } catch (err) {
      set({ cloudBusyId: null });
      get().showToast(`Delete failed: ${String(err)}`, "error");
    }
  },
}));
