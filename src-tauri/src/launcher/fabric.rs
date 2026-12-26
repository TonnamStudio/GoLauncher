use crate::launcher::vanilla::{collect_library_download_tasks, merge_version_json};
use crate::models::ModLoaderType;
use crate::paths::LauncherPaths;
use crate::runtime::downloader::download_batch;
use serde_json::Value;
use std::fs;
use tauri::AppHandle;

pub async fn fetch_fabric_or_quilt_versions(
    client: &reqwest::Client,
    loader: &ModLoaderType,
    mc_version: &str,
) -> anyhow::Result<Vec<String>> {
    let url = match loader {
        ModLoaderType::Fabric => format!(
            "https://meta.fabricmc.net/v2/versions/loader/{}",
            urlencoding::encode(mc_version)
        ),
        ModLoaderType::Quilt => format!(
            "https://meta.quiltmc.org/v3/versions/loader/{}",
            urlencoding::encode(mc_version)
        ),
        _ => return Ok(vec![]),
    };

    let arr: Vec<Value> = client
        .get(&url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut versions = Vec::new();
    for item in arr {
        if let Some(v) = item.pointer("/loader/version").and_then(|v| v.as_str()) {
            versions.push(v.to_string());
        }
    }
    Ok(versions)
}

pub async fn prepare_fabric_or_quilt(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    loader: &ModLoaderType,
    mc_version: &str,
    loader_version: Option<&str>,
    base_vanilla_json: &Value,
    concurrency: usize,
) -> anyhow::Result<(String, Value)> {
    let resolved_ver = match loader_version.filter(|s| !s.trim().is_empty()) {
        Some(v) => v.to_string(),
        None => {
            let list = fetch_fabric_or_quilt_versions(client, loader, mc_version).await?;
            list.into_iter().next().ok_or_else(|| {
                anyhow::anyhow!(
                    "No compatible {} loader version found for Minecraft {}",
                    loader.as_str(),
                    mc_version
                )
            })?
        }
    };

    let loader_name = loader.as_str();
    let version_id = format!("{loader_name}-loader-{resolved_ver}-{mc_version}");
    let ver_dir = paths.shared_versions.join(&version_id);
    fs::create_dir_all(&ver_dir)?;
    let profile_json_path = ver_dir.join(format!("{version_id}.json"));

    let child_json: Value = if profile_json_path.exists() {
        serde_json::from_str(&fs::read_to_string(&profile_json_path)?)?
    } else {
        let profile_url = match loader {
            ModLoaderType::Fabric => format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
                urlencoding::encode(mc_version),
                urlencoding::encode(&resolved_ver)
            ),
            ModLoaderType::Quilt => format!(
                "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
                urlencoding::encode(mc_version),
                urlencoding::encode(&resolved_ver)
            ),
            _ => unreachable!(),
        };
        let fetched: Value = client
            .get(&profile_url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        fs::write(&profile_json_path, serde_json::to_string_pretty(&fetched)?)?;
        fetched
    };

    let lib_tasks = collect_library_download_tasks(&child_json, &paths.shared_libraries);
    download_batch(
        app,
        client,
        "loader-libs",
        &format!("Installing {} ({resolved_ver})", loader_name.to_uppercase()),
        "Downloading modloader libraries",
        lib_tasks,
        concurrency,
    )
    .await?;

    let merged = merge_version_json(base_vanilla_json, &child_json);
    Ok((resolved_ver, merged))
}
