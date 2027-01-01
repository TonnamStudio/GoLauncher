use crate::content::jar_inspector::image_file_to_data_url;
use crate::content::prism::sync_profile_disk_content;
use crate::db::Database;
use crate::models::{ExternalInstanceCandidate, GameProfile, ModLoaderType};
use crate::paths::LauncherPaths;
use crate::runtime::downloader::emit_progress;
use rusqlite::Connection;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

/// Discovers instances from Modrinth App, CurseForge App, or Official Minecraft Launcher.
pub fn discover_external_instances(
    source: &str,
    custom_root: Option<&Path>,
) -> Vec<ExternalInstanceCandidate> {
    match source.to_lowercase().as_str() {
        "modrinth" => discover_modrinth_instances(custom_root),
        "curseforge" => discover_curseforge_instances(custom_root),
        "official" => discover_official_instances(custom_root),
        _ => vec![],
    }
}

fn discover_modrinth_instances(custom_root: Option<&Path>) -> Vec<ExternalInstanceCandidate> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom_root {
        roots.push(c.to_path_buf());
    } else if let Some(appdata) = dirs::data_dir() {
        roots.push(appdata.join("ModrinthApp"));
        roots.push(appdata.join("com.modrinth.theseus"));
    }

    let mut out = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for root in roots {
        if !root.exists() {
            continue;
        }
        // 1. Read Modrinth App's SQLite `app.db` (`profiles` table) when available
        let db_path = root.join("app.db");
        let profiles_dir = if root.join("profiles").is_dir() {
            root.join("profiles")
        } else {
            root.clone()
        };

        if db_path.is_file() {
            if let Ok(conn) = Connection::open(&db_path) {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT path, name, game_version, mod_loader, mod_loader_version, icon_path FROM profiles",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, Option<String>>(4)?,
                            row.get::<_, Option<String>>(5)?,
                        ))
                    }) {
                        for row in rows.flatten() {
                            let (rel_path, name, game_version, loader_raw, loader_ver, icon_path) = row;
                            let inst_dir = {
                                let p = PathBuf::from(&rel_path);
                                if p.is_absolute() && p.is_dir() {
                                    p
                                } else {
                                    profiles_dir.join(&rel_path)
                                }
                            };
                            if !inst_dir.is_dir() {
                                continue;
                            }
                            let key = inst_dir.to_string_lossy().to_lowercase();
                            if !seen_paths.insert(key) {
                                continue;
                            }
                            let icon_data_url = icon_path.and_then(|ip| {
                                let p = PathBuf::from(&ip);
                                if p.is_file() {
                                    image_file_to_data_url(&p)
                                } else {
                                    image_file_to_data_url(&root.join(&ip))
                                }
                            });
                            out.push(ExternalInstanceCandidate {
                                source: "modrinth".to_string(),
                                id: inst_dir.to_string_lossy().to_string(),
                                name,
                                path: inst_dir.to_string_lossy().to_string(),
                                game_version,
                                loader: normalize_loader(&loader_raw).as_str().to_string(),
                                loader_version: loader_ver.filter(|s| !s.is_empty()),
                                icon_data_url,
                                mod_count: count_jars_in_dir(&inst_dir.join("mods")),
                                has_saves: dir_has_subdirs(&inst_dir.join("saves")),
                                memory_mb: None,
                            });
                        }
                    }
                }
            }
        }

        // 2. Fallback: scan `profiles/` subdirectories for `profile.json` or `mods/`
        if let Ok(entries) = fs::read_dir(&profiles_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let key = p.to_string_lossy().to_lowercase();
                if !seen_paths.insert(key) {
                    continue;
                }
                let pjson = p.join("profile.json");
                let has_mc_dirs = p.join("mods").is_dir() || p.join("saves").is_dir() || pjson.is_file();
                if !has_mc_dirs {
                    continue;
                }
                let folder_name = entry.file_name().to_string_lossy().to_string();
                let mut name = folder_name.clone();
                let mut game_version = "1.21.4".to_string();
                let mut loader = ModLoaderType::Vanilla;
                let mut loader_version = None;
                let mut icon_data_url = None;

                if let Ok(raw) = fs::read_to_string(&pjson) {
                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                        if let Some(n) = v.pointer("/metadata/name").or_else(|| v.get("name")).and_then(|x| x.as_str()) {
                            name = n.to_string();
                        }
                        if let Some(gv) = v.pointer("/metadata/game_version").or_else(|| v.get("game_version")).and_then(|x| x.as_str()) {
                            game_version = gv.to_string();
                        }
                        if let Some(ld) = v.pointer("/metadata/loader").or_else(|| v.get("loader")).and_then(|x| x.as_str()) {
                            loader = normalize_loader(ld);
                        }
                        if let Some(lv) = v.pointer("/metadata/loader_version/id").or_else(|| v.get("loader_version")).and_then(|x| x.as_str()) {
                            loader_version = Some(lv.to_string());
                        }
                        if let Some(ic) = v.pointer("/metadata/icon").and_then(|x| x.as_str()) {
                            icon_data_url = image_file_to_data_url(Path::new(ic));
                        }
                    }
                }

                out.push(ExternalInstanceCandidate {
                    source: "modrinth".to_string(),
                    id: p.to_string_lossy().to_string(),
                    name,
                    path: p.to_string_lossy().to_string(),
                    game_version,
                    loader: loader.as_str().to_string(),
                    loader_version,
                    icon_data_url,
                    mod_count: count_jars_in_dir(&p.join("mods")),
                    has_saves: dir_has_subdirs(&p.join("saves")),
                    memory_mb: None,
                });
            }
        }
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn discover_curseforge_instances(custom_root: Option<&Path>) -> Vec<ExternalInstanceCandidate> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom_root {
        roots.push(c.to_path_buf());
    } else {
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join("curseforge").join("minecraft").join("Instances"));
        }
        if let Some(appdata) = dirs::data_dir() {
            roots.push(appdata.join("CurseForge").join("minecraft").join("Instances"));
        }
    }

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for root in roots {
        if !root.exists() {
            continue;
        }
        let scan_dir = if root.join("minecraftinstance.json").is_file() {
            if let Some(c) = inspect_curseforge_dir(&root) {
                out.push(c);
            }
            continue;
        } else if root.join("Instances").is_dir() {
            root.join("Instances")
        } else {
            root
        };

        let Ok(entries) = fs::read_dir(&scan_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let key = p.to_string_lossy().to_lowercase();
            if !seen.insert(key) {
                continue;
            }
            if let Some(cand) = inspect_curseforge_dir(&p) {
                out.push(cand);
            }
        }
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn inspect_curseforge_dir(inst_dir: &Path) -> Option<ExternalInstanceCandidate> {
    let json_path = inst_dir.join("minecraftinstance.json");
    if !json_path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&json_path).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;

    let folder_name = inst_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("CurseForge Instance")
        .to_string();
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_string();
    let game_version = v
        .get("gameVersion")
        .and_then(|x| x.as_str())
        .unwrap_or("1.21.4")
        .to_string();

    let ml_name = v
        .pointer("/baseModLoader/name")
        .and_then(|x| x.as_str())
        .unwrap_or_default();
    let (loader, loader_version) = parse_loader_id_string(ml_name);

    let memory_mb = v
        .get("allocatedMemory")
        .and_then(|x| x.as_u64())
        .map(|m| m as u32)
        .filter(|m| *m >= 1024);

    let mut icon_data_url = None;
    for icon_cand in ["icon.png", "thumbnail.png", "logo.png"] {
        let p = inst_dir.join(icon_cand);
        if p.is_file() {
            icon_data_url = image_file_to_data_url(&p);
            break;
        }
    }

    Some(ExternalInstanceCandidate {
        source: "curseforge".to_string(),
        id: inst_dir.to_string_lossy().to_string(),
        name,
        path: inst_dir.to_string_lossy().to_string(),
        game_version,
        loader: loader.as_str().to_string(),
        loader_version,
        icon_data_url,
        mod_count: count_jars_in_dir(&inst_dir.join("mods")),
        has_saves: dir_has_subdirs(&inst_dir.join("saves")),
        memory_mb,
    })
}

