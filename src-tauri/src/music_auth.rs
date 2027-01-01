use crate::db::Database;
use crate::models::{
    MusicAccountsStatus, MusicPlaylist, MusicProviderAccount, MusicTrack, RemoteLibraryPlaylist,
};
use crate::music::{
    collect_ytm_items_pub, extract_runs_text_pub, extract_ytm_header_thumb_pub,
    extract_ytm_header_title_pub, format_duration_secs, upsert_saved_playlist,
};
use crate::paths::LauncherPaths;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

const DESKTOP_CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn get_music_accounts_status(db: &Database) -> MusicAccountsStatus {
    let ytm_cookie = db.get_raw_setting("ytm_cookie_header").unwrap_or_default();
    let ytm_sapisid = db.get_raw_setting("ytm_sapisid").unwrap_or_default();
    let ytm_connected = !ytm_cookie.trim().is_empty() && !ytm_sapisid.trim().is_empty();

    let sp_token = db.get_raw_setting("spotify_access_token").unwrap_or_default();
    let sp_connected = !sp_token.trim().is_empty();

    MusicAccountsStatus {
        youtube_music: MusicProviderAccount {
            connected: ytm_connected,
            display_name: if ytm_connected {
                db.get_raw_setting("ytm_display_name")
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| Some("YouTube Music Account".to_string()))
            } else {
                None
            },
            handle: if ytm_connected {
                db.get_raw_setting("ytm_handle")
                    .filter(|s| !s.trim().is_empty())
            } else {
                None
            },
            avatar_url: if ytm_connected {
                db.get_raw_setting("ytm_avatar_url")
                    .filter(|s| !s.trim().is_empty())
            } else {
                None
            },
        },
        spotify: MusicProviderAccount {
            connected: sp_connected,
            display_name: if sp_connected {
                db.get_raw_setting("spotify_display_name")
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| Some("Spotify Account".to_string()))
            } else {
                None
            },
            handle: if sp_connected {
                db.get_raw_setting("spotify_user_id")
                    .filter(|s| !s.trim().is_empty())
            } else {
                None
            },
            avatar_url: if sp_connected {
                db.get_raw_setting("spotify_avatar_url")
                    .filter(|s| !s.trim().is_empty())
            } else {
                None
            },
        },
    }
}

/// Computes YouTube Music's `SAPISIDHASH` authorization header from `SAPISID` / `__Secure-3PAPISID`.
pub fn build_sapisid_hash(sapisid: &str, origin: &str, unix_ts: u64) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{unix_ts} {sapisid} {origin}").as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("SAPISIDHASH {unix_ts}_{digest}")
}

/// Builds combined `SAPISIDHASH` + `SAPISID1PHASH` + `SAPISID3PHASH` header from full cookie string.
pub fn build_multi_sapisid_auth(cookie_header: &str, fallback_sapisid: &str, origin: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut cmap: HashMap<&str, &str> = HashMap::new();
    for part in cookie_header.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            cmap.insert(k.trim(), v.trim());
        }
    }

    let mut parts = Vec::new();
    for (cname, scheme) in [
        ("SAPISID", "SAPISIDHASH"),
        ("__Secure-1PAPISID", "SAPISID1PHASH"),
        ("__Secure-3PAPISID", "SAPISID3PHASH"),
    ] {
        if let Some(val) = cmap.get(cname).filter(|s| !s.is_empty()) {
            let mut hasher = Sha1::new();
            hasher.update(format!("{ts} {val} {origin}").as_bytes());
            parts.push(format!("{scheme} {ts}_{}", hex::encode(hasher.finalize())));
        }
    }

    if parts.is_empty() && !fallback_sapisid.is_empty() {
        parts.push(build_sapisid_hash(fallback_sapisid, origin, ts));
    }

    parts.join(" ")
}

pub fn get_ytm_auth_headers(db: &Database) -> Option<(String, String)> {
    let cookie = db
        .get_raw_setting("ytm_cookie_header")
        .filter(|s| !s.trim().is_empty())?;
    let sapisid = db
        .get_raw_setting("ytm_sapisid")
        .filter(|s| !s.trim().is_empty())?;
    let auth = build_multi_sapisid_auth(&cookie, &sapisid, "https://music.youtube.com");
    Some((cookie, auth))
}

