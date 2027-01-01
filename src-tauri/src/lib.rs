pub mod api;
pub mod auth;
pub mod cloud_sync;
pub mod content;
pub mod db;
pub mod discord;
pub mod launcher;
pub mod models;
pub mod music;
pub mod music_auth;
pub mod paths;
pub mod performance;
pub mod runtime;
pub mod updater;

use api::aggregator::search_unified_hub;
use api::curseforge::{fetch_curseforge_project_details, list_curseforge_versions};
use api::modrinth::{fetch_modrinth_project_details, list_modrinth_versions};
use auth::microsoft::{
    build_desktop_authorize_url, login_microsoft_from_redirect_url, login_microsoft_popup,
    poll_device_code_once, refresh_microsoft_account, start_device_code_flow,
    MicrosoftDeviceCodeInfo,
};
use auth::offline::create_offline_account;
use auth::skins::{
    apply_wardrobe_skin as apply_wardrobe_skin_impl, delete_wardrobe_skin as delete_wardrobe_skin_impl,
    get_minecraft_skin_profile, import_skin_by_username as import_skin_by_username_impl,
    set_active_minecraft_cape, upload_skin_png_file,
};
use content::conflict_checker::scan_profile_mod_conflicts;
use content::external_import::{discover_external_instances, import_external_instances};
use content::extras::{
    add_saved_server, backup_profile_world as backup_profile_world_impl,
    create_desktop_shortcut as create_desktop_shortcut_impl,
    delete_profile_world as delete_profile_world_impl, delete_screenshot,
    delete_world_backup as delete_world_backup_impl, duplicate_installation,
    duplicate_profile_world as duplicate_profile_world_impl, export_installation_archive,
    list_profile_configs as list_profile_configs_impl, list_saved_servers, list_screenshots,
    list_world_backups as list_world_backups_impl, list_world_saves,
    read_profile_config as read_profile_config_impl, remove_saved_server,
    reset_profile_config as reset_profile_config_impl,
    restore_world_backup as restore_world_backup_impl,
    save_profile_config as save_profile_config_impl,
};
use content::server_ping::ping_servers_batch;
use content::installer::{
    check_profile_updates, import_local_files, install_content_with_dependencies,
    install_modpack_from_store_direct, install_specific_content_version, remove_installed_content,
    toggle_content_enabled, update_all_in_profile,
};
use content::jar_inspector::image_file_to_data_url;
use content::modpack::import_modpack_archive;
use content::prism::{
    discover_prism_instances, import_prism_instance_folder, sync_profile_disk_content,
};
use db::Database;
use discord::DiscordRpcManager;
use launcher::fabric::{fetch_fabric_or_quilt_versions, prepare_fabric_or_quilt};
use launcher::forge::{fetch_forge_or_neoforge_versions, prepare_forge_or_neoforge};
use launcher::process::{
    launch_profile_process, upload_log_to_mclogs as upload_log_to_mclogs_impl,
};
use launcher::vanilla::{
    fetch_minecraft_versions, prepare_vanilla_version, MinecraftVersionEntry,
};
use models::{
    CloudInstallationEntry, ConfigFileEntry, ContentType, ExternalInstanceCandidate, GameProfile,
    GoogleDriveStatus, InstalledContent, LauncherSettings, LocalSkinEntry, MclogsUploadResult,
    MinecraftSkinProfile, ModLoaderType, ModPreflightReport, ModpackVersionEntry,
    MusicAccountsStatus, MusicPlaylist, MusicStreamResult, MusicTrack, PerformanceHardwareProfile,
    PlayerAccount, PrismInstanceCandidate, ProjectDetailsInfo, QuickPlayTarget,
    RemoteLibraryPlaylist, SavedServerEntry, ScreenshotEntry, ServerLiveStatus, UnifiedSearchItem,
    WorldBackupEntry, WorldSaveEntry,
};
use music::MusicAudioProxy;
use paths::LauncherPaths;
use runtime::downloader::{download_single_file, emit_progress, DownloadTaskItem};
use runtime::java_manager::{
    ensure_java_runtime, list_java_statuses, required_java_major, JavaRuntimeStatus,
};
use updater::{
    check_github_launcher_update, current_launcher_version, download_and_run_launcher_update,
    LauncherUpdateInfo,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, State};

pub struct AppState {
    pub paths: LauncherPaths,
    pub db: Database,
    pub http: reqwest::Client,
    pub running_pids: Arc<Mutex<HashMap<String, u32>>>,
    pub user_stopped_set: Arc<Mutex<HashSet<String>>>,
    pub discord: Arc<DiscordRpcManager>,
    pub music_proxy: Arc<MusicAudioProxy>,
    pub startup_launch_profile: Mutex<Option<String>>,
}

#[tauri::command]
fn get_google_drive_status(state: State<'_, Arc<AppState>>) -> GoogleDriveStatus {
    cloud_sync::get_google_drive_status(&state.db)
}

