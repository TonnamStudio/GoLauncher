use crate::content::jar_inspector::{format_file_modified, image_file_to_data_url};
use crate::content::prism::sync_profile_disk_content;
use crate::db::Database;
use crate::models::{
    ConfigFileEntry, GameProfile, ModLoaderType, SavedServerEntry, ScreenshotEntry,
    WorldBackupEntry, WorldSaveEntry,
};
use crate::paths::LauncherPaths;
use flate2::read::GzDecoder;
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

/// Duplicates an existing Installation (metadata + mods + configs + resourcepacks + shaderpacks + options).
pub fn duplicate_installation(
    db: &Database,
    paths: &LauncherPaths,
    source_profile_id: &str,
    custom_name: Option<String>,
) -> anyhow::Result<GameProfile> {
    let src = db.get_profile(source_profile_id)?;
    let new_name = custom_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{} (Copy)", src.name));

    let created = db.create_profile(
        &new_name,
        &src.game_version,
        src.loader.clone(),
        src.loader_version.clone(),
        src.preset_tag.clone(),
        src.icon.clone(),
        src.memory_mb,
    )?;

    if src.jvm_args.is_some() || src.java_path.is_some() {
        let _ = db.update_profile_full(
            &created.id,
            &created.name,
            &created.game_version,
            created.loader.clone(),
            created.loader_version.clone(),
            created.icon.clone(),
            created.memory_mb,
            src.jvm_args.clone(),
            src.java_path.clone(),
        );
    }

    let src_dir = paths.profile_dir(&src.slug);
    let dst_dir = paths.ensure_profile_dirs(&created.slug)?;

    for folder in ["mods", "config", "resourcepacks", "shaderpacks"] {
        let s = src_dir.join(folder);
        if s.is_dir() {
            copy_dir_all(&s, &dst_dir.join(folder))?;
        }
    }
    for file in [
        "options.txt",
        "servers.dat",
        "go_servers.json",
        "optionsof.txt",
        "optionsshaders.txt",
    ] {
        let sf = src_dir.join(file);
        if sf.is_file() {
            let _ = fs::copy(&sf, dst_dir.join(file));
        }
    }

    // Clone installed_content records preserving source & project IDs
    let old_items = db.list_installed_content(&src.id)?;
    for mut item in old_items {
        item.id = uuid::Uuid::new_v4().to_string();
        item.profile_id = created.id.clone();
        let _ = db.upsert_installed_content(&item);
    }
    let _ = sync_profile_disk_content(db, &created.id, &dst_dir, &HashMap::new());

    db.get_profile(&created.id)
}

/// Exports an Installation as either a Modrinth `.mrpack` OR a Prism/MultiMC compatible `.zip` archive!
pub fn export_installation_archive(
    db: &Database,
    paths: &LauncherPaths,
    profile_id: &str,
    dest_file: &Path,
) -> anyhow::Result<()> {
    let profile = db.get_profile(profile_id)?;
    let profile_dir = paths.profile_dir(&profile.slug);

    if let Some(parent) = dest_file.parent() {
        fs::create_dir_all(parent)?;
    }

    let out_file = fs::File::create(dest_file)?;
    let mut zip = zip::ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let is_mrpack = dest_file
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("mrpack"))
        .unwrap_or(true);

    if is_mrpack {
        // Build `modrinth.index.json`
        let mut deps = serde_json::Map::new();
        deps.insert("minecraft".into(), json!(profile.game_version));
        let loader_ver = profile
            .loader_version
            .clone()
            .unwrap_or_else(|| "*".to_string());
        match profile.loader {
            ModLoaderType::Fabric => {
                deps.insert("fabric-loader".into(), json!(loader_ver));
            }
            ModLoaderType::Quilt => {
                deps.insert("quilt-loader".into(), json!(loader_ver));
            }
            ModLoaderType::Neoforge => {
                deps.insert("neoforge".into(), json!(loader_ver));
            }
            ModLoaderType::Forge => {
                deps.insert("forge".into(), json!(loader_ver));
            }
            ModLoaderType::Vanilla => {}
        }

        let index_json = json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": profile.name,
            "summary": format!("Exported from Go Launcher ({} {})", profile.loader.as_str(), profile.game_version),
            "files": [],
            "dependencies": deps
        });

        zip.start_file("modrinth.index.json", opts)?;
        zip.write_all(serde_json::to_string_pretty(&index_json)?.as_bytes())?;

        add_profile_files_to_zip(&mut zip, &profile_dir, "overrides", opts)?;
    } else {
        // Build Prism Launcher / MultiMC compatible `.zip` (`mmc-pack.json` + `instance.cfg` + `.minecraft/...`)
        let mut components = vec![json!({
            "important": true,
            "uid": "net.minecraft",
            "version": profile.game_version
        })];
        let lv = profile.loader_version.clone().unwrap_or_default();
        match profile.loader {
            ModLoaderType::Fabric => components.push(json!({
                "uid": "net.fabricmc.fabric-loader",
                "version": lv
            })),
            ModLoaderType::Quilt => components.push(json!({
                "uid": "org.quiltmc.quilt-loader",
                "version": lv
            })),
            ModLoaderType::Neoforge => components.push(json!({
                "uid": "net.neoforged",
                "version": lv
            })),
            ModLoaderType::Forge => components.push(json!({
                "uid": "net.minecraftforge",
                "version": lv
            })),
            ModLoaderType::Vanilla => {}
        }

        let mmc_pack = json!({
            "components": components,
            "formatVersion": 1
        });
        zip.start_file("mmc-pack.json", opts)?;
        zip.write_all(serde_json::to_string_pretty(&mmc_pack)?.as_bytes())?;

        let instance_cfg = format!(
            "[General]\nInstanceType=OneSix\nname={}\nMaxMemAlloc={}\n",
            profile.name, profile.memory_mb
        );
        zip.start_file("instance.cfg", opts)?;
        zip.write_all(instance_cfg.as_bytes())?;

        add_profile_files_to_zip(&mut zip, &profile_dir, ".minecraft", opts)?;
    }

    zip.finish()?;
    Ok(())
}