pub fn get_spotify_access_token(db: &Database) -> Option<String> {
    db.get_raw_setting("spotify_access_token")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Reads merged live cookies for `music.youtube.com` + `www.youtube.com` from WebView2's cookie store.
fn collect_ytm_cookies_from_window(win: &WebviewWindow) -> Option<(String, String)> {
    let mut map: HashMap<String, String> = HashMap::new();
    for url_str in ["https://music.youtube.com/", "https://www.youtube.com/"] {
        if let Ok(url) = url_str.parse::<tauri::Url>() {
            if let Ok(list) = win.cookies_for_url(url) {
                for c in list {
                    map.insert(c.name().to_string(), c.value().to_string());
                }
            }
        }
    }

    let sapisid = map
        .get("SAPISID")
        .or_else(|| map.get("__Secure-3PAPISID"))
        .or_else(|| map.get("__Secure-1PAPISID"))
        .cloned()
        .filter(|s| !s.is_empty())?;

    let has_sid = map.contains_key("SID")
        || map.contains_key("__Secure-3PSID")
        || map.contains_key("LOGIN_INFO");
    if !has_sid {
        return None;
    }

    let header = map
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    Some((header, sapisid))
}

/// Runs an invisible background WebView2 page on `https://music.youtube.com/` to execute an
/// authenticated same-origin `music.youtube.com/youtubei/v1/browse` call using Chromium's own
/// auto-rotated `PSIDTS`/`SIDCC`/`LOGIN_INFO` cookies! (Zero popup, zero password prompt!)
async fn fetch_ytm_browse_via_hidden_webview(
    app: &AppHandle,
    db: &Database,
    browse_id: &str,
) -> anyhow::Result<Value> {
    let win_label = format!("ytm-bg-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let (tx, rx) = oneshot::channel::<Result<Value, String>>();
    let tx_shared = Arc::new(Mutex::new(Some(tx)));

    let tx_srv = Arc::clone(&tx_shared);
    tokio::spawn(async move {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        while tokio::time::Instant::now() < deadline {
            let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_secs(2), listener.accept()).await
            else {
                if tx_srv.lock().unwrap().is_none() {
                    break;
                }
                continue;
            };

            let mut raw = Vec::new();
            let mut buf = [0u8; 16384];
            let mut content_len: Option<usize> = None;
            let mut header_end: Option<usize> = None;

            loop {
                match tokio::time::timeout(Duration::from_secs(3), socket.read(&mut buf)).await {
                    Ok(Ok(0)) | Err(_) => break,
                    Ok(Ok(n)) => {
                        raw.extend_from_slice(&buf[..n]);
                        if header_end.is_none() {
                            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_end = Some(pos + 4);
                                let hdr_str = String::from_utf8_lossy(&raw[..pos]);
                                if hdr_str.starts_with("OPTIONS ") {
                                    let opt = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n";
                                    let _ = socket.write_all(opt.as_bytes()).await;
                                    header_end = None;
                                    raw.clear();
                                    break;
                                }
                                for line in hdr_str.lines() {
                                    if let Some((k, v)) = line.split_once(':') {
                                        if k.trim().eq_ignore_ascii_case("content-length") {
                                            content_len = v.trim().parse::<usize>().ok();
                                        }
                                    }
                                }
                            }
                        }
                        if let (Some(hend), Some(cl)) = (header_end, content_len) {
                            if raw.len() >= hend + cl {
                                break;
                            }
                        }
                    }
                    Ok(Err(_)) => break,
                }
            }

            if let Some(hend) = header_end {
                let body_bytes = &raw[hend..];
                let ok_resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
                let _ = socket.write_all(ok_resp.as_bytes()).await;

                if let Ok(val) = serde_json::from_slice::<Value>(body_bytes) {
                    if let Some(sender) = tx_srv.lock().unwrap().take() {
                        if let Some(err_str) = val.get("__go_err").and_then(|e| e.as_str()) {
                            let _ = sender.send(Err(err_str.to_string()));
                        } else {
                            let _ = sender.send(Ok(val));
                        }
                    }
                    break;
                }
            }
        }
    });

    let safe_browse_id = browse_id.replace('"', "").replace('\\', "");
    let init_script = format!(
        r#"(function() {{
  if (window.__goYtmBgRan) return;
  window.__goYtmBgRan = true;

  function postBack(obj) {{
    fetch("http://127.0.0.1:{port}/ytm-bg", {{
      method: "POST",
      headers: {{ "Content-Type": "text/plain" }},
      body: JSON.stringify(obj)
    }}).catch(function() {{}});
  }}

  async function sha1Hex(str) {{
    var buf = new TextEncoder().encode(str);
    var hash = await crypto.subtle.digest("SHA-1", buf);
    return Array.from(new Uint8Array(hash)).map(function(b) {{
      return b.toString(16).padStart(2, "0");
    }}).join("");
  }}

  function getCookie(name) {{
    var parts = document.cookie.split(";");
    for (var i = 0; i < parts.length; i++) {{
      var p = parts[i].trim();
      if (p.indexOf(name + "=") === 0) return p.slice(name.length + 1);
    }}
    return "";
  }}

  async function run() {{
    if (location.hostname !== "music.youtube.com") return;
    // Wait briefly for ytcfg to initialize
    for (var i = 0; i < 20; i++) {{
      if (window.ytcfg && typeof window.ytcfg.get === "function") break;
      await new Promise(function(r) {{ setTimeout(r, 200); }});
    }}
    var loggedIn = window.ytcfg && window.ytcfg.get ? window.ytcfg.get("LOGGED_IN") : false;
    var sapisid = getCookie("SAPISID") || getCookie("__Secure-3PAPISID") || getCookie("__Secure-1PAPISID");
    if (!loggedIn && !sapisid) {{
      postBack({{ __go_err: "YouTube Music session expired. Please click Sign in to YouTube Music again." }});
      return;
    }}
    var ts = Math.floor(Date.now() / 1000);
    var origin = "https://music.youtube.com";
    var authParts = [];
    var c0 = getCookie("SAPISID");
    var c1 = getCookie("__Secure-1PAPISID");
    var c3 = getCookie("__Secure-3PAPISID");
    if (c0) authParts.push("SAPISIDHASH " + ts + "_" + await sha1Hex(ts + " " + c0 + " " + origin));
    if (c1) authParts.push("SAPISID1PHASH " + ts + "_" + await sha1Hex(ts + " " + c1 + " " + origin));
    if (c3) authParts.push("SAPISID3PHASH " + ts + "_" + await sha1Hex(ts + " " + c3 + " " + origin));

    var clientVer = (window.ytcfg && window.ytcfg.get && window.ytcfg.get("INNERTUBE_CLIENT_VERSION")) || "1.20250310.01.00";
    var visitor = (window.ytcfg && window.ytcfg.get && window.ytcfg.get("VISITOR_DATA")) || "";
    var headers = {{
      "Content-Type": "application/json",
      "X-Origin": origin,
      "X-Goog-AuthUser": String((window.ytcfg && window.ytcfg.get && window.ytcfg.get("SESSION_INDEX")) || "0")
    }};
    if (authParts.length > 0) headers["Authorization"] = authParts.join(" ");
    if (visitor) headers["X-Goog-Visitor-Id"] = visitor;

    try {{
      var resp = await fetch("/youtubei/v1/browse?prettyPrint=false", {{
        method: "POST",
        credentials: "include",
        headers: headers,
        body: JSON.stringify({{
          browseId: "{safe_browse_id}",
          context: {{
            client: {{
              clientName: "WEB_REMIX",
              clientVersion: clientVer,
              hl: "en",
              gl: "US"
            }}
          }}
        }})
      }});
      var json = await resp.json();
      postBack(json);
    }} catch (e) {{
      postBack({{ __go_err: String(e) }});
    }}
  }}

  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", function() {{ setTimeout(run, 400); }});
  }} else {{
    setTimeout(run, 400);
  }}
}})();"#
    );

    let target_url: tauri::Url = "https://music.youtube.com/".parse().unwrap();
    let bg_win = WebviewWindowBuilder::new(app, &win_label, WebviewUrl::External(target_url))
        .title("GoLauncher Music Sync")
        .user_agent(DESKTOP_CHROME_UA)
        .initialization_script(&init_script)
        .visible(false)
        .inner_size(800.0, 600.0)
        .build()
        .map_err(|e| anyhow::anyhow!("Background YTM sync failed to start: {e}"))?;

    let result = tokio::time::timeout(Duration::from_secs(18), rx).await;

    // Refresh stored cookies while the background window has freshly rotated PSIDTS/SIDCC!
    if let Some((fresh_cookie, fresh_sap)) = collect_ytm_cookies_from_window(&bg_win) {
        let _ = db.set_raw_setting("ytm_cookie_header", &fresh_cookie);
        let _ = db.set_raw_setting("ytm_sapisid", &fresh_sap);
    }

    if let Some(w) = app.get_webview_window(&win_label) {
        let _ = w.close();
    }

    match result {
        Ok(Ok(Ok(val))) => Ok(val),
        Ok(Ok(Err(msg))) => anyhow::bail!("{msg}"),
        _ => anyhow::bail!("Timed out loading YouTube Music library. Try signing in to YouTube Music again."),
    }
}

