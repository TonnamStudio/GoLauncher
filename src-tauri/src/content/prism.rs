use crate::content::jar_inspector::{
    format_file_modified, image_bytes_to_data_url, image_file_to_data_url, inspect_jar_or_pack,
};
use crate::db::Database;
use crate::models::{
    ContentType, GameProfile, InstalledContent, ModLoaderType, PrismInstanceCandidate,
};
use crate::paths::LauncherPaths;
use crate::runtime::downloader::emit_progress;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Default)]
pub struct PwTomlMeta {
    pub name: Option<String>,
    pub source: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub sha512: Option<String>,
}

/// Discovers Prism Launcher / MultiMC instances from `%APPDATA%\PrismLauncher` (or a custom directory).
pub fn discover_prism_instances(custom_root: Option<&Path>) -> Vec<PrismInstanceCandidate> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom_root {
        roots.push(c.to_path_buf());
    } else if let Some(appdata) = dirs::data_dir() {
        roots.push(appdata.join("PrismLauncher"));
        roots.push(appdata.join("MultiMC"));
    }

    let mut out = Vec::new();
    for root in roots {
        // Support passing either the PrismLauncher root OR its `instances/` subfolder OR a single instance folder
        let (instances_dir, icons_dir) = if root.join("mmc-pack.json").exists() || root.join("instance.cfg").exists() {
            let parent_icons = root
                .parent()
                .and_then(|p| p.parent())
                .map(|p| p.join("icons"));
            if let Some(cand) = inspect_single_prism_dir(&root, parent_icons.as_deref()) {
                out.push(cand);
            }
            continue;
        } else if root.join("instances").is_dir() {
            (root.join("instances"), Some(root.join("icons")))
        } else {
            let parent_icons = root.parent().map(|p| p.join("icons"));
            (root, parent_icons)
        };

        let Ok(entries) = fs::read_dir(&instances_dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.starts_with('.') || dir_name.starts_with("_MMC") {
                continue;
            }
            if let Some(cand) = inspect_single_prism_dir(&path, icons_dir.as_deref()) {
                out.push(cand);
            }
        }
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn inspect_single_prism_dir(
    inst_dir: &Path,
    icons_dir: Option<&Path>,
) -> Option<PrismInstanceCandidate> {
    let mmc_path = inst_dir.join("mmc-pack.json");
    let cfg_path = inst_dir.join("instance.cfg");
    if !mmc_path.exists() && !cfg_path.exists() {
        return None;
    }

    let cfg_map = parse_instance_cfg(&cfg_path);
    let folder_name = inst_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Prism Instance")
        .to_string();
    let name = cfg_map
        .get("name")
        .cloned()
        .filter(|s| !s.is_empty())
        .unwrap_or(folder_name);

    let memory_mb = cfg_map.get("MaxMemAlloc").and_then(|v| v.parse::<u32>().ok());

    let (game_version, loader, loader_version) = if mmc_path.exists() {
        parse_mmc_pack_file(&mmc_path)
    } else {
        ("1.21.4".to_string(), ModLoaderType::Vanilla, None)
    };

    let mc_dir = find_prism_mc_subdir(inst_dir);
    let mod_count = mc_dir
        .as_ref()
        .map(|d| count_jars_in_dir(&d.join("mods")))
        .unwrap_or(0);

    let icon_data_url = resolve_prism_icon(inst_dir, mc_dir.as_deref(), cfg_map.get("iconKey").map(|s| s.as_str()), icons_dir);

    Some(PrismInstanceCandidate {
        name,
        path: inst_dir.to_string_lossy().to_string(),
        game_version,
        loader: loader.as_str().to_string(),
        loader_version,
        icon_data_url,
        mod_count,
        memory_mb,
    })
}

/// Imports a live Prism Launcher instance folder into Go Launcher!
pub fn import_prism_instance_folder(
    app: &AppHandle,
    db: &Database,
    paths: &LauncherPaths,
    inst_dir: &Path,
) -> anyhow::Result<GameProfile> {
    let icons_dir = inst_dir
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("icons"));

    let cand = inspect_single_prism_dir(inst_dir, icons_dir.as_deref())
        .ok_or_else(|| anyhow::anyhow!("Invalid Prism Launcher instance folder: {:?}", inst_dir))?;

    emit_progress(
        app,
        "prism-import",
        &format!("Importing Prism Instance: {}", cand.name),
        "Copying mods, configs, resource packs, and worlds...",
        15,
        100,
        false,
        None,
    );

    let settings = db.get_settings()?;
    let cfg_map = parse_instance_cfg(&inst_dir.join("instance.cfg"));
    let mem = cand.memory_mb.unwrap_or(settings.default_memory_mb);

    let profile = db.create_profile(
        &cand.name,
        &cand.game_version,
        ModLoaderType::from_str_lossy(&cand.loader),
        cand.loader_version,
        Some("prism".to_string()),
        cand.icon_data_url,
        mem,
    )?;

    if let Some(jvm) = cfg_map.get("JvmArgs").filter(|s| !s.trim().is_empty()) {
        let _ = db.update_profile_full(
            &profile.id,
            &profile.name,
            &profile.game_version,
            profile.loader.clone(),
            profile.loader_version.clone(),
            profile.icon.clone(),
            profile.memory_mb,
            Some(jvm.clone()),
            None,
        );
    }

    let target_dir = paths.ensure_profile_dirs(&profile.slug)?;
    if let Some(src_mc) = find_prism_mc_subdir(inst_dir) {
        // Copy mods, config, resourcepacks, shaderpacks, saves, options.txt, servers.dat
        for folder in ["mods", "config", "resourcepacks", "shaderpacks", "saves"] {
            let s = src_mc.join(folder);
            if s.is_dir() {
                copy_dir_recursive(&s, &target_dir.join(folder), folder == "mods")?;
            }
        }
        for single in ["options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"] {
            let sf = src_mc.join(single);
            if sf.is_file() {
                let _ = fs::copy(&sf, target_dir.join(single));
            }
        }

        // Index all imported mods/packs with real embedded icons & Prism `.index/*.pw.toml` provider metadata!
        let pw_index = read_packwiz_index_dir(&src_mc.join("mods").join(".index"));
        sync_profile_disk_content(db, &profile.id, &target_dir, &pw_index)?;
    }

    emit_progress(
        app,
        "prism-import",
        &format!("Imported '{}'", cand.name),
        "Completed",
        100,
        100,
        true,
        None,
    );

    db.get_profile(&profile.id)
}

