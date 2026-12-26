use crate::launcher::vanilla::{collect_library_download_tasks, maven_to_rel_path, merge_version_json};
use crate::models::ModLoaderType;
use crate::paths::LauncherPaths;
use crate::runtime::downloader::{
    download_batch, download_single_file_with_progress, emit_progress, DownloadTaskItem,
};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use tauri::AppHandle;

/// Lists available NeoForge or Forge versions for a specific Minecraft version.
pub async fn fetch_forge_or_neoforge_versions(
    client: &reqwest::Client,
    loader: &ModLoaderType,
    mc_version: &str,
) -> anyhow::Result<Vec<String>> {
    match loader {
        ModLoaderType::Neoforge => fetch_neoforge_versions(client, mc_version).await,
        ModLoaderType::Forge => fetch_forge_versions(client, mc_version).await,
        _ => Ok(vec![]),
    }
}

async fn fetch_neoforge_versions(
    client: &reqwest::Client,
    mc_version: &str,
) -> anyhow::Result<Vec<String>> {
    // NeoForge 1.20.1 uses net/neoforged/forge, while 1.20.2+ uses net/neoforged/neoforge
    if mc_version == "1.20.1" {
        let json: Value = client
            .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/forge")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let mut list: Vec<String> = json
            .get("versions")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .filter(|s| s.starts_with("1.20.1-"))
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        list.reverse();
        return Ok(list);
    }

    // Map "1.21.4" -> "21.4.", "1.21" -> "21.0.", "26.4.1" -> "26.4.1." / "26.4."
    let parts: Vec<&str> = mc_version.split('.').collect();
    if parts.len() < 2 {
        return Ok(vec![]);
    }
    let prefix = if parts[0] == "1" {
        let minor = parts[1];
        let patch = parts.get(2).copied().unwrap_or("0");
        format!("{minor}.{patch}.")
    } else {
        format!("{mc_version}.")
    };

    let json: Value = client
        .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut list: Vec<String> = json
        .get("versions")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .filter(|s| s.starts_with(&prefix))
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default();
    list.reverse();
    Ok(list)
}