// =========================================================================
// 1. YouTube Music 1-Click Native Sign-In (Zero API Key / Zero Setup!)
// =========================================================================

pub async fn sign_in_youtube_music(
    app: &AppHandle,
    db: &Database,
    client: &reqwest::Client,
) -> anyhow::Result<MusicAccountsStatus> {
    if let Some(existing) = app.get_webview_window("ytmusic-login") {
        let _ = existing.close();
    }

    let login_url: tauri::Url = "https://accounts.google.com/ServiceLogin?service=youtube&passive=true&continue=https%3A%2F%2Fmusic.youtube.com%2F"
        .parse()
        .map_err(|e| anyhow::anyhow!("Invalid YouTube Music login URL: {e}"))?;

    let closed_flag = Arc::new(Mutex::new(false));
    let on_ytm_flag = Arc::new(Mutex::new(false));

    let on_ytm_nav = Arc::clone(&on_ytm_flag);
    let login_win = WebviewWindowBuilder::new(app, "ytmusic-login", WebviewUrl::External(login_url))
        .title("Sign in to YouTube Music — GoLauncher")
        .user_agent(DESKTOP_CHROME_UA)
        .inner_size(560.0, 720.0)
        .resizable(true)
        .center()
        .focused(true)
        .on_navigation(move |url| {
            let host = url.host_str().unwrap_or_default().to_lowercase();
            if host == "music.youtube.com" {
                *on_ytm_nav.lock().unwrap() = true;
            }
            true
        })
        .build()
        .map_err(|e| anyhow::anyhow!("Could not open YouTube Music sign-in window: {e}"))?;

    let closed_ev = Arc::clone(&closed_flag);
    login_win.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            *closed_ev.lock().unwrap() = true;
        }
    });

    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);

    let captured: Option<(String, String)> = loop {
        if *closed_flag.lock().unwrap() || tokio::time::Instant::now() > deadline {
            break None;
        }

        let arrived_on_ytm = *on_ytm_flag.lock().unwrap()
            || login_win
                .url()
                .ok()
                .and_then(|u| u.host_str().map(|h| h.eq_ignore_ascii_case("music.youtube.com")))
                .unwrap_or(false);

        if arrived_on_ytm {
            if collect_ytm_cookies_from_window(&login_win).is_some() {
                // Wait 1.5s so music.youtube.com finishes setting LOGIN_INFO / SIDCC / PSIDTS cookies!
                tokio::time::sleep(Duration::from_millis(1500)).await;
                if let Some(full) = collect_ytm_cookies_from_window(&login_win) {
                    break Some(full);
                }
            }
        }

        tokio::time::sleep(Duration::from_millis(600)).await;
    };

    if let Some(w) = app.get_webview_window("ytmusic-login") {
        let _ = w.close();
    }

    let Some((cookie_header, sapisid)) = captured else {
        anyhow::bail!("YouTube Music sign-in was cancelled or timed out.");
    };

    let (display_name, handle, avatar_url) =
        fetch_ytm_account_profile(client, &cookie_header, &sapisid)
            .await
            .unwrap_or_else(|| ("YouTube Music User".to_string(), None, None));

    db.set_raw_setting("ytm_cookie_header", &cookie_header)?;
    db.set_raw_setting("ytm_sapisid", &sapisid)?;
    db.set_raw_setting("ytm_display_name", &display_name)?;
    db.set_raw_setting("ytm_handle", handle.as_deref().unwrap_or(""))?;
    db.set_raw_setting("ytm_avatar_url", avatar_url.as_deref().unwrap_or(""))?;

    Ok(get_music_accounts_status(db))
}

