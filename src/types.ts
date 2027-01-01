export type ModLoaderType = "vanilla" | "fabric" | "quilt" | "neoforge" | "forge";

export type ContentType = "mod" | "modpack" | "resourcepack" | "shader" | "world" | "datapack";

export interface GameProfile {
  id: string;
  name: string;
  slug: string;
  gameVersion: string;
  loader: ModLoaderType;
  loaderVersion?: string | null;
  presetTag?: string | null;
  icon?: string | null;
  memoryMb: number;
  jvmArgs?: string | null;
  javaPath?: string | null;
  lastPlayed?: string | null;
  createdAt: string;
  playtimeSeconds: number;
  sortOrder: number;
  modCount: number;
  syncUuid?: string | null;
  groupName?: string | null;
  autoBackupWorlds?: boolean;
}

export interface PlayerAccount {
  id: string;
  username: string;
  uuid: string;
  accountType: "microsoft" | "offline";
  accessToken?: string | null;
  refreshToken?: string | null;
  expiresAt?: number | null;
  skinUrl?: string | null;
  isActive: boolean;
}

export interface InstalledContent {
  id: string;
  profileId: string;
  contentType: ContentType;
  name: string;
  fileName: string;
  versionName: string;
  source: "modrinth" | "curseforge" | "github" | "local" | "unknown";
  sourceProjectId?: string | null;
  sourceVersionId?: string | null;
  sha512?: string | null;
  murmur2?: number | null;
  iconUrl?: string | null;
  author?: string | null;
  modifiedAt?: string | null;
  enabled: boolean;
  hasUpdate: boolean;
  latestVersionId?: string | null;
  latestVersionName?: string | null;
  latestSource?: string | null;
}

export interface ModpackVersionEntry {
  versionId: string;
  name: string;
  versionNumber: string;
  releaseType: "release" | "beta" | "alpha" | string;
  gameVersions: string[];
  loaders: string[];
  publishedAt: string;
  fileName: string;
  downloadUrl: string;
  sha512?: string | null;
  source: string;
}

export interface ProjectGalleryImage {
  url: string;
  title?: string | null;
}

export interface ProjectDetailsInfo {
  projectId: string;
  source: string;
  title: string;
  author: string;
  summary: string;
  body: string;
  iconUrl?: string | null;
  webUrl?: string | null;
  downloads: number;
  categories: string[];
  gallery: ProjectGalleryImage[];
}

export interface ScreenshotEntry {
  fileName: string;
  filePath: string;
  dataUrl: string;
  modifiedAt: string;
  sizeKb: number;
}

export interface WorldSaveEntry {
  folderName: string;
  displayName: string;
  iconDataUrl?: string | null;
  modifiedAt: string;
  sizeBytes?: number;
}

export interface WorldBackupEntry {
  fileName: string;
  worldFolder: string;
  sizeBytes: number;
  createdAt: string;
  filePath: string;
  isAuto: boolean;
}

export interface ConfigFileEntry {
  relPath: string;
  fileName: string;
  extension: string;
  sizeBytes: number;
  modifiedAt: string;
  hasBackup: boolean;
}

export interface MclogsUploadResult {
  id: string;
  url: string;
  rawUrl: string;
}

export interface ExternalInstanceCandidate {
  source: "modrinth" | "curseforge" | "official" | string;
  id: string;
  name: string;
  path: string;
  gameVersion: string;
  loader: string;
  loaderVersion?: string | null;
  iconDataUrl?: string | null;
  modCount: number;
  hasSaves: boolean;
  memoryMb?: number | null;
}

export interface MusicTrack {
  id: string;
  title: string;
  artist: string;
  durationText: string;
  durationSeconds: number;
  thumbnailUrl?: string | null;
  source: "youtube" | "spotify" | string;
  youtubeId?: string | null;
  sourceUrl: string;
}

export interface MusicPlaylist {
  id: string;
  name: string;
  source: "youtube" | "spotify" | "custom" | string;
  sourceUrl?: string | null;
  author?: string | null;
  coverUrl?: string | null;
  tracks: MusicTrack[];
  updatedAt: string;
}

export interface MusicStreamResult {
  youtubeId: string;
  playbackMode: "audio" | "embed" | string;
  streamUrl: string;
  mimeType: string;
  title: string;
  artist: string;
  durationSeconds: number;
  thumbnailUrl?: string | null;
  fallbackEmbedUrl: string;
}

export interface MusicProviderAccount {
  connected: boolean;
  displayName?: string | null;
  handle?: string | null;
  avatarUrl?: string | null;
}

export interface MusicAccountsStatus {
  youtubeMusic: MusicProviderAccount;
  spotify: MusicProviderAccount;
}

export interface RemoteLibraryPlaylist {
  id: string;
  name: string;
  source: "youtube" | "spotify" | string;
  trackCount?: number | null;
  coverUrl?: string | null;
  sourceUrl: string;
  isLiked: boolean;
}

export interface SavedServerEntry {
  name: string;
  address: string;
}

export interface ServerLiveStatus {
  address: string;
  online: boolean;
  latencyMs?: number | null;
  playersOnline?: number | null;
  playersMax?: number | null;
  versionName?: string | null;
  motdClean: string;
  faviconDataUrl?: string | null;
  error?: string | null;
}

