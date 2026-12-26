use crate::api::curseforge::resolve_curseforge_specific_file;
use crate::api::modrinth::identify_by_sha512;
use crate::content::fingerprint::compute_file_fingerprints;
use crate::content::prism::{
    extract_embedded_modpack_icon, import_prism_export_zip, is_prism_export_zip,
    sync_profile_disk_content,
};
use crate::db::Database;
use crate::models::{GameProfile, ModLoaderType};
use crate::paths::LauncherPaths;
use crate::runtime::downloader::{download_batch, emit_progress, DownloadTaskItem};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use tauri::AppHandle;

/// Imports a Modrinth `.mrpack`, CurseForge `manifest.json` `.zip`, OR Prism Launcher exported `.zip` into a complete ready-to-play GameProfile!
pub async fn import_modpack_archive(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    archive_path: &Path,
    override_name: Option<&str>,
    override_icon: Option<String>,
    curseforge_api_key: &str,
) -> anyhow::Result<GameProfile> {
    // 1. Check if this `.zip` is a Prism Launcher / MultiMC exported instance (`mmc-pack.json`)!
    if is_prism_export_zip(archive_path) {
        return import_prism_export_zip(app, db, paths, archive_path);
    }

    let settings = db.get_settings()?;
    let concurrency = settings.max_concurrent_downloads.clamp(16, 96);

    // Resolve icon: prefer explicit `override_icon` (from Browse Modpacks), then embedded `icon.png`, then Modrinth SHA-512 project icon!
    let mut resolved_icon = override_icon.or_else(|| extract_embedded_modpack_icon(archive_path));
    if resolved_icon.is_none() {
        if let Ok((sha512, _)) = compute_file_fingerprints(archive_path) {
            if let Some((_pid, _vid, _vname, _title, mr_icon)) =
                identify_by_sha512(client, &sha512).await
            {
                resolved_icon = mr_icon;
            }
        }
    }
    let final_icon = resolved_icon.or_else(|| Some("builtin:modpack".to_string()));

    // Inspect archive type (Modrinth vs CurseForge)
    let (is_modrinth, index_json_str) = {
        let file = fs::File::open(archive_path)?;
        let mut zip = zip::ZipArchive::new(file)?;
        let has_mr = zip.file_names().any(|n| n == "modrinth.index.json");
        let has_cf = zip.file_names().any(|n| n == "manifest.json");
        let res = if has_mr {
            let mut mr = zip.by_name("modrinth.index.json")?;
            let mut s = String::new();
            mr.read_to_string(&mut s)?;
            (true, s)
        } else if has_cf {
            let mut cf = zip.by_name("manifest.json")?;
            let mut s = String::new();
            cf.read_to_string(&mut s)?;
            (false, s)
        } else {
            anyhow::bail!("Unsupported modpack archive (missing modrinth.index.json or manifest.json)");
        };
        res
    };

    let meta: Value = serde_json::from_str(&index_json_str)?;

    if is_modrinth {
        import_mrpack(
            app,
            client,
            db,
            paths,
            archive_path,
            &meta,
            override_name,
            final_icon,
            settings.default_memory_mb,
            concurrency,
        )
        .await
    } else {
        import_curseforge_pack(
            app,
            client,
            db,
            paths,
            archive_path,
            &meta,
            override_name,
            final_icon,
            curseforge_api_key,
            settings.default_memory_mb,
            concurrency,
        )
        .await
    }
}

