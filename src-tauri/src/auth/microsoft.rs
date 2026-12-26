use crate::models::PlayerAccount;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

/// Official public desktop Client ID & endpoints for Minecraft / Xbox Live OAuth 2.0 (zero user setup required).
pub const MINECRAFT_DESKTOP_CLIENT_ID: &str = "00000000402b5328";
pub const LIVE_AUTHORIZE_URL: &str = "https://login.live.com/oauth20_authorize.srf";
pub const LIVE_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
pub const LIVE_REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
pub const LIVE_XBOX_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftDeviceCodeInfo {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    pub interval: u64,
    pub expires_in: u64,
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    user_code: String,
    verification_uri: String,
    device_code: String,
    interval: Option<u64>,
    expires_in: u64,
}

#[derive(Deserialize)]
struct MsTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}

#[derive(Deserialize)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: serde_json::Value,
}

#[derive(Deserialize)]
struct McLoginResponse {
    access_token: String,
    expires_in: i64,
}

#[derive(Deserialize)]
struct McProfileSkin {
    url: String,
    state: Option<String>,
}

#[derive(Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
    skins: Option<Vec<McProfileSkin>>,
}

pub fn build_desktop_authorize_url() -> String {
    format!(
        "{LIVE_AUTHORIZE_URL}?client_id={MINECRAFT_DESKTOP_CLIENT_ID}&response_type=code&scope={}&redirect_uri={}&prompt=select_account",
        urlencoding::encode(LIVE_XBOX_SCOPE),
        urlencoding::encode(LIVE_REDIRECT_URI)
    )
}

/// Opens a native Microsoft OAuth2 popup window (like CurseForge / Modrinth / Prism) — zero Azure Client ID required!
pub async fn login_microsoft_popup(
    app: &AppHandle,
    client: &reqwest::Client,
) -> anyhow::Result<PlayerAccount> {
    // Close any stale login window if already open
    if let Some(existing) = app.get_webview_window("ms-login") {
        let _ = existing.close();
    }

    let auth_url: tauri::Url = build_desktop_authorize_url()
        .parse()
        .map_err(|e| anyhow::anyhow!("Invalid auth URL: {e}"))?;

    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx_shared = Arc::new(Mutex::new(Some(tx)));

    let tx_nav = Arc::clone(&tx_shared);
    let app_for_nav = app.clone();

    let login_win = WebviewWindowBuilder::new(app, "ms-login", WebviewUrl::External(auth_url))
        .title("Sign in with Microsoft — Go Launcher")
        .inner_size(520.0, 680.0)
        .resizable(true)
        .center()
        .focused(true)
        .on_navigation(move |url| {
            let is_desktop_redirect = url.path().eq_ignore_ascii_case("/oauth20_desktop.srf")
                || url.as_str().starts_with(LIVE_REDIRECT_URI);

            if is_desktop_redirect {
                let mut code_opt: Option<String> = None;
                let mut err_opt: Option<String> = None;

                for (k, v) in url.query_pairs() {
                    if k == "code" && !v.is_empty() {
                        code_opt = Some(v.into_owned());
                    } else if (k == "error_description" || k == "error") && err_opt.is_none() {
                        err_opt = Some(v.into_owned());
                    }
                }

                if let Some(sender) = tx_nav.lock().unwrap().take() {
                    if let Some(code) = code_opt {
                        let _ = sender.send(Ok(code));
                    } else {
                        let msg = err_opt.unwrap_or_else(|| "Microsoft sign-in was cancelled.".into());
                        let _ = sender.send(Err(msg));
                    }
                }

                let app_close = app_for_nav.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(w) = app_close.get_webview_window("ms-login") {
                        let _ = w.close();
                    }
                });

                return false;
            }
            true
        })
        .build()
        .map_err(|e| anyhow::anyhow!("Could not open Microsoft sign-in window: {e}"))?;

    // If user closes the popup manually, resolve the channel cleanly
    let tx_close = Arc::clone(&tx_shared);
    login_win.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            if let Some(sender) = tx_close.lock().unwrap().take() {
                let _ = sender.send(Err("Sign-in window closed.".into()));
            }
        }
    });

    let auth_code = match rx.await {
        Ok(Ok(code)) => code,
        Ok(Err(msg)) => anyhow::bail!("{msg}"),
        Err(_) => anyhow::bail!("Sign-in window closed before completing authentication."),
    };

    exchange_live_code_to_minecraft(client, &auth_code).await
}