fn add_profile_files_to_zip(
    zip: &mut zip::ZipWriter<fs::File>,
    profile_dir: &Path,
    prefix: &str,
    opts: SimpleFileOptions,
) -> anyhow::Result<()> {
    for folder in ["mods", "config", "resourcepacks", "shaderpacks"] {
        let dir = profile_dir.join(folder);
        if dir.is_dir() {
            add_dir_recursive_to_zip(zip, &dir, &format!("{prefix}/{folder}"), opts)?;
        }
    }
    for single in ["options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"] {
        let f = profile_dir.join(single);
        if f.is_file() {
            if let Ok(bytes) = fs::read(&f) {
                zip.start_file(format!("{prefix}/{single}"), opts)?;
                zip.write_all(&bytes)?;
            }
        }
    }
    Ok(())
}

fn add_dir_recursive_to_zip(
    zip: &mut zip::ZipWriter<fs::File>,
    dir: &Path,
    zip_prefix: &str,
    opts: SimpleFileOptions,
) -> anyhow::Result<()> {
    for entry in fs::read_dir(dir)?.flatten() {
        let p = entry.path();
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname == ".index" {
            continue;
        }
        let rel = format!("{zip_prefix}/{fname}");
        if p.is_dir() {
            add_dir_recursive_to_zip(zip, &p, &rel, opts)?;
        } else if p.is_file() {
            let bytes = fs::read(&p)?;
            zip.start_file(rel, opts)?;
            zip.write_all(&bytes)?;
        }
    }
    Ok(())
}

/// Lists screenshots inside `<profile>/screenshots/` (newest first).
pub fn list_screenshots(paths: &LauncherPaths, slug: &str) -> Vec<ScreenshotEntry> {
    let dir = paths.profile_dir(slug).join("screenshots");
    let _ = fs::create_dir_all(&dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return vec![];
    };

    let mut items: Vec<(std::time::SystemTime, ScreenshotEntry)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            continue;
        }

        let Ok(meta) = fs::metadata(&p) else {
            continue;
        };
        let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let Some(data_url) = image_file_to_data_url(&p) else {
            continue;
        };

        items.push((
            mtime,
            ScreenshotEntry {
                file_name: entry.file_name().to_string_lossy().to_string(),
                file_path: p.to_string_lossy().to_string(),
                data_url,
                modified_at: format_file_modified(&p).unwrap_or_default(),
                size_kb: (meta.len() / 1024).max(1),
            },
        ));
    }

    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, s)| s).collect()
}

