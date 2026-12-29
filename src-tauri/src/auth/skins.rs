use crate::auth::microsoft::refresh_microsoft_account;
use crate::db::Database;
use crate::models::{
    LocalSkinEntry, MinecraftCapeInfo, MinecraftSkinProfile, PlayerAccount,
};
use crate::paths::LauncherPaths;
use base64::Engine;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MINECRAFT_SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const MINECRAFT_CAPES_ACTIVE_URL: &str =
    "https://api.minecraftservices.com/minecraft/profile/capes/active";

fn skins_dir(paths: &LauncherPaths) -> PathBuf {
    let dir = paths.root.join("skins");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn wardrobe_index_path(paths: &LauncherPaths) -> PathBuf {
    skins_dir(paths).join("wardrobe.json")
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WardrobeRecord {
    id: String,
    name: String,
    variant: String, // "classic" | "slim"
    file_name: String,
    created_at: String,
}

fn read_wardrobe_records(paths: &LauncherPaths) -> Vec<WardrobeRecord> {
    fs::read_to_string(wardrobe_index_path(paths))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_wardrobe_records(paths: &LauncherPaths, records: &[WardrobeRecord]) -> anyhow::Result<()> {
    let dir = skins_dir(paths);
    fs::create_dir_all(&dir)?;
    fs::write(
        wardrobe_index_path(paths),
        serde_json::to_string_pretty(records)?,
    )?;
    Ok(())
}

pub fn list_local_skins(paths: &LauncherPaths) -> Vec<LocalSkinEntry> {
    let dir = skins_dir(paths);
    let mut out = Vec::new();
    for rec in read_wardrobe_records(paths) {
        let p = dir.join(&rec.file_name);
        if let Ok(bytes) = fs::read(&p) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            out.push(LocalSkinEntry {
                id: rec.id,
                name: rec.name,
                variant: rec.variant,
                file_path: p.to_string_lossy().to_string(),
                data_url: format!("data:image/png;base64,{b64}"),
                created_at: rec.created_at,
            });
        }
    }
    out
}

pub fn save_png_to_wardrobe(
    paths: &LauncherPaths,
    name: &str,
    variant: &str,
    png_bytes: &[u8],
) -> anyhow::Result<LocalSkinEntry> {
    validate_png_bytes(png_bytes)?;
    let id = uuid::Uuid::new_v4().to_string();
    let file_name = format!("{id}.png");
    let dest = skins_dir(paths).join(&file_name);
    fs::write(&dest, png_bytes)?;

    let clean_variant = normalize_variant(variant);
    let clean_name = if name.trim().is_empty() {
        "Custom Skin".to_string()
    } else {
        name.trim().to_string()
    };
    let created_at = chrono::Utc::now().format("%Y-%m-%d").to_string();

    let mut records = read_wardrobe_records(paths);
    records.insert(
        0,
        WardrobeRecord {
            id: id.clone(),
            name: clean_name.clone(),
            variant: clean_variant.clone(),
            file_name,
            created_at: created_at.clone(),
        },
    );
    write_wardrobe_records(paths, &records)?;

    let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
    Ok(LocalSkinEntry {
        id,
        name: clean_name,
        variant: clean_variant,
        file_path: dest.to_string_lossy().to_string(),
        data_url: format!("data:image/png;base64,{b64}"),
        created_at,
    })
}

pub fn delete_wardrobe_skin(paths: &LauncherPaths, skin_id: &str) -> anyhow::Result<()> {
    let dir = skins_dir(paths);
    let mut records = read_wardrobe_records(paths);
    if let Some(pos) = records.iter().position(|r| r.id == skin_id) {
        let removed = records.remove(pos);
        let _ = fs::remove_file(dir.join(&removed.file_name));
        write_wardrobe_records(paths, &records)?;
    }
    Ok(())
}

async fn ensure_active_account_fresh(
    db: &Database,
    http: &reqwest::Client,
) -> anyhow::Result<PlayerAccount> {
    let accounts = db.list_accounts()?;
    let mut active = accounts
        .into_iter()
        .find(|a| a.is_active)
        .ok_or_else(|| anyhow::anyhow!("No active player account selected."))?;

    if active.account_type == "microsoft" {
        let now = chrono::Utc::now().timestamp();
        if active.expires_at.unwrap_or(0) - now < 300 {
            let settings = db.get_settings().ok();
            let cid = settings
                .map(|s| s.microsoft_client_id)
                .unwrap_or_default();
            if let Ok(refreshed) = refresh_microsoft_account(http, &cid, &active).await {
                let _ = db.upsert_account(&refreshed);
                active = refreshed;
            }
        }
    }
    Ok(active)
}

async fn fetch_image_as_data_url(http: &reqwest::Client, url: &str) -> Option<String> {
    let resp = http
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() {
        return None;
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:image/png;base64,{b64}"))
}

/// Fetches the active player's official Mojang Skin & Capes (for Microsoft accounts)
/// along with CORS-free base64 PNG textures for the 3D Skin Viewer and the Local Wardrobe.
pub async fn get_minecraft_skin_profile(
    db: &Database,
    paths: &LauncherPaths,
    http: &reqwest::Client,
) -> anyhow::Result<MinecraftSkinProfile> {
    let active = ensure_active_account_fresh(db, http).await?;
    let local_skins = list_local_skins(paths);

    if active.account_type != "microsoft" {
        let preview = local_skins.first().map(|s| s.data_url.clone());
        let variant = local_skins
            .first()
            .map(|s| s.variant.clone())
            .unwrap_or_else(|| "classic".to_string());
        return Ok(MinecraftSkinProfile {
            account_type: active.account_type,
            username: active.username,
            uuid: active.uuid,
            active_skin_url: None,
            active_skin_data_url: preview,
            active_variant: variant,
            capes: vec![],
            active_cape_data_url: None,
            local_skins,
        });
    }

    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing — please sign in again."))?;

    let resp = http
        .get(MINECRAFT_PROFILE_URL)
        .bearer_auth(token)
        .timeout(Duration::from_secs(12))
        .send()
        .await?;

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Mojang Profile API ({code}): {body}");
    }

    let val: Value = resp.json().await?;
    let mut active_skin_url = None;
    let mut active_variant = "classic".to_string();

    if let Some(skins) = val.get("skins").and_then(|v| v.as_array()) {
        let chosen = skins
            .iter()
            .find(|s| s.get("state").and_then(|x| x.as_str()) == Some("ACTIVE"))
            .or_else(|| skins.first());
        if let Some(s) = chosen {
            active_skin_url = s.get("url").and_then(|x| x.as_str()).map(|x| x.to_string());
            active_variant = normalize_variant(
                s.get("variant")
                    .and_then(|x| x.as_str())
                    .unwrap_or("classic"),
            );
        }
    }

    let mut capes = Vec::new();
    let mut active_cape_url: Option<String> = None;
    if let Some(arr) = val.get("capes").and_then(|v| v.as_array()) {
        for c in arr {
            let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let state = c
                .get("state")
                .and_then(|x| x.as_str())
                .unwrap_or("INACTIVE")
                .to_string();
            let url = c.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let alias = c
                .get("alias")
                .and_then(|x| x.as_str())
                .unwrap_or("Cape")
                .to_string();
            if state == "ACTIVE" && !url.is_empty() {
                active_cape_url = Some(url.clone());
            }
            if !id.is_empty() {
                capes.push(MinecraftCapeInfo {
                    id,
                    state,
                    url,
                    alias,
                });
            }
        }
    }

    let active_skin_data_url = match &active_skin_url {
        Some(u) => fetch_image_as_data_url(http, u).await,
        None => None,
    };
    let active_cape_data_url = match &active_cape_url {
        Some(u) => fetch_image_as_data_url(http, u).await,
        None => None,
    };

    Ok(MinecraftSkinProfile {
        account_type: active.account_type,
        username: active.username,
        uuid: active.uuid,
        active_skin_url,
        active_skin_data_url,
        active_variant,
        capes,
        active_cape_data_url,
        local_skins,
    })
}

/// Uploads a local `.png` skin directly to Mojang (`POST /minecraft/profile/skins`)
/// using clean RFC-7578 `multipart/form-data`, and optionally saves it to the Local Wardrobe!
pub async fn upload_skin_png_file(
    db: &Database,
    paths: &LauncherPaths,
    http: &reqwest::Client,
    file_path: &Path,
    variant: &str,
    save_to_wardrobe: bool,
    skin_name: Option<&str>,
) -> anyhow::Result<MinecraftSkinProfile> {
    let png_bytes = fs::read(file_path)?;
    validate_png_bytes(&png_bytes)?;

    let clean_variant = normalize_variant(variant);
    let fallback_name = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Custom Skin");

    if save_to_wardrobe {
        let _ = save_png_to_wardrobe(
            paths,
            skin_name.unwrap_or(fallback_name),
            &clean_variant,
            &png_bytes,
        );
    }

    let active = ensure_active_account_fresh(db, http).await?;
    if active.account_type == "microsoft" {
        let token = active
            .access_token
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing."))?;
        upload_png_bytes_to_mojang(http, token, &clean_variant, &png_bytes).await?;
    }

    get_minecraft_skin_profile(db, paths, http).await
}

/// Applies an existing Local Wardrobe skin directly to Mojang!
pub async fn apply_wardrobe_skin(
    db: &Database,
    paths: &LauncherPaths,
    http: &reqwest::Client,
    skin_id: &str,
    variant_override: Option<&str>,
) -> anyhow::Result<MinecraftSkinProfile> {
    let records = read_wardrobe_records(paths);
    let rec = records
        .iter()
        .find(|r| r.id == skin_id)
        .ok_or_else(|| anyhow::anyhow!("Skin not found in wardrobe"))?;
    let p = skins_dir(paths).join(&rec.file_name);
    let png_bytes = fs::read(&p)?;
    let variant = normalize_variant(variant_override.unwrap_or(&rec.variant));

    let active = ensure_active_account_fresh(db, http).await?;
    if active.account_type != "microsoft" {
        anyhow::bail!(
            "Sign in with a Microsoft account to apply skins to your official Minecraft profile (saved locally for preview)."
        );
    }
    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing."))?;
    upload_png_bytes_to_mojang(http, token, &variant, &png_bytes).await?;

    get_minecraft_skin_profile(db, paths, http).await
}

/// Imports any Java player's skin by Minecraft username into the Local Wardrobe!
pub async fn import_skin_by_username(
    paths: &LauncherPaths,
    http: &reqwest::Client,
    target_username: &str,
) -> anyhow::Result<LocalSkinEntry> {
    let clean = target_username.trim();
    if clean.is_empty() {
        anyhow::bail!("Enter a Minecraft username to import.");
    }

    let lookup_url = format!(
        "https://api.mojang.com/users/profiles/minecraft/{}",
        urlencoding::encode(clean)
    );
    let lookup_resp = http
        .get(&lookup_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    if !lookup_resp.status().is_success() {
        anyhow::bail!("Player '{clean}' not found on Mojang.");
    }
    let lookup_json: Value = lookup_resp.json().await?;
    let uuid = lookup_json
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("Missing UUID for '{clean}'"))?;
    let canonical_name = lookup_json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(clean);

    let session_url = format!(
        "https://sessionserver.mojang.com/session/minecraft/profile/{uuid}"
    );
    let session_json: Value = http
        .get(&session_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let tex_b64 = session_json
        .get("properties")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))
        })
        .and_then(|p| p.get("value").and_then(|v| v.as_str()))
        .ok_or_else(|| anyhow::anyhow!("No skin texture found for '{canonical_name}'"))?;

    let decoded = base64::engine::general_purpose::STANDARD.decode(tex_b64)?;
    let tex_json: Value = serde_json::from_slice(&decoded)?;
    let skin_url = tex_json
        .pointer("/textures/SKIN/url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("Player '{canonical_name}' uses a default skin"))?;
    let variant = if tex_json
        .pointer("/textures/SKIN/metadata/model")
        .and_then(|v| v.as_str())
        == Some("slim")
    {
        "slim"
    } else {
        "classic"
    };

    let png_bytes = http
        .get(skin_url)
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    save_png_to_wardrobe(paths, canonical_name, variant, &png_bytes)
}