async fn fetch_forge_versions(
    client: &reqwest::Client,
    mc_version: &str,
) -> anyhow::Result<Vec<String>> {
    let xml = client
        .get("https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    let prefix = format!("{mc_version}-");
    let mut versions = Vec::new();
    for seg in xml.split("<version>").skip(1) {
        if let Some(ver) = seg.split("</version>").next() {
            let trimmed = ver.trim();
            if let Some(short) = trimmed.strip_prefix(&prefix) {
                // strip optional trailing "-1.7.10" style suffix if present, keep full artifact id or short
                if !short.is_empty() {
                    versions.push(trimmed.to_string());
                }
            }
        }
    }
    Ok(versions)
}

/// Installs NeoForge or Forge cleanly in the background (downloading libraries in parallel + executing processors).
pub async fn prepare_forge_or_neoforge(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    java_exe: &Path,
    loader: &ModLoaderType,
    mc_version: &str,
    loader_version: Option<&str>,
    base_vanilla_json: &Value,
    concurrency: usize,
) -> anyhow::Result<(String, Value)> {
    let resolved_ver = match loader_version.filter(|s| !s.trim().is_empty()) {
        Some(v) => v.to_string(),
        None => {
            let list = fetch_forge_or_neoforge_versions(client, loader, mc_version).await?;
            // Prefer non-beta if available
            list.iter()
                .find(|v| !v.contains("beta") && !v.contains("alpha"))
                .cloned()
                .or_else(|| list.into_iter().next())
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "No compatible {} version found for Minecraft {}",
                        loader.as_str(),
                        mc_version
                    )
                })?
        }
    };

    let loader_name = loader.as_str();
    let marker_id = format!("{loader_name}-{resolved_ver}");
    let ver_dir = paths.shared_versions.join(&marker_id);
    fs::create_dir_all(&ver_dir)?;
    let done_marker = ver_dir.join(".installed_ok");
    let cached_json_path = ver_dir.join(format!("{marker_id}.json"));

    if done_marker.exists() && cached_json_path.exists() {
        let child_json: Value = serde_json::from_str(&fs::read_to_string(&cached_json_path)?)?;
        let merged = merge_version_json(base_vanilla_json, &child_json);
        return Ok((resolved_ver, merged));
    }

    // Determine installer Maven URL
    let installer_url = match loader {
        ModLoaderType::Neoforge => {
            if resolved_ver.starts_with("1.20.1-") {
                format!(
                    "https://maven.neoforged.net/releases/net/neoforged/forge/{resolved_ver}/forge-{resolved_ver}-installer.jar"
                )
            } else {
                format!(
                    "https://maven.neoforged.net/releases/net/neoforged/neoforge/{resolved_ver}/neoforge-{resolved_ver}-installer.jar"
                )
            }
        }
        ModLoaderType::Forge => {
            let full_coord = if resolved_ver.starts_with(&format!("{mc_version}-")) {
                resolved_ver.clone()
            } else {
                format!("{mc_version}-{resolved_ver}")
            };
            format!(
                "https://maven.minecraftforge.net/net/minecraftforge/forge/{full_coord}/forge-{full_coord}-installer.jar"
            )
        }
        _ => unreachable!(),
    };

    let installer_jar = paths
        .cache_downloads
        .join(format!("{marker_id}-installer.jar"));

    download_single_file_with_progress(
        app,
        client,
        "forge-install",
        &format!("Installing {} ({resolved_ver})", loader_name.to_uppercase()),
        "Downloading installer JAR",
        &DownloadTaskItem::new(installer_url, installer_jar.clone()),
    )
    .await?;

    // Inspect installer.jar contents
    let work_dir = paths.cache_downloads.join(format!("work-{marker_id}"));
    if work_dir.exists() {
        let _ = fs::remove_dir_all(&work_dir);
    }
    fs::create_dir_all(&work_dir)?;

    let (install_profile, child_version_json) =
        extract_installer_metadata(&installer_jar, &paths.shared_libraries, &work_dir)?;

    // Download all libraries from BOTH install_profile.json and version.json in parallel!
    let mut all_lib_tasks =
        collect_library_download_tasks(&child_version_json, &paths.shared_libraries);
    all_lib_tasks.extend(collect_library_download_tasks(
        &install_profile,
        &paths.shared_libraries,
    ));

    download_batch(
        app,
        client,
        "forge-libs",
        &format!("Installing {} ({resolved_ver})", loader_name.to_uppercase()),
        "Downloading modloader libraries",
        all_lib_tasks,
        concurrency,
    )
    .await?;

    // Run modern Forge / NeoForge processors if present in install_profile.json
    if let Some(processors) = install_profile.get("processors").and_then(|v| v.as_array()) {
        if !processors.is_empty() {
            let java_exe_owned = java_exe.to_path_buf();
            let shared_libs = paths.shared_libraries.clone();
            let mc_jar = paths
                .shared_versions
                .join(mc_version)
                .join(format!("{mc_version}.jar"));
            let install_profile_clone = install_profile.clone();
            let work_dir_clone = work_dir.clone();
            let app_clone = app.clone();
            let title = format!("Patching {} ({resolved_ver})", loader_name.to_uppercase());
            let installer_jar_clone = installer_jar.clone();

            tokio::task::spawn_blocking(move || {
                run_installer_processors(
                    &app_clone,
                    &title,
                    &java_exe_owned,
                    &install_profile_clone,
                    &shared_libs,
                    &mc_jar,
                    &installer_jar_clone,
                    &work_dir_clone,
                )
            })
            .await??;
        }
    }

    let _ = fs::remove_dir_all(&work_dir);

    fs::write(
        &cached_json_path,
        serde_json::to_string_pretty(&child_version_json)?,
    )?;
    fs::write(&done_marker, "ok")?;

    emit_progress(
        app,
        "forge-install",
        &format!("{} Installed", loader_name.to_uppercase()),
        "Ready to launch",
        100,
        100,
        true,
        None,
    );

    let merged = merge_version_json(base_vanilla_json, &child_version_json);
    Ok((resolved_ver, merged))
}