fn discover_official_instances(custom_root: Option<&Path>) -> Vec<ExternalInstanceCandidate> {
    let mc_root = if let Some(c) = custom_root {
        c.to_path_buf()
    } else if let Some(appdata) = dirs::data_dir() {
        appdata.join(".minecraft")
    } else {
        return vec![];
    };

    let profiles_json = mc_root.join("launcher_profiles.json");
    let Ok(raw) = fs::read_to_string(&profiles_json) else {
        return vec![];
    };
    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return vec![];
    };
    let Some(map) = v.get("profiles").and_then(|p| p.as_object()) else {
        return vec![];
    };

    let mut out = Vec::new();
    for (key, entry) in map {
        let last_ver = entry
            .get("lastVersionId")
            .and_then(|x| x.as_str())
            .unwrap_or("1.21.4");
        let raw_name = entry
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();
        let name = if raw_name.is_empty() {
            format!("Official ({last_ver})")
        } else {
            raw_name.to_string()
        };

        let game_dir = entry
            .get("gameDir")
            .and_then(|x| x.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| mc_root.clone());

        let (game_version, loader, loader_version) = parse_official_version_id(last_ver);
        let icon = entry
            .get("icon")
            .and_then(|x| x.as_str())
            .filter(|s| s.starts_with("data:image/"))
            .map(|s| s.to_string());

        out.push(ExternalInstanceCandidate {
            source: "official".to_string(),
            id: format!("{}||{}", key, game_dir.to_string_lossy()),
            name,
            path: game_dir.to_string_lossy().to_string(),
            game_version,
            loader: loader.as_str().to_string(),
            loader_version,
            icon_data_url: icon,
            mod_count: count_jars_in_dir(&game_dir.join("mods")),
            has_saves: dir_has_subdirs(&game_dir.join("saves")),
            memory_mb: None,
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Imports selected Modrinth, CurseForge, or Official Launcher instances into GoLauncher!
pub fn import_external_instances(
    app: &AppHandle,
    db: &Database,
    paths: &LauncherPaths,
    source: &str,
    selected_ids: &[String],
    custom_root: Option<&Path>,
) -> anyhow::Result<Vec<GameProfile>> {
    let discovered = discover_external_instances(source, custom_root);
    let settings = db.get_settings()?;
    let mut created = Vec::new();

    for (idx, sel_id) in selected_ids.iter().enumerate() {
        let Some(cand) = discovered
            .iter()
            .find(|c| c.id == *sel_id || c.path == *sel_id)
        else {
            continue;
        };

        emit_progress(
            app,
            "external-import",
            &format!("Importing {} ({}/{})", cand.name, idx + 1, selected_ids.len()),
            "Copying mods, configs, resource packs, shaders, and worlds...",
            ((idx * 100) / selected_ids.len().max(1)) as usize,
            100,
            false,
            None,
        );

        let profile = db.create_profile(
            &cand.name,
            &cand.game_version,
            ModLoaderType::from_str_lossy(&cand.loader),
            cand.loader_version.clone(),
            Some(cand.source.clone()),
            cand.icon_data_url.clone(),
            cand.memory_mb.unwrap_or(settings.default_memory_mb),
        )?;

        let src_dir = PathBuf::from(&cand.path);
        let target_dir = paths.ensure_profile_dirs(&profile.slug)?;

        for folder in ["mods", "config", "resourcepacks", "shaderpacks", "saves"] {
            let s = src_dir.join(folder);
            if s.is_dir() {
                let _ = copy_dir_all(&s, &target_dir.join(folder));
            }
        }
        for single in [
            "options.txt",
            "servers.dat",
            "optionsof.txt",
            "optionsshaders.txt",
        ] {
            let sf = src_dir.join(single);
            if sf.is_file() {
                let _ = fs::copy(&sf, target_dir.join(single));
            }
        }

        let _ = sync_profile_disk_content(db, &profile.id, &target_dir, &HashMap::new());
        if let Ok(fresh) = db.get_profile(&profile.id) {
            created.push(fresh);
        }
    }

    emit_progress(
        app,
        "external-import",
        "External Launcher Import",
        &format!("Imported {} installation(s)", created.len()),
        100,
        100,
        true,
        None,
    );

    Ok(created)
}

fn normalize_loader(raw: &str) -> ModLoaderType {
    let l = raw.to_lowercase();
    if l.contains("neoforge") {
        ModLoaderType::Neoforge
    } else if l.contains("fabric") {
        ModLoaderType::Fabric
    } else if l.contains("quilt") {
        ModLoaderType::Quilt
    } else if l.contains("forge") {
        ModLoaderType::Forge
    } else {
        ModLoaderType::Vanilla
    }
}

fn parse_loader_id_string(raw: &str) -> (ModLoaderType, Option<String>) {
    let lower = raw.to_lowercase();
    for (prefix, loader) in [
        ("neoforge-", ModLoaderType::Neoforge),
        ("fabric-", ModLoaderType::Fabric),
        ("quilt-", ModLoaderType::Quilt),
        ("forge-", ModLoaderType::Forge),
    ] {
        if lower.starts_with(prefix) {
            let ver = raw[prefix.len()..].trim().to_string();
            return (loader, if ver.is_empty() { None } else { Some(ver) });
        }
    }
    (normalize_loader(raw), None)
}

pub fn parse_official_version_id(last_ver: &str) -> (String, ModLoaderType, Option<String>) {
    let v = last_ver.trim();
    if v.is_empty() || v == "latest-release" || v == "latest-snapshot" {
        return ("1.21.4".to_string(), ModLoaderType::Vanilla, None);
    }
    if let Some(rest) = v.strip_prefix("fabric-loader-") {
        if let Some((lv, mc)) = rest.rsplit_once('-') {
            return (mc.to_string(), ModLoaderType::Fabric, Some(lv.to_string()));
        }
    }
    if let Some(rest) = v.strip_prefix("quilt-loader-") {
        if let Some((lv, mc)) = rest.rsplit_once('-') {
            return (mc.to_string(), ModLoaderType::Quilt, Some(lv.to_string()));
        }
    }
    if let Some(rest) = v.strip_prefix("neoforge-") {
        // e.g. neoforge-21.1.72 -> MC 1.21.1
        let parts: Vec<&str> = rest.split('.').collect();
        let mc = if parts.len() >= 2 {
            format!("1.{}.{}", parts[0], parts[1])
        } else {
            "1.21.1".to_string()
        };
        return (mc, ModLoaderType::Neoforge, Some(rest.to_string()));
    }
    if let Some((mc, fv)) = v.split_once("-forge-") {
        return (mc.to_string(), ModLoaderType::Forge, Some(fv.to_string()));
    }
    (v.to_string(), ModLoaderType::Vanilla, None)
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

fn dir_has_subdirs(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| e.path().is_dir())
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
