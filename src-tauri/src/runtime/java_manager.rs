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
    #[serde(default)]
    pub is_graalvm: bool,
}

/// Detects whether a `java.exe` / `javaw.exe` binary belongs to an Oracle/CE GraalVM distribution
/// with the JVMCI Graal Enterprise/CE JIT compiler (`libgraal` / `jdk.graal.compiler`).
pub fn is_graalvm_runtime(java_exe: &Path) -> bool {
    let path_low = java_exe.to_string_lossy().to_lowercase();
    if path_low.contains("graalvm") {
        return true;
    }

    let Some(bin_dir) = java_exe.parent() else {
        return false;
    };
    let Some(java_home) = bin_dir.parent() else {
        return false;
    };

    if java_home.join("lib").join("jvmci").is_dir() {
        return true;
    }
    if java_home
        .join("jmods")
        .join("jdk.graal.compiler.jmod")
        .is_file()
    {
        return true;
    }
    if let Ok(release_txt) = fs::read_to_string(java_home.join("release")) {
        let low = release_txt.to_lowercase();
        if low.contains("graal") || low.contains("jvmci-") {
            return true;
        }
    }
    false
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
    // 0. Prefer GoLauncher-managed Oracle GraalVM Enterprise JIT runtimes FIRST (Java 17/21/25)!
    let graal_dir = paths.shared_runtimes.join(format!("graalvm-{major}"));
    if let Some(exe) = find_java_exe_in_dir(&graal_dir, 0) {
        if let Some((m, ver)) = probe_java_major(&exe) {
            if m == major {
                return Some((exe, ver));
            }
        }
    }

    // 1. Check GoLauncher managed standard Adoptium runtimes
    let managed_dir = paths.shared_runtimes.join(format!("java-{major}"));
    if let Some(exe) = find_java_exe_in_dir(&managed_dir, 0) {
        if let Some((m, ver)) = probe_java_major(&exe) {
            if m == major {
                return Some((exe, ver));
            }
        }
    }

    // 2. Check common Windows JDK directories (prefer GraalVM installations first, then standard JDKs)
    let program_files =
        std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    let vendor_roots = [
        "GraalVM",
        "Java",
        "Oracle",
        "Eclipse Adoptium",
        "AdoptOpenJDK",
        "Microsoft",
        "Azul Systems",
        "BellSoft",
    ];
    let mut fallback_match: Option<(PathBuf, String)> = None;
    for vendor in vendor_roots {
        let root = PathBuf::from(&program_files).join(vendor);
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let candidate = entry.path().join("bin").join("java.exe");
                if candidate.exists() {
                    if let Some((m, ver)) = probe_java_major(&candidate) {
                        if m == major {
                            if is_graalvm_runtime(&candidate) {
                                return Some((candidate, ver));
                            }
                            if fallback_match.is_none() {
                                fallback_match = Some((candidate, ver));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(found) = fallback_match {
        return Some(found);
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
                let is_graalvm = is_graalvm_runtime(&exe);
                JavaRuntimeStatus {
                    major,
                    installed: true,
                    path: Some(exe.to_string_lossy().to_string()),
                    version_string: Some(ver),
                    is_graalvm,
                }
            } else {
                JavaRuntimeStatus {
                    major,
                    installed: false,
                    path: None,
                    version_string: None,
                    is_graalvm: false,
                }
            }
        })
        .collect()
}

/// Downloads and installs Oracle GraalVM Enterprise JIT JDK (for Java 21 or Java 25)
/// into `shared/runtimes/graalvm-{major}` for maximum Minecraft JIT compile throughput.
pub async fn install_graalvm_runtime(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    major: u32,
) -> anyhow::Result<PathBuf> {
    if major != 21 && major != 25 && major != 17 {
        return Err(anyhow::anyhow!(
            "Oracle GraalVM JIT is supported for Java 17, 21, and 25 (requested Java {major})"
        ));
    }

    let graal_dir = paths.shared_runtimes.join(format!("graalvm-{major}"));
    if let Some(exe) = find_java_exe_in_dir(&graal_dir, 0) {
        if let Some((m, _)) = probe_java_major(&exe) {
            if m == major && is_graalvm_runtime(&exe) {
                return Ok(exe);
            }
        }
    }

    let task_id = format!("graalvm-{major}");
    let title = format!("Installing Oracle GraalVM {major} (Enterprise JIT)");
    let graal_url = format!(
        "https://download.oracle.com/graalvm/{major}/latest/graalvm-jdk-{major}_windows-x64_bin.zip"
    );

    emit_progress(
        app,
        &task_id,
        &title,
        "Connecting to Oracle GraalVM CDN...",
        0,
        100,
        false,
        None,
    );

    let resp = client.get(&graal_url).send().await?.error_for_status()?;
    let total_bytes = resp.content_length().unwrap_or(280_000_000) as usize;
    fs::create_dir_all(&paths.cache_downloads)?;
    let zip_path = paths
        .cache_downloads
        .join(format!("oracle-graalvm-{major}.zip"));

    let mut file = tokio::fs::File::create(&zip_path).await?;
    let mut downloaded: usize = 0;
    let mut stream = resp.bytes_stream();
    let mut last_reported: usize = 0;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        downloaded += bytes.len();
        if downloaded - last_reported >= 1024 * 1024 {
            last_reported = downloaded;
            emit_progress(
                app,
                &task_id,
                &title,
                "Downloading Oracle GraalVM Enterprise JIT...",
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
        "Extracting GraalVM Enterprise JIT...",
        95,
        100,
        false,
        None,
    );

    if graal_dir.exists() {
        let _ = fs::remove_dir_all(&graal_dir);
    }
    fs::create_dir_all(&graal_dir)?;

    let zip_path_clone = zip_path.clone();
    let target_dir_clone = graal_dir.clone();
    tokio::task::spawn_blocking(move || extract_zip(&zip_path_clone, &target_dir_clone)).await??;
    let _ = fs::remove_file(&zip_path);

    emit_progress(
        app,
        &task_id,
        &title,
        "Oracle GraalVM Enterprise JIT installed",
        100,
        100,
        true,
        None,
    );

    find_java_exe_in_dir(&graal_dir, 0).ok_or_else(|| {
        anyhow::anyhow!("Could not locate java.exe after extracting Oracle GraalVM {major}")
    })
}

/// Automatically downloads and extracts Adoptium Temurin JRE/JDK if not installed.
/// Automatically resolves the fastest Java runtime for the requested major version:
/// - For Java 21 & Java 25, automatically prefers (and auto-installs if missing!) **Oracle GraalVM
///   Enterprise Native JIT (`libgraal`)** even if a standard HotSpot JDK is already on the PC/laptop,
///   seamlessly falling back to an existing local JDK if offline.
pub async fn ensure_java_runtime(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    major: u32,
) -> anyhow::Result<PathBuf> {
    let existing = find_installed_java(paths, major);

    if let Some((ref exe, _)) = existing {
        if (major != 21 && major != 25) || is_graalvm_runtime(exe) {
            return Ok(exe.clone());
        }
    }

    // For modern Minecraft (Java 21 & Java 25), automatically upgrade to Oracle GraalVM Enterprise JIT!
    if major == 21 || major == 25 {
        match install_graalvm_runtime(app, client, paths, major).await {
            Ok(graal_exe) => return Ok(graal_exe),
            Err(_) => {
                if let Some((fallback_exe, _)) = existing {
                    return Ok(fallback_exe);
                }
            }
        }
    }

    if let Some((exe, _)) = existing {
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
