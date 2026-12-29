use crate::auth::microsoft::refresh_microsoft_account;
use crate::db::Database;
use crate::models::{LocalSkinEntry, MinecraftCapeInfo, MinecraftSkinProfile, PlayerAccount};
use crate::paths::LauncherPaths;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MINECRAFT_SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const MINECRAFT_CAPES_ACTIVE_URL: &str =
    "https://api.minecraftservices.com/minecraft/profile/capes/active";

/// Cache Mojang `/minecraft/profile` responses for 5 minutes to completely avoid HTTP 429 rate limits!
const PROFILE_CACHE_TTL_SECS: i64 = 300;
/// Even when the user clicks "Refresh Profile", enforce a minimum 15-second gap between live Mojang GETs.
const FORCE_REFRESH_COOLDOWN_SECS: i64 = 15;

fn skins_dir(paths: &LauncherPaths) -> PathBuf {
    let dir = paths.root.join("skins");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn tex_cache_dir(paths: &LauncherPaths) -> PathBuf {
    let dir = skins_dir(paths).join("tex_cache");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn profile_cache_path(paths: &LauncherPaths, uuid: &str) -> PathBuf {
    let clean: String = uuid.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    skins_dir(paths).join(format!("profile_cache_{clean}.json"))
}

fn wardrobe_index_path(paths: &LauncherPaths) -> PathBuf {
    skins_dir(paths).join("wardrobe.json")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WardrobeRecord {
    id: String,
    name: String,
    variant: String, // "classic" | "slim"
    file_name: String,
    created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedMojangProfile {
    fetched_at: i64,
    active_skin_url: Option<String>,
    active_variant: String,
    capes: Vec<MinecraftCapeInfo>,
}

fn read_cached_profile(paths: &LauncherPaths, uuid: &str) -> Option<CachedMojangProfile> {
    let raw = fs::read_to_string(profile_cache_path(paths, uuid)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_cached_profile(paths: &LauncherPaths, uuid: &str, cached: &CachedMojangProfile) {
    if let Ok(raw) = serde_json::to_string_pretty(cached) {
        let _ = fs::write(profile_cache_path(paths, uuid), raw);
    }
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

pub fn delete_wardrobe_skin(
    paths: &LauncherPaths,
    skin_id: &str,
) -> anyhow::Result<Vec<LocalSkinEntry>> {
    let dir = skins_dir(paths);
    let mut records = read_wardrobe_records(paths);
    if let Some(pos) = records.iter().position(|r| r.id == skin_id) {
        let removed = records.remove(pos);
        let _ = fs::remove_file(dir.join(&removed.file_name));
        write_wardrobe_records(paths, &records)?;
    }
    Ok(list_local_skins(paths))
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

/// Downloads a Mojang texture PNG (`textures.minecraft.net`) and caches it on disk by URL hash
/// so 3D previews and cape thumbnails load instantaneously with zero CORS/network flakiness!
async fn fetch_cached_texture_data_url(
    paths: &LauncherPaths,
    http: &reqwest::Client,
    raw_url: &str,
) -> Option<String> {
    let https_url = if let Some(rest) = raw_url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        raw_url.to_string()
    };

    let mut hasher = Sha1::new();
    hasher.update(https_url.as_bytes());
    let key = hex::encode(hasher.finalize());
    let cache_file = tex_cache_dir(paths).join(format!("{key}.png"));

    if let Ok(cached_bytes) = fs::read(&cache_file) {
        if cached_bytes.len() > 24 && &cached_bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&cached_bytes);
            return Some(format!("data:image/png;base64,{b64}"));
        }
    }

    for url_try in [https_url.as_str(), raw_url] {
        if let Ok(resp) = http
            .get(url_try)
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(bytes) = resp.bytes().await {
                    if bytes.len() > 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
                        let _ = fs::write(&cache_file, &bytes);
                        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                        return Some(format!("data:image/png;base64,{b64}"));
                    }
                }
            }
        }
    }
    None
}

/// Fallback skin fetcher using `sessionserver.mojang.com` (separate rate limit from `/minecraft/profile`!)
async fn fetch_sessionserver_fallback(
    http: &reqwest::Client,
    uuid: &str,
) -> Option<(String, String, Option<String>)> {
    let clean_uuid = uuid.replace('-', "");
    let url = format!("https://sessionserver.mojang.com/session/minecraft/profile/{clean_uuid}");
    let resp = http
        .get(&url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: Value = resp.json().await.ok()?;
    let tex_b64 = val
        .get("properties")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|p| p.get("name").and_then(|n| n.as_str()) == Some("textures"))
        })
        .and_then(|p| p.get("value").and_then(|v| v.as_str()))?;
    let decoded = base64::engine::general_purpose::STANDARD.decode(tex_b64).ok()?;
    let tex_json: Value = serde_json::from_slice(&decoded).ok()?;
    let skin_url = tex_json
        .pointer("/textures/SKIN/url")
        .and_then(|v| v.as_str())?
        .to_string();
    let variant = if tex_json
        .pointer("/textures/SKIN/metadata/model")
        .and_then(|v| v.as_str())
        == Some("slim")
    {
        "slim".to_string()
    } else {
        "classic".to_string()
    };
    let cape_url = tex_json
        .pointer("/textures/CAPE/url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    Some((skin_url, variant, cape_url))
}

fn parse_mojang_profile_json(val: &Value) -> CachedMojangProfile {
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
            if !id.is_empty() {
                capes.push(MinecraftCapeInfo {
                    id,
                    state,
                    url,
                    alias,
                    data_url: None,
                });
            }
        }
    }

    CachedMojangProfile {
        fetched_at: chrono::Utc::now().timestamp(),
        active_skin_url,
        active_variant,
        capes,
    }
}