pub fn sign_out_youtube_music(db: &Database) -> anyhow::Result<MusicAccountsStatus> {
    for k in [
        "ytm_cookie_header",
        "ytm_sapisid",
        "ytm_display_name",
        "ytm_handle",
        "ytm_avatar_url",
    ] {
        db.set_raw_setting(k, "")?;
    }
    Ok(get_music_accounts_status(db))
}

async fn fetch_ytm_account_profile(
    client: &reqwest::Client,
    cookie_header: &str,
    sapisid: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    let auth = build_multi_sapisid_auth(cookie_header, sapisid, "https://music.youtube.com");

    let resp = client
        .post("https://music.youtube.com/youtubei/v1/account/account_menu?prettyPrint=false")
        .header("User-Agent", DESKTOP_CHROME_UA)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .header("X-Origin", "https://music.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("Cookie", cookie_header)
        .header("Authorization", auth)
        .json(&json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20250310.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;

    let v: Value = resp.json().await.ok()?;
    let header = find_object_by_key(&v, "activeAccountHeaderRenderer")?;
    let name = header
        .get("accountName")
        .map(extract_runs_text_pub)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "YouTube Music User".to_string());
    let handle = header
        .get("channelHandle")
        .or_else(|| header.get("email"))
        .map(extract_runs_text_pub)
        .filter(|s| !s.trim().is_empty());
    let avatar = header
        .pointer("/accountPhoto/thumbnails")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Some((name, handle, avatar))
}

fn ytm_response_is_logged_in(v: &Value) -> bool {
    let raw = v.to_string();
    raw.contains("\"logged_in\",\"value\":\"1\"")
        || raw.contains("\"yt_li\",\"value\":\"1\"")
        || raw.contains("musicTwoRowItemRenderer")
        || raw.contains("musicResponsiveListItemRenderer")
}

/// Lists the signed-in user's YouTube Music library playlists (including Liked Music & Private Playlists).
/// Automatically refreshes expired Google PSIDTS/SIDCC cookies via a hidden WebView2 page if needed!
pub async fn list_youtube_music_library(
    app: &AppHandle,
    db: &Database,
    client: &reqwest::Client,
) -> anyhow::Result<Vec<RemoteLibraryPlaylist>> {
    // 1. Refresh cookies from main WebView2 jar if available
    if let Some(main_win) = app.get_webview_window("main") {
        if let Some((live_cookie, live_sap)) = collect_ytm_cookies_from_window(&main_win) {
            let _ = db.set_raw_setting("ytm_cookie_header", &live_cookie);
            let _ = db.set_raw_setting("ytm_sapisid", &live_sap);
        }
    }

    let Some((cookie, auth)) = get_ytm_auth_headers(db) else {
        anyhow::bail!("Please sign in to YouTube Music first.");
    };

    // 2. Fast path: try direct Rust InnerTube browse
    let mut browse_json: Option<Value> = None;
    if let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
        .header("User-Agent", DESKTOP_CHROME_UA)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .header("X-Origin", "https://music.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("Cookie", &cookie)
        .header("Authorization", &auth)
        .json(&json!({
            "browseId": "FEmusic_liked_playlists",
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20250310.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if ytm_response_is_logged_in(&v) {
                    browse_json = Some(v);
                }
            }
        }
    }

    // 3. Fallback: execute inside hidden live music.youtube.com WebView2 (auto-rotates Google PSIDTS/SIDCC!)
    let v = match browse_json {
        Some(v) => v,
        None => fetch_ytm_browse_via_hidden_webview(app, db, "FEmusic_liked_playlists").await?,
    };

    let mut playlists = vec![RemoteLibraryPlaylist {
        id: "LM".to_string(),
        name: "Liked Music".to_string(),
        source: "youtube".to_string(),
        track_count: None,
        cover_url: Some(
            "https://www.gstatic.com/youtube/media/ytm/images/pbg/liked-music-@576.png".to_string(),
        ),
        source_url: "https://music.youtube.com/playlist?list=LM".to_string(),
        is_liked: true,
    }];
    let mut seen = HashSet::new();
    seen.insert("LM".to_string());

    collect_ytm_library_playlists(&v, &mut playlists, &mut seen);
    Ok(playlists)
}

fn collect_ytm_library_playlists(
    v: &Value,
    out: &mut Vec<RemoteLibraryPlaylist>,
    seen: &mut HashSet<String>,
) {
    match v {
        Value::Object(map) => {
            if let Some(item) = map.get("musicTwoRowItemRenderer") {
                if let Some(pl) = parse_ytm_two_row_playlist(item) {
                    if seen.insert(pl.id.clone()) {
                        out.push(pl);
                    }
                }
            }
            if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                if let Some(pl) = parse_ytm_list_row_playlist(item) {
                    if seen.insert(pl.id.clone()) {
                        out.push(pl);
                    }
                }
            }
            for child in map.values() {
                collect_ytm_library_playlists(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_ytm_library_playlists(child, out, seen);
            }
        }
        _ => {}
    }
}

fn parse_ytm_two_row_playlist(item: &Value) -> Option<RemoteLibraryPlaylist> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .or_else(|| item.pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId"))
        .and_then(|x| x.as_str())?;

    let list_id = browse_id.strip_prefix("VL").unwrap_or(browse_id);
    if list_id.is_empty() || list_id == "SE" || list_id.starts_with("FE") || list_id.starts_with("UC") {
        return None;
    }

    let name = item
        .get("title")
        .map(extract_runs_text_pub)
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }

    let cover_url = item
        .pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    let subtitle = item
        .get("subtitle")
        .map(extract_runs_text_pub)
        .unwrap_or_default();
    let track_count = subtitle
        .split(|c: char| !c.is_ascii_digit())
        .find_map(|tok| tok.parse::<usize>().ok());

    Some(RemoteLibraryPlaylist {
        id: list_id.to_string(),
        name,
        source: "youtube".to_string(),
        track_count,
        cover_url,
        source_url: format!("https://music.youtube.com/playlist?list={list_id}"),
        is_liked: list_id == "LM",
    })
}

fn parse_ytm_list_row_playlist(item: &Value) -> Option<RemoteLibraryPlaylist> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .or_else(|| {
            item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/browseEndpoint/browseId")
        })
        .and_then(|x| x.as_str())?;

    let list_id = browse_id.strip_prefix("VL")?;
    if list_id.is_empty() || list_id == "SE" || list_id.starts_with("FE") {
        return None;
    }
    let name = item
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
        .map(extract_runs_text_pub)
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() {
        return None;
    }
    let cover_url = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Some(RemoteLibraryPlaylist {
        id: list_id.to_string(),
        name,
        source: "youtube".to_string(),
        track_count: None,
        cover_url,
        source_url: format!("https://music.youtube.com/playlist?list={list_id}"),
        is_liked: list_id == "LM",
    })
}