#[allow(clippy::too_many_arguments)]
async fn import_mrpack(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    archive_path: &Path,
    meta: &Value,
    override_name: Option<&str>,
    icon: Option<String>,
    memory_mb: u32,
    concurrency: usize,
) -> anyhow::Result<GameProfile> {
    let pack_name = override_name
        .map(|s| s.to_string())
        .or_else(|| meta.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "Modrinth Modpack".to_string());

    let deps = meta.get("dependencies").ok_or_else(|| {
        anyhow::anyhow!("modrinth.index.json missing dependencies object")
    })?;
    let mc_version = deps
        .get("minecraft")
        .and_then(|v| v.as_str())
        .unwrap_or("26.4.1")
        .to_string();

    let (loader, loader_ver) = if let Some(v) = deps.get("fabric-loader").and_then(|v| v.as_str()) {
        (ModLoaderType::Fabric, Some(v.to_string()))
    } else if let Some(v) = deps.get("quilt-loader").and_then(|v| v.as_str()) {
        (ModLoaderType::Quilt, Some(v.to_string()))
    } else if let Some(v) = deps.get("neoforge").and_then(|v| v.as_str()) {
        (ModLoaderType::Neoforge, Some(v.to_string()))
    } else if let Some(v) = deps.get("forge").and_then(|v| v.as_str()) {
        (ModLoaderType::Forge, Some(v.to_string()))
    } else {
        (ModLoaderType::Vanilla, None)
    };

    let profile = db.create_profile(
        &pack_name,
        &mc_version,
        loader,
        loader_ver,
        Some("modpack".to_string()),
        icon,
        memory_mb.max(4096),
    )?;
    let profile_dir = paths.ensure_profile_dirs(&profile.slug)?;

    // Build parallel download list from `files[]`
    let mut tasks = Vec::new();

    if let Some(files) = meta.get("files").and_then(|v| v.as_array()) {
        for f in files {
            if f.pointer("/env/client").and_then(|v| v.as_str()) == Some("unsupported") {
                continue;
            }
            let Some(rel_path) = f.get("path").and_then(|v| v.as_str()) else {
                continue;
            };
            if rel_path.contains("..") {
                continue;
            }
            let Some(url) = f
                .get("downloads")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
            else {
                continue;
            };

            let sha1 = f
                .pointer("/hashes/sha1")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let sha512 = f
                .pointer("/hashes/sha512")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let dest = profile_dir.join(rel_path);
            tasks.push(DownloadTaskItem {
                url: url.to_string(),
                dest,
                sha1,
                sha512,
                expected_size: f.get("fileSize").and_then(|v| v.as_u64()),
                fast_exist_check: true,
            });
        }
    }

    download_batch(
        app,
        client,
        "mrpack-files",
        &format!("Installing Modpack: {pack_name}"),
        "Downloading modpack files",
        tasks,
        concurrency,
    )
    .await?;

    // Extract `overrides/` and `client-overrides/`
    extract_overrides_from_zip(archive_path, &profile_dir, &["overrides/", "client-overrides/"])?;

    // Inspect all extracted & downloaded JARs/ZIPs to extract their embedded icons, real names, real versions & modified dates!
    let _ = sync_profile_disk_content(db, &profile.id, &profile_dir, &HashMap::new());

    emit_progress(
        app,
        "mrpack-files",
        &format!("Modpack '{pack_name}' Ready!"),
        "Ready to play",
        100,
        100,
        true,
        None,
    );

    db.get_profile(&profile.id)
}

