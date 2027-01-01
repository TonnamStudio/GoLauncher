use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModLoaderType {
    Vanilla,
    Fabric,
    Quilt,
    Neoforge,
    Forge,
}

impl ModLoaderType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Neoforge => "neoforge",
            Self::Forge => "forge",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "fabric" => Self::Fabric,
            "quilt" => Self::Quilt,
            "neoforge" => Self::Neoforge,
            "forge" => Self::Forge,
            _ => Self::Vanilla,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    Mod,
    Modpack,
    ResourcePack,
    Shader,
    World,
    Datapack,
}

impl ContentType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Modpack => "modpack",
            Self::ResourcePack => "resourcepack",
            Self::Shader => "shader",
            Self::World => "world",
            Self::Datapack => "datapack",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "modpack" => Self::Modpack,
            "resourcepack" => Self::ResourcePack,
            "shader" => Self::Shader,
            "world" => Self::World,
            "datapack" => Self::Datapack,
            _ => Self::Mod,
        }
    }

    pub fn target_subfolder(&self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resourcepacks",
            Self::Shader => "shaderpacks",
            Self::World => "saves",
            Self::Datapack => "datapacks",
            Self::Modpack => "",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub game_version: String,
    pub loader: ModLoaderType,
    pub loader_version: Option<String>,
    pub preset_tag: Option<String>,
    pub icon: Option<String>,
    pub memory_mb: u32,
    pub jvm_args: Option<String>,
    pub java_path: Option<String>,
    pub last_played: Option<String>,
    pub created_at: String,
    pub playtime_seconds: u64,
    pub sort_order: i64,
    pub mod_count: usize,
    pub sync_uuid: Option<String>,
    #[serde(default)]
    pub group_name: Option<String>,
    #[serde(default)]
    pub auto_backup_worlds: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAccount {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub account_type: String, // "microsoft" | "offline"
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub expires_at: Option<i64>,
    pub skin_url: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledContent {
    pub id: String,
    pub profile_id: String,
    pub content_type: ContentType,
    pub name: String,
    pub file_name: String,
    pub version_name: String,
    pub source: String, // "modrinth" | "curseforge" | "github" | "unknown"
    pub source_project_id: Option<String>,
    pub source_version_id: Option<String>,
    pub sha512: Option<String>,
    pub murmur2: Option<u32>,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub modified_at: Option<String>,
    pub enabled: bool,
    pub has_update: bool,
    pub latest_version_id: Option<String>,
    pub latest_version_name: Option<String>,
    pub latest_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModpackVersionEntry {
    pub version_id: String,
    pub name: String,
    pub version_number: String,
    pub release_type: String, // "release" | "beta" | "alpha"
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub published_at: String,
    pub file_name: String,
    pub download_url: String,
    pub sha512: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGalleryImage {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetailsInfo {
    pub project_id: String,
    pub source: String,
    pub title: String,
    pub author: String,
    pub summary: String,
    pub body: String,
    pub icon_url: Option<String>,
    pub web_url: Option<String>,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub gallery: Vec<ProjectGalleryImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotEntry {
    pub file_name: String,
    pub file_path: String,
    pub data_url: String,
    pub modified_at: String,
    pub size_kb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSaveEntry {
    pub folder_name: String,
    pub display_name: String,
    pub icon_data_url: Option<String>,
    pub modified_at: String,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldBackupEntry {
    pub file_name: String,
    pub world_folder: String,
    pub size_bytes: u64,
    pub created_at: String,
    pub file_path: String,
    pub is_auto: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFileEntry {
    pub rel_path: String,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
    pub modified_at: String,
    pub has_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MclogsUploadResult {
    pub id: String,
    pub url: String,
    pub raw_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalInstanceCandidate {
    pub source: String, // "modrinth" | "curseforge" | "official"
    pub id: String,
    pub name: String,
    pub path: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub icon_data_url: Option<String>,
    pub mod_count: usize,
    pub has_saves: bool,
    pub memory_mb: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration_text: String,
    pub duration_seconds: u64,
    pub thumbnail_url: Option<String>,
    pub source: String, // "youtube" | "spotify"
    pub youtube_id: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicPlaylist {
    pub id: String,
    pub name: String,
    pub source: String, // "youtube" | "spotify" | "custom"
    pub source_url: Option<String>,
    pub author: Option<String>,
    pub cover_url: Option<String>,
    pub tracks: Vec<MusicTrack>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicStreamResult {
    pub youtube_id: String,
    pub playback_mode: String, // "audio" (direct Rust proxy) | "embed" (official YouTube IFrame fallback)
    pub stream_url: String,
    pub mime_type: String,
    pub title: String,
    pub artist: String,
    pub duration_seconds: u64,
    pub thumbnail_url: Option<String>,
    pub fallback_embed_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicProviderAccount {
    pub connected: bool,
    pub display_name: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicAccountsStatus {
    pub youtube_music: MusicProviderAccount,
    pub spotify: MusicProviderAccount,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteLibraryPlaylist {
    pub id: String,
    pub name: String,
    pub source: String, // "youtube" | "spotify"
    pub track_count: Option<usize>,
    pub cover_url: Option<String>,
    pub source_url: String,
    pub is_liked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedServerEntry {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerLiveStatus {
    pub address: String,
    pub online: bool,
    pub latency_ms: Option<u64>,
    pub players_online: Option<u32>,
    pub players_max: Option<u32>,
    pub version_name: Option<String>,
    pub motd_clean: String,
    pub favicon_data_url: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPreflightIssue {
    pub severity: String, // "error" | "warning"
    pub kind: String,     // "conflict" | "missing_dependency" | "loader_mismatch"
    pub mod_name: String,
    pub mod_id: String,
    pub file_name: String,
    pub installed_item_id: Option<String>,
    pub target_mod_id: String,
    pub detail: String,
    pub suggested_query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModPreflightReport {
    pub scanned_jars: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub issues: Vec<ModPreflightIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftCapeInfo {
    pub id: String,
    pub state: String, // "ACTIVE" | "INACTIVE"
    pub url: String,
    pub alias: String,
    #[serde(default)]
    pub data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSkinEntry {
    pub id: String,
    pub name: String,
    pub variant: String, // "classic" | "slim"
    pub file_path: String,
    pub data_url: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftSkinProfile {
    pub account_type: String,
    pub username: String,
    pub uuid: String,
    pub active_skin_url: Option<String>,
    pub active_skin_data_url: Option<String>,
    pub active_variant: String, // "classic" | "slim"
    pub capes: Vec<MinecraftCapeInfo>,
    pub active_cape_data_url: Option<String>,
    pub local_skins: Vec<LocalSkinEntry>,
    #[serde(default)]
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickPlayTarget {
    pub kind: String, // "world" | "server"
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrismInstanceCandidate {
    pub name: String,
    pub path: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub icon_data_url: Option<String>,
    pub mod_count: usize,
    pub memory_mb: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMatch {
    pub source: String, // "modrinth" | "curseforge" | "github"
    pub project_id: String,
    pub slug: String,
    pub url: Option<String>,
    pub downloads: u64,
    pub latest_version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedSearchItem {
    pub unified_id: String,
    pub title: String,
    pub slug: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub content_type: ContentType,
    pub total_downloads: u64,
    pub categories: Vec<String>,
    pub loaders: Vec<String>,
    pub game_versions: Vec<String>,
    pub sources: Vec<SourceMatch>,
    pub primary_source: String,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub default_memory_mb: u32,
    pub max_concurrent_downloads: usize,
    pub curseforge_api_key: String,
    pub microsoft_client_id: String,
    pub close_on_launch: bool,
    pub auto_install_dependencies: bool,
    pub enable_discord_rpc: bool,
    pub discord_client_id: String,
    pub custom_jvm_args: String,
    pub data_dir: String,
    pub total_system_memory_mb: u32,
    #[serde(default)]
    pub performance_mode: bool,
    #[serde(default = "default_perf_gc_profile")]
    pub perf_gc_profile: String, // "max_fps" | "low_stutter"
    #[serde(default = "default_true")]
    pub perf_throttle_background: bool,
    #[serde(default = "default_true")]
    pub perf_minimize_launcher: bool,
}

fn default_true() -> bool {
    true
}

fn default_perf_gc_profile() -> String {
    "max_fps".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceHardwareProfile {
    pub cpu_name: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_ram_mb: u32,
    pub available_ram_mb: u32,
    pub tier: String, // "low_end" | "mid" | "high"
    pub recommended_mem_mb: u32,
    pub active_optimizations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub task_id: String,
    pub title: String,
    pub stage: String,
    pub completed: usize,
    pub total: usize,
    pub percent: f32,
    pub speed_mbps: f32,
    pub finished: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLogEvent {
    pub profile_id: String,
    pub timestamp: String,
    pub level: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashReportAdvice {
    pub profile_id: String,
    pub exit_code: i32,
    pub summary: String,
    pub detail: String,
    pub suggested_mod_query: Option<String>,
    pub suggested_action: Option<String>,
    #[serde(default)]
    pub culprit_mod_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleDriveStatus {
    pub connected: bool,
    pub sync_mode: String, // "oauth" | "local_drive" | "none"
    pub email: Option<String>,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub client_id: String,
    pub has_client_secret: bool,
    pub has_builtin_oauth: bool,
    pub local_drive_folder: Option<String>,
    pub detected_drive_folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudInstallationEntry {
    pub file_id: String,
    pub sync_uuid: String,
    pub profile_name: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub mod_count: usize,
    pub has_worlds: bool,
    pub origin_platform: String,
    pub origin_device: String,
    pub revision: u64,
    pub size_bytes: u64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoSyncCloudItem {
    pub content_type: ContentType,
    pub name: String,
    pub file_name: String,
    pub version_name: String,
    pub source: String,
    pub source_project_id: Option<String>,
    pub source_version_id: Option<String>,
    pub sha512: Option<String>,
    pub murmur2: Option<u32>,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub enabled: bool,
    pub bundled_in_zip: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoSyncCloudManifest {
    pub schema_version: u32,
    pub sync_uuid: String,
    pub revision: u64,
    pub exported_at: String,
    pub origin_platform: String,
    pub origin_device: String,
    pub profile_name: String,
    pub game_version: String,
    pub loader: ModLoaderType,
    pub loader_version: Option<String>,
    pub icon: Option<String>,
    pub include_worlds: bool,
    pub items: Vec<GoSyncCloudItem>,
    pub servers: Vec<SavedServerEntry>,
}