/// Fetches a YouTube Music playlist (including Private & Liked Music `LM`) using the signed-in session,
/// with automatic hidden-WebView2 fallback if Google rotated PSIDTS cookies!
pub async fn fetch_ytm_authenticated_playlist(
    app: Option<&AppHandle>,
    db: &Database,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    list_id: &str,
    name_hint: Option<&str>,
    cover_hint: Option<&str>,
) -> anyhow::Result<MusicPlaylist> {
    if let Some(app_h) = app {
        if let Some(main_win) = app_h.get_webview_window("main") {
            if let Some((live_cookie, live_sap)) = collect_ytm_cookies_from_window(&main_win) {
                let _ = db.set_raw_setting("ytm_cookie_header", &live_cookie);
                let _ = db.set_raw_setting("ytm_sapisid", &live_sap);
            }
        }
    }

    let Some((cookie, auth)) = get_ytm_auth_headers(db) else {
        anyhow::bail!("Please sign in to YouTube Music first.");
    };

    let browse_id = if list_id.starts_with("VL") {
        list_id.to_string()
    } else {
        format!("VL{list_id}")
    };

    let mut browse_json: Option<Value> = None;
    if let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
        .header("User-Agent", DESKTOP_CHROME_UA)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .header("X-Origin", "https://music.youtube.com")
        .header("X-Goog-AuthUser", "0")
        .header("Cookie", &cookie)
        .header("Authorization", &auth)
        .json(&json!({
            "browseId": browse_id,
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20250310.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        }))
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                if ytm_response_is_logged_in(&v) {
                    browse_json = Some(v);
                }
            }
        }
    }

    let v = match browse_json {
        Some(v) => v,
        None => {
            if let Some(app_h) = app {
                fetch_ytm_browse_via_hidden_webview(app_h, db, &browse_id).await?
            } else {
                anyhow::bail!("YouTube Music session expired. Open Account Library to auto-refresh.");
            }
        }
    };

    let mut tracks = Vec::new();
    let mut seen = HashSet::new();
    collect_ytm_items_pub(&v, &mut tracks, &mut seen);

    if tracks.is_empty() {
        anyhow::bail!("No tracks found in this YouTube Music playlist.");
    }

    let title = extract_ytm_header_title_pub(&v)
        .or_else(|| name_hint.map(|s| s.to_string()))
        .unwrap_or_else(|| {
            if list_id == "LM" {
                "Liked Music".to_string()
            } else {
                format!("YouTube Music ({list_id})")
            }
        });

    let cover_url = extract_ytm_header_thumb_pub(&v)
        .or_else(|| cover_hint.map(|s| s.to_string()))
        .or_else(|| tracks.first().and_then(|t| t.thumbnail_url.clone()));

    let clean_id = list_id.trim_start_matches("VL");
    let playlist = MusicPlaylist {
        id: format!("yt_pl_{clean_id}"),
        name: title,
        source: "youtube".to_string(),
        source_url: Some(format!("https://music.youtube.com/playlist?list={clean_id}")),
        author: db
            .get_raw_setting("ytm_display_name")
            .filter(|s| !s.trim().is_empty()),
        cover_url,
        tracks,
        updated_at: chrono::Utc::now().to_rfc3339(),
    };

    upsert_saved_playlist(paths, playlist)
}

// =========================================================================
// 2. Spotify 1-Click Native Sign-In & Auto-Refreshing Session
// =========================================================================

