use crate::paths::LauncherPaths;
use crate::runtime::downloader::{
    download_batch, download_single_file, download_single_file_with_progress, emit_progress,
    DownloadTaskItem,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const MOJANG_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftVersionEntry {
    pub id: String,
    pub version_type: String,
    pub url: String,
    pub release_time: String,
}

#[derive(Deserialize)]
struct MojangManifest {
    versions: Vec<MojangManifestEntry>,
}

#[derive(Deserialize)]
struct MojangManifestEntry {
    id: String,
    #[serde(rename = "type")]
    version_type: String,
    url: String,
    #[serde(rename = "releaseTime")]
    release_time: String,
}

pub async fn fetch_minecraft_versions(
    client: &reqwest::Client,
    include_snapshots: bool,
) -> anyhow::Result<Vec<MinecraftVersionEntry>> {
    let manifest: MojangManifest = client
        .get(MOJANG_MANIFEST_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    Ok(manifest
        .versions
        .into_iter()
        .filter(|v| include_snapshots || v.version_type == "release")
        .map(|v| MinecraftVersionEntry {
            id: v.id,
            version_type: v.version_type,
            url: v.url,
            release_time: v.release_time,
        })
        .collect())
}

/// Converts Maven coordinates `group:artifact:version[:classifier][@ext]` to relative file path.
pub fn maven_to_rel_path(coords: &str) -> Option<PathBuf> {
    let (coord_part, ext) = if let Some((c, e)) = coords.split_once('@') {
        (c, e)
    } else {
        (coords, "jar")
    };
    let parts: Vec<&str> = coord_part.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();

    let filename = if let Some(cls) = classifier {
        format!("{artifact}-{version}-{cls}.{ext}")
    } else {
        format!("{artifact}-{version}.{ext}")
    };

    let mut path = PathBuf::new();
    for seg in group.split('/') {
        path.push(seg);
    }
    path.push(artifact);
    path.push(version);
    path.push(filename);
    Some(path)
}

/// Extracts `(group, artifact, classifier)` key for classpath deduplication so modloader overrides win.
pub fn maven_dedup_key(coords: &str) -> String {
    let coord_part = coords.split('@').next().unwrap_or(coords);
    let parts: Vec<&str> = coord_part.split(':').collect();
    if parts.len() >= 4 {
        format!("{}:{}:{}", parts[0], parts[1], parts[3])
    } else if parts.len() >= 2 {
        format!("{}:{}", parts[0], parts[1])
    } else {
        coords.to_string()
    }
}

pub fn evaluate_rules(rules_val: Option<&Value>) -> bool {
    let Some(rules) = rules_val.and_then(|v| v.as_array()) else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules {
        let action = rule
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("allow");

        // Skip rules requiring demo/custom resolution/quickplay features unless matched
        if let Some(features) = rule.get("features").and_then(|v| v.as_object()) {
            let mut feat_match = true;
            for (_k, v) in features {
                if v.as_bool() == Some(true) {
                    feat_match = false;
                }
            }
            if !feat_match {
                continue;
            }
        }

        let mut os_match = true;
        if let Some(os) = rule.get("os") {
            if let Some(name) = os.get("name").and_then(|v| v.as_str()) {
                if name != "windows" {
                    os_match = false;
                }
            }
            if let Some(arch) = os.get("arch").and_then(|v| v.as_str()) {
                // We run on 64-bit Windows (x86_64), so "x86" (32-bit only rule) does not match
                if arch == "x86" || arch == "arm64" {
                    os_match = false;
                }
            }
        }

        if os_match {
            allowed = action == "allow";
        }
    }
    allowed
}

/// Ensures the Vanilla version JSON, client.jar, libraries, and assets are downloaded into `shared/`.
pub async fn prepare_vanilla_version(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    mc_version: &str,
    concurrency: usize,
) -> anyhow::Result<Value> {
    let ver_dir = paths.shared_versions.join(mc_version);
    fs::create_dir_all(&ver_dir)?;
    let json_path = ver_dir.join(format!("{mc_version}.json"));

    if !json_path.exists() {
        emit_progress(
            app,
            "mc-manifest",
            &format!("Preparing Minecraft {mc_version}"),
            "Fetching Mojang version manifest...",
            5,
            100,
            false,
            None,
        );
        let versions = fetch_minecraft_versions(client, true).await?;
        let entry = versions
            .into_iter()
            .find(|v| v.id == mc_version)
            .ok_or_else(|| anyhow::anyhow!("Minecraft version {mc_version} not found on Mojang servers"))?;

        download_single_file(
            client,
            &DownloadTaskItem::new(entry.url, json_path.clone()),
        )
        .await?;
    }

    let raw = fs::read_to_string(&json_path)?;
    let ver_json: Value = serde_json::from_str(&raw)?;

    // 1. Client JAR (byte-level progress streaming!)
    let client_jar_path = ver_dir.join(format!("{mc_version}.jar"));
    if let Some(client_dl) = ver_json.pointer("/downloads/client") {
        if let Some(url) = client_dl.get("url").and_then(|v| v.as_str()) {
            let sha1 = client_dl
                .get("sha1")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let expected_size = client_dl.get("size").and_then(|v| v.as_u64());
            download_single_file_with_progress(
                app,
                client,
                "mc-client",
                &format!("Installing Minecraft {mc_version}"),
                "Downloading Minecraft client.jar",
                &DownloadTaskItem {
                    url: url.to_string(),
                    dest: client_jar_path,
                    sha1,
                    sha512: None,
                    expected_size,
                    fast_exist_check: true,
                },
            )
            .await?;
        }
    }

    // 2. Vanilla Libraries + Classifiers Natives
    let lib_tasks = collect_library_download_tasks(&ver_json, &paths.shared_libraries);
    download_batch(
        app,
        client,
        "mc-libs",
        &format!("Installing Minecraft {mc_version}"),
        "Downloading libraries",
        lib_tasks,
        concurrency,
    )
    .await?;

    // 3. Asset Index & Asset Objects
    if let Some(asset_index) = ver_json.get("assetIndex") {
        if let (Some(id), Some(url)) = (
            asset_index.get("id").and_then(|v| v.as_str()),
            asset_index.get("url").and_then(|v| v.as_str()),
        ) {
            let index_path = paths
                .shared_assets
                .join("indexes")
                .join(format!("{id}.json"));
            let sha1 = asset_index
                .get("sha1")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            download_single_file(
                client,
                &DownloadTaskItem {
                    url: url.to_string(),
                    dest: index_path.clone(),
                    sha1,
                    sha512: None,
                    expected_size: asset_index.get("size").and_then(|v| v.as_u64()),
                    fast_exist_check: true,
                },
            )
            .await?;

            let idx_raw = fs::read_to_string(&index_path)?;
            let idx_json: Value = serde_json::from_str(&idx_raw)?;
            if let Some(objects) = idx_json.get("objects").and_then(|v| v.as_object()) {
                let mut asset_tasks = Vec::with_capacity(objects.len());
                for (_name, obj) in objects {
                    if let Some(hash) = obj.get("hash").and_then(|v| v.as_str()) {
                        if hash.len() >= 2 {
                            let prefix = &hash[0..2];
                            let dest = paths
                                .shared_assets
                                .join("objects")
                                .join(prefix)
                                .join(hash);
                            let url = format!(
                                "https://resources.download.minecraft.net/{prefix}/{hash}"
                            );
                            let expected_size = obj.get("size").and_then(|v| v.as_u64());
                            asset_tasks.push(DownloadTaskItem {
                                url,
                                dest,
                                sha1: Some(hash.to_string()),
                                sha512: None,
                                expected_size,
                                fast_exist_check: true,
                            });
                        }
                    }
                }
                download_batch(
                    app,
                    client,
                    "mc-assets",
                    &format!("Installing Minecraft {mc_version}"),
                    "Downloading game assets",
                    asset_tasks,
                    concurrency.max(64),
                )
                .await?;
            }
        }
    }

    Ok(ver_json)
}

pub fn collect_library_download_tasks(
    ver_json: &Value,
    libraries_dir: &Path,
) -> Vec<DownloadTaskItem> {
    let mut tasks = Vec::new();
    let Some(libs) = ver_json.get("libraries").and_then(|v| v.as_array()) else {
        return tasks;
    };

    for lib in libs {
        if !evaluate_rules(lib.get("rules")) {
            continue;
        }
        let name = lib.get("name").and_then(|v| v.as_str()).unwrap_or_default();
        // Skip non-x86_64 Windows native variants
        if name.contains("natives-windows-arm64") || name.contains("natives-windows-x86") {
            continue;
        }
        if name.contains("natives-linux") || name.contains("natives-macos") || name.contains("natives-osx") {
            continue;
        }

        // Standard artifact block
        if let Some(artifact) = lib.pointer("/downloads/artifact") {
            if let Some(url) = artifact.get("url").and_then(|v| v.as_str()) {
                if !url.is_empty() {
                    let rel = artifact
                        .get("path")
                        .and_then(|v| v.as_str())
                        .map(PathBuf::from)
                        .or_else(|| maven_to_rel_path(name));
                    if let Some(rel_path) = rel {
                        tasks.push(DownloadTaskItem {
                            url: url.to_string(),
                            dest: libraries_dir.join(rel_path),
                            sha1: artifact
                                .get("sha1")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string()),
                            sha512: None,
                            expected_size: artifact.get("size").and_then(|v| v.as_u64()),
                            fast_exist_check: true,
                        });
                    }
                }
            }
        } else if let Some(rel_path) = maven_to_rel_path(name) {
            // Fabric / Quilt / Forge style: `name` + `url` Maven base
            let base_url = lib
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("https://libraries.minecraft.net/");
            let base_trimmed = base_url.trim_end_matches('/');
            let rel_slash = rel_path.to_string_lossy().replace('\\', "/");
            tasks.push(DownloadTaskItem {
                url: format!("{base_trimmed}/{rel_slash}"),
                dest: libraries_dir.join(rel_path),
                sha1: None,
                sha512: None,
                expected_size: None,
                fast_exist_check: true,
            });
        }

        // Legacy classifiers natives (<= 1.18.2)
        if let Some(win_key_raw) = lib.pointer("/natives/windows").and_then(|v| v.as_str()) {
            let win_key = win_key_raw.replace("${arch}", "64");
            if let Some(classifier_obj) = lib
                .pointer("/downloads/classifiers")
                .and_then(|c| c.get(&win_key))
            {
                if let (Some(url), Some(path_str)) = (
                    classifier_obj.get("url").and_then(|v| v.as_str()),
                    classifier_obj.get("path").and_then(|v| v.as_str()),
                ) {
                    tasks.push(DownloadTaskItem {
                        url: url.to_string(),
                        dest: libraries_dir.join(path_str),
                        sha1: classifier_obj
                            .get("sha1")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        sha512: None,
                        expected_size: classifier_obj.get("size").and_then(|v| v.as_u64()),
                        fast_exist_check: true,
                    });
                }
            }
        }
    }

    tasks
}

/// Merges a child modloader Version JSON (Fabric/Quilt/Forge/NeoForge) onto its base Vanilla JSON.
pub fn merge_version_json(base: &Value, child: &Value) -> Value {
    let mut merged = base.clone();

    if let Some(main_class) = child.get("mainClass") {
        merged["mainClass"] = main_class.clone();
    }
    if let Some(mc_args) = child.get("minecraftArguments") {
        merged["minecraftArguments"] = mc_args.clone();
    }

    // Merge arguments.game and arguments.jvm
    for key in ["game", "jvm"] {
        let mut combined_arr = Vec::new();
        if let Some(base_arr) = base
            .get("arguments")
            .and_then(|a| a.get(key))
            .and_then(|v| v.as_array())
        {
            combined_arr.extend(base_arr.iter().cloned());
        }
        if let Some(child_arr) = child
            .get("arguments")
            .and_then(|a| a.get(key))
            .and_then(|v| v.as_array())
        {
            combined_arr.extend(child_arr.iter().cloned());
        }
        if !combined_arr.is_empty() {
            if !merged.get("arguments").map(|v| v.is_object()).unwrap_or(false) {
                merged["arguments"] = serde_json::json!({});
            }
            merged["arguments"][key] = Value::Array(combined_arr);
        }
    }

    // Merge libraries with child overriding base libraries of the same (group:artifact[:classifier])
    let mut child_keys = HashMap::new();
    let mut final_libs = Vec::new();

    if let Some(c_libs) = child.get("libraries").and_then(|v| v.as_array()) {
        for lib in c_libs {
            if let Some(name) = lib.get("name").and_then(|v| v.as_str()) {
                child_keys.insert(maven_dedup_key(name), true);
            }
            final_libs.push(lib.clone());
        }
    }

    if let Some(b_libs) = base.get("libraries").and_then(|v| v.as_array()) {
        for lib in b_libs {
            let keep = if let Some(name) = lib.get("name").and_then(|v| v.as_str()) {
                !child_keys.contains_key(&maven_dedup_key(name))
            } else {
                true
            };
            if keep {
                final_libs.push(lib.clone());
            }
        }
    }

    merged["libraries"] = Value::Array(final_libs);
    merged
}

/// Extracts `.dll` files from any native library JARs into `<profile_dir>/natives`.
pub fn extract_natives_for_version(
    ver_json: &Value,
    libraries_dir: &Path,
    natives_dir: &Path,
) -> anyhow::Result<()> {
    fs::create_dir_all(natives_dir)?;
    let Some(libs) = ver_json.get("libraries").and_then(|v| v.as_array()) else {
        return Ok(());
    };

    for lib in libs {
        if !evaluate_rules(lib.get("rules")) {
            continue;
        }
        let name = lib.get("name").and_then(|v| v.as_str()).unwrap_or_default();
        if name.contains("natives-windows-arm64") || name.contains("natives-windows-x86") {
            continue;
        }

        let mut candidate_jars = Vec::new();

        // Modern 1.19+ native jars
        if name.contains("natives-windows") {
            if let Some(p) = lib
                .pointer("/downloads/artifact/path")
                .and_then(|v| v.as_str())
                .map(PathBuf::from)
                .or_else(|| maven_to_rel_path(name))
            {
                candidate_jars.push(libraries_dir.join(p));
            }
        }

        // Legacy <= 1.18.2 classifiers natives
        if let Some(win_key_raw) = lib.pointer("/natives/windows").and_then(|v| v.as_str()) {
            let win_key = win_key_raw.replace("${arch}", "64");
            if let Some(path_str) = lib
                .pointer("/downloads/classifiers")
                .and_then(|c| c.get(&win_key))
                .and_then(|o| o.get("path"))
                .and_then(|v| v.as_str())
            {
                candidate_jars.push(libraries_dir.join(path_str));
            }
        }

        for jar_path in candidate_jars {
            if !jar_path.exists() {
                continue;
            }
            if let Ok(file) = fs::File::open(&jar_path) {
                if let Ok(mut archive) = zip::ZipArchive::new(file) {
                    for i in 0..archive.len() {
                        if let Ok(mut entry) = archive.by_index(i) {
                            let entry_name = entry.name().to_string();
                            if entry_name.starts_with("META-INF/") || entry.is_dir() {
                                continue;
                            }
                            if entry_name.ends_with(".dll") {
                                if let Some(fname) = Path::new(&entry_name).file_name() {
                                    let out = natives_dir.join(fname);
                                    if !out.exists() {
                                        if let Ok(mut out_f) = fs::File::create(&out) {
                                            let _ = std::io::copy(&mut entry, &mut out_f);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