fn extract_installer_metadata(
    installer_jar: &Path,
    libraries_dir: &Path,
    work_dir: &Path,
) -> anyhow::Result<(Value, Value)> {
    let file = fs::File::open(installer_jar)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let mut install_profile_str = None;
    let mut version_json_str = None;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            continue;
        }

        if name == "install_profile.json" {
            let mut s = String::new();
            entry.read_to_string(&mut s)?;
            install_profile_str = Some(s);
        } else if name == "version.json" {
            let mut s = String::new();
            entry.read_to_string(&mut s)?;
            version_json_str = Some(s);
        } else if let Some(rel_maven) = name.strip_prefix("maven/") {
            if !rel_maven.is_empty() {
                let dest = libraries_dir.join(rel_maven);
                if let Some(p) = dest.parent() {
                    fs::create_dir_all(p)?;
                }
                let mut out = fs::File::create(&dest)?;
                std::io::copy(&mut entry, &mut out)?;
            }
        } else if name.starts_with("data/") {
            let dest = work_dir.join(&name);
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p)?;
            }
            let mut out = fs::File::create(&dest)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }

    let install_profile: Value = serde_json::from_str(
        &install_profile_str
            .ok_or_else(|| anyhow::anyhow!("ไม่พบ install_profile.json ในไฟล์ Installer"))?,
    )?;

    // Modern Forge/NeoForge has top-level `version.json`; Legacy Forge <=1.12.2 embeds `versionInfo` + universal jar
    let version_json: Value = if let Some(v_str) = version_json_str {
        serde_json::from_str(&v_str)?
    } else if let Some(v_info) = install_profile.get("versionInfo") {
        // Legacy Forge <=1.12.2: extract embedded universal jar specified in `install.filePath` to `install.path`
        if let (Some(file_path), Some(maven_coord)) = (
            install_profile
                .pointer("/install/filePath")
                .and_then(|v| v.as_str()),
            install_profile
                .pointer("/install/path")
                .and_then(|v| v.as_str()),
        ) {
            if let Some(rel_dest) = maven_to_rel_path(maven_coord) {
                let file2 = fs::File::open(installer_jar)?;
                let mut arch2 = zip::ZipArchive::new(file2)?;
                if let Ok(mut uni_entry) = arch2.by_name(file_path) {
                    let dest = libraries_dir.join(rel_dest);
                    if let Some(p) = dest.parent() {
                        fs::create_dir_all(p)?;
                    }
                    let mut out = fs::File::create(&dest)?;
                    std::io::copy(&mut uni_entry, &mut out)?;
                };
            }
        }
        v_info.clone()
    } else {
        anyhow::bail!("ไม่พบ version.json หรือ versionInfo ในไฟล์ Installer");
    };

    Ok((install_profile, version_json))
}