async fn capture_spotify_token_via_webview(
    app: &AppHandle,
    visible: bool,
    timeout_secs: u64,
) -> anyhow::Result<(String, String)> {
    let label = if visible {
        "spotify-login".to_string()
    } else {
        format!("spotify-bg-{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
    };
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.close();
    }

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx_shared = Arc::new(Mutex::new(Some(tx)));

    let tx_srv = Arc::clone(&tx_shared);
    tokio::spawn(async move {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
        while tokio::time::Instant::now() < deadline {
            let accept_res =
                tokio::time::timeout(Duration::from_secs(2), listener.accept()).await;
            let Ok(Ok((mut socket, _))) = accept_res else {
                if tx_srv.lock().unwrap().is_none() {
                    break;
                }
                continue;
            };

            let mut buf = vec![0u8; 32768];
            let Ok(n) = socket.read(&mut buf).await else {
                continue;
            };
            let req = String::from_utf8_lossy(&buf[..n]);

            if req.starts_with("OPTIONS ") {
                let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n";
                let _ = socket.write_all(resp.as_bytes()).await;
                continue;
            }

            if let Some((_, body)) = req.split_once("\r\n\r\n") {
                if let Ok(parsed) = serde_json::from_str::<Value>(body.trim()) {
                    if let Some(token) = parsed
                        .get("accessToken")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| s.len() > 20)
                    {
                        let ok_resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}";
                        let _ = socket.write_all(ok_resp.as_bytes()).await;
                        if let Some(sender) = tx_srv.lock().unwrap().take() {
                            let _ = sender.send(Ok(token.to_string()));
                        }
                        break;
                    }
                }
            }

            let bad_resp = "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
            let _ = socket.write_all(bad_resp.as_bytes()).await;
        }
    });

    let init_script = format!(
        r#"(function() {{
  if (window.__goLauncherSpotifyHook) return;
  window.__goLauncherSpotifyHook = true;
  var sent = false;
  var tested = new Set();

  function verifyAndSend(token) {{
    if (sent || !token || token.length < 25 || tested.has(token)) return;
    tested.add(token);
    origFetch("https://api.spotify.com/v1/me", {{
      headers: {{ "Authorization": "Bearer " + token }}
    }}).then(function(r) {{
      if (!r.ok) return null;
      return r.json();
    }}).then(function(me) {{
      if (me && me.id && !sent) {{
        sent = true;
        origFetch("http://127.0.0.1:{port}/spotify-auth", {{
          method: "POST",
          headers: {{ "Content-Type": "text/plain" }},
          body: JSON.stringify({{ accessToken: token }})
        }}).catch(function() {{}});
      }}
    }}).catch(function() {{}});
  }}

  var origFetch = window.fetch.bind(window);
  window.fetch = function(input, init) {{
    try {{
      var url = typeof input === "string" ? input : (input && input.url ? input.url : "");
      if (url.indexOf("spotify.com") !== -1) {{
        var auth = null;
        if (init && init.headers) {{
          if (typeof init.headers.get === "function") {{
            auth = init.headers.get("authorization") || init.headers.get("Authorization");
          }} else {{
            auth = init.headers["Authorization"] || init.headers["authorization"];
          }}
        }}
        if (!auth && input && input.headers && typeof input.headers.get === "function") {{
          auth = input.headers.get("authorization") || input.headers.get("Authorization");
        }}
        if (auth && auth.indexOf("Bearer ") === 0) {{
          verifyAndSend(auth.slice(7).trim());
        }}
      }}
    }} catch (e) {{}}
    return origFetch(input, init);
  }};

  function tryWebPlayerToken() {{
    if (sent || location.hostname !== "open.spotify.com") return;
    origFetch("https://open.spotify.com/get_access_token?reason=transport&productType=web_player", {{
      credentials: "include"
    }}).then(function(r) {{ return r.ok ? r.json() : null; }})
      .then(function(d) {{
        if (d && d.accessToken && !d.isAnonymous) {{
          verifyAndSend(d.accessToken);
        }}
      }}).catch(function() {{}});
  }}

  setInterval(tryWebPlayerToken, 1500);
}})();"#
    );

    let url_str = if visible {
        "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F"
    } else {
        "https://open.spotify.com/"
    };
    let login_url: tauri::Url = url_str
        .parse()
        .map_err(|e| anyhow::anyhow!("Invalid Spotify URL: {e}"))?;

    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(login_url))
        .title("Sign in to Spotify — GoLauncher")
        .user_agent(DESKTOP_CHROME_UA)
        .initialization_script(&init_script)
        .visible(visible)
        .inner_size(560.0, 740.0);
    if visible {
        builder = builder.resizable(true).center().focused(true);
    }

    let login_win = builder
        .build()
        .map_err(|e| anyhow::anyhow!("Could not open Spotify sign-in window: {e}"))?;

    let tx_close = Arc::clone(&tx_shared);
    login_win.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            if let Some(sender) = tx_close.lock().unwrap().take() {
                let _ = sender.send(Err("Spotify sign-in window closed.".into()));
            }
        }
    });

    let access_token = match tokio::time::timeout(Duration::from_secs(timeout_secs), rx).await {
        Ok(Ok(Ok(token))) => token,
        Ok(Ok(Err(msg))) => {
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.close();
            }
            anyhow::bail!("{msg}");
        }
        _ => {
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.close();
            }
            anyhow::bail!("Spotify sign-in timed out or session expired. Click Sign in to Spotify.");
        }
    };

    let sp_origin: tauri::Url = "https://open.spotify.com/".parse().unwrap();
    let sp_dc = login_win
        .cookies_for_url(sp_origin)
        .ok()
        .and_then(|list| list.into_iter().find(|c| c.name() == "sp_dc"))
        .map(|c| c.value().to_string())
        .unwrap_or_default();

    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.close();
    }

    Ok((access_token, sp_dc))
}

