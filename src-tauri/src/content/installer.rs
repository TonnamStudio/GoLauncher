use crate::api::curseforge::{
    identify_by_murmur2, resolve_curseforge_download, search_curseforge,
};
use crate::api::github::resolve_github_or_direct_url;
use crate::api::modrinth::{
    identify_by_sha512, resolve_modrinth_download, search_modrinth, ResolvedDownloadFile,
};
use crate::content::fingerprint::compute_file_fingerprints;
use crate::content::jar_inspector::{format_file_modified, inspect_jar_or_pack};
use crate::content::modpack::import_modpack_archive;
use crate::content::prism::is_prism_export_zip;
use crate::db::Database;
use crate::models::{ContentType, GameProfile, InstalledContent, ModLoaderType};
use crate::paths::LauncherPaths;
use crate::runtime::downloader::{download_single_file, emit_progress, DownloadTaskItem};
use crate::runtime::java_manager::extract_zip;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

/// Installs a Modpack directly from Browse Modpacks WITHOUT tying it to an existing profile's game version!
#[allow(clippy::too_many_arguments)]
pub async fn install_modpack_from_store_direct(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    source: &str,
    project_id: &str,
    fallback_sources: &[(String, String)],
    version_filter: Option<&str>,
    loader_filter: Option<&ModLoaderType>,
    card_icon_url: Option<String>,
    curseforge_api_key: &str,
) -> anyhow::Result<GameProfile> {
    let mc_ver = version_filter.unwrap_or("");
    let ld = loader_filter.cloned().unwrap_or(ModLoaderType::Vanilla);

    let resolved = resolve_across_sources(
        client,
        source,
        project_id,
        fallback_sources,
        &ContentType::Modpack,
        mc_ver,
        &ld,
        curseforge_api_key,
    )
    .await?;

    let archive_dest = paths.cache_downloads.join(&resolved.2.file_name);
    emit_progress(
        app,
        "modpack-dl",
        &format!("Downloading Modpack: {}", resolved.2.project_title),
        "Downloading modpack archive...",
        10,
        100,
        false,
        None,
    );
    download_single_file(
        client,
        &DownloadTaskItem {
            url: resolved.2.download_url.clone(),
            dest: archive_dest.clone(),
            sha1: None,
            sha512: resolved.2.sha512.clone(),
            expected_size: None,
            fast_exist_check: false,
        },
    )
    .await?;

    let icon_to_use = card_icon_url.or(resolved.2.icon_url);
    import_modpack_archive(
        app,
        client,
        db,
        paths,
        &archive_dest,
        Some(&resolved.2.project_title),
        icon_to_use,
        curseforge_api_key,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn install_content_with_dependencies(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    source: &str,
    project_id: &str,
    fallback_sources: &[(String, String)], // [(source, project_id)]
    content_type: ContentType,
    curseforge_api_key: &str,
    auto_deps: bool,
) -> anyhow::Result<Vec<InstalledContent>> {
    if content_type == ContentType::Modpack {
        let _ = install_modpack_from_store_direct(
            app,
            client,
            db,
            paths,
            source,
            project_id,
            fallback_sources,
            None,
            None,
            None,
            curseforge_api_key,
        )
        .await?;
        return Ok(vec![]);
    }

    let profile_dir = paths.ensure_profile_dirs(&profile.slug)?;
    let existing = db.list_installed_content(&profile.id)?;
    let mut already_installed_projects: HashSet<String> = existing
        .iter()
        .filter_map(|e| {
            e.source_project_id
                .as_ref()
                .map(|pid| format!("{}:{}", e.source, pid))
        })
        .collect();

    let mut queue: VecDeque<(String, String, Vec<(String, String)>, usize)> = VecDeque::new();
    queue.push_back((
        source.to_string(),
        project_id.to_string(),
        fallback_sources.to_vec(),
        0,
    ));

    let mut visited: HashSet<String> = HashSet::new();
    let mut newly_installed = Vec::new();

    while let Some((cur_src, cur_pid, cur_fallbacks, depth)) = queue.pop_front() {
        let visit_key = format!("{cur_src}:{cur_pid}");
        if !visited.insert(visit_key.clone()) {
            continue;
        }
        if depth > 0 && already_installed_projects.contains(&visit_key) {
            continue;
        }

        let (actual_src, actual_pid, resolved) = match resolve_across_sources(
            client,
            &cur_src,
            &cur_pid,
            &cur_fallbacks,
            &content_type,
            &profile.game_version,
            &profile.loader,
            curseforge_api_key,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => {
                if depth == 0 {
                    return Err(e);
                } else {
                    // Best-effort for transitive optional/cross-platform dependencies
                    continue;
                }
            }
        };

        let task_id = format!("install-{actual_pid}");
        emit_progress(
            app,
            &task_id,
            &format!("Installing {}", resolved.project_title),
            &resolved.file_name,
            30,
            100,
            false,
            None,
        );

        let dest_folder = profile_dir.join(content_type.target_subfolder());
        fs::create_dir_all(&dest_folder)?;
        let dest_file = dest_folder.join(&resolved.file_name);

        download_single_file(
            client,
            &DownloadTaskItem {
                url: resolved.download_url.clone(),
                dest: dest_file.clone(),
                sha1: None,
                sha512: resolved.sha512.clone(),
                expected_size: None,
                fast_exist_check: false,
            },
        )
        .await?;

        // Special handling for Worlds (extract into saves/) and Datapacks (copy into existing world saves)
        post_process_special_content(&content_type, &dest_file, &profile_dir)?;

        let (sha512, murmur2) = compute_file_fingerprints(&dest_file)
            .map(|(s, m)| (Some(s), Some(m)))
            .unwrap_or((resolved.sha512.clone(), None));
        let inspected = inspect_jar_or_pack(&dest_file);
        let modified_at = format_file_modified(&dest_file);

        let record = InstalledContent {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: profile.id.clone(),
            content_type: content_type.clone(),
            name: resolved.project_title.clone(),
            file_name: resolved.file_name.clone(),
            version_name: inspected.version.unwrap_or_else(|| resolved.version_name.clone()),
            source: actual_src.clone(),
            source_project_id: Some(actual_pid.clone()),
            source_version_id: Some(resolved.version_id.clone()),
            sha512,
            murmur2,
            icon_url: inspected.icon_data_url.or_else(|| resolved.icon_url.clone()),
            author: resolved.author.clone().or(inspected.author),
            modified_at,
            enabled: true,
            has_update: false,
            latest_version_id: None,
            latest_version_name: None,
            latest_source: None,
        };

        db.upsert_installed_content(&record)?;
        already_installed_projects.insert(format!("{actual_src}:{actual_pid}"));
        newly_installed.push(record);

        emit_progress(
            app,
            &task_id,
            &format!("Installed {}", resolved.project_title),
            "Completed",
            100,
            100,
            true,
            None,
        );

        // Enqueue required dependencies (Cross-Source!) up to depth 3
        if auto_deps && content_type == ContentType::Mod && depth < 3 {
            for dep_id in resolved.required_dependencies {
                queue.push_back((actual_src.clone(), dep_id, vec![], depth + 1));
            }
        }
    }

    Ok(newly_installed)
}

/// Installs an exact user-selected version of a Mod, Shader, Resource Pack, or Datapack into an Installation!
#[allow(clippy::too_many_arguments)]
pub async fn install_specific_content_version(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    content_type: ContentType,
    source: &str,
    project_id: &str,
    version_id: &str,
    version_name: &str,
    title: &str,
    file_name: &str,
    download_url: &str,
    sha512: Option<String>,
    fallback_icon_url: Option<String>,
    curseforge_api_key: &str,
    auto_deps: bool,
) -> anyhow::Result<InstalledContent> {
    let profile_dir = paths.ensure_profile_dirs(&profile.slug)?;
    let dest_folder = profile_dir.join(content_type.target_subfolder());
    fs::create_dir_all(&dest_folder)?;
    let dest_file = dest_folder.join(file_name);

    let task_id = format!("install-{project_id}-{version_id}");
    emit_progress(
        app,
        &task_id,
        &format!("Installing {title} ({version_name})"),
        file_name,
        25,
        100,
        false,
        None,
    );

    download_single_file(
        client,
        &DownloadTaskItem {
            url: download_url.to_string(),
            dest: dest_file.clone(),
            sha1: None,
            sha512: sha512.clone(),
            expected_size: None,
            fast_exist_check: false,
        },
    )
    .await?;

    post_process_special_content(&content_type, &dest_file, &profile_dir)?;

    let (calc_sha512, murmur2) = compute_file_fingerprints(&dest_file)
        .map(|(s, m)| (Some(s), Some(m)))
        .unwrap_or((sha512, None));
    let inspected = inspect_jar_or_pack(&dest_file);
    let modified_at = format_file_modified(&dest_file);

    let record = InstalledContent {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile.id.clone(),
        content_type: content_type.clone(),
        name: title.to_string(),
        file_name: file_name.to_string(),
        version_name: inspected
            .version
            .unwrap_or_else(|| version_name.to_string()),
        source: source.to_string(),
        source_project_id: Some(project_id.to_string()),
        source_version_id: Some(version_id.to_string()),
        sha512: calc_sha512,
        murmur2,
        icon_url: inspected.icon_data_url.or(fallback_icon_url),
        author: inspected.author,
        modified_at,
        enabled: true,
        has_update: false,
        latest_version_id: None,
        latest_version_name: None,
        latest_source: None,
    };

    db.upsert_installed_content(&record)?;

    // Also pull required dependencies for Mods if auto_deps is enabled
    if auto_deps && content_type == ContentType::Mod {
        let deps = match source {
            "modrinth" => {
                resolve_modrinth_download(
                    client,
                    project_id,
                    &content_type,
                    &profile.game_version,
                    &profile.loader,
                )
                .await
                .map(|r| r.required_dependencies)
                .unwrap_or_default()
            }
            "curseforge" => {
                resolve_curseforge_download(
                    client,
                    curseforge_api_key,
                    project_id,
                    &content_type,
                    &profile.game_version,
                    &profile.loader,
                )
                .await
                .map(|r| r.required_dependencies)
                .unwrap_or_default()
            }
            _ => vec![],
        };

        for dep_id in deps {
            let _ = install_content_with_dependencies(
                app,
                client,
                db,
                paths,
                profile,
                source,
                &dep_id,
                &[],
                ContentType::Mod,
                curseforge_api_key,
                true,
            )
            .await;
        }
    }

    emit_progress(
        app,
        &task_id,
        &format!("Installed {title}"),
        "Completed",
        100,
        100,
        true,
        None,
    );

    Ok(record)
}

#[allow(clippy::too_many_arguments)]
async fn resolve_across_sources(
    client: &reqwest::Client,
    primary_src: &str,
    primary_pid: &str,
    fallbacks: &[(String, String)],
    content_type: &ContentType,
    mc_version: &str,
    loader: &crate::models::ModLoaderType,
    cf_key: &str,
) -> anyhow::Result<(String, String, ResolvedDownloadFile)> {
    let mut attempts: Vec<(String, String)> =
        vec![(primary_src.to_string(), primary_pid.to_string())];
    for (s, p) in fallbacks {
        if !(s == primary_src && p == primary_pid) {
            attempts.push((s.clone(), p.clone()));
        }
    }

    let mut last_err = None;
    let mut known_title: Option<String> = None;

    for (src, pid) in attempts {
        let res = match src.as_str() {
            "modrinth" => {
                resolve_modrinth_download(client, &pid, content_type, mc_version, loader).await
            }
            "curseforge" => {
                resolve_curseforge_download(client, cf_key, &pid, content_type, mc_version, loader)
                    .await
            }
            "github" | "direct" => resolve_github_or_direct_url(client, &pid, mc_version).await,
            _ => Err(anyhow::anyhow!("ไม่รู้จักแหล่งดาวน์โหลด: {src}")),
        };

        match res {
            Ok(file) => return Ok((src, pid, file)),
            Err(e) => {
                if known_title.is_none() {
                    known_title = Some(pid.clone());
                }
                last_err = Some(e);
            }
        }
    }

    // Cross-source automatic search fallback! (e.g. CurseForge dependency missing -> search Modrinth by name, or vice versa)
    if let Some(ref query_hint) = known_title {
        if primary_src == "curseforge" {
            if let Ok(hits) =
                search_modrinth(client, query_hint, content_type, Some(mc_version), Some(loader), 3)
                    .await
            {
                if let Some(first) = hits.first() {
                    if let Ok(file) = resolve_modrinth_download(
                        client,
                        &first.slug,
                        content_type,
                        mc_version,
                        loader,
                    )
                    .await
                    {
                        let pid = first
                            .sources
                            .first()
                            .map(|s| s.project_id.clone())
                            .unwrap_or_else(|| first.slug.clone());
                        return Ok(("modrinth".to_string(), pid, file));
                    }
                }
            }
        } else if primary_src == "modrinth" && !cf_key.trim().is_empty() {
            if let Ok(hits) = search_curseforge(
                client,
                cf_key,
                query_hint,
                content_type,
                Some(mc_version),
                Some(loader),
                3,
            )
            .await
            {
                if let Some(first) = hits.first() {
                    if let Some(cf_src) = first.sources.first() {
                        if let Ok(file) = resolve_curseforge_download(
                            client,
                            cf_key,
                            &cf_src.project_id,
                            content_type,
                            mc_version,
                            loader,
                        )
                        .await
                        {
                            return Ok(("curseforge".to_string(), cf_src.project_id.clone(), file));
                        }
                    }
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("ไม่พบไฟล์ดาวน์โหลดที่รองรับ")))
}

fn post_process_special_content(
    content_type: &ContentType,
    downloaded_file: &Path,
    profile_dir: &Path,
) -> anyhow::Result<()> {
    if *content_type == ContentType::World && downloaded_file.extension().and_then(|e| e.to_str()) == Some("zip") {
        let stem = downloaded_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ImportedWorld");
        let world_out = profile_dir.join("saves").join(stem);
        fs::create_dir_all(&world_out)?;
        let _ = extract_zip(downloaded_file, &world_out);
    } else if *content_type == ContentType::Datapack {
        // Also copy datapack into existing singleplayer worlds so it's immediately usable
        let saves_dir = profile_dir.join("saves");
        if let Ok(entries) = fs::read_dir(&saves_dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() && entry.path().join("level.dat").exists() {
                    let dp_dir = entry.path().join("datapacks");
                    let _ = fs::create_dir_all(&dp_dir);
                    if let Some(fname) = downloaded_file.file_name() {
                        let _ = fs::copy(downloaded_file, dp_dir.join(fname));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Imports local `.jar`, `.zip`, or `.mrpack` files via Drag & Drop or File Picker, fingerprinting them against Modrinth & CurseForge!
pub async fn import_local_files(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    file_paths: Vec<String>,
    default_type: Option<ContentType>,
    curseforge_api_key: &str,
) -> anyhow::Result<Vec<InstalledContent>> {
    let profile_dir = paths.ensure_profile_dirs(&profile.slug)?;
    let mut imported = Vec::new();

    for raw_path in file_paths {
        let src_path = PathBuf::from(&raw_path);
        if !src_path.exists() {
            continue;
        }

        // Detect Modpack archive (.mrpack, CurseForge manifest.json zip, or Prism Launcher zip)
        if is_modpack_archive(&src_path) {
            let _ = import_modpack_archive(
                app,
                client,
                db,
                paths,
                &src_path,
                None,
                None,
                curseforge_api_key,
            )
            .await?;
            continue;
        }

        let detected_type = default_type
            .clone()
            .unwrap_or_else(|| detect_local_content_type(&src_path));
        let file_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("local_item.jar")
            .to_string();

        let dest_dir = profile_dir.join(detected_type.target_subfolder());
        fs::create_dir_all(&dest_dir)?;
        let dest_path = dest_dir.join(&file_name);
        if src_path != dest_path {
            fs::copy(&src_path, &dest_path)?;
        }

        post_process_special_content(&detected_type, &dest_path, &profile_dir)?;

        let (sha512, murmur2) = compute_file_fingerprints(&dest_path)?;
        let inspected = inspect_jar_or_pack(&dest_path);
        let modified_at = format_file_modified(&dest_path);

        // Fingerprint lookup on Modrinth (SHA-512) -> fallback to CurseForge (Murmur2), enriched with embedded JAR metadata!
        let mut source = "unknown".to_string();
        let mut source_project_id = None;
        let mut source_version_id = None;
        let mut version_name = inspected
            .version
            .clone()
            .unwrap_or_else(|| "1.0".to_string());
        let mut display_name = inspected.name.clone().unwrap_or_else(|| {
            file_name
                .trim_end_matches(".jar")
                .trim_end_matches(".zip")
                .to_string()
        });
        let mut icon_url = inspected.icon_data_url;

        if let Some((pid, vid, vname, title, api_icon)) = identify_by_sha512(client, &sha512).await {
            source = "modrinth".to_string();
            source_project_id = Some(pid);
            source_version_id = Some(vid);
            if inspected.version.is_none() {
                version_name = vname;
            }
            if inspected.name.is_none() {
                display_name = title;
            }
            if icon_url.is_none() {
                icon_url = api_icon;
            }
        } else if let Some((cf_mid, cf_fid, cf_name)) =
            identify_by_murmur2(client, curseforge_api_key, murmur2).await
        {
            source = "curseforge".to_string();
            source_project_id = Some(cf_mid);
            source_version_id = Some(cf_fid);
            if inspected.version.is_none() {
                version_name = cf_name.clone();
            }
            if inspected.name.is_none() {
                display_name = cf_name;
            }
        }

        let item = InstalledContent {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: profile.id.clone(),
            content_type: detected_type,
            name: display_name,
            file_name,
            version_name,
            source,
            source_project_id,
            source_version_id,
            sha512: Some(sha512),
            murmur2: Some(murmur2),
            icon_url,
            author: inspected.author,
            modified_at,
            enabled: true,
            has_update: false,
            latest_version_id: None,
            latest_version_name: None,
            latest_source: None,
        };

        db.upsert_installed_content(&item)?;
        imported.push(item);
    }

    Ok(imported)
}

fn is_modpack_archive(path: &Path) -> bool {
    if is_prism_export_zip(path) {
        return true;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if ext == "mrpack" {
        return true;
    }
    if ext == "zip" {
        if let Ok(f) = fs::File::open(path) {
            if let Ok(mut z) = zip::ZipArchive::new(f) {
                if z.by_name("modrinth.index.json").is_ok() {
                    return true;
                }
                if z.by_name("manifest.json").is_ok() && z.by_name("pack.mcmeta").is_err() {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_local_content_type(path: &Path) -> ContentType {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if ext == "jar" {
        return ContentType::Mod;
    }
    if ext == "zip" {
        if let Ok(f) = fs::File::open(path) {
            if let Ok(mut z) = zip::ZipArchive::new(f) {
                let mut has_shaders = false;
                let mut has_level_dat = false;
                let mut has_data = false;
                for i in 0..z.len().min(60) {
                    if let Ok(entry) = z.by_index(i) {
                        let n = entry.name();
                        if n.starts_with("shaders/") {
                            has_shaders = true;
                        }
                        if n.ends_with("level.dat") {
                            has_level_dat = true;
                        }
                        if n.starts_with("data/") {
                            has_data = true;
                        }
                    }
                }
                if has_shaders {
                    return ContentType::Shader;
                }
                if has_level_dat {
                    return ContentType::World;
                }
                if has_data && z.by_name("assets/").is_err() {
                    return ContentType::Datapack;
                }
                return ContentType::ResourcePack;
            }
        }
    }
    ContentType::Mod
}

pub fn toggle_content_enabled(
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    item_id: &str,
    enable: bool,
) -> anyhow::Result<()> {
    let items = db.list_installed_content(&profile.id)?;
    let item = items
        .into_iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| anyhow::anyhow!("ไม่พบรายการมอดที่เลือก"))?;

    let folder = paths
        .profile_dir(&profile.slug)
        .join(item.content_type.target_subfolder());
    let old_path = folder.join(&item.file_name);

    let base_clean = item.file_name.trim_end_matches(".disabled").to_string();
    let new_file_name = if enable {
        base_clean
    } else {
        format!("{base_clean}.disabled")
    };
    let new_path = folder.join(&new_file_name);

    if old_path.exists() && old_path != new_path {
        fs::rename(&old_path, &new_path)?;
    }

    db.update_installed_enabled(item_id, &new_file_name, enable)?;
    Ok(())
}

pub fn remove_installed_content(
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    item_id: &str,
) -> anyhow::Result<()> {
    let items = db.list_installed_content(&profile.id)?;
    if let Some(item) = items.into_iter().find(|i| i.id == item_id) {
        let folder = paths
            .profile_dir(&profile.slug)
            .join(item.content_type.target_subfolder());
        let p = folder.join(&item.file_name);
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
    }
    db.delete_installed_content(item_id)?;
    Ok(())
}

/// Checks every installed item in a profile for available updates on Modrinth or CurseForge!
pub async fn check_profile_updates(
    client: &reqwest::Client,
    db: &Database,
    profile: &GameProfile,
    curseforge_api_key: &str,
) -> anyhow::Result<Vec<InstalledContent>> {
    let mut items = db.list_installed_content(&profile.id)?;

    for item in &mut items {
        let Some(ref pid) = item.source_project_id else {
            continue;
        };
        let resolved = match item.source.as_str() {
            "modrinth" => {
                resolve_modrinth_download(
                    client,
                    pid,
                    &item.content_type,
                    &profile.game_version,
                    &profile.loader,
                )
                .await
                .ok()
            }
            "curseforge" => {
                resolve_curseforge_download(
                    client,
                    curseforge_api_key,
                    pid,
                    &item.content_type,
                    &profile.game_version,
                    &profile.loader,
                )
                .await
                .ok()
            }
            _ => None,
        };

        if let Some(latest) = resolved {
            let current_vid = item.source_version_id.as_deref().unwrap_or_default();
            let sha_differs = match (&item.sha512, &latest.sha512) {
                (Some(a), Some(b)) => !a.eq_ignore_ascii_case(b),
                _ => true,
            };
            if !current_vid.is_empty() && current_vid != latest.version_id && sha_differs {
                item.has_update = true;
                item.latest_version_id = Some(latest.version_id);
                item.latest_version_name = Some(latest.version_name);
                item.latest_source = Some(item.source.clone());
            }
        }
    }

    Ok(items)
}

/// One-click Update All: updates every outdated mod/pack in the profile!
pub async fn update_all_in_profile(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    profile: &GameProfile,
    curseforge_api_key: &str,
) -> anyhow::Result<usize> {
    let checked = check_profile_updates(client, db, profile, curseforge_api_key).await?;
    let outdated: Vec<InstalledContent> = checked.into_iter().filter(|i| i.has_update).collect();
    let mut updated_count = 0;

    for old_item in outdated {
        let Some(ref pid) = old_item.source_project_id else {
            continue;
        };
        let was_enabled = old_item.enabled;
        // Remove old file before installing updated version
        let folder = paths
            .profile_dir(&profile.slug)
            .join(old_item.content_type.target_subfolder());
        let old_file = folder.join(&old_item.file_name);
        if old_file.exists() {
            let _ = fs::remove_file(&old_file);
        }
        let _ = db.delete_installed_content(&old_item.id);

        if let Ok(installed) = install_content_with_dependencies(
            app,
            client,
            db,
            paths,
            profile,
            &old_item.source,
            pid,
            &[],
            old_item.content_type.clone(),
            curseforge_api_key,
            false,
        )
        .await
        {
            if !was_enabled {
                if let Some(first) = installed.first() {
                    let _ = toggle_content_enabled(db, paths, profile, &first.id, false);
                }
            }
            updated_count += 1;
        }
    }

    Ok(updated_count)
}