pub fn delete_screenshot(paths: &LauncherPaths, slug: &str, file_name: &str) -> anyhow::Result<()> {
    if file_name.contains("..") || file_name.contains('/') || file_name.contains('\\') {
        anyhow::bail!("Invalid screenshot filename");
    }
    let target = paths.profile_dir(slug).join("screenshots").join(file_name);
    if target.is_file() {
        fs::remove_file(target)?;
    }
    Ok(())
}

/// Lists Singleplayer World saves inside `<profile>/saves/` for 1-click Quick Play!
pub fn list_world_saves(paths: &LauncherPaths, slug: &str) -> Vec<WorldSaveEntry> {
    let saves_dir = paths.profile_dir(slug).join("saves");
    let Ok(entries) = fs::read_dir(&saves_dir) else {
        return vec![];
    };

    let mut out: Vec<(std::time::SystemTime, WorldSaveEntry)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() || !p.join("level.dat").is_file() {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().to_string();
        let level_dat = p.join("level.dat");
        let mtime = fs::metadata(&level_dat)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let modified_at = format_file_modified(&level_dat).unwrap_or_default();
        let icon_data_url = image_file_to_data_url(&p.join("icon.png"));
        let display_name = extract_level_name_from_nbt(&level_dat).unwrap_or_else(|| folder_name.clone());
        let size_bytes = dir_size_bytes(&p);

        out.push((
            mtime,
            WorldSaveEntry {
                folder_name,
                display_name,
                icon_data_url,
                modified_at,
                size_bytes,
            },
        ));
    }

    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, w)| w).collect()
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total = total.saturating_add(dir_size_bytes(&p));
        } else if let Ok(meta) = entry.metadata() {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

fn validate_single_segment(name: &str) -> anyhow::Result<()> {
    if name.trim().is_empty()
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        anyhow::bail!("Invalid name: {name}");
    }
    Ok(())
}

/// Creates a `.zip` backup of `<profile>/saves/<world_folder>` inside `<profile>/world-backups/`.
pub fn backup_profile_world(
    paths: &LauncherPaths,
    slug: &str,
    world_folder: &str,
    is_auto: bool,
) -> anyhow::Result<WorldBackupEntry> {
    validate_single_segment(world_folder)?;
    let profile_dir = paths.profile_dir(slug);
    let world_dir = profile_dir.join("saves").join(world_folder);
    if !world_dir.is_dir() {
        anyhow::bail!("World folder not found: {world_folder}");
    }

    let backups_dir = profile_dir.join("world-backups");
    fs::create_dir_all(&backups_dir)?;

    let safe_prefix: String = world_folder
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let tag = if is_auto { "auto" } else { "manual" };
    let file_name = format!("{safe_prefix}__{tag}__{stamp}.zip");
    let dest = backups_dir.join(&file_name);

    let out_file = fs::File::create(&dest)?;
    let mut zip = zip::ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    add_dir_recursive_to_zip(&mut zip, &world_dir, world_folder, opts)?;
    zip.finish()?;

    // Prune older auto-backups beyond 5 for the same world to keep disk tidy
    if is_auto {
        let auto_prefix = format!("{safe_prefix}__auto__");
        if let Ok(entries) = fs::read_dir(&backups_dir) {
            let mut autos: Vec<(std::time::SystemTime, std::path::PathBuf)> = entries
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with(&auto_prefix) && n.ends_with(".zip") {
                        let mtime = e
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                        Some((mtime, e.path()))
                    } else {
                        None
                    }
                })
                .collect();
            autos.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, old_path) in autos.into_iter().skip(5) {
                let _ = fs::remove_file(old_path);
            }
        }
    }

    let size_bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    let created_at = format_file_modified(&dest).unwrap_or_default();

    Ok(WorldBackupEntry {
        file_name,
        world_folder: world_folder.to_string(),
        size_bytes,
        created_at,
        file_path: dest.to_string_lossy().to_string(),
        is_auto,
    })
}

/// Automatically backs up up to the 3 most recently modified worlds before launching the game.
pub fn auto_backup_recent_worlds(paths: &LauncherPaths, slug: &str) -> Vec<String> {
    let worlds = list_world_saves(paths, slug);
    let mut notes = Vec::new();
    for w in worlds.into_iter().take(3) {
        // Skip massive worlds > 500 MB for instant pre-launch auto-backup; users can still manually backup any size
        if w.size_bytes > 500 * 1024 * 1024 {
            continue;
        }
        if let Ok(entry) = backup_profile_world(paths, slug, &w.folder_name, true) {
            notes.push(format!(
                "[GoLauncher Auto-Backup] Backed up world '{}' -> {} ({:.1} MB)",
                w.display_name,
                entry.file_name,
                entry.size_bytes as f64 / (1024.0 * 1024.0)
            ));
        }
    }
    notes
}