/// Completes sign-in if the user signed in via external browser and pasted the redirected `oauth20_desktop.srf?code=...` URL (or raw code).
pub async fn login_microsoft_from_redirect_url(
    client: &reqwest::Client,
    url_or_code: &str,
) -> anyhow::Result<PlayerAccount> {
    let trimmed = url_or_code.trim();
    if trimmed.is_empty() {
        anyhow::bail!("Please paste the redirect URL or authorization code.");
    }

    let code = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let parsed: tauri::Url = trimmed
            .parse()
            .map_err(|_| anyhow::anyhow!("Invalid redirect URL"))?;
        let mut found = None;
        for (k, v) in parsed.query_pairs() {
            if k == "code" && !v.is_empty() {
                found = Some(v.into_owned());
                break;
            }
        }
        found.ok_or_else(|| {
            anyhow::anyhow!("No '?code=' parameter found in the pasted URL. Copy the full address bar URL after signing in.")
        })?
    } else {
        trimmed.to_string()
    };

    exchange_live_code_to_minecraft(client, &code).await
}

async fn exchange_live_code_to_minecraft(
    client: &reqwest::Client,
    auth_code: &str,
) -> anyhow::Result<PlayerAccount> {
    let resp = client
        .post(LIVE_TOKEN_URL)
        .form(&[
            ("client_id", MINECRAFT_DESKTOP_CLIENT_ID),
            ("code", auth_code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", LIVE_REDIRECT_URI),
            ("scope", LIVE_XBOX_SCOPE),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to exchange Microsoft authorization code: {body}");
    }

    let ms_token: MsTokenResponse = resp.json().await?;
    exchange_ms_token_to_minecraft(client, ms_token).await
}

/// Refreshes a Microsoft account (supports BOTH 1-click Live Desktop OAuth AND custom Azure Client IDs!).
pub async fn refresh_microsoft_account(
    client: &reqwest::Client,
    custom_client_id: &str,
    existing: &PlayerAccount,
) -> anyhow::Result<PlayerAccount> {
    let Some(ref refresh_tok) = existing.refresh_token else {
        anyhow::bail!("No refresh token stored for {}", existing.username);
    };

    // Try 1-click Live Desktop refresh first (default), fallback to custom Azure Client ID if configured
    let mut token_opt: Option<MsTokenResponse> = None;

    if let Ok(resp) = client
        .post(LIVE_TOKEN_URL)
        .form(&[
            ("client_id", MINECRAFT_DESKTOP_CLIENT_ID),
            ("refresh_token", refresh_tok.as_str()),
            ("grant_type", "refresh_token"),
            ("redirect_uri", LIVE_REDIRECT_URI),
            ("scope", LIVE_XBOX_SCOPE),
        ])
        .send()
        .await
    {
        if resp.status().is_success() {
            token_opt = resp.json().await.ok();
        }
    }

    if token_opt.is_none() && !custom_client_id.trim().is_empty() {
        let resp = client
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("client_id", custom_client_id.trim()),
                ("refresh_token", refresh_tok.as_str()),
                ("grant_type", "refresh_token"),
                ("scope", "XboxLive.signin offline_access"),
            ])
            .send()
            .await?
            .error_for_status()?;
        token_opt = Some(resp.json().await?);
    }

    let ms_token =
        token_opt.ok_or_else(|| anyhow::anyhow!("Session expired — please sign in with Microsoft again."))?;
    let mut refreshed = exchange_ms_token_to_minecraft(client, ms_token).await?;
    refreshed.id = existing.id.clone();
    refreshed.is_active = existing.is_active;
    Ok(refreshed)
}

/// Optional Device Code flow (only if a user configures their own custom Azure Client ID).
pub async fn start_device_code_flow(
    client: &reqwest::Client,
    client_id: &str,
) -> anyhow::Result<MicrosoftDeviceCodeInfo> {
    let cid = client_id.trim();
    if cid.is_empty() {
        anyhow::bail!("Custom Azure Client ID is empty — use the 1-Click 'Sign in with Microsoft' popup button instead!");
    }

    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", cid),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to request Microsoft Device Code: {body}");
    }

    let parsed: DeviceCodeResponse = resp.json().await?;
    Ok(MicrosoftDeviceCodeInfo {
        user_code: parsed.user_code,
        verification_uri: parsed.verification_uri,
        device_code: parsed.device_code,
        interval: parsed.interval.unwrap_or(5),
        expires_in: parsed.expires_in,
    })
}

