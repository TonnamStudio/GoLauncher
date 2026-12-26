use crate::paths::LauncherPaths;
use crate::runtime::downloader::emit_progress;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntimeStatus {
    pub major: u32,
    pub installed: bool,
    pub path: Option<String>,
    pub version_string: Option<String>,
}

/// Determines the required Java major version for a given Minecraft version string.
/// Note: When Mojang's version JSON is already downloaded, we also prefer `javaVersion.majorVersion` directly!
pub fn required_java_major(mc_version: &str) -> u32 {
    let v = mc_version.trim();

    // Minecraft 26.x+ (2026+ year-based versioning) & 26w* snapshots require Java 25!
    if v.starts_with("26") || v.starts_with("27") || v.starts_with("25w4") || v.starts_with("25w5") {
        return 25;
    }

    if v.starts_with("24w") || v.starts_with("25w") {
        return 21;
    }

    let parts: Vec<&str> = v.split(['.', '-']).collect();
    if parts.len() >= 2 {
        if let Ok(first_num) = parts[0].parse::<u32>() {
            if first_num >= 26 {
                return 25;
            }
            if first_num == 1 {
                if let Ok(minor) = parts[1].parse::<u32>() {
                    let patch = parts
                        .get(2)
                        .and_then(|p| p.parse::<u32>().ok())
                        .unwrap_or(0);
                    if minor >= 21 || (minor == 20 && patch >= 5) {
                        return 21;
                    }
                    if minor >= 17 {
                        return 17;
                    }
                    return 8;
                }
            }
        }
    }

    21
}

/// Finds `java.exe` inside a directory recursively (up to depth 4).
fn find_java_exe_in_dir(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 4 || !dir.exists() {
        return None;
    }
    let direct = dir.join("bin").join("java.exe");
    if direct.exists() {
        return Some(direct);
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_java_exe_in_dir(&path, depth + 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// Probes `java -version` to check its major version (e.g., "1.8.0_422" -> 8, "17.0.12" -> 17, "21.0.5" -> 21).
pub fn probe_java_major(java_exe: &Path) -> Option<(u32, String)> {
    let mut cmd = Command::new(java_exe);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let first_line = combined.lines().next()?.trim().to_string();
    // Look for quoted version like "21.0.5" or "1.8.0_412"
    let start = combined.find('"')? + 1;
    let rest = &combined[start..];
    let end = rest.find('"')?;
    let ver_str = &rest[..end];

    let nums: Vec<&str> = ver_str.split(['.', '_', '-']).collect();
    let first: u32 = nums.first()?.parse().ok()?;
    let major = if first == 1 {
        nums.get(1)?.parse().ok()?
    } else {
        first
    };
    Some((major, first_line))
}

pub fn find_installed_java(paths: &LauncherPaths, major: u32) -> Option<(PathBuf, String)> {
    // 1. Check GoLauncher managed runtimes first
    let managed_dir = paths.shared_runtimes.join(format!("java-{major}"));
    if let Some(exe) = find_java_exe_in_dir(&managed_dir, 0) {
        if let Some((m, ver)) = probe_java_major(&exe) {
            if m == major {
                return Some((exe, ver));
            }
        }
    }

    // 2. Check common Windows JDK directories (Eclipse Adoptium, Java, Microsoft, BellSoft, Zulu)
    let program_files = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let vendor_roots = [
        "Eclipse Adoptium",
        "AdoptOpenJDK",
        "Java",
        "Microsoft",
        "Azul Systems",
        "BellSoft",
    ];
    for vendor in vendor_roots {
        let root = PathBuf::from(&program_files).join(vendor);
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("bin").join("java.exe");
                if candidate.exists() {
                    if let Some((m, ver)) = probe_java_major(&candidate) {
                        if m == major {
                            return Some((candidate, ver));
                        }
                    }
                }
            }
        }
    }

    // 3. Check system PATH `java`
    if let Ok(path_java) = Command::new("where").arg("java").output() {
        let text = String::from_utf8_lossy(&path_java.stdout);
        for line in text.lines() {
            let candidate = PathBuf::from(line.trim());
            if candidate.exists() {
                if let Some((m, ver)) = probe_java_major(&candidate) {
                    if m == major {
                        return Some((candidate, ver));
                    }
                }
            }
        }
    }

    None
}

pub fn list_java_statuses(paths: &LauncherPaths) -> Vec<JavaRuntimeStatus> {
    [8, 17, 21, 25]
        .into_iter()
        .map(|major| {
            if let Some((exe, ver)) = find_installed_java(paths, major) {
                JavaRuntimeStatus {
                    major,
                    installed: true,
                    path: Some(exe.to_string_lossy().to_string()),
                    version_string: Some(ver),
                }
            } else {
                JavaRuntimeStatus {
                    major,
                    installed: false,
                    path: None,
                    version_string: None,
                }
            }
        })
        .collect()
}

/// Automatically downloads and extracts Adoptium Temurin JRE/JDK if not installed.
pub async fn ensure_java_runtime(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    major: u32,
) -> anyhow::Result<PathBuf> {
    if let Some((exe, _)) = find_installed_java(paths, major) {
        return Ok(exe);
    }

    let task_id = format!("java-{major}");
    let title = format!("Auto-Installing Java {major} (Adoptium Temurin)");

    let jre_url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jre/hotspot/normal/eclipse"
    );
    let jdk_url = format!(
        "https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jdk/hotspot/normal/eclipse"
    );

    emit_progress(app, &task_id, &title, "Connecting to Adoptium servers...", 0, 100, false, None);

    let mut resp = client.get(&jre_url).send().await?;
    if !resp.status().is_success() {
        resp = client.get(&jdk_url).send().await?.error_for_status()?;
    }

    let total_bytes = resp.content_length().unwrap_or(50_000_000) as usize;
    let zip_path = paths
        .cache_downloads
        .join(format!("adoptium-java-{major}.zip"));

    let mut file = tokio::fs::File::create(&zip_path).await?;
    let mut downloaded: usize = 0;
    let mut stream = resp.bytes_stream();
    let mut last_reported: usize = 0;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len();
        if downloaded - last_reported >= 512 * 1024 {
            last_reported = downloaded;
            emit_progress(
                app,
                &task_id,
                &title,
                "Downloading Java Runtime...",
                downloaded.min(total_bytes),
                total_bytes,
                false,
                None,
            );
        }
    }
    file.flush().await?;
    drop(file);

    emit_progress(
        app,
        &task_id,
        &title,
        "Extracting Java Runtime...",
        95,
        100,
        false,
        None,
    );

    let target_dir = paths.shared_runtimes.join(format!("java-{major}"));
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir)?;

    let zip_path_clone = zip_path.clone();
    let target_dir_clone = target_dir.clone();
    tokio::task::spawn_blocking(move || extract_zip(&zip_path_clone, &target_dir_clone)).await??;
    let _ = fs::remove_file(&zip_path);

    emit_progress(app, &task_id, &title, "Java installed successfully", 100, 100, true, None);

    find_java_exe_in_dir(&target_dir, 0)
        .ok_or_else(|| anyhow::anyhow!("Could not locate java.exe after extracting Java {major}"))
}

pub fn extract_zip(zip_path: &Path, target_dir: &Path) -> anyhow::Result<()> {
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = target_dir.join(rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
        }
    }
    Ok(())
}