async fn hydrate_profile_from_cached(
    paths: &LauncherPaths,
    http: &reqwest::Client,
    active: &PlayerAccount,
    mut cached: CachedMojangProfile,
    override_skin_data_url: Option<String>,
    notice: Option<String>,
) -> MinecraftSkinProfile {
    let local_skins = list_local_skins(paths);

    let active_skin_data_url = match override_skin_data_url {
        Some(d) => Some(d),
        None => match &cached.active_skin_url {
            Some(u) => fetch_cached_texture_data_url(paths, http, u).await,
            None => None,
        },
    };

    let mut active_cape_data_url = None;
    for cape in &mut cached.capes {
        if !cape.url.is_empty() {
            cape.data_url = fetch_cached_texture_data_url(paths, http, &cape.url).await;
            if cape.state == "ACTIVE" {
                active_cape_data_url = cape.data_url.clone();
            }
        }
    }

    MinecraftSkinProfile {
        account_type: active.account_type.clone(),
        username: active.username.clone(),
        uuid: active.uuid.clone(),
        active_skin_url: cached.active_skin_url,
        active_skin_data_url,
        active_variant: cached.active_variant,
        capes: cached.capes,
        active_cape_data_url,
        local_skins,
        notice,
    }
}

/// Fetches the active player's Skin & Capes with smart disk caching + Mojang 429 fallback
/// so opening the Skins tab NEVER crashes with 429 Too Many Requests!
pub async fn get_minecraft_skin_profile(
    db: &Database,
    paths: &LauncherPaths,
    http: &reqwest::Client,
    force_refresh: bool,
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
            notice: None,
        });
    }

    let now = chrono::Utc::now().timestamp();
    let existing_cache = read_cached_profile(paths, &active.uuid);

    // Serve fresh cache automatically (5 min TTL, or 15s cooldown on manual Refresh) to prevent 429s!
    if let Some(ref c) = existing_cache {
        let age = now - c.fetched_at;
        let ttl = if force_refresh {
            FORCE_REFRESH_COOLDOWN_SECS
        } else {
            PROFILE_CACHE_TTL_SECS
        };
        if age >= 0 && age < ttl {
            return Ok(hydrate_profile_from_cached(paths, http, &active, c.clone(), None, None).await);
        }
    }

    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing — please sign in again."))?;

    let resp_res = http
        .get(MINECRAFT_PROFILE_URL)
        .bearer_auth(token)
        .timeout(Duration::from_secs(12))
        .send()
        .await;

    match resp_res {
        Ok(resp) if resp.status().is_success() => {
            let val: Value = resp.json().await?;
            let parsed = parse_mojang_profile_json(&val);
            write_cached_profile(paths, &active.uuid, &parsed);
            Ok(hydrate_profile_from_cached(paths, http, &active, parsed, None, None).await)
        }
        Ok(resp) => {
            let status = resp.status();
            // Graceful fallback on 429 or temporary Mojang error: NEVER break the UI or hide the wardrobe!
            if let Some(c) = existing_cache {
                let note = if status.as_u16() == 429 {
                    Some("Mojang API is temporarily rate-limiting requests (429). Showing your cached skin & capes — wait ~30 seconds before refreshing.".to_string())
                } else {
                    Some(format!("Mojang API returned {status}. Showing cached profile."))
                };
                return Ok(hydrate_profile_from_cached(paths, http, &active, c, None, note).await);
            }

            // No cache yet: fallback to sessionserver.mojang.com so the user's 3D skin STILL loads!
            if let Some((skin_url, variant, cape_url)) =
                fetch_sessionserver_fallback(http, &active.uuid).await
            {
                let skin_data = fetch_cached_texture_data_url(paths, http, &skin_url).await;
                let cape_data = match &cape_url {
                    Some(cu) => fetch_cached_texture_data_url(paths, http, cu).await,
                    None => None,
                };
                return Ok(MinecraftSkinProfile {
                    account_type: active.account_type,
                    username: active.username,
                    uuid: active.uuid,
                    active_skin_url: Some(skin_url),
                    active_skin_data_url: skin_data,
                    active_variant: variant,
                    capes: vec![],
                    active_cape_data_url: cape_data,
                    local_skins,
                    notice: Some("Mojang Profile API is temporarily rate-limited (429). Loaded your current skin via Session Server — capes will appear after ~30 seconds.".to_string()),
                });
            }

            let body = resp.text().await.unwrap_or_default();
            Ok(MinecraftSkinProfile {
                account_type: active.account_type,
                username: active.username,
                uuid: active.uuid,
                active_skin_url: None,
                active_skin_data_url: local_skins.first().map(|s| s.data_url.clone()),
                active_variant: "classic".to_string(),
                capes: vec![],
                active_cape_data_url: None,
                local_skins,
                notice: Some(if status.as_u16() == 429 {
                    "Mojang rate limit (429) reached. Please wait 30-60 seconds before refreshing again.".to_string()
                } else {
                    format!("Mojang Profile API ({status}): {body}")
                }),
            })
        }
        Err(e) => {
            if let Some(c) = existing_cache {
                return Ok(hydrate_profile_from_cached(
                    paths,
                    http,
                    &active,
                    c,
                    None,
                    Some(format!("Network error ({e}). Showing cached profile.")),
                )
                .await);
            }
            Err(anyhow::anyhow!("Failed to reach Mojang API: {e}"))
        }
    }
}

