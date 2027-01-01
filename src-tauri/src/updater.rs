use crate::paths::LauncherPaths;
use crate::runtime::downloader::{download_single_file_with_progress, DownloadTaskItem};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

pub const DEFAULT_GITHUB_REPO: &str = "TonnamStudio/GoLauncher";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_title: String,
    pub release_notes: String,
    pub published_at: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub repo: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RepoVersionManifest {
    version: String,
    #[serde(default)]
    build_id: Option<u64>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    installer_url: Option<String>,
    #[serde(default)]
    asset_name: Option<String>,
}

pub fn current_launcher_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn current_launcher_build_id() -> u64 {
    option_env!("GOLAUNCHER_BUILD_ID")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

/// Parses `"v1.2.3"` or `"1.2"` into `(major, minor, patch)` for reliable version comparison.
pub fn parse_semver_tuple(ver: &str) -> (u32, u32, u32) {
    let cleaned = ver
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()
        .unwrap_or("0.0.0");
    let mut parts = cleaned.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    parse_semver_tuple(candidate) > parse_semver_tuple(current)
}

async fn check_repo_version_json(
    client: &reqwest::Client,
    repo: &str,
    current: &str,
) -> Option<LauncherUpdateInfo> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let raw_url = format!("https://raw.githubusercontent.com/{repo}/main/version.json?t={ts}");
    let resp = client
        .get(&raw_url)
        .header("Cache-Control", "no-cache")
        .header("Pragma", "no-cache")
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body_text = resp.text().await.ok()?;
    let clean_json = body_text.trim_start_matches('\u{feff}').trim();
    let manifest: RepoVersionManifest = serde_json::from_str(clean_json).ok()?;
    let clean_latest = manifest
        .version
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();
    if clean_latest.is_empty() {
        return None;
    }

    let asset_name = manifest
        .asset_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("GoLauncher_{clean_latest}_x64-setup.exe"));
    let download_url = manifest
        .installer_url
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            Some(format!(
                "https://github.com/{repo}/raw/main/installer/{asset_name}"
            ))
        });

    let cur_build = current_launcher_build_id();
    let remote_build = manifest.build_id.unwrap_or(0);
    let same_ver_hotfix = parse_semver_tuple(&clean_latest) == parse_semver_tuple(current)
        && cur_build > 0
        && remote_build > cur_build;
    let has_update = is_newer_version(current, &clean_latest) || same_ver_hotfix;
    Some(LauncherUpdateInfo {
        current_version: current.to_string(),
        latest_version: clean_latest.clone(),
        has_update,
        release_title: manifest
            .title
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("GoLauncher {clean_latest}")),
        release_notes: manifest
            .notes
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Bug fixes and improvements.".to_string()),
        published_at: manifest.published_at.unwrap_or_default(),
        html_url: format!("https://github.com/{repo}"),
        download_url,
        asset_name: Some(asset_name),
        repo: repo.to_string(),
    })
}

