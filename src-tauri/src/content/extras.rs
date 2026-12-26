use crate::content::jar_inspector::{format_file_modified, image_file_to_data_url};
use crate::content::prism::sync_profile_disk_content;
use crate::db::Database;
use crate::models::{
    GameProfile, ModLoaderType, SavedServerEntry, ScreenshotEntry, WorldSaveEntry,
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

        out.push((
            mtime,
            WorldSaveEntry {
                folder_name,
                display_name,
                icon_data_url,
                modified_at,
            },
        ));
    }

    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, w)| w).collect()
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