/// Checks if a `.zip` archive is a Prism Launcher / MultiMC exported instance (`mmc-pack.json` at root or 1 folder deep).
pub fn is_prism_export_zip(archive_path: &Path) -> bool {
    let Ok(file) = fs::File::open(archive_path) else {
        return false;
    };
    let Ok(zip) = zip::ZipArchive::new(file) else {
        return false;
    };
    let result = zip
        .file_names()
        .any(|n| n == "mmc-pack.json" || n.ends_with("/mmc-pack.json"));
    result
}

/// Imports an exported Prism Launcher / MultiMC `.zip` archive!
pub fn import_prism_export_zip(
    app: &AppHandle,
    db: &Database,
    paths: &LauncherPaths,
    archive_path: &Path,
) -> anyhow::Result<GameProfile> {
    let temp_extract = paths
        .cache_downloads
        .join(format!("prism-zip-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&temp_extract)?;

    emit_progress(
        app,
        "prism-zip",
        "Importing Prism Launcher Archive",
        "Extracting instance archive...",
        20,
        100,
        false,
        None,
    );

    crate::runtime::java_manager::extract_zip(archive_path, &temp_extract)?;

    // Locate directory containing `mmc-pack.json`
    let inst_root = if temp_extract.join("mmc-pack.json").exists() {
        temp_extract.clone()
    } else {
        let mut sub = None;
        if let Ok(entries) = fs::read_dir(&temp_extract) {
            for e in entries.flatten() {
                if e.path().is_dir() && e.path().join("mmc-pack.json").exists() {
                    sub = Some(e.path());
                    break;
                }
            }
        }
        sub.unwrap_or_else(|| temp_extract.clone())
    };

    let res = import_prism_instance_folder(app, db, paths, &inst_root);
    let _ = fs::remove_dir_all(&temp_extract);
    res
}

/// Scans `<profile_dir>/mods`, `resourcepacks`, and `shaderpacks` on disk, extracting embedded `.jar`/`.zip` icons, names, versions & modified timestamps!
pub fn sync_profile_disk_content(
    db: &Database,
    profile_id: &str,
    profile_dir: &Path,
    pw_hints: &HashMap<String, PwTomlMeta>,
) -> anyhow::Result<Vec<InstalledContent>> {
    let existing = db.list_installed_content(profile_id)?;
    let mut by_filename: HashMap<String, InstalledContent> = existing
        .into_iter()
        .map(|it| (it.file_name.clone(), it))
        .collect();

    let scan_targets = [
        (ContentType::Mod, "mods", &["jar"][..]),
        (ContentType::ResourcePack, "resourcepacks", &["zip"][..]),
        (ContentType::Shader, "shaderpacks", &["zip"][..]),
    ];

    let mut seen_files = std::collections::HashSet::new();

    for (ct, subfolder, valid_exts) in scan_targets {
        let folder = profile_dir.join(subfolder);
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let fname = entry.file_name().to_string_lossy().to_string();
            let enabled = !fname.ends_with(".disabled");
            let clean_name = fname.trim_end_matches(".disabled");
            let ext = Path::new(clean_name)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_lowercase();

            if !valid_exts.contains(&ext.as_str()) {
                continue;
            }

            seen_files.insert((ct.as_str().to_string(), fname.clone()));
            let modified_str = format_file_modified(&path);

            if let Some(mut cur) = by_filename.remove(&fname) {
                let mut needs_update = false;
                if cur.icon_url.is_none()
                    || cur.version_name == "Modpack"
                    || cur.version_name == "Local File"
                    || cur.modified_at != modified_str
                {
                    let inspected = inspect_jar_or_pack(&path);
                    if cur.icon_url.is_none() && inspected.icon_data_url.is_some() {
                        cur.icon_url = inspected.icon_data_url;
                        needs_update = true;
                    }
                    if let Some(real_name) = inspected.name {
                        if cur.name == clean_name.trim_end_matches(".jar").trim_end_matches(".zip")
                        {
                            cur.name = real_name;
                            needs_update = true;
                        }
                    }
                    if let Some(real_ver) = inspected.version {
                        if cur.version_name == "Modpack"
                            || cur.version_name == "Local File"
                            || cur.version_name.is_empty()
                        {
                            cur.version_name = real_ver;
                            needs_update = true;
                        }
                    }
                    if cur.modified_at != modified_str {
                        cur.modified_at = modified_str;
                        needs_update = true;
                    }
                }
                if needs_update {
                    let _ = db.upsert_installed_content(&cur);
                }
                continue;
            }

            // Brand new file on disk (imported via Modpack, Prism, or manually dropped in Explorer!)
            let inspected = inspect_jar_or_pack(&path);
            let pw = pw_hints.get(clean_name);

            let fallback_stem = clean_name
                .trim_end_matches(".jar")
                .trim_end_matches(".zip")
                .to_string();

            let display_name = pw
                .and_then(|p| p.name.clone())
                .or(inspected.name)
                .unwrap_or(fallback_stem);

            let version_name = inspected.version.unwrap_or_else(|| "1.0".to_string());
            let source = pw
                .map(|p| p.source.clone())
                .unwrap_or_else(|| "unknown".to_string());

            let rec = InstalledContent {
                id: uuid::Uuid::new_v4().to_string(),
                profile_id: profile_id.to_string(),
                content_type: ct.clone(),
                name: display_name,
                file_name: fname,
                version_name,
                source,
                source_project_id: pw.and_then(|p| p.project_id.clone()),
                source_version_id: pw.and_then(|p| p.version_id.clone()),
                sha512: pw.and_then(|p| p.sha512.clone()),
                murmur2: None,
                icon_url: inspected.icon_data_url,
                author: inspected.author,
                modified_at: modified_str,
                enabled,
                has_update: false,
                latest_version_id: None,
                latest_version_name: None,
                latest_source: None,
            };

            let _ = db.upsert_installed_content(&rec);
        }
    }

    // Prune DB records whose files were deleted manually from disk
    for (_fname, leftover) in by_filename {
        if matches!(
            leftover.content_type,
            ContentType::Mod | ContentType::ResourcePack | ContentType::Shader
        ) {
            let folder = profile_dir.join(leftover.content_type.target_subfolder());
            if !folder.join(&leftover.file_name).exists() {
                let _ = db.delete_installed_content(&leftover.id);
            }
        }
    }

    db.list_installed_content(profile_id)
}

fn find_prism_mc_subdir(inst_dir: &Path) -> Option<PathBuf> {
    for sub in [".minecraft", "minecraft"] {
        let p = inst_dir.join(sub);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

fn count_jars_in_dir(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.ends_with(".jar") || n.ends_with(".jar.disabled")
        })
        .count()
}

fn parse_instance_cfg(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('[') || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().trim_matches('"').to_string());
        }
    }
    map
}