#[allow(clippy::too_many_arguments)]
fn run_installer_processors(
    app: &AppHandle,
    title: &str,
    java_exe: &Path,
    install_profile: &Value,
    libraries_dir: &Path,
    mc_jar: &Path,
    installer_jar: &Path,
    work_dir: &Path,
) -> anyhow::Result<()> {
    // Build `{DATA_KEY}` lookup map for client side
    let mut data_vars: HashMap<String, String> = HashMap::new();
    data_vars.insert("SIDE".into(), "client".into());
    data_vars.insert(
        "MINECRAFT_JAR".into(),
        mc_jar.to_string_lossy().to_string(),
    );
    data_vars.insert(
        "INSTALLER".into(),
        installer_jar.to_string_lossy().to_string(),
    );
    data_vars.insert(
        "ROOT".into(),
        libraries_dir
            .parent()
            .unwrap_or(libraries_dir)
            .to_string_lossy()
            .to_string(),
    );
    data_vars.insert(
        "LIBRARY_DIR".into(),
        libraries_dir.to_string_lossy().to_string(),
    );

    if let Some(data_obj) = install_profile.get("data").and_then(|v| v.as_object()) {
        for (key, val) in data_obj {
            if let Some(client_val) = val.get("client").and_then(|v| v.as_str()) {
                let resolved = resolve_processor_token(client_val, libraries_dir, work_dir, &data_vars);
                data_vars.insert(key.clone(), resolved);
            }
        }
    }

    let processors = install_profile
        .get("processors")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let client_processors: Vec<&Value> = processors
        .iter()
        .filter(|proc| {
            if let Some(sides) = proc.get("sides").and_then(|v| v.as_array()) {
                sides.iter().any(|s| s.as_str() == Some("client"))
            } else {
                true
            }
        })
        .collect();

    let total = client_processors.len();
    for (idx, proc) in client_processors.into_iter().enumerate() {
        let jar_coord = proc
            .get("jar")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Processor missing jar field"))?;

        emit_progress(
            app,
            "forge-install",
            title,
            &format!("Running processor ({}/{total}): {jar_coord}", idx + 1),
            idx + 1,
            total.max(1),
            false,
            None,
        );

        let jar_path = libraries_dir.join(
            maven_to_rel_path(jar_coord)
                .ok_or_else(|| anyhow::anyhow!("Invalid processor coordinate {jar_coord}"))?,
        );
        let main_class = read_jar_main_class(&jar_path)?;

        let mut cp_entries = vec![jar_path.to_string_lossy().to_string()];
        if let Some(cp_arr) = proc.get("classpath").and_then(|v| v.as_array()) {
            for c in cp_arr {
                if let Some(coord) = c.as_str() {
                    if let Some(rel) = maven_to_rel_path(coord) {
                        cp_entries.push(libraries_dir.join(rel).to_string_lossy().to_string());
                    }
                }
            }
        }

        let mut resolved_args = Vec::new();
        if let Some(args_arr) = proc.get("args").and_then(|v| v.as_array()) {
            for a in args_arr {
                if let Some(raw_arg) = a.as_str() {
                    resolved_args.push(resolve_processor_token(
                        raw_arg,
                        libraries_dir,
                        work_dir,
                        &data_vars,
                    ));
                }
            }
        }

        let mut cmd = Command::new(java_exe);
        cmd.arg("-cp")
            .arg(cp_entries.join(";"))
            .arg(&main_class)
            .args(&resolved_args);

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }

        let output = cmd.output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            anyhow::bail!(
                "Forge/NeoForge Processor ({jar_coord}) ล้มเหลว:\n{stderr}\n{stdout}"
            );
        }
    }

    Ok(())
}

fn resolve_processor_token(
    token: &str,
    libraries_dir: &Path,
    work_dir: &Path,
    vars: &HashMap<String, String>,
) -> String {
    let trimmed = token.trim();
    // [group:artifact:version:classifier@ext] -> Maven path
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        if let Some(rel) = maven_to_rel_path(inner) {
            let full = libraries_dir.join(rel);
            if let Some(p) = full.parent() {
                let _ = fs::create_dir_all(p);
            }
            return full.to_string_lossy().to_string();
        }
    }
    // /data/... -> extracted data file inside work_dir
    if let Some(stripped) = trimmed.strip_prefix('/') {
        if stripped.starts_with("data/") {
            return work_dir.join(stripped).to_string_lossy().to_string();
        }
    }
    // {VAR_NAME} -> variable lookup (may also appear embedded inside flags)
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        let key = &trimmed[1..trimmed.len() - 1];
        if let Some(val) = vars.get(key) {
            return val.clone();
        }
    }

    let mut result = trimmed.to_string();
    for (k, v) in vars {
        let pat = format!("{{{k}}}");
        if result.contains(&pat) {
            result = result.replace(&pat, v);
        }
    }
    result
}

fn read_jar_main_class(jar_path: &Path) -> anyhow::Result<String> {
    let file = fs::File::open(jar_path)
        .map_err(|e| anyhow::anyhow!("เปิดไฟล์ Processor JAR ไม่ได้ ({:?}): {e}", jar_path))?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut mf = archive.by_name("META-INF/MANIFEST.MF")?;
    let mut content = String::new();
    mf.read_to_string(&mut content)?;

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Main-Class:") {
            return Ok(rest.trim().to_string());
        }
    }
    anyhow::bail!("ไม่พบ Main-Class ใน META-INF/MANIFEST.MF ของ {:?}", jar_path)
}