/// Checks BOTH GitHub Releases (`/repos/{owner}/{repo}/releases/latest`) AND direct repository
/// `version.json` (`raw.githubusercontent.com/{owner}/{repo}/main/version.json`), choosing whichever is newer!
pub async fn check_github_launcher_update(
    client: &reqwest::Client,
    repo_override: Option<&str>,
) -> anyhow::Result<LauncherUpdateInfo> {
    let repo = repo_override
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && s.contains('/'))
        .unwrap_or(DEFAULT_GITHUB_REPO);

    let current = current_launcher_version().to_string();
    // Fast path: check version.json first so repos without GitHub Releases don't waste time waiting on API 404!
    let manifest_opt = check_repo_version_json(client, repo, &current).await;
    if let Some(ref man) = manifest_opt {
        if man.has_update && man.download_url.is_some() {
            return Ok(man.clone());
        }
    }

    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let rel_resp_res = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .header("Cache-Control", "no-cache")
        .timeout(Duration::from_secs(10))
        .send()
        .await;

    let mut release_candidate: Option<LauncherUpdateInfo> = None;

    if let Ok(resp) = rel_resp_res {
        if resp.status().is_success() {
            if let Ok(rel) = resp.json::<Value>().await {
                let tag_name = rel
                    .get("tag_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&current);
                let clean_latest = tag_name
                    .trim_start_matches('v')
                    .trim_start_matches('V')
                    .to_string();

                let release_title = rel
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(tag_name)
                    .to_string();
                let release_notes = rel
                    .get("body")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Bug fixes and improvements.")
                    .to_string();
                let published_at = rel
                    .get("published_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .chars()
                    .take(10)
                    .collect::<String>();
                let html_url = rel
                    .get("html_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("https://github.com/{repo}/releases"));

                let mut best_asset: Option<(String, String)> = None;
                if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
                    let find_matching = |pred: &dyn Fn(&str) -> bool| -> Option<(String, String)> {
                        for a in assets {
                            let name = a.get("name").and_then(|v| v.as_str())?;
                            let url = a.get("browser_download_url").and_then(|v| v.as_str())?;
                            if pred(&name.to_lowercase()) {
                                return Some((name.to_string(), url.to_string()));
                            }
                        }
                        None
                    };

                    best_asset =
                        find_matching(&|n| n.ends_with("-setup.exe") || n.ends_with("_setup.exe"))
                            .or_else(|| find_matching(&|n| n.ends_with(".msi")))
                            .or_else(|| find_matching(&|n| n.ends_with(".exe")));
                }

                let has_update = is_newer_version(&current, &clean_latest);
                release_candidate = Some(LauncherUpdateInfo {
                    current_version: current.clone(),
                    latest_version: clean_latest,
                    has_update,
                    release_title,
                    release_notes,
                    published_at,
                    html_url,
                    download_url: best_asset.as_ref().map(|(_, u)| u.clone()),
                    asset_name: best_asset.map(|(n, _)| n),
                    repo: repo.to_string(),
                });
            }
        }
    }

    match (release_candidate, manifest_opt) {
        (Some(rel_info), Some(man_info)) => {
            if is_newer_version(&rel_info.latest_version, &man_info.latest_version) {
                Ok(man_info)
            } else {
                Ok(rel_info)
            }
        }
        (Some(rel_info), None) => Ok(rel_info),
        (None, Some(man_info)) => Ok(man_info),
        (None, None) => Ok(LauncherUpdateInfo {
            current_version: current.clone(),
            latest_version: current,
            has_update: false,
            release_title: "GoLauncher 1.0".to_string(),
            release_notes: "No newer release published on GitHub yet.".to_string(),
            published_at: String::new(),
            html_url: format!("https://github.com/{repo}/releases"),
            download_url: None,
            asset_name: None,
            repo: repo.to_string(),
        }),
    }
}

/// Downloads the latest Setup `.exe` / `.msi` from GitHub and launches it to update GoLauncher!
pub async fn download_and_run_launcher_update(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    download_url: &str,
    asset_name: &str,
) -> anyhow::Result<()> {
    let updates_dir = paths.cache_downloads.join("launcher-updates");
    fs::create_dir_all(&updates_dir)?;

    let safe_name: String = asset_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let installer_path = updates_dir.join(&safe_name);
    // Always remove any previously cached installer with the same filename so hotfix rebuilds download fresh
    if installer_path.exists() {
        let _ = fs::remove_file(&installer_path);
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let fresh_url = if download_url.contains('?') {
        format!("{download_url}&t={ts}")
    } else {
        format!("{download_url}?t={ts}")
    };

    tokio::time::timeout(
        Duration::from_secs(120),
        download_single_file_with_progress(
            app,
            client,
            "launcher-self-update",
            "Updating GoLauncher",
            &safe_name,
            &DownloadTaskItem {
                url: fresh_url,
                dest: installer_path.clone(),
                sha1: None,
                sha512: None,
                expected_size: None,
                fast_exist_check: false,
            },
        ),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Update download timed out after 120 seconds. Please check your connection and retry."))??;

    if safe_name.to_lowercase().ends_with(".msi") {
        let mut cmd = Command::new("powershell");
        cmd.env("GL_UPDATER_MSI", &installer_path);
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Start-Sleep -Milliseconds 900; Start-Process -FilePath 'msiexec.exe' -ArgumentList '/i',$env:GL_UPDATER_MSI",
        ]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.spawn()?;
    } else {
        // Pass installer path via environment variable to PowerShell `Start-Process` so Rust's
        // argv quote-escaping never collides with `cmd.exe` `start ""`, even on paths with spaces!
        let mut cmd = Command::new("powershell");
        cmd.env("GL_UPDATER_EXE", &installer_path);
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Start-Sleep -Milliseconds 900; Start-Process -FilePath $env:GL_UPDATER_EXE -ArgumentList '/P','/UPDATE','/R'",
        ]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.spawn()?;
    }

    // Exit GoLauncher cleanly right away so the passive updater can replace `go-launcher.exe` and auto-restart it
    let app_clone = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        app_clone.exit(0);
    });

    Ok(())
}