pub async fn sign_in_spotify(
    app: &AppHandle,
    db: &Database,
    client: &reqwest::Client,
) -> anyhow::Result<MusicAccountsStatus> {
    let (access_token, sp_dc) = capture_spotify_token_via_webview(app, true, 300).await?;

    let me_resp = client
        .get("https://api.spotify.com/v1/me")
        .bearer_auth(&access_token)
        .header("User-Agent", DESKTOP_CHROME_UA)
        .timeout(Duration::from_secs(12))
        .send()
        .await?;

    if !me_resp.status().is_success() {
        anyhow::bail!(
            "Failed to verify Spotify profile ({}). Please try signing in again.",
            me_resp.status()
        );
    }

    let me: Value = me_resp.json().await?;
    let display_name = me
        .get("display_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| me.get("id").and_then(|v| v.as_str()))
        .unwrap_or("Spotify User")
        .to_string();
    let user_id = me
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let avatar_url = me
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .unwrap_or_default()
        .to_string();

    db.set_raw_setting("spotify_access_token", &access_token)?;
    db.set_raw_setting("spotify_sp_dc", &sp_dc)?;
    db.set_raw_setting("spotify_display_name", &display_name)?;
    db.set_raw_setting("spotify_user_id", &user_id)?;
    db.set_raw_setting("spotify_avatar_url", &avatar_url)?;

    Ok(get_music_accounts_status(db))
}

async fn ensure_fresh_spotify_token(
    app: Option<&AppHandle>,
    db: &Database,
) -> anyhow::Result<String> {
    if let Some(app_h) = app {
        if let Ok((fresh_tok, fresh_dc)) = capture_spotify_token_via_webview(app_h, false, 15).await
        {
            let _ = db.set_raw_setting("spotify_access_token", &fresh_tok);
            if !fresh_dc.is_empty() {
                let _ = db.set_raw_setting("spotify_sp_dc", &fresh_dc);
            }
            return Ok(fresh_tok);
        }
    }
    anyhow::bail!("Spotify session expired. Click the Refresh button on Spotify to reconnect.")
}

pub fn sign_out_spotify(db: &Database) -> anyhow::Result<MusicAccountsStatus> {
    for k in [
        "spotify_access_token",
        "spotify_sp_dc",
        "spotify_display_name",
        "spotify_user_id",
        "spotify_avatar_url",
    ] {
        db.set_raw_setting(k, "")?;
    }
    Ok(get_music_accounts_status(db))
}

/// Lists the signed-in user's Spotify library playlists (including Private Playlists & Liked Songs).
/// Automatically refreshes expired 1-hour Bearer tokens silently via hidden WebView2!
pub async fn list_spotify_library(
    app: &AppHandle,
    db: &Database,
    client: &reqwest::Client,
) -> anyhow::Result<Vec<RemoteLibraryPlaylist>> {
    let mut token = get_spotify_access_token(db)
        .ok_or_else(|| anyhow::anyhow!("Please sign in to Spotify first."))?;

    let mut resp = client
        .get("https://api.spotify.com/v1/me/playlists?limit=50")
        .bearer_auth(&token)
        .header("User-Agent", DESKTOP_CHROME_UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if resp.status().as_u16() == 401 {
        token = ensure_fresh_spotify_token(Some(app), db).await?;
        resp = client
            .get("https://api.spotify.com/v1/me/playlists?limit=50")
            .bearer_auth(&token)
            .header("User-Agent", DESKTOP_CHROME_UA)
            .timeout(Duration::from_secs(15))
            .send()
            .await?;
    }

    if !resp.status().is_success() {
        anyhow::bail!("Spotify API error ({})", resp.status());
    }

    let v: Value = resp.json().await?;
    let mut out = vec![RemoteLibraryPlaylist {
        id: "liked".to_string(),
        name: "Liked Songs".to_string(),
        source: "spotify".to_string(),
        track_count: None,
        cover_url: Some("https://misc.scdn.co/liked-songs/liked-songs-640.png".to_string()),
        source_url: "https://open.spotify.com/collection/tracks".to_string(),
        is_liked: true,
    }];

    if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
        for item in items {
            let Some(id) = item.get("id").and_then(|x| x.as_str()) else {
                continue;
            };
            let name = item
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("Spotify Playlist")
                .to_string();
            let track_count = item
                .pointer("/tracks/total")
                .and_then(|x| x.as_u64())
                .map(|n| n as usize);
            let cover_url = item
                .get("images")
                .and_then(|x| x.as_array())
                .and_then(|arr| arr.first())
                .and_then(|i| i.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string());

            out.push(RemoteLibraryPlaylist {
                id: id.to_string(),
                name,
                source: "spotify".to_string(),
                track_count,
                cover_url,
                source_url: format!("https://open.spotify.com/playlist/{id}"),
                is_liked: false,
            });
        }
    }

    Ok(out)
}

/// Imports either Spotify "Liked Songs" (`id == "liked"`) or any Private/Public Spotify Playlist!
pub async fn fetch_spotify_authenticated_playlist(
    app: Option<&AppHandle>,
    db: &Database,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    playlist_id: &str,
) -> anyhow::Result<MusicPlaylist> {
    let mut token = get_spotify_access_token(db)
        .ok_or_else(|| anyhow::anyhow!("Please sign in to Spotify first."))?;

    if playlist_id == "liked" {
        let mut tracks = Vec::new();
        let mut next_url = Some("https://api.spotify.com/v1/me/tracks?limit=50".to_string());
        let mut pages = 0;

        while let Some(url) = next_url.take() {
            if pages >= 3 {
                break;
            }
            pages += 1;
            let mut resp = client
                .get(&url)
                .bearer_auth(&token)
                .header("User-Agent", DESKTOP_CHROME_UA)
                .timeout(Duration::from_secs(15))
                .send()
                .await?;
            if resp.status().as_u16() == 401 {
                token = ensure_fresh_spotify_token(app, db).await?;
                resp = client
                    .get(&url)
                    .bearer_auth(&token)
                    .header("User-Agent", DESKTOP_CHROME_UA)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await?;
            }
            if !resp.status().is_success() {
                anyhow::bail!("Spotify Liked Songs error ({})", resp.status());
            }
            let v: Value = resp.json().await?;
            if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                for entry in items {
                    if let Some(tr) = entry.get("track").and_then(parse_spotify_api_track) {
                        tracks.push(tr);
                    }
                }
            }
            next_url = v
                .get("next")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string());
        }

        if tracks.is_empty() {
            anyhow::bail!("No Liked Songs found in your Spotify account.");
        }

        let pl = MusicPlaylist {
            id: "spotify_liked_songs".to_string(),
            name: "Spotify Liked Songs".to_string(),
            source: "spotify".to_string(),
            source_url: Some("https://open.spotify.com/collection/tracks".to_string()),
            author: db
                .get_raw_setting("spotify_display_name")
                .filter(|s| !s.trim().is_empty()),
            cover_url: Some("https://misc.scdn.co/liked-songs/liked-songs-640.png".to_string()),
            tracks,
            updated_at: chrono::Utc::now().to_rfc3339(),
        };
        return upsert_saved_playlist(paths, pl);
    }

    let mut meta_resp = client
        .get(format!("https://api.spotify.com/v1/playlists/{playlist_id}"))
        .bearer_auth(&token)
        .header("User-Agent", DESKTOP_CHROME_UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;

    if meta_resp.status().as_u16() == 401 {
        token = ensure_fresh_spotify_token(app, db).await?;
        meta_resp = client
            .get(format!("https://api.spotify.com/v1/playlists/{playlist_id}"))
            .bearer_auth(&token)
            .header("User-Agent", DESKTOP_CHROME_UA)
            .timeout(Duration::from_secs(15))
            .send()
            .await?;
    }
    if !meta_resp.status().is_success() {
        anyhow::bail!("Spotify playlist error ({})", meta_resp.status());
    }

    let meta: Value = meta_resp.json().await?;
    let name = meta
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("Spotify Playlist")
        .to_string();
    let author = meta
        .pointer("/owner/display_name")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let cover_url = meta
        .get("images")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.first())
        .and_then(|i| i.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    let mut tracks = Vec::new();
    if let Some(items) = meta.pointer("/tracks/items").and_then(|x| x.as_array()) {
        for entry in items {
            if let Some(tr) = entry.get("track").and_then(parse_spotify_api_track) {
                tracks.push(tr);
            }
        }
    }

    if let Some(next_url) = meta.pointer("/tracks/next").and_then(|x| x.as_str()) {
        if let Ok(r2) = client
            .get(next_url)
            .bearer_auth(&token)
            .header("User-Agent", DESKTOP_CHROME_UA)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            if let Ok(v2) = r2.json::<Value>().await {
                if let Some(items) = v2.get("items").and_then(|x| x.as_array()) {
                    for entry in items {
                        if let Some(tr) = entry.get("track").and_then(parse_spotify_api_track) {
                            tracks.push(tr);
                        }
                    }
                }
            }
        }
    }

    if tracks.is_empty() {
        anyhow::bail!("No tracks found in this Spotify playlist.");
    }

    let pl = MusicPlaylist {
        id: format!("spotify_playlist_{playlist_id}"),
        name,
        source: "spotify".to_string(),
        source_url: Some(format!("https://open.spotify.com/playlist/{playlist_id}")),
        author,
        cover_url,
        tracks,
        updated_at: chrono::Utc::now().to_rfc3339(),
    };
    upsert_saved_playlist(paths, pl)
}