/// Uploads a local `.png` skin directly to Mojang (`POST /minecraft/profile/skins`),
/// reusing Mojang's response JSON directly (ZERO extra `GET /minecraft/profile` call!).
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

    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    let immediate_data_url = format!("data:image/png;base64,{b64}");

    let active = ensure_active_account_fresh(db, http).await?;
    if active.account_type != "microsoft" {
        return get_minecraft_skin_profile(db, paths, http, false).await;
    }

    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing."))?;

    let updated_json = upload_png_bytes_to_mojang(http, token, &clean_variant, &png_bytes).await?;
    let parsed = parse_mojang_profile_json(&updated_json);
    write_cached_profile(paths, &active.uuid, &parsed);
    Ok(hydrate_profile_from_cached(
        paths,
        http,
        &active,
        parsed,
        Some(immediate_data_url),
        None,
    )
    .await)
}

/// Applies an existing Local Wardrobe skin directly to Mojang — ZERO redundant `GET /minecraft/profile`!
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
            "Sign in with a Microsoft account to apply skins to your official Minecraft profile."
        );
    }
    let token = active
        .access_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Microsoft access token missing."))?;

    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    let immediate_data_url = format!("data:image/png;base64,{b64}");

    let updated_json = upload_png_bytes_to_mojang(http, token, &variant, &png_bytes).await?;
    let parsed = parse_mojang_profile_json(&updated_json);
    write_cached_profile(paths, &active.uuid, &parsed);
    Ok(hydrate_profile_from_cached(
        paths,
        http,
        &active,
        parsed,
        Some(immediate_data_url),
        None,
    )
    .await)
}