pub fn list_world_backups(paths: &LauncherPaths, slug: &str) -> Vec<WorldBackupEntry> {
    let backups_dir = paths.profile_dir(slug).join("world-backups");
    let Ok(entries) = fs::read_dir(&backups_dir) else {
        return vec![];
    };

    let mut out: Vec<(std::time::SystemTime, WorldBackupEntry)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        if !file_name.to_lowercase().ends_with(".zip") {
            continue;
        }
        let meta = match fs::metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let parts: Vec<&str> = file_name.split("__").collect();
        let world_folder = parts
            .first()
            .map(|s| s.to_string())
            .unwrap_or_else(|| file_name.trim_end_matches(".zip").to_string());
        let is_auto = parts.get(1).map(|t| *t == "auto").unwrap_or(false);

        out.push((
            mtime,
            WorldBackupEntry {
                file_name,
                world_folder,
                size_bytes: meta.len(),
                created_at: format_file_modified(&p).unwrap_or_default(),
                file_path: p.to_string_lossy().to_string(),
                is_auto,
            },
        ));
    }

    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, b)| b).collect()
}

/// Safely restores a world backup `.zip` into `<profile>/saves/` (blocks path traversal).
pub fn restore_world_backup(
    paths: &LauncherPaths,
    slug: &str,
    backup_file_name: &str,
) -> anyhow::Result<String> {
    validate_single_segment(backup_file_name)?;
    let profile_dir = paths.profile_dir(slug);
    let zip_path = profile_dir.join("world-backups").join(backup_file_name);
    if !zip_path.is_file() {
        anyhow::bail!("Backup file not found: {backup_file_name}");
    }

    let saves_dir = profile_dir.join("saves");
    fs::create_dir_all(&saves_dir)?;

    let file = fs::File::open(&zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    // Determine top-level folder inside the backup zip
    let mut root_folder: Option<String> = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let normalized = entry.name().replace('\\', "/");
        if normalized.contains("..") || normalized.starts_with('/') {
            anyhow::bail!("Unsafe path inside backup archive: {}", entry.name());
        }
        if let Some(first) = normalized.split('/').next().filter(|s| !s.is_empty()) {
            root_folder.get_or_insert_with(|| first.to_string());
        }
    }

    let folder_name = root_folder.unwrap_or_else(|| {
        backup_file_name
            .split("__")
            .next()
            .unwrap_or("RestoredWorld")
            .to_string()
    });
    validate_single_segment(&folder_name)?;

    let target_world_dir = saves_dir.join(&folder_name);
    if target_world_dir.exists() {
        // Safety snapshot before overwriting an existing world
        let _ = backup_profile_world(paths, slug, &folder_name, true);
        fs::remove_dir_all(&target_world_dir)?;
    }

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            anyhow::bail!("Blocked unsafe zip path traversal in world backup");
        };
        let out_path = saves_dir.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }

    Ok(folder_name)
}

pub fn delete_world_backup(
    paths: &LauncherPaths,
    slug: &str,
    backup_file_name: &str,
) -> anyhow::Result<()> {
    validate_single_segment(backup_file_name)?;
    let target = paths
        .profile_dir(slug)
        .join("world-backups")
        .join(backup_file_name);
    if target.is_file() {
        fs::remove_file(target)?;
    }
    Ok(())
}

pub fn duplicate_profile_world(
    paths: &LauncherPaths,
    slug: &str,
    world_folder: &str,
) -> anyhow::Result<String> {
    validate_single_segment(world_folder)?;
    let saves_dir = paths.profile_dir(slug).join("saves");
    let src = saves_dir.join(world_folder);
    if !src.is_dir() {
        anyhow::bail!("World folder not found: {world_folder}");
    }

    let mut idx = 1u32;
    let mut dst_name = format!("{world_folder}_copy");
    while saves_dir.join(&dst_name).exists() {
        idx += 1;
        dst_name = format!("{world_folder}_copy_{idx}");
    }
    copy_dir_all(&src, &saves_dir.join(&dst_name))?;
    Ok(dst_name)
}