/// Equips or unequips an official Minecraft Cape (`PUT` / `DELETE /minecraft/profile/capes/active`).
pub async fn set_active_minecraft_cape(
    db: &Database,
    paths: &LauncherPaths,
    http: &reqwest::Client,
    cape_id: Option<&str>,
) -> anyhow::Result<MinecraftSkinProfile> {
    let active = ensure_active_account_fresh(db, http).await?;
    if active.account_type != "microsoft" {
        anyhow::bail!("Capes require an official Microsoft Minecraft account.");
    }
    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing."))?;

    let resp = if let Some(cid) = cape_id.filter(|s| !s.trim().is_empty()) {
        http.put(MINECRAFT_CAPES_ACTIVE_URL)
            .bearer_auth(token)
            .json(&json!({ "capeId": cid }))
            .timeout(Duration::from_secs(12))
            .send()
            .await?
    } else {
        http.delete(MINECRAFT_CAPES_ACTIVE_URL)
            .bearer_auth(token)
            .timeout(Duration::from_secs(12))
            .send()
            .await?
    };

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to update cape ({code}): {body}");
    }

    get_minecraft_skin_profile(db, paths, http).await
}

async fn upload_png_bytes_to_mojang(
    http: &reqwest::Client,
    bearer_token: &str,
    variant: &str,
    png_bytes: &[u8],
) -> anyhow::Result<()> {
    let boundary = format!("----GoLauncherSkinBoundary{}", uuid::Uuid::new_v4().simple());
    let mut body: Vec<u8> = Vec::with_capacity(png_bytes.len() + 512);

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"variant\"\r\n\r\n");
    body.extend_from_slice(variant.as_bytes());
    body.extend_from_slice(b"\r\n");

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n",
    );
    body.extend_from_slice(png_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let resp = http
        .post(MINECRAFT_SKINS_URL)
        .bearer_auth(bearer_token)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if !resp.status().is_success() {
        let code = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        anyhow::bail!("Mojang rejected skin upload ({code}): {txt}");
    }
    Ok(())
}

fn normalize_variant(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("slim") {
        "slim".to_string()
    } else {
        "classic".to_string()
    }
}

/// Validates PNG header and ensures dimensions are standard Minecraft skin sizes (64x64 or 64x32).
pub fn validate_png_bytes(bytes: &[u8]) -> anyhow::Result<()> {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        anyhow::bail!("Invalid PNG file. Please choose a valid 64x64 or 64x32 Minecraft skin .png");
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != 64 || (height != 64 && height != 32) {
        anyhow::bail!(
            "Skin dimensions must be 64x64 or 64x32 pixels (this file is {width}x{height})."
        );
    }
    Ok(())
}