/// Imports any Java player's skin by Minecraft username into the Local Wardrobe
/// (NEVER calls `/minecraft/profile`!).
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
    if lookup_resp.status().as_u16() == 429 {
        anyhow::bail!("Mojang username lookup rate-limited (429). Please wait 15 seconds and retry.");
    }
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

    let (skin_url, variant, _cape) = fetch_sessionserver_fallback(http, uuid)
        .await
        .ok_or_else(|| anyhow::anyhow!("Could not load skin texture for '{canonical_name}'"))?;

    let https_url = if let Some(rest) = skin_url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        skin_url
    };

    let png_bytes = http
        .get(&https_url)
        .timeout(Duration::from_secs(12))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    save_png_to_wardrobe(paths, canonical_name, &variant, &png_bytes)
}

/// Equips or hides an official Minecraft Cape (`PUT` / `DELETE /minecraft/profile/capes/active`),
/// directly parsing Mojang's response JSON (ZERO extra `GET /minecraft/profile` call!)
/// and gracefully handling Mojang's 429 cooldown!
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

    let mut attempt = 0u8;
    let resp = loop {
        attempt += 1;
        let r = if let Some(cid) = cape_id.filter(|s| !s.trim().is_empty()) {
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
        if r.status().as_u16() == 429 && attempt == 1 {
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        break r;
    };

    if resp.status().as_u16() == 429 {
        anyhow::bail!(
            "Mojang limits how fast you can switch capes (429 Too Many Requests). Please wait ~30 seconds and try again."
        );
    }

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to update cape ({code}): {body}");
    }

    let body_text = resp.text().await.unwrap_or_default();
    if let Ok(val) = serde_json::from_str::<Value>(&body_text) {
        if val.get("capes").is_some() || val.get("skins").is_some() {
            let parsed = parse_mojang_profile_json(&val);
            write_cached_profile(paths, &active.uuid, &parsed);
            return Ok(hydrate_profile_from_cached(paths, http, &active, parsed, None, None).await);
        }
    }

    // If Mojang returned 204/empty body on DELETE, update local cache directly instead of hitting GET /minecraft/profile!
    let mut cached = read_cached_profile(paths, &active.uuid).unwrap_or(CachedMojangProfile {
        fetched_at: chrono::Utc::now().timestamp(),
        active_skin_url: None,
        active_variant: "classic".to_string(),
        capes: vec![],
    });
    for c in &mut cached.capes {
        if let Some(cid) = cape_id {
            c.state = if c.id == cid {
                "ACTIVE".to_string()
            } else {
                "INACTIVE".to_string()
            };
        } else {
            c.state = "INACTIVE".to_string();
        }
    }
    write_cached_profile(paths, &active.uuid, &cached);
    Ok(hydrate_profile_from_cached(paths, http, &active, cached, None, None).await)
}

async fn upload_png_bytes_to_mojang(
    http: &reqwest::Client,
    bearer_token: &str,
    variant: &str,
    png_bytes: &[u8],
) -> anyhow::Result<Value> {
    let mut attempt = 0u8;
    loop {
        attempt += 1;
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

        if resp.status().as_u16() == 429 {
            if attempt == 1 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            anyhow::bail!(
                "Mojang limits how fast you can change skins (429 Too Many Requests). Please wait ~30 seconds and try again."
            );
        }

        if !resp.status().is_success() {
            let code = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            anyhow::bail!("Mojang rejected skin upload ({code}): {txt}");
        }

        let txt = resp.text().await.unwrap_or_default();
        return Ok(serde_json::from_str::<Value>(&txt).unwrap_or_else(|_| json!({})));
    }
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