pub fn delete_profile_world(
    paths: &LauncherPaths,
    slug: &str,
    world_folder: &str,
) -> anyhow::Result<()> {
    validate_single_segment(world_folder)?;
    let target = paths.profile_dir(slug).join("saves").join(world_folder);
    if target.is_dir() {
        fs::remove_dir_all(target)?;
    }
    Ok(())
}

/// Lists editable text config files inside `<profile>/config/`, `<profile>/defaultconfigs/`, and root options files.
pub fn list_profile_configs(paths: &LauncherPaths, slug: &str) -> Vec<ConfigFileEntry> {
    let profile_dir = paths.profile_dir(slug);
    let mut out = Vec::new();

    for root_file in ["options.txt", "optionsof.txt", "optionsshaders.txt"] {
        let p = profile_dir.join(root_file);
        if p.is_file() {
            if let Some(entry) = make_config_entry(&profile_dir, &p) {
                out.push(entry);
            }
        }
    }

    for folder in ["config", "defaultconfigs"] {
        let dir = profile_dir.join(folder);
        if dir.is_dir() {
            collect_config_files(&profile_dir, &dir, 0, &mut out);
        }
    }

    out.sort_by(|a, b| a.rel_path.to_lowercase().cmp(&b.rel_path.to_lowercase()));
    out
}

fn collect_config_files(
    profile_dir: &Path,
    current: &Path,
    depth: usize,
    out: &mut Vec<ConfigFileEntry>,
) {
    if depth > 4 || out.len() >= 600 {
        return;
    }
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_config_files(profile_dir, &p, depth + 1, out);
        } else if p.is_file() {
            if let Some(item) = make_config_entry(profile_dir, &p) {
                out.push(item);
            }
        }
    }
}

fn make_config_entry(profile_dir: &Path, file: &Path) -> Option<ConfigFileEntry> {
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if !matches!(
        ext.as_str(),
        "toml" | "json" | "json5" | "properties" | "cfg" | "conf" | "yml" | "yaml" | "txt" | "ini"
    ) {
        return None;
    }
    let meta = fs::metadata(file).ok()?;
    if meta.len() > 2 * 1024 * 1024 {
        return None;
    }
    let rel = file
        .strip_prefix(profile_dir)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    let file_name = file.file_name()?.to_string_lossy().to_string();
    let bak_path = format!("{}.golauncher.bak", file.to_string_lossy());
    Some(ConfigFileEntry {
        rel_path: rel,
        file_name,
        extension: ext,
        size_bytes: meta.len(),
        modified_at: format_file_modified(file).unwrap_or_default(),
        has_backup: Path::new(&bak_path).is_file(),
    })
}

fn resolve_safe_config_path(profile_dir: &Path, rel_path: &str) -> anyhow::Result<std::path::PathBuf> {
    let norm = rel_path.replace('\\', "/");
    if norm.is_empty() || norm.contains("..") || norm.starts_with('/') || norm.contains(':') {
        anyhow::bail!("Invalid config path: {rel_path}");
    }
    let allowed = norm.starts_with("config/")
        || norm.starts_with("defaultconfigs/")
        || matches!(norm.as_str(), "options.txt" | "optionsof.txt" | "optionsshaders.txt");
    if !allowed {
        anyhow::bail!("Config editing is restricted to config/ and Minecraft options files");
    }
    let candidate = profile_dir.join(&norm);
    Ok(candidate)
}