fn parse_spotify_api_track(track: &Value) -> Option<MusicTrack> {
    let id = track.get("id").and_then(|x| x.as_str())?;
    let title = track.get("name").and_then(|x| x.as_str())?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = track
        .get("artists")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "Spotify".to_string());
    let dur_ms = track.get("duration_ms").and_then(|x| x.as_u64()).unwrap_or(0);
    let dur_sec = dur_ms / 1000;
    let thumbnail_url = track
        .pointer("/album/images")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Some(MusicTrack {
        id: format!("sp_{id}"),
        title,
        artist,
        duration_text: format_duration_secs(dur_sec),
        duration_seconds: dur_sec,
        thumbnail_url,
        source: "spotify".to_string(),
        youtube_id: None,
        source_url: format!("https://open.spotify.com/track/{id}"),
    })
}

fn find_object_by_key<'a>(v: &'a Value, target_key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(target_key) {
                return Some(found);
            }
            for child in map.values() {
                if let Some(found) = find_object_by_key(child, target_key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => {
            for child in arr {
                if let Some(found) = find_object_by_key(child, target_key) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sapisidhash_format() {
        let h = build_sapisid_hash("abc123/xyz", "https://music.youtube.com", 1700000000);
        assert!(h.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(h.len(), "SAPISIDHASH 1700000000_".len() + 40);
    }
}