pub async fn poll_device_code_once(
    client: &reqwest::Client,
    client_id: &str,
    device_code: &str,
) -> anyhow::Result<Option<PlayerAccount>> {
    let resp = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
        .form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id.trim()),
            ("device_code", device_code),
        ])
        .send()
        .await?;

    if !resp.status().is_success() {
        let err_json: serde_json::Value = resp.json().await.unwrap_or_default();
        let err_code = err_json
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        if err_code == "authorization_pending" || err_code == "slow_down" {
            return Ok(None);
        }
        let desc = err_json
            .get("error_description")
            .and_then(|v| v.as_str())
            .unwrap_or(err_code);
        anyhow::bail!("Microsoft sign-in cancelled or expired: {desc}");
    }

    let ms_token: MsTokenResponse = resp.json().await?;
    let account = exchange_ms_token_to_minecraft(client, ms_token).await?;
    Ok(Some(account))
}

async fn exchange_ms_token_to_minecraft(
    client: &reqwest::Client,
    ms_token: MsTokenResponse,
) -> anyhow::Result<PlayerAccount> {
    // 1. Xbox Live Authenticate — try MBI_SSL ticket formats (`t=`, bare, `d=`) so both Live SDK & Azure tokens succeed!
    let ticket_candidates = [
        format!("t={}", ms_token.access_token),
        ms_token.access_token.clone(),
        format!("d={}", ms_token.access_token),
    ];

    let mut xbl_opt: Option<XboxAuthResponse> = None;
    let mut last_xbl_err = String::new();

    for rps_ticket in ticket_candidates {
        let resp = client
            .post("https://user.auth.xboxlive.com/user/authenticate")
            .header("Accept", "application/json")
            .json(&json!({
                "Properties": {
                    "AuthMethod": "RPS",
                    "SiteName": "user.auth.xboxlive.com",
                    "RpsTicket": rps_ticket
                },
                "RelyingParty": "http://auth.xboxlive.com",
                "TokenType": "JWT"
            }))
            .send()
            .await?;

        if resp.status().is_success() {
            xbl_opt = Some(resp.json().await?);
            break;
        } else {
            last_xbl_err = resp.text().await.unwrap_or_default();
        }
    }

    let xbl_resp = xbl_opt.ok_or_else(|| {
        anyhow::anyhow!("Xbox Live authentication failed: {last_xbl_err}")
    })?;

    let uhs = xbl_resp
        .display_claims
        .get("xui")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|obj| obj.get("uhs"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("Xbox User Hash (uhs) missing from response"))?
        .to_string();

    // 2. XSTS Authorize
    let xsts_http = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .json(&json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_resp.token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await?;

    if !xsts_http.status().is_success() {
        let err_val: serde_json::Value = xsts_http.json().await.unwrap_or_default();
        let xerr = err_val.get("XErr").and_then(|v| v.as_u64()).unwrap_or(0);
        match xerr {
            2148916233 => anyhow::bail!(
                "This Microsoft account does not have an Xbox Live profile yet. Please sign into xbox.com once to set up your Gamertag, then try again."
            ),
            2148916238 => anyhow::bail!(
                "Child/Teen Microsoft accounts require adult approval in a Microsoft Family group before signing into third-party launchers."
            ),
            _ => anyhow::bail!("Xbox XSTS authorization failed (XErr: {xerr})"),
        }
    }

    let xsts_resp: XboxAuthResponse = xsts_http.json().await?;

    // 3. Minecraft Services Login
    let mc_login: McLoginResponse = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({
            "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_resp.token)
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    // 4. Fetch Minecraft Profile (UUID + Username + Skin)
    let profile_resp = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_login.access_token)
        .send()
        .await?;

    if !profile_resp.status().is_success() {
        anyhow::bail!(
            "This Microsoft account does not own Minecraft: Java Edition (or if using Xbox Game Pass, open the official Minecraft Launcher once to activate your profile)."
        );
    }

    let mc_profile: McProfileResponse = profile_resp.json().await?;
    let formatted_uuid = format_dashed_uuid(&mc_profile.id);
    let skin_url = mc_profile.skins.and_then(|skins| {
        skins
            .into_iter()
            .find(|s| s.state.as_deref() == Some("ACTIVE"))
            .map(|s| s.url)
    });

    let expires_at = chrono::Utc::now().timestamp() + mc_login.expires_in.min(ms_token.expires_in);

    Ok(PlayerAccount {
        id: uuid::Uuid::new_v4().to_string(),
        username: mc_profile.name,
        uuid: formatted_uuid,
        account_type: "microsoft".to_string(),
        access_token: Some(mc_login.access_token),
        refresh_token: ms_token.refresh_token,
        expires_at: Some(expires_at),
        skin_url,
        is_active: true,
    })
}

fn format_dashed_uuid(raw: &str) -> String {
    let clean: String = raw.chars().filter(|c| *c != '-').collect();
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        raw.to_string()
    }
}