pub fn read_profile_config(
    paths: &LauncherPaths,
    slug: &str,
    rel_path: &str,
) -> anyhow::Result<String> {
    let target = resolve_safe_config_path(&paths.profile_dir(slug), rel_path)?;
    let bytes = fs::read(&target)?;
    if bytes.len() > 2 * 1024 * 1024 {
        anyhow::bail!("Config file is larger than 2 MB");
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub fn save_profile_config(
    paths: &LauncherPaths,
    slug: &str,
    rel_path: &str,
    content: &str,
) -> anyhow::Result<()> {
    let target = resolve_safe_config_path(&paths.profile_dir(slug), rel_path)?;
    let bak_path = std::path::PathBuf::from(format!("{}.golauncher.bak", target.to_string_lossy()));
    if target.is_file() && !bak_path.is_file() {
        let _ = fs::copy(&target, &bak_path);
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, content.as_bytes())?;
    Ok(())
}

pub fn reset_profile_config(
    paths: &LauncherPaths,
    slug: &str,
    rel_path: &str,
) -> anyhow::Result<String> {
    let target = resolve_safe_config_path(&paths.profile_dir(slug), rel_path)?;
    let bak_path = std::path::PathBuf::from(format!("{}.golauncher.bak", target.to_string_lossy()));
    if !bak_path.is_file() {
        anyhow::bail!("No original backup found for {rel_path}");
    }
    let original = fs::read_to_string(&bak_path)?;
    fs::write(&target, original.as_bytes())?;
    Ok(original)
}

/// Creates a Windows Desktop `.lnk` shortcut that launches GoLauncher directly into this Installation!
pub fn create_desktop_shortcut(profile_id: &str, profile_name: &str) -> anyhow::Result<String> {
    let desktop = dirs::desktop_dir()
        .ok_or_else(|| anyhow::anyhow!("Could not locate Windows Desktop directory"))?;
    let exe_path = std::env::current_exe()?;
    let safe_name: String = profile_name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let link_name = format!("GoLauncher - {}.lnk", safe_name.trim());
    let link_path = desktop.join(&link_name);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let ps_escape = |s: &str| s.replace('\'', "''");
        let ps_script = format!(
            "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
             $s.TargetPath = '{}'; \
             $s.Arguments = '--launch-profile {}'; \
             $s.WorkingDirectory = '{}'; \
             $s.IconLocation = '{},0'; \
             $s.Description = 'Launch {} via GoLauncher'; \
             $s.Save()",
            ps_escape(&link_path.to_string_lossy()),
            ps_escape(&exe_path.to_string_lossy()),
            ps_escape(profile_id),
            ps_escape(
                &exe_path
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default()
            ),
            ps_escape(&exe_path.to_string_lossy()),
            ps_escape(profile_name),
        );

        let output = std::process::Command::new("powershell")
            .creation_flags(0x08000000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &ps_script,
            ])
            .output()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Failed to create Desktop shortcut: {err}");
        }
    }

    Ok(link_path.to_string_lossy().to_string())
}

/// Lists Multiplayer Servers from `<profile>/go_servers.json` merged with Minecraft's `<profile>/servers.dat`!
pub fn list_saved_servers(paths: &LauncherPaths, slug: &str) -> Vec<SavedServerEntry> {
    let pdir = paths.profile_dir(slug);
    let json_path = pdir.join("go_servers.json");
    let mut servers: Vec<SavedServerEntry> = fs::read_to_string(&json_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    // Also parse any servers added inside Minecraft itself from `servers.dat`
    let dat_path = pdir.join("servers.dat");
    if dat_path.is_file() {
        for s in parse_servers_dat_nbt(&dat_path) {
            if !servers
                .iter()
                .any(|e| e.address.eq_ignore_ascii_case(&s.address))
            {
                servers.push(s);
            }
        }
    }

    servers
}

pub fn add_saved_server(
    paths: &LauncherPaths,
    slug: &str,
    name: &str,
    address: &str,
) -> anyhow::Result<Vec<SavedServerEntry>> {
    let clean_addr = address.trim();
    if clean_addr.is_empty() {
        anyhow::bail!("Server address cannot be empty");
    }
    let clean_name = if name.trim().is_empty() {
        clean_addr
    } else {
        name.trim()
    };

    let mut list = list_saved_servers(paths, slug);
    list.retain(|s| !s.address.eq_ignore_ascii_case(clean_addr));
    list.insert(
        0,
        SavedServerEntry {
            name: clean_name.to_string(),
            address: clean_addr.to_string(),
        },
    );

    save_servers_both_formats(&paths.profile_dir(slug), &list)?;
    Ok(list)
}

pub fn remove_saved_server(
    paths: &LauncherPaths,
    slug: &str,
    address: &str,
) -> anyhow::Result<Vec<SavedServerEntry>> {
    let mut list = list_saved_servers(paths, slug);
    list.retain(|s| !s.address.eq_ignore_ascii_case(address.trim()));
    save_servers_both_formats(&paths.profile_dir(slug), &list)?;
    Ok(list)
}

fn save_servers_both_formats(pdir: &Path, list: &[SavedServerEntry]) -> anyhow::Result<()> {
    fs::create_dir_all(pdir)?;
    fs::write(
        pdir.join("go_servers.json"),
        serde_json::to_string_pretty(list)?,
    )?;

    // Also write valid uncompressed Minecraft `servers.dat` NBT so servers appear inside Minecraft's Multiplayer menu!
    let mut nbt = Vec::new();
    nbt.push(0x0A); // Root TAG_Compound
    nbt.extend_from_slice(&0u16.to_be_bytes());

    nbt.push(0x09); // TAG_List "servers"
    write_nbt_str(&mut nbt, "servers");
    nbt.push(0x0A); // Element type TAG_Compound
    nbt.extend_from_slice(&(list.len() as i32).to_be_bytes());

    for srv in list {
        nbt.push(0x08); // TAG_String "name"
        write_nbt_str(&mut nbt, "name");
        write_nbt_str(&mut nbt, &srv.name);

        nbt.push(0x08); // TAG_String "ip"
        write_nbt_str(&mut nbt, "ip");
        write_nbt_str(&mut nbt, &srv.address);

        nbt.push(0x00); // TAG_End compound
    }
    nbt.push(0x00); // TAG_End root

    let _ = fs::write(pdir.join("servers.dat"), nbt);
    Ok(())
}

fn write_nbt_str(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize) as u16;
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(&bytes[..len as usize]);
}