fn parse_mmc_pack_file(path: &Path) -> (String, ModLoaderType, Option<String>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return ("1.21.4".into(), ModLoaderType::Vanilla, None);
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return ("1.21.4".into(), ModLoaderType::Vanilla, None);
    };

    let mut mc_ver = "1.21.4".to_string();
    let mut loader = ModLoaderType::Vanilla;
    let mut loader_ver = None;

    if let Some(comps) = json.get("components").and_then(|v| v.as_array()) {
        for c in comps {
            let uid = c.get("uid").and_then(|v| v.as_str()).unwrap_or_default();
            let ver = c
                .get("version")
                .or_else(|| c.get("cachedVersion"))
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            match uid {
                "net.minecraft" if !ver.is_empty() => mc_ver = ver.to_string(),
                "net.fabricmc.fabric-loader" => {
                    loader = ModLoaderType::Fabric;
                    if !ver.is_empty() {
                        loader_ver = Some(ver.to_string());
                    }
                }
                "org.quiltmc.quilt-loader" => {
                    loader = ModLoaderType::Quilt;
                    if !ver.is_empty() {
                        loader_ver = Some(ver.to_string());
                    }
                }
                "net.neoforged" => {
                    loader = ModLoaderType::Neoforge;
                    if !ver.is_empty() {
                        loader_ver = Some(ver.to_string());
                    }
                }
                "net.minecraftforge" => {
                    loader = ModLoaderType::Forge;
                    if !ver.is_empty() {
                        loader_ver = Some(ver.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    (mc_ver, loader, loader_ver)
}

fn resolve_prism_icon(
    inst_dir: &Path,
    mc_dir: Option<&Path>,
    icon_key: Option<&str>,
    icons_dir: Option<&Path>,
) -> Option<String> {
    // 1. Direct `icon.png` inside instance or `.minecraft`
    for direct in [
        Some(inst_dir.join("icon.png")),
        mc_dir.map(|d| d.join("icon.png")),
    ]
    .into_iter()
    .flatten()
    {
        if direct.is_file() {
            if let Some(url) = image_file_to_data_url(&direct) {
                return Some(url);
            }
        }
    }

    // 2. Lookup `iconKey` inside PrismLauncher/icons (may have no extension or .png/.webp/.gif/.jpg/.ico!)
    if let (Some(key), Some(ic_dir)) = (icon_key.filter(|k| !k.is_empty() && *k != "default"), icons_dir) {
        let candidates = [
            ic_dir.join(key),
            ic_dir.join(format!("{key}.png")),
            ic_dir.join(format!("{key}.webp")),
            ic_dir.join(format!("{key}.gif")),
            ic_dir.join(format!("{key}.jpg")),
            ic_dir.join(format!("{key}.ico")),
        ];
        for cand in candidates {
            if cand.is_file() {
                if let Some(url) = image_file_to_data_url(&cand) {
                    return Some(url);
                }
            }
        }
    }

    None
}

fn copy_dir_recursive(src: &Path, dst: &Path, skip_dot_index: bool) -> anyhow::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)?.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if skip_dot_index && name == ".index" {
            continue;
        }
        let target = dst.join(&name);
        if path.is_dir() {
            copy_dir_recursive(&path, &target, false)?;
        } else if path.is_file() {
            let _ = fs::copy(&path, &target);
        }
    }
    Ok(())
}

fn read_packwiz_index_dir(index_dir: &Path) -> HashMap<String, PwTomlMeta> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir(index_dir) else {
        return map;
    };

    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };

        let mut filename = None;
        let mut name = None;
        let mut source = "unknown".to_string();
        let mut project_id = None;
        let mut version_id = None;
        let mut sha512 = None;
        let mut section = "";

        for line in raw.lines() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                section = &t[1..t.len() - 1];
                if section == "update.modrinth" {
                    source = "modrinth".to_string();
                } else if section == "update.curseforge" {
                    source = "curseforge".to_string();
                }
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                match (section, key) {
                    ("", "name") => name = Some(val.to_string()),
                    ("", "filename") => filename = Some(val.to_string()),
                    ("download", "hash") if val.len() == 128 => sha512 = Some(val.to_string()),
                    ("update.modrinth", "mod-id") => project_id = Some(val.to_string()),
                    ("update.modrinth", "version") => version_id = Some(val.to_string()),
                    ("update.curseforge", "project-id") => project_id = Some(val.to_string()),
                    ("update.curseforge", "file-id") => version_id = Some(val.to_string()),
                    _ => {}
                }
            }
        }

        if let Some(fname) = filename {
            map.insert(
                fname,
                PwTomlMeta {
                    name,
                    source,
                    project_id,
                    version_id,
                    sha512,
                },
            );
        }
    }

    map
}

/// Helper to extract an embedded icon (`icon.png` / `overrides/icon.png`) from a `.mrpack` or CurseForge `.zip` modpack archive!
pub fn extract_embedded_modpack_icon(archive_path: &Path) -> Option<String> {
    let file = fs::File::open(archive_path).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    for candidate in [
        "icon.png",
        "overrides/icon.png",
        "client-overrides/icon.png",
        "logo.png",
    ] {
        if let Ok(mut entry) = zip.by_name(candidate) {
            if entry.size() <= 2 * 1024 * 1024 {
                let mut buf = Vec::with_capacity(entry.size() as usize);
                if entry.read_to_end(&mut buf).is_ok() {
                    if let Some(data_url) = image_bytes_to_data_url(&buf) {
                        return Some(data_url);
                    }
                }
            }
        }
    }
    None
}