export interface ModPreflightIssue {
  severity: "error" | "warning" | string;
  kind: "conflict" | "missing_dependency" | "loader_mismatch" | string;
  modName: string;
  modId: string;
  fileName: string;
  installedItemId?: string | null;
  targetModId: string;
  detail: string;
  suggestedQuery?: string | null;
}

export interface ModPreflightReport {
  scannedJars: number;
  errorCount: number;
  warningCount: number;
  issues: ModPreflightIssue[];
}

export interface MinecraftCapeInfo {
  id: string;
  state: "ACTIVE" | "INACTIVE" | string;
  url: string;
  alias: string;
  dataUrl?: string | null;
}

export interface LocalSkinEntry {
  id: string;
  name: string;
  variant: "classic" | "slim" | string;
  filePath: string;
  dataUrl: string;
  createdAt: string;
}

export interface MinecraftSkinProfile {
  accountType: "microsoft" | "offline" | string;
  username: string;
  uuid: string;
  activeSkinUrl?: string | null;
  activeSkinDataUrl?: string | null;
  activeVariant: "classic" | "slim" | string;
  capes: MinecraftCapeInfo[];
  activeCapeDataUrl?: string | null;
  localSkins: LocalSkinEntry[];
  notice?: string | null;
}

export interface QuickPlayTarget {
  kind: "world" | "server";
  value: string;
}

export interface PrismInstanceCandidate {
  name: string;
  path: string;
  gameVersion: string;
  loader: string;
  loaderVersion?: string | null;
  iconDataUrl?: string | null;
  modCount: number;
  memoryMb?: number | null;
}

export interface SourceMatch {
  source: "modrinth" | "curseforge" | "github";
  projectId: string;
  slug: string;
  url?: string | null;
  downloads: number;
  latestVersionId?: string | null;
}

export interface UnifiedSearchItem {
  unifiedId: string;
  title: string;
  slug: string;
  author: string;
  description: string;
  iconUrl?: string | null;
  contentType: ContentType;
  totalDownloads: number;
  categories: string[];
  loaders: string[];
  gameVersions: string[];
  sources: SourceMatch[];
  primarySource: string;
  updatedAt?: string | null;
}

export interface LauncherSettings {
  defaultMemoryMb: number;
  maxConcurrentDownloads: number;
  curseforgeApiKey: string;
  microsoftClientId: string;
  closeOnLaunch: boolean;
  autoInstallDependencies: boolean;
  enableDiscordRpc: boolean;
  discordClientId: string;
  customJvmArgs: string;
  dataDir: string;
  totalSystemMemoryMb: number;
  performanceMode: boolean;
  perfGcProfile: "max_fps" | "low_stutter" | string;
  perfThrottleBackground: boolean;
  perfMinimizeLauncher: boolean;
}

export interface PerformanceHardwareProfile {
  cpuName: string;
  physicalCores: number;
  logicalCores: number;
  totalRamMb: number;
  availableRamMb: number;
  tier: "low_end" | "mid" | "high" | string;
  recommendedMemMb: number;
  activeOptimizations: string[];
}

export interface DownloadProgressEvent {
  taskId: string;
  title: string;
  stage: string;
  completed: number;
  total: number;
  percent: number;
  speedMbps: number;
  finished: boolean;
  error?: string | null;
}

export interface GameLogEvent {
  profileId: string;
  timestamp: string;
  level: string;
  line: string;
}

export interface CrashReportAdvice {
  profileId: string;
  exitCode: number;
  summary: string;
  detail: string;
  suggestedModQuery?: string | null;
  suggestedAction?: string | null;
  culpritModHint?: string | null;
}

export interface MinecraftVersionEntry {
  id: string;
  versionType: string;
  releaseTime: string;
}

export interface MicrosoftDeviceCodeInfo {
  userCode: string;
  verificationUri: string;
  deviceCode: string;
  interval: number;
  expiresIn: number;
}

export interface JavaRuntimeStatus {
  major: number;
  installed: boolean;
  path?: string | null;
  versionString?: string | null;
  isGraalvm?: boolean;
}

export interface LauncherUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseTitle: string;
  releaseNotes: string;
  publishedAt: string;
  htmlUrl: string;
  downloadUrl?: string | null;
  assetName?: string | null;
  repo: string;
}



export interface GoogleDriveStatus {
  connected: boolean;
  syncMode: "oauth" | "local_drive" | "none" | string;
  email?: string | null;
  name?: string | null;
  avatarUrl?: string | null;
  clientId: string;
  hasClientSecret: boolean;
  hasBuiltinOauth: boolean;
  localDriveFolder?: string | null;
  detectedDriveFolders: string[];
}

export interface CloudInstallationEntry {
  fileId: string;
  syncUuid: string;
  profileName: string;
  gameVersion: string;
  loader: string;
  loaderVersion?: string | null;
  modCount: number;
  hasWorlds: boolean;
  originPlatform: string;
  originDevice: string;
  revision: number;
  sizeBytes: number;
  updatedAt: string;
}