#[tauri::command]
fn save_google_drive_oauth_config(
    state: State<'_, Arc<AppState>>,
    client_id: String,
    client_secret: String,
) -> Result<GoogleDriveStatus, String> {
    cloud_sync::save_google_drive_oauth_config(&state.db, &client_id, &client_secret)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_google_oauth_json(
    state: State<'_, Arc<AppState>>,
    json_path: String,
) -> Result<GoogleDriveStatus, String> {
    cloud_sync::import_google_oauth_json(&state.db, &json_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_local_google_drive_folder(
    state: State<'_, Arc<AppState>>,
    folder_path: String,
) -> Result<GoogleDriveStatus, String> {
    cloud_sync::set_local_drive_folder(&state.db, &folder_path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn sign_in_google_drive(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<GoogleDriveStatus, String> {
    cloud_sync::sign_in_google_drive(&app, &state.db, &state.http)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sign_out_google_drive(state: State<'_, Arc<AppState>>) -> Result<GoogleDriveStatus, String> {
    cloud_sync::sign_out_google_drive(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_cloud_installations(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<CloudInstallationEntry>, String> {
    cloud_sync::list_cloud_installations(&state.db, &state.http)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn upload_installation_to_google_drive(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    include_worlds: bool,
) -> Result<CloudInstallationEntry, String> {
    cloud_sync::upload_installation_to_drive(
        &app,
        &state.db,
        &state.paths,
        &state.http,
        &profile_id,
        include_worlds,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_installation_from_google_drive(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    file_id: String,
) -> Result<GameProfile, String> {
    cloud_sync::download_installation_from_drive(
        &app,
        &state.db,
        &state.paths,
        &state.http,
        &file_id,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_cloud_installation(
    state: State<'_, Arc<AppState>>,
    file_id: String,
) -> Result<(), String> {
    cloud_sync::delete_cloud_installation(&state.db, &state.http, &file_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> Result<LauncherSettings, String> {
    state.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_performance_hardware_info() -> PerformanceHardwareProfile {
    performance::detect_hardware_profile()
}

#[tauri::command]
fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: LauncherSettings,
) -> Result<(), String> {
    state.db.save_settings(&settings).map_err(|e| e.to_string())?;
    state
        .discord
        .configure(settings.enable_discord_rpc, &settings.discord_client_id);
    Ok(())
}

#[tauri::command]
fn update_discord_presence(
    state: State<'_, Arc<AppState>>,
    details: String,
    status_line: String,
    icon_url: Option<String>,
) {
    state
        .discord
        .set_ui_presence(details, status_line, icon_url);
}

#[tauri::command]
fn list_profiles(state: State<'_, Arc<AppState>>) -> Result<Vec<GameProfile>, String> {
    state.db.list_profiles().map_err(|e| e.to_string())
}

#[tauri::command]
fn create_profile(
    state: State<'_, Arc<AppState>>,
    name: String,
    game_version: String,
    loader: String,
    loader_version: Option<String>,
    preset_tag: Option<String>,
    icon: Option<String>,
    memory_mb: u32,
) -> Result<GameProfile, String> {
    let profile = state
        .db
        .create_profile(
            &name,
            &game_version,
            ModLoaderType::from_str_lossy(&loader),
            loader_version,
            preset_tag,
            icon,
            memory_mb,
        )
        .map_err(|e| e.to_string())?;
    state
        .paths
        .ensure_profile_dirs(&profile.slug)
        .map_err(|e| e.to_string())?;
    Ok(profile)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn update_profile(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
    game_version: String,
    loader: String,
    loader_version: Option<String>,
    icon: Option<String>,
    memory_mb: u32,
    jvm_args: Option<String>,
    java_path: Option<String>,
) -> Result<GameProfile, String> {
    state
        .db
        .update_profile_full(
            &id,
            &name,
            &game_version,
            ModLoaderType::from_str_lossy(&loader),
            loader_version,
            icon,
            memory_mb,
            jvm_args,
            java_path,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    if let Some(slug) = state.db.delete_profile(&id).map_err(|e| e.to_string())? {
        let dir = state.paths.profile_dir(&slug);
        if dir.exists() {
            let _ = fs::remove_dir_all(dir);
        }
    }
    Ok(())
}

#[tauri::command]
fn reorder_installations(
    state: State<'_, Arc<AppState>>,
    ordered_ids: Vec<String>,
) -> Result<(), String> {
    state
        .db
        .reorder_profiles(&ordered_ids)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn duplicate_profile(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    custom_name: Option<String>,
) -> Result<GameProfile, String> {
    let state_clone = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        duplicate_installation(
            &state_clone.db,
            &state_clone.paths,
            &profile_id,
            custom_name,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn export_profile_archive(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    dest_path: String,
) -> Result<(), String> {
    let state_clone = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        export_installation_archive(
            &state_clone.db,
            &state_clone.paths,
            &profile_id,
            &PathBuf::from(dest_path),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_profile_folder(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    subfolder: Option<String>,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let mut dir = state
        .paths
        .ensure_profile_dirs(&profile.slug)
        .map_err(|e| e.to_string())?;
    if let Some(sub) = subfolder.filter(|s| !s.is_empty() && !s.contains("..")) {
        dir = dir.join(sub);
        let _ = fs::create_dir_all(&dir);
    }
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    Ok(())
}

#[tauri::command]
async fn get_minecraft_versions(
    state: State<'_, Arc<AppState>>,
    include_snapshots: bool,
) -> Result<Vec<MinecraftVersionEntry>, String> {
    fetch_minecraft_versions(&state.http, include_snapshots)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_modloader_versions(
    state: State<'_, Arc<AppState>>,
    loader: String,
    game_version: String,
) -> Result<Vec<String>, String> {
    let lt = ModLoaderType::from_str_lossy(&loader);
    match lt {
        ModLoaderType::Vanilla => Ok(vec![]),
        ModLoaderType::Fabric | ModLoaderType::Quilt => {
            fetch_fabric_or_quilt_versions(&state.http, &lt, &game_version)
                .await
                .map_err(|e| e.to_string())
        }
        ModLoaderType::Neoforge | ModLoaderType::Forge => {
            fetch_forge_or_neoforge_versions(&state.http, &lt, &game_version)
                .await
                .map_err(|e| e.to_string())
        }
    }
}

#[tauri::command]
fn list_accounts(state: State<'_, Arc<AppState>>) -> Result<Vec<PlayerAccount>, String> {
    state.db.list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_offline_account(
    state: State<'_, Arc<AppState>>,
    username: String,
) -> Result<PlayerAccount, String> {
    let acc = create_offline_account(&username).map_err(|e| e.to_string())?;
    state.db.upsert_account(&acc).map_err(|e| e.to_string())?;
    Ok(acc)
}

#[tauri::command]
fn set_active_account(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state
        .db
        .set_active_account(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_account(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.db.delete_account(&id).map_err(|e| e.to_string())
}

/// 1-Click Microsoft Popup Login (CurseForge / Modrinth / Prism style — zero Client ID setup!).
#[tauri::command]
async fn login_microsoft_interactive(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<PlayerAccount, String> {
    let acc = login_microsoft_popup(&app, &state.http)
        .await
        .map_err(|e| e.to_string())?;
    state.db.upsert_account(&acc).map_err(|e| e.to_string())?;
    Ok(acc)
}

#[tauri::command]
fn get_microsoft_browser_login_url() -> String {
    build_desktop_authorize_url()
}

#[tauri::command]
async fn complete_microsoft_browser_login(
    state: State<'_, Arc<AppState>>,
    redirect_url: String,
) -> Result<PlayerAccount, String> {
    let acc = login_microsoft_from_redirect_url(&state.http, &redirect_url)
        .await
        .map_err(|e| e.to_string())?;
    state.db.upsert_account(&acc).map_err(|e| e.to_string())?;
    Ok(acc)
}

#[tauri::command]
async fn start_microsoft_login(
    state: State<'_, Arc<AppState>>,
) -> Result<MicrosoftDeviceCodeInfo, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    start_device_code_flow(&state.http, &settings.microsoft_client_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn poll_microsoft_login(
    state: State<'_, Arc<AppState>>,
    device_code: String,
) -> Result<Option<PlayerAccount>, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let res = poll_device_code_once(&state.http, &settings.microsoft_client_id, &device_code)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(ref acc) = res {
        state.db.upsert_account(acc).map_err(|e| e.to_string())?;
    }
    Ok(res)
}

#[tauri::command]
async fn get_java_statuses(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<JavaRuntimeStatus>, String> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || list_java_statuses(&paths))
        .await
        .map_err(|e| e.to_string())
}

/// Pre-downloads Java + Minecraft Client + Libraries + Assets + Modloader so the Installation is 100% ready before even launching!
#[tauri::command]
async fn prepare_installation(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let concurrency = settings.max_concurrent_downloads.clamp(16, 96);

    emit_progress(
        &app,
        "prep-init",
        &format!("Installing {}", profile.name),
        "Preparing Minecraft manifest & core files...",
        2,
        100,
        false,
        None,
    );

    let vanilla_json = prepare_vanilla_version(
        &app,
        &state.http,
        &state.paths,
        &profile.game_version,
        concurrency,
    )
    .await
    .map_err(|e| e.to_string())?;

    let java_exe = if let Some(ref custom) = profile.java_path.as_ref().filter(|s| !s.is_empty()) {
        PathBuf::from(custom)
    } else {
        let major = vanilla_json
            .pointer("/javaVersion/majorVersion")
            .and_then(|v| v.as_u64())
            .map(|m| m as u32)
            .unwrap_or_else(|| required_java_major(&profile.game_version));
        ensure_java_runtime(&app, &state.http, &state.paths, major)
            .await
            .map_err(|e| e.to_string())?
    };

    match profile.loader {
        ModLoaderType::Vanilla => {}
        ModLoaderType::Fabric | ModLoaderType::Quilt => {
            prepare_fabric_or_quilt(
                &app,
                &state.http,
                &state.paths,
                &profile.loader,
                &profile.game_version,
                profile.loader_version.as_deref(),
                &vanilla_json,
                concurrency,
            )
            .await
            .map_err(|e| e.to_string())?;
        }
        ModLoaderType::Neoforge | ModLoaderType::Forge => {
            prepare_forge_or_neoforge(
                &app,
                &state.http,
                &state.paths,
                &java_exe,
                &profile.loader,
                &profile.game_version,
                profile.loader_version.as_deref(),
                &vanilla_json,
                concurrency,
            )
            .await
            .map_err(|e| e.to_string())?;
        }
    }

    emit_progress(
        &app,
        "prep-done",
        &format!("{} Installed", profile.name),
        "All game files verified and ready to launch",
        100,
        100,
        true,
        None,
    );
    Ok(())
}

#[tauri::command]
async fn install_java_version(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    major: u32,
) -> Result<String, String> {
    let p = ensure_java_runtime(&app, &state.http, &state.paths, major)
        .await
        .map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
async fn install_graalvm_version(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    major: u32,
) -> Result<String, String> {
    let p = crate::runtime::java_manager::install_graalvm_runtime(
        &app,
        &state.http,
        &state.paths,
        major,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
async fn launch_game(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    quick_play: Option<QuickPlayTarget>,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let accounts = state.db.list_accounts().map_err(|e| e.to_string())?;
    let mut active_account = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| "Please select or create a player account before launching.".to_string())?;

    // Refresh Microsoft token automatically if expired or expiring within 5 minutes
    if active_account.account_type == "microsoft" {
        let now = chrono::Utc::now().timestamp();
        if active_account.expires_at.unwrap_or(0) - now < 300 {
            if let Ok(refreshed) = refresh_microsoft_account(
                &state.http,
                &settings.microsoft_client_id,
                &active_account,
            )
            .await
            {
                let _ = state.db.upsert_account(&refreshed);
                active_account = refreshed;
            }
        }
    }

    let _ = state.db.touch_profile_last_played(&profile.id);
    let state_for_playtime = Arc::clone(&state);
    let pid_for_playtime = profile.id.clone();

    launch_profile_process(
        app,
        state.http.clone(),
        state.paths.clone(),
        profile,
        active_account,
        settings,
        quick_play,
        Arc::clone(&state.running_pids),
        Arc::clone(&state.user_stopped_set),
        Arc::clone(&state.discord),
        Arc::new(move |secs| {
            let _ = state_for_playtime
                .db
                .add_profile_playtime(&pid_for_playtime, secs);
        }),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn kill_running_game(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<(), String> {
    let pid_opt = state.running_pids.lock().unwrap().get(&profile_id).copied();
    if let Some(pid) = pid_opt {
        state
            .user_stopped_set
            .lock()
            .unwrap()
            .insert(profile_id);
        let mut cmd = std::process::Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let _ = cmd.output();
    }
    Ok(())
}

#[tauri::command]
async fn search_hub(
    state: State<'_, Arc<AppState>>,
    query: String,
    content_type: String,
    game_version: Option<String>,
    loader: Option<String>,
    source_filter: Option<String>,
) -> Result<Vec<UnifiedSearchItem>, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let ct = ContentType::from_str_lossy(&content_type);
    let ld = loader.map(|l| ModLoaderType::from_str_lossy(&l));

    search_unified_hub(
        &state.http,
        &settings.curseforge_api_key,
        &query,
        &ct,
        game_version.as_deref(),
        ld.as_ref(),
        source_filter.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_hub_item(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    source: String,
    project_id: String,
    fallback_sources: Option<Vec<(String, String)>>,
    content_type: String,
) -> Result<Vec<InstalledContent>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let ct = ContentType::from_str_lossy(&content_type);
    let fb = fallback_sources.unwrap_or_default();

    install_content_with_dependencies(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &profile,
        &source,
        &project_id,
        &fb,
        ct,
        &settings.curseforge_api_key,
        settings.auto_install_dependencies,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_project_details(
    state: State<'_, Arc<AppState>>,
    source: String,
    project_id: String,
) -> Result<ProjectDetailsInfo, String> {
    match source.to_lowercase().as_str() {
        "modrinth" => fetch_modrinth_project_details(&state.http, &project_id)
            .await
            .map_err(|e| e.to_string()),
        "curseforge" => {
            let settings = state.db.get_settings().map_err(|e| e.to_string())?;
            fetch_curseforge_project_details(&state.http, &settings.curseforge_api_key, &project_id)
                .await
                .map_err(|e| e.to_string())
        }
        _ => Err(format!("Details preview not supported for source: {source}")),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn install_specific_content_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    content_type: String,
    source: String,
    project_id: String,
    version_id: String,
    version_name: String,
    title: String,
    file_name: String,
    download_url: String,
    sha512: Option<String>,
    icon_url: Option<String>,
) -> Result<InstalledContent, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let ct = ContentType::from_str_lossy(&content_type);

    install_specific_content_version(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &profile,
        ct,
        &source,
        &project_id,
        &version_id,
        &version_name,
        &title,
        &file_name,
        &download_url,
        sha512,
        icon_url,
        &settings.curseforge_api_key,
        settings.auto_install_dependencies,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_profile_screenshots(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<ScreenshotEntry>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || list_screenshots(&paths, &profile.slug))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile_screenshot(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    file_name: String,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    delete_screenshot(&state.paths, &profile.slug, &file_name).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_profile_worlds(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<WorldSaveEntry>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || list_world_saves(&paths, &profile.slug))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profile_servers(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<SavedServerEntry>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    Ok(list_saved_servers(&state.paths, &profile.slug))
}

#[tauri::command]
fn add_profile_server(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    name: String,
    address: String,
) -> Result<Vec<SavedServerEntry>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    add_saved_server(&state.paths, &profile.slug, &name, &address).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_profile_server(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    address: String,
) -> Result<Vec<SavedServerEntry>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    remove_saved_server(&state.paths, &profile.slug, &address).map_err(|e| e.to_string())
}

#[tauri::command]
async fn ping_minecraft_servers(
    state: State<'_, Arc<AppState>>,
    addresses: Vec<String>,
) -> Result<Vec<ServerLiveStatus>, String> {
    Ok(ping_servers_batch(&state.http, &addresses).await)
}

#[tauri::command]
async fn check_profile_mod_conflicts(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<ModPreflightReport, String> {
    let state_clone = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        let profile = state_clone.db.get_profile(&profile_id)?;
        scan_profile_mod_conflicts(&state_clone.db, &state_clone.paths, &profile)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_skin_profile(
    state: State<'_, Arc<AppState>>,
    force_refresh: Option<bool>,
) -> Result<MinecraftSkinProfile, String> {
    get_minecraft_skin_profile(
        &state.db,
        &state.paths,
        &state.http,
        force_refresh.unwrap_or(false),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn upload_skin_file(
    state: State<'_, Arc<AppState>>,
    file_path: String,
    variant: String,
    save_to_wardrobe: bool,
    skin_name: Option<String>,
) -> Result<MinecraftSkinProfile, String> {
    upload_skin_png_file(
        &state.db,
        &state.paths,
        &state.http,
        &PathBuf::from(file_path),
        &variant,
        save_to_wardrobe,
        skin_name.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn apply_wardrobe_skin(
    state: State<'_, Arc<AppState>>,
    skin_id: String,
    variant_override: Option<String>,
) -> Result<MinecraftSkinProfile, String> {
    apply_wardrobe_skin_impl(
        &state.db,
        &state.paths,
        &state.http,
        &skin_id,
        variant_override.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_wardrobe_skin(
    state: State<'_, Arc<AppState>>,
    skin_id: String,
) -> Result<Vec<LocalSkinEntry>, String> {
    delete_wardrobe_skin_impl(&state.paths, &skin_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_skin_by_username(
    state: State<'_, Arc<AppState>>,
    target_username: String,
) -> Result<LocalSkinEntry, String> {
    import_skin_by_username_impl(&state.paths, &state.http, &target_username)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_active_cape(
    state: State<'_, Arc<AppState>>,
    cape_id: Option<String>,
) -> Result<MinecraftSkinProfile, String> {
    set_active_minecraft_cape(&state.db, &state.paths, &state.http, cape_id.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_modpack_versions(
    state: State<'_, Arc<AppState>>,
    source: String,
    project_id: String,
) -> Result<Vec<ModpackVersionEntry>, String> {
    match source.to_lowercase().as_str() {
        "modrinth" => list_modrinth_versions(&state.http, &project_id)
            .await
            .map_err(|e| e.to_string()),
        "curseforge" => {
            let settings = state.db.get_settings().map_err(|e| e.to_string())?;
            list_curseforge_versions(&state.http, &settings.curseforge_api_key, &project_id)
                .await
                .map_err(|e| e.to_string())
        }
        _ => Err(format!("Unsupported modpack source: {source}")),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn install_specific_modpack_version(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    title: String,
    file_name: String,
    download_url: String,
    sha512: Option<String>,
    icon_url: Option<String>,
    custom_name: Option<String>,
) -> Result<GameProfile, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let safe_fname = file_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == '+' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let archive_dest = state.paths.cache_downloads.join(&safe_fname);

    emit_progress(
        &app,
        "modpack-dl",
        &format!("Downloading Modpack: {title}"),
        &format!("Downloading {file_name}..."),
        10,
        100,
        false,
        None,
    );

    download_single_file(
        &state.http,
        &DownloadTaskItem {
            url: download_url,
            dest: archive_dest.clone(),
            sha1: None,
            sha512,
            expected_size: None,
            fast_exist_check: false,
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    let desired_name = custom_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(title);

    import_modpack_archive(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &archive_dest,
        Some(&desired_name),
        icon_url,
        &settings.curseforge_api_key,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_modpack_hub_item(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    source: String,
    project_id: String,
    fallback_sources: Option<Vec<(String, String)>>,
    game_version: Option<String>,
    loader: Option<String>,
    icon_url: Option<String>,
) -> Result<GameProfile, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let fb = fallback_sources.unwrap_or_default();
    let ld = loader
        .filter(|s| !s.is_empty() && s != "all")
        .map(|l| ModLoaderType::from_str_lossy(&l));

    install_modpack_from_store_direct(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &source,
        &project_id,
        &fb,
        game_version.as_deref(),
        ld.as_ref(),
        icon_url,
        &settings.curseforge_api_key,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_profile_content(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<InstalledContent>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let profile_dir = state
        .paths
        .ensure_profile_dirs(&profile.slug)
        .map_err(|e| e.to_string())?;
    let state_clone = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        sync_profile_disk_content(
            &state_clone.db,
            &profile.id,
            &profile_dir,
            &std::collections::HashMap::new(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn encode_image_icon(file_path: String) -> Result<String, String> {
    image_file_to_data_url(&PathBuf::from(&file_path)).ok_or_else(|| {
        "Unsupported or invalid image file (use PNG, JPG, WEBP, GIF, ICO, or SVG up to 4 MB)".to_string()
    })
}

#[tauri::command]
async fn list_prism_instances(
    custom_path: Option<String>,
) -> Result<Vec<PrismInstanceCandidate>, String> {
    tokio::task::spawn_blocking(move || {
        let p = custom_path.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
        discover_prism_instances(p.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_prism_instances(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    instance_paths: Vec<String>,
) -> Result<Vec<GameProfile>, String> {
    let state_clone = Arc::clone(&state);
    tokio::task::spawn_blocking(move || {
        let mut created = Vec::new();
        for raw in instance_paths {
            let p = PathBuf::from(&raw);
            if p.exists() {
                let prof = import_prism_instance_folder(
                    &app,
                    &state_clone.db,
                    &state_clone.paths,
                    &p,
                )
                .map_err(|e| e.to_string())?;
                created.push(prof);
            }
        }
        Ok(created)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn toggle_profile_content(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    item_id: String,
    enabled: bool,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    toggle_content_enabled(&state.db, &state.paths, &profile, &item_id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile_content(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    item_id: String,
) -> Result<(), String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    remove_installed_content(&state.db, &state.paths, &profile, &item_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_files_to_profile(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    file_paths: Vec<String>,
    content_type: Option<String>,
) -> Result<Vec<InstalledContent>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    let ct = content_type.map(|c| ContentType::from_str_lossy(&c));

    import_local_files(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &profile,
        file_paths,
        ct,
        &settings.curseforge_api_key,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_modpack_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    file_path: String,
) -> Result<GameProfile, String> {
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    import_modpack_archive(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &PathBuf::from(file_path),
        None,
        None,
        &settings.curseforge_api_key,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_updates(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<InstalledContent>, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    check_profile_updates(&state.http, &state.db, &profile, &settings.curseforge_api_key)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_all_content(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<usize, String> {
    let profile = state
        .db
        .get_profile(&profile_id)
        .map_err(|e| e.to_string())?;
    let settings = state.db.get_settings().map_err(|e| e.to_string())?;
    update_all_in_profile(
        &app,
        &state.http,
        &state.db,
        &state.paths,
        &profile,
        &settings.curseforge_api_key,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_launcher_version() -> String {
    current_launcher_version().to_string()
}

#[tauri::command]
async fn check_launcher_update(
    state: State<'_, Arc<AppState>>,
    repo: Option<String>,
) -> Result<LauncherUpdateInfo, String> {
    check_github_launcher_update(&state.http, repo.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_launcher_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    download_and_run_launcher_update(
        &app,
        &state.http,
        &state.paths,
        &download_url,
        &asset_name,
    )
    .await
    .map_err(|e| e.to_string())
}

// =========================================================================
// GoLauncher 1.3.0: World Backups, Config Editor, mclo.gs, Groups,
// Desktop Shortcuts, External Importers & Built-in Music Player
// =========================================================================

#[tauri::command]
fn set_profile_group(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    group_name: Option<String>,
) -> Result<GameProfile, String> {
    state
        .db
        .set_profile_group(&profile_id, group_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_profile_auto_backup(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    enabled: bool,
) -> Result<GameProfile, String> {
    state
        .db
        .set_profile_auto_backup(&profile_id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_desktop_shortcut(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    create_desktop_shortcut_impl(&profile.id, &profile.name).map_err(|e| e.to_string())
}

#[tauri::command]
fn consume_startup_launch_profile(state: State<'_, Arc<AppState>>) -> Option<String> {
    state.startup_launch_profile.lock().unwrap().take()
}

#[tauri::command]
fn backup_profile_world(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    world_folder: String,
) -> Result<WorldBackupEntry, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    backup_profile_world_impl(&state.paths, &profile.slug, &world_folder, false)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_world_backups(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<WorldBackupEntry>, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    Ok(list_world_backups_impl(&state.paths, &profile.slug))
}

#[tauri::command]
fn restore_world_backup(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    backup_file_name: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    restore_world_backup_impl(&state.paths, &profile.slug, &backup_file_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_world_backup(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    backup_file_name: String,
) -> Result<(), String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    delete_world_backup_impl(&state.paths, &profile.slug, &backup_file_name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn duplicate_profile_world(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    world_folder: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    duplicate_profile_world_impl(&state.paths, &profile.slug, &world_folder)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile_world(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    world_folder: String,
) -> Result<(), String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    delete_profile_world_impl(&state.paths, &profile.slug, &world_folder)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profile_configs(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
) -> Result<Vec<ConfigFileEntry>, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    Ok(list_profile_configs_impl(&state.paths, &profile.slug))
}

#[tauri::command]
fn read_profile_config(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    rel_path: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    read_profile_config_impl(&state.paths, &profile.slug, &rel_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_profile_config(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    rel_path: String,
    content: String,
) -> Result<(), String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    save_profile_config_impl(&state.paths, &profile.slug, &rel_path, &content)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reset_profile_config(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    rel_path: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    reset_profile_config_impl(&state.paths, &profile.slug, &rel_path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn upload_log_to_mclogs(
    state: State<'_, Arc<AppState>>,
    content: String,
) -> Result<MclogsUploadResult, String> {
    upload_log_to_mclogs_impl(&state.http, &content)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn disable_culprit_mod(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    mod_hint: String,
) -> Result<String, String> {
    let profile = state.db.get_profile(&profile_id).map_err(|e| e.to_string())?;
    let items = state
        .db
        .list_installed_content(&profile.id)
        .map_err(|e| e.to_string())?;
    let needle = mod_hint.trim().to_lowercase();
    let needle_norm = needle.replace(['-', '_', ' '], "").trim_end_matches(".jar").to_string();

    if let Some(matched) = items.iter().find(|it| {
        if !it.enabled || it.content_type != ContentType::Mod {
            return false;
        }
        let fn_l = it.file_name.to_lowercase();
        let nm_l = it.name.to_lowercase();
        let fn_norm = fn_l.replace(['-', '_', ' '], "");
        let nm_norm = nm_l.replace(['-', '_', ' '], "");
        fn_l.contains(&needle)
            || nm_l.contains(&needle)
            || (!needle_norm.is_empty() && (fn_norm.contains(&needle_norm) || nm_norm.contains(&needle_norm)))
    }) {
        toggle_content_enabled(&state.db, &state.paths, &profile, &matched.id, false)
            .map_err(|e| e.to_string())?;
        return Ok(matched.name.clone());
    }

    // Fallback: scan disk `mods/` directly for any enabled `.jar` matching the hint
    let mods_dir = state.paths.profile_dir(&profile.slug).join("mods");
    if let Ok(entries) = fs::read_dir(&mods_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let fname = entry.file_name().to_string_lossy().to_string();
            let lower = fname.to_lowercase();
            if !lower.ends_with(".jar") {
                continue;
            }
            let fn_norm = lower.replace(['-', '_', ' '], "");
            if lower.contains(&needle) || (!needle_norm.is_empty() && fn_norm.contains(&needle_norm)) {
                let disabled = mods_dir.join(format!("{fname}.disabled"));
                fs::rename(&p, &disabled).map_err(|e| e.to_string())?;
                return Ok(fname);
            }
        }
    }

    Err(format!(
        "Could not find an enabled mod matching '{mod_hint}' in '{}'",
        profile.name
    ))
}

#[tauri::command]
fn list_external_launcher_instances(
    source: String,
    custom_root: Option<String>,
) -> Result<Vec<ExternalInstanceCandidate>, String> {
    let custom = custom_root
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    Ok(discover_external_instances(&source, custom.as_deref()))
}

#[tauri::command]
fn import_external_launcher_instances(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    source: String,
    selected_ids: Vec<String>,
    custom_root: Option<String>,
) -> Result<Vec<GameProfile>, String> {
    let custom = custom_root
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    import_external_instances(
        &app,
        &state.db,
        &state.paths,
        &source,
        &selected_ids,
        custom.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_music_playlists(state: State<'_, Arc<AppState>>) -> Vec<MusicPlaylist> {
    music::load_music_playlists(&state.paths)
}

#[tauri::command]
async fn import_music_url(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    url: String,
) -> Result<MusicPlaylist, String> {
    music::import_music_url(Some(&app), &state.db, &state.http, &state.paths, &url)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_music_accounts_status(state: State<'_, Arc<AppState>>) -> MusicAccountsStatus {
    music_auth::get_music_accounts_status(&state.db)
}

#[tauri::command]
async fn sign_in_youtube_music(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<MusicAccountsStatus, String> {
    music_auth::sign_in_youtube_music(&app, &state.db, &state.http)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sign_out_youtube_music(
    state: State<'_, Arc<AppState>>,
) -> Result<MusicAccountsStatus, String> {
    music_auth::sign_out_youtube_music(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
async fn sign_in_spotify(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<MusicAccountsStatus, String> {
    music_auth::sign_in_spotify(&app, &state.db, &state.http)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn sign_out_spotify(state: State<'_, Arc<AppState>>) -> Result<MusicAccountsStatus, String> {
    music_auth::sign_out_spotify(&state.db).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_music_library(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    provider: String,
) -> Result<Vec<RemoteLibraryPlaylist>, String> {
    match provider.to_lowercase().as_str() {
        "youtube" | "ytmusic" => {
            music_auth::list_youtube_music_library(&app, &state.db, &state.http)
                .await
                .map_err(|e| e.to_string())
        }
        "spotify" => music_auth::list_spotify_library(&app, &state.db, &state.http)
            .await
            .map_err(|e| e.to_string()),
        other => Err(format!("Unsupported music provider: {other}")),
    }
}

#[tauri::command]
async fn import_music_library_playlist(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    provider: String,
    playlist_id: String,
    name_hint: Option<String>,
    cover_hint: Option<String>,
) -> Result<MusicPlaylist, String> {
    match provider.to_lowercase().as_str() {
        "youtube" | "ytmusic" => music_auth::fetch_ytm_authenticated_playlist(
            Some(&app),
            &state.db,
            &state.http,
            &state.paths,
            &playlist_id,
            name_hint.as_deref(),
            cover_hint.as_deref(),
        )
        .await
        .map_err(|e| e.to_string()),
        "spotify" => music_auth::fetch_spotify_authenticated_playlist(
            Some(&app),
            &state.db,
            &state.http,
            &state.paths,
            &playlist_id,
        )
        .await
        .map_err(|e| e.to_string()),
        other => Err(format!("Unsupported music provider: {other}")),
    }
}

#[tauri::command]
async fn search_music_tracks(
    state: State<'_, Arc<AppState>>,
    query: String,
) -> Result<Vec<MusicTrack>, String> {
    music::search_music_tracks(&state.http, &query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn resolve_music_stream(
    state: State<'_, Arc<AppState>>,
    track: MusicTrack,
    playlist_id: Option<String>,
) -> Result<MusicStreamResult, String> {
    music::resolve_track_stream(
        &state.http,
        &state.music_proxy,
        &state.paths,
        &track,
        playlist_id.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_custom_music_playlist(
    state: State<'_, Arc<AppState>>,
    name: String,
) -> Result<Vec<MusicPlaylist>, String> {
    music::create_custom_playlist(&state.paths, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_music_playlist(
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
) -> Result<Vec<MusicPlaylist>, String> {
    music::delete_music_playlist(&state.paths, &playlist_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn add_track_to_music_playlist(
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
    track: MusicTrack,
) -> Result<Vec<MusicPlaylist>, String> {
    music::add_track_to_playlist(&state.paths, &playlist_id, track).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_track_from_music_playlist(
    state: State<'_, Arc<AppState>>,
    playlist_id: String,
    track_id: String,
) -> Result<Vec<MusicPlaylist>, String> {
    music::remove_track_from_playlist(&state.paths, &playlist_id, &track_id)
        .map_err(|e| e.to_string())
}

pub fn run() {
    let paths = LauncherPaths::init().expect("Failed to initialize GoLauncher directories");
    let data_dir_str = paths.root.to_string_lossy().to_string();
    let db = Database::open(&paths.db_file, &data_dir_str).expect("Failed to open SQLite database");

    if let Ok(profiles) = db.list_profiles() {
        for p in profiles {
            let _ = paths.ensure_profile_dirs(&p.slug);
        }
    }

    // Parse optional Desktop Shortcut CLI flag: `--launch-profile <profile_id>`
    let cli_args: Vec<String> = std::env::args().collect();
    let startup_profile = cli_args
        .windows(2)
        .find(|w| w[0] == "--launch-profile")
        .map(|w| w[1].clone());

    let http = reqwest::Client::builder()
        .user_agent("TonnamStudio/GoLauncher/1.3.0 (https://github.com/TonnamStudio/GoLauncher)")
        .pool_max_idle_per_host(64)
        .tcp_nodelay(true)
        .connect_timeout(Duration::from_secs(12))
        .build()
        .expect("Failed to create HTTP client");

    let initial_settings = db.get_settings().ok();
    let discord = Arc::new(DiscordRpcManager::start(
        initial_settings
            .as_ref()
            .map(|s| s.enable_discord_rpc)
            .unwrap_or(true),
        initial_settings
            .as_ref()
            .map(|s| s.discord_client_id.clone())
            .unwrap_or_default(),
        http.clone(),
    ));

    let app_state = Arc::new(AppState {
        paths,
        db,
        http,
        running_pids: Arc::new(Mutex::new(HashMap::new())),
        user_stopped_set: Arc::new(Mutex::new(HashSet::new())),
        discord,
        music_proxy: Arc::new(MusicAudioProxy::new()),
        startup_launch_profile: Mutex::new(startup_profile),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_performance_hardware_info,
            update_discord_presence,
            list_profiles,
            create_profile,
            update_profile,
            delete_profile,
            reorder_installations,
            duplicate_profile,
            export_profile_archive,
            open_profile_folder,
            get_minecraft_versions,
            get_modloader_versions,
            list_accounts,
            add_offline_account,
            set_active_account,
            remove_account,
            login_microsoft_interactive,
            get_microsoft_browser_login_url,
            complete_microsoft_browser_login,
            start_microsoft_login,
            poll_microsoft_login,
            get_java_statuses,
            install_java_version,
            install_graalvm_version,
            prepare_installation,
            launch_game,
            kill_running_game,
            search_hub,
            install_hub_item,
            get_project_details,
            install_specific_content_file,
            get_modpack_versions,
            install_specific_modpack_version,
            install_modpack_hub_item,
            list_profile_content,
            toggle_profile_content,
            delete_profile_content,
            import_files_to_profile,
            import_modpack_file,
            encode_image_icon,
            list_prism_instances,
            import_prism_instances,
            list_profile_screenshots,
            delete_profile_screenshot,
            list_profile_worlds,
            list_profile_servers,
            add_profile_server,
            remove_profile_server,
            ping_minecraft_servers,
            check_profile_mod_conflicts,
            get_skin_profile,
            upload_skin_file,
            apply_wardrobe_skin,
            delete_wardrobe_skin,
            import_skin_by_username,
            set_active_cape,
            check_updates,
            update_all_content,
            get_launcher_version,
            check_launcher_update,
            install_launcher_update,
            get_google_drive_status,
            save_google_drive_oauth_config,
            import_google_oauth_json,
            set_local_google_drive_folder,
            sign_in_google_drive,
            sign_out_google_drive,
            list_cloud_installations,
            upload_installation_to_google_drive,
            download_installation_from_google_drive,
            delete_cloud_installation,
            set_profile_group,
            set_profile_auto_backup,
            create_desktop_shortcut,
            consume_startup_launch_profile,
            backup_profile_world,
            list_world_backups,
            restore_world_backup,
            delete_world_backup,
            duplicate_profile_world,
            delete_profile_world,
            list_profile_configs,
            read_profile_config,
            save_profile_config,
            reset_profile_config,
            upload_log_to_mclogs,
            disable_culprit_mod,
            list_external_launcher_instances,
            import_external_launcher_instances,
            list_music_playlists,
            import_music_url,
            search_music_tracks,
            resolve_music_stream,
            create_custom_music_playlist,
            delete_music_playlist,
            add_track_to_music_playlist,
            remove_track_from_music_playlist,
            get_music_accounts_status,
            sign_in_youtube_music,
            sign_out_youtube_music,
            sign_in_spotify,
            sign_out_spotify,
            list_music_library,
            import_music_library_playlist,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GoLauncher 1.3.0");
}

#[cfg(test)]
mod tests {
    use crate::api::aggregator::normalize_dedup_key;
    use crate::content::fingerprint::curseforge_murmur2;
    use crate::db::crate_offline_uuid;
    use crate::launcher::process::analyze_crash_log;
    use crate::launcher::vanilla::{maven_dedup_key, maven_to_rel_path};
    use crate::models::{GameProfile, ModLoaderType};
    use crate::runtime::java_manager::required_java_major;

    #[test]
    fn test_required_java_versions() {
        assert_eq!(required_java_major("1.8.9"), 8);
        assert_eq!(required_java_major("1.12.2"), 8);
        assert_eq!(required_java_major("1.16.5"), 8);
        assert_eq!(required_java_major("1.17.1"), 17);
        assert_eq!(required_java_major("1.20.1"), 17);
        assert_eq!(required_java_major("1.20.4"), 17);
        assert_eq!(required_java_major("1.20.5"), 21);
        assert_eq!(required_java_major("1.21.4"), 21);
        assert_eq!(required_java_major("1.21.11"), 21);
        assert_eq!(required_java_major("26.4.1"), 25);
    }

    #[test]
    fn test_maven_path_and_dedup() {
        let rel = maven_to_rel_path("net.fabricmc:fabric-loader:0.16.10").unwrap();
        assert_eq!(
            rel.to_string_lossy().replace('\\', "/"),
            "net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"
        );
        let rel_cls = maven_to_rel_path("net.neoforged:neoforge:21.4.80:universal").unwrap();
        assert_eq!(
            rel_cls.to_string_lossy().replace('\\', "/"),
            "net/neoforged/neoforge/21.4.80/neoforge-21.4.80-universal.jar"
        );
        assert_eq!(
            maven_dedup_key("org.ow2.asm:asm:9.7.1"),
            maven_dedup_key("org.ow2.asm:asm:9.6")
        );
    }

    #[test]
    fn test_dedup_normalization_across_stores() {
        assert_eq!(
            normalize_dedup_key("Sodium", "sodium"),
            normalize_dedup_key("Sodium (Fabric)", "sodium-fabric")
        );
    }

    #[test]
    fn test_curseforge_murmur2_ignores_whitespace() {
        let a = curseforge_murmur2(b"helloworld");
        let b = curseforge_murmur2(b"hello \t\r\n world");
        assert_eq!(a, b);
    }

    #[test]
    fn test_offline_uuid_v3_deterministic() {
        let u1 = crate_offline_uuid("Tonnam");
        let u2 = crate_offline_uuid("Tonnam");
        assert_eq!(u1, u2);
        assert_eq!(u1.len(), 36);
    }

    #[test]
    fn test_smart_crash_analyzer_missing_fabric_dep() {
        let dummy = GameProfile {
            id: "1".into(),
            name: "Test".into(),
            slug: "test".into(),
            game_version: "1.21.4".into(),
            loader: ModLoaderType::Fabric,
            loader_version: None,
            preset_tag: None,
            icon: None,
            memory_mb: 4096,
            jvm_args: None,
            java_path: None,
            last_played: None,
            created_at: "".into(),
            playtime_seconds: 0,
            sort_order: 0,
            mod_count: 1,
            sync_uuid: Some("1".into()),
            group_name: None,
            auto_backup_worlds: false,
        };
        let log = "Mod 'Sodium' (sodium) 0.6.0 requires any version of fabric-api, which is missing!";
        let advice = analyze_crash_log(&dummy, 1, log);
        assert_eq!(advice.suggested_mod_query.as_deref(), Some("Fabric API"));
    }

    #[test]
    fn test_culprit_mod_detection_and_log_sanitization() {
        use crate::launcher::process::{detect_culprit_mod_hint, sanitize_log_for_upload};
        let log = "Mixin apply for mod journeymap failed journeymap.mixins.json:WorldMixin";
        assert_eq!(detect_culprit_mod_hint(log).as_deref(), Some("journeymap"));

        let dirty = "--accessToken secret123 path C:\\Users\\tonnam\\AppData\\Roaming\\GoLauncher";
        let clean = sanitize_log_for_upload(dirty);
        assert!(!clean.contains("secret123"));
        assert!(!clean.contains("tonnam"));
        assert!(clean.contains("[REDACTED]"));
    }

    #[test]
    fn test_official_launcher_version_id_parsing() {
        use crate::content::external_import::parse_official_version_id;
        assert_eq!(
            parse_official_version_id("fabric-loader-0.16.10-1.21.4"),
            ("1.21.4".into(), ModLoaderType::Fabric, Some("0.16.10".into()))
        );
        assert_eq!(
            parse_official_version_id("1.20.1-forge-47.3.0"),
            ("1.20.1".into(), ModLoaderType::Forge, Some("47.3.0".into()))
        );
        assert_eq!(
            parse_official_version_id("neoforge-21.1.72"),
            ("1.21.1".into(), ModLoaderType::Neoforge, Some("21.1.72".into()))
        );
    }

    #[test]
    fn test_github_updater_semver_comparison() {
        use crate::updater::{current_launcher_version, is_newer_version, parse_semver_tuple};
        assert_eq!(current_launcher_version(), "1.3.0");
        assert_eq!(parse_semver_tuple("v1.3.1"), (1, 3, 1));
        assert!(is_newer_version("1.3.0", "v1.3.1"));
        assert!(is_newer_version("1.2.1", "1.3.0"));
        assert!(!is_newer_version("1.3.0", "v1.3.0"));
        assert!(!is_newer_version("1.3.0", "1.2.1"));
    }

    #[test]
    fn test_discord_activity_payload_format() {
        use crate::discord::{build_activity_payload, GamePresenceState, UiPresenceState};
        let ui = UiPresenceState {
            details: "In GoLauncher".into(),
            state: "Browsing Installations (3)".into(),
            icon_url: None,
        };
        let idle_payload = build_activity_payload(1700000000, &ui, None, false, false);
        assert_eq!(
            idle_payload.pointer("/args/activity/name").and_then(|v| v.as_str()),
            Some("GoLauncher")
        );
        assert_eq!(
            idle_payload
                .pointer("/args/activity/assets/large_image")
                .and_then(|v| v.as_str()),
            Some("grass")
        );
        assert_eq!(
            idle_payload
                .pointer("/args/activity/buttons/0/label")
                .and_then(|v| v.as_str()),
            Some("Download GoLauncher")
        );

        let game = GamePresenceState {
            profile_name: "Cobblemon Pack".into(),
            game_version: "1.21.4".into(),
            loader: "fabric".into(),
            mod_count: 35,
            icon_url: Some("https://cdn.modrinth.com/icon.png".into()),
            sub_status: "Multiplayer (play.example.net)".into(),
            started_unix: 1700000500,
        };
        let game_payload = build_activity_payload(1700000000, &ui, Some(&game), true, false);
        assert_eq!(
            game_payload.pointer("/args/activity/details").and_then(|v| v.as_str()),
            Some("Playing Cobblemon Pack")
        );
        assert!(game_payload
            .pointer("/args/activity/state")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .contains("Multiplayer (play.example.net) • MC 1.21.4 (Fabric • 35 Mods)"));
    }
}