#[allow(clippy::too_many_arguments)]
async fn import_curseforge_pack(
    app: &AppHandle,
    client: &reqwest::Client,
    db: &Database,
    paths: &LauncherPaths,
    archive_path: &Path,
    meta: &Value,
    override_name: Option<&str>,
    icon: Option<String>,
    curseforge_api_key: &str,
    memory_mb: u32,
    concurrency: usize,
) -> anyhow::Result<GameProfile> {
    let pack_name = override_name
        .map(|s| s.to_string())
        .or_else(|| meta.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "CurseForge Modpack".to_string());

    let mc_version = meta
        .pointer("/minecraft/version")
        .and_then(|v| v.as_str())
        .unwrap_or("26.4.1")
        .to_string();

    let loader_id = meta
        .pointer("/minecraft/modLoaders")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|o| o.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or("forge");

    let (loader, loader_ver) = if let Some(v) = loader_id.strip_prefix("fabric-") {
        (ModLoaderType::Fabric, Some(v.to_string()))
    } else if let Some(v) = loader_id.strip_prefix("quilt-") {
        (ModLoaderType::Quilt, Some(v.to_string()))
    } else if let Some(v) = loader_id.strip_prefix("neoforge-") {
        (ModLoaderType::Neoforge, Some(v.to_string()))
    } else if let Some(v) = loader_id.strip_prefix("forge-") {
        (ModLoaderType::Forge, Some(v.to_string()))
    } else {
        (ModLoaderType::Forge, None)
    };

    let profile = db.create_profile(
        &pack_name,
        &mc_version,
        loader,
        loader_ver,
        Some("modpack".to_string()),
        icon,
        memory_mb.max(4096),
    )?;
    let profile_dir = paths.ensure_profile_dirs(&profile.slug)?;

    let overrides_prefix = meta
        .get("overrides")
        .and_then(|v| v.as_str())
        .map(|s| format!("{}/", s.trim_end_matches('/')))
        .unwrap_or_else(|| "overrides/".to_string());

    extract_overrides_from_zip(archive_path, &profile_dir, &[&overrides_prefix])?;

    if let Some(files) = meta.get("files").and_then(|v| v.as_array()) {
        if !files.is_empty() && curseforge_api_key.trim().is_empty() {
            let _ = sync_profile_disk_content(db, &profile.id, &profile_dir, &HashMap::new());
            anyhow::bail!(
                "Created installation and extracted overrides, but a CurseForge API Key is required in Options & Accounts to download the {} CurseForge mods.",
                files.len()
            );
        }

        let mut dl_tasks = Vec::new();

        for (idx, f) in files.iter().enumerate() {
            let Some(pid) = f.get("projectID").and_then(|v| v.as_u64()) else {
                continue;
            };
            let Some(fid) = f.get("fileID").and_then(|v| v.as_u64()) else {
                continue;
            };

            if idx % 10 == 0 {
                emit_progress(
                    app,
                    "cfpack-resolve",
                    &format!("Preparing {pack_name}"),
                    &format!("Resolving mod files ({}/{})", idx + 1, files.len()),
                    idx,
                    files.len(),
                    false,
                    None,
                );
            }

            if let Ok(resolved) =
                resolve_curseforge_specific_file(client, curseforge_api_key, pid, fid).await
            {
                let subfolder = if resolved.file_name.ends_with(".zip") {
                    "resourcepacks"
                } else {
                    "mods"
                };
                let dest = profile_dir.join(subfolder).join(&resolved.file_name);
                dl_tasks.push(DownloadTaskItem {
                    url: resolved.download_url,
                    dest,
                    sha1: None,
                    sha512: None,
                    expected_size: None,
                    fast_exist_check: true,
                });
            }
        }

        download_batch(
            app,
            client,
            "cfpack-dl",
            &format!("Installing {pack_name}"),
            "Downloading modpack files",
            dl_tasks,
            concurrency,
        )
        .await?;
    }

    let _ = sync_profile_disk_content(db, &profile.id, &profile_dir, &HashMap::new());

    emit_progress(
        app,
        "cfpack-dl",
        &format!("Modpack '{pack_name}' Ready!"),
        "Ready to play",
        100,
        100,
        true,
        None,
    );

    db.get_profile(&profile.id)
}

fn extract_overrides_from_zip(
    archive_path: &Path,
    profile_dir: &Path,
    prefixes: &[&str],
) -> anyhow::Result<()> {
    let file = fs::File::open(archive_path)?;
    let mut zip = zip::ZipArchive::new(file)?;

    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().to_string();
        for prefix in prefixes {
            if let Some(rel) = name.strip_prefix(prefix) {
                if rel.is_empty() || rel.contains("..") {
                    continue;
                }
                let out = profile_dir.join(rel);
                if let Some(p) = out.parent() {
                    fs::create_dir_all(p)?;
                }
                let mut out_f = fs::File::create(&out)?;
                std::io::copy(&mut entry, &mut out_f)?;
                break;
            }
        }
    }
    Ok(())
}