/// Scans uncompressed or gzipped `level.dat` NBT bytes for `TAG_String` `"LevelName"`.
fn extract_level_name_from_nbt(level_dat: &Path) -> Option<String> {
    let raw = read_maybe_gzipped(level_dat)?;
    find_nbt_string_tag(&raw, b"LevelName")
}

/// Scans `servers.dat` NBT bytes for pairs of `"name"` and `"ip"` `TAG_String`s.
fn parse_servers_dat_nbt(servers_dat: &Path) -> Vec<SavedServerEntry> {
    let Some(bytes) = read_maybe_gzipped(servers_dat) else {
        return vec![];
    };
    let mut results = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut i = 0;

    while i + 5 < bytes.len() {
        if bytes[i] == 0x08 {
            let key_len = u16::from_be_bytes([bytes[i + 1], bytes[i + 2]]) as usize;
            if key_len > 0 && key_len <= 16 && i + 3 + key_len + 2 <= bytes.len() {
                let key = &bytes[i + 3..i + 3 + key_len];
                if key == b"name" || key == b"ip" {
                    let val_pos = i + 3 + key_len;
                    let val_len =
                        u16::from_be_bytes([bytes[val_pos], bytes[val_pos + 1]]) as usize;
                    if val_len <= 256 && val_pos + 2 + val_len <= bytes.len() {
                        if let Ok(val_str) =
                            std::str::from_utf8(&bytes[val_pos + 2..val_pos + 2 + val_len])
                        {
                            if key == b"name" {
                                cur_name = Some(val_str.to_string());
                            } else if key == b"ip" && !val_str.trim().is_empty() {
                                results.push(SavedServerEntry {
                                    name: cur_name
                                        .take()
                                        .unwrap_or_else(|| val_str.to_string()),
                                    address: val_str.to_string(),
                                });
                            }
                            i = val_pos + 2 + val_len;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }

    results
}

fn find_nbt_string_tag(bytes: &[u8], tag_name: &[u8]) -> Option<String> {
    let tlen = tag_name.len();
    for i in 0..bytes.len().saturating_sub(tlen + 5) {
        if bytes[i] == 0x08 {
            let klen = u16::from_be_bytes([bytes[i + 1], bytes[i + 2]]) as usize;
            if klen == tlen && &bytes[i + 3..i + 3 + tlen] == tag_name {
                let vpos = i + 3 + tlen;
                let vlen = u16::from_be_bytes([bytes[vpos], bytes[vpos + 1]]) as usize;
                if vpos + 2 + vlen <= bytes.len() {
                    return String::from_utf8(bytes[vpos + 2..vpos + 2 + vlen].to_vec()).ok();
                }
            }
        }
    }
    None
}

fn read_maybe_gzipped(path: &Path) -> Option<Vec<u8>> {
    let raw = fs::read(path).ok()?;
    if raw.starts_with(&[0x1F, 0x8B]) {
        let mut decoder = GzDecoder::new(&raw[..]);
        let mut out = Vec::new();
        decoder.read_to_end(&mut out).ok()?;
        Some(out)
    } else {
        Some(raw)
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)?.flatten() {
        let p = entry.path();
        let out = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_all(&p, &out)?;
        } else if p.is_file() {
            let _ = fs::copy(&p, &out);
        }
    }
    Ok(())
}
