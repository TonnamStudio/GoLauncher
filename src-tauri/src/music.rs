use crate::db::Database;
use crate::models::{MusicPlaylist, MusicStreamResult, MusicTrack};
use crate::music_auth::{
    fetch_spotify_authenticated_playlist, fetch_ytm_authenticated_playlist,
    get_spotify_access_token, get_ytm_auth_headers,
};
use crate::paths::LauncherPaths;
use futures_util::StreamExt;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const ANDROID_VR_165_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const ANDROID_VR_160_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

#[derive(Debug, Clone)]
struct CachedAudioStream {
    url: String,
    user_agent: String,
    mime_type: String,
    content_length: u64,
    title: String,
    artist: String,
    duration_seconds: u64,
    thumbnail_url: Option<String>,
    fetched_at: Instant,
}

/// Lightweight localhost HTTP proxy for streaming YouTube / YouTube Music audio directly to
/// Tauri WebView2's `<audio>` element with full HTTP Range seeking, zero CORS issues, and zero ads.
pub struct MusicAudioProxy {
    port: Mutex<Option<u16>>,
    cache: Arc<Mutex<HashMap<String, CachedAudioStream>>>,
}

impl MusicAudioProxy {
    pub fn new() -> Self {
        Self {
            port: Mutex::new(None),
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn ensure_started(&self, client: reqwest::Client) -> anyhow::Result<u16> {
        if let Some(p) = *self.port.lock().unwrap() {
            return Ok(p);
        }

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        {
            let mut guard = self.port.lock().unwrap();
            if let Some(existing) = *guard {
                return Ok(existing);
            }
            *guard = Some(port);
        }

        let cache = Arc::clone(&self.cache);
        tokio::spawn(async move {
            loop {
                let Ok((socket, _)) = listener.accept().await else {
                    continue;
                };
                let client_c = client.clone();
                let cache_c = Arc::clone(&cache);
                tokio::spawn(async move {
                    let _ = handle_proxy_connection(socket, client_c, cache_c).await;
                });
            }
        });

        Ok(port)
    }

    async fn get_or_resolve_audio(
        &self,
        client: &reqwest::Client,
        video_id: &str,
    ) -> anyhow::Result<CachedAudioStream> {
        get_or_resolve_audio_inner(client, &self.cache, video_id).await
    }
}

async fn get_or_resolve_audio_inner(
    client: &reqwest::Client,
    cache: &Arc<Mutex<HashMap<String, CachedAudioStream>>>,
    video_id: &str,
) -> anyhow::Result<CachedAudioStream> {
    if let Some(entry) = cache.lock().unwrap().get(video_id).cloned() {
        if entry.fetched_at.elapsed() < Duration::from_secs(25 * 60) {
            return Ok(entry);
        }
    }
    let fresh = fetch_youtube_audio_stream(client, video_id).await?;
    cache
        .lock()
        .unwrap()
        .insert(video_id.to_string(), fresh.clone());
    Ok(fresh)
}

async fn handle_proxy_connection(
    mut socket: tokio::net::TcpStream,
    client: reqwest::Client,
    cache: Arc<Mutex<HashMap<String, CachedAudioStream>>>,
) -> anyhow::Result<()> {
    let (reader, mut writer) = socket.split();
    let mut buf_reader = BufReader::new(reader);

    let mut request_line = String::new();
    if buf_reader.read_line(&mut request_line).await? == 0 {
        return Ok(());
    }

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = buf_reader.read_line(&mut line).await?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("range") {
                range_header = Some(v.trim().to_string());
            }
        }
    }

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let path = parts[1];

    if method.eq_ignore_ascii_case("OPTIONS") {
        let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\nAccess-Control-Allow-Headers: Range\r\nConnection: close\r\n\r\n";
        let _ = writer.write_all(resp.as_bytes()).await;
        return Ok(());
    }

    let video_id = path
        .split_once("v=")
        .map(|(_, rest)| rest.split('&').next().unwrap_or_default().trim().to_string())
        .unwrap_or_default();

    if video_id.is_empty()
        || !video_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        let resp = "HTTP/1.1 400 Bad Request\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = writer.write_all(resp.as_bytes()).await;
        return Ok(());
    }

    let stream_info = match get_or_resolve_audio_inner(&client, &cache, &video_id).await {
        Ok(s) => s,
        Err(e) => {
            let body = format!("Audio stream unavailable: {e}");
            let resp = format!(
                "HTTP/1.1 502 Bad Gateway\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = writer.write_all(resp.as_bytes()).await;
            return Ok(());
        }
    };

    // Parse client's requested byte range (`Range: bytes=start-[end]`).
    // YouTube's `googlevideo.com` rejects open-ended `Range: bytes=0-` with 403 Forbidden,
    // while Chromium's `<audio>` expects the full requested span (`0..total-1`) on one HTTP response.
    // Solution: answer Chromium with the full requested span, and internally stream 512 KB bounded
    // chunks from `googlevideo.com` seamlessly until EOF (or until Chromium closes the socket to seek)!
    let (is_range_req, client_start, client_req_end) = parse_client_range(range_header.as_deref());

    let first_end = compute_upstream_chunk_end(
        client_start,
        client_req_end,
        stream_info.content_length,
    );
    let first_range = format!("bytes={client_start}-{first_end}");

    let mut active_stream = stream_info;
    let first_upstream = match client
        .get(&active_stream.url)
        .header("User-Agent", active_stream.user_agent.as_str())
        .header("Range", first_range.as_str())
        .send()
        .await
    {
        Ok(r) if r.status().is_success() || r.status().as_u16() == 206 => r,
        _ => {
            cache.lock().unwrap().remove(&video_id);
            active_stream = get_or_resolve_audio_inner(&client, &cache, &video_id).await?;
            let retry_end = compute_upstream_chunk_end(
                client_start,
                client_req_end,
                active_stream.content_length,
            );
            let retry_range = format!("bytes={client_start}-{retry_end}");
            let r = client
                .get(&active_stream.url)
                .header("User-Agent", active_stream.user_agent.as_str())
                .header("Range", retry_range.as_str())
                .send()
                .await?;
            if !r.status().is_success() && r.status().as_u16() != 206 {
                let err_resp = format!(
                    "HTTP/1.1 502 Bad Gateway\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = writer.write_all(err_resp.as_bytes()).await;
                return Ok(());
            }
            r
        }
    };

    let content_type = first_upstream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .filter(|ct| ct.starts_with("audio/"))
        .unwrap_or(&active_stream.mime_type)
        .to_string();

    // Extract exact total length from upstream `Content-Range: bytes start-end/TOTAL` (most reliable!)
    let total_len = first_upstream
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_total_from_content_range)
        .unwrap_or(active_stream.content_length);

    if total_len == 0 {
        let err_resp = "HTTP/1.1 502 Bad Gateway\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = writer.write_all(err_resp.as_bytes()).await;
        return Ok(());
    }

    if client_start >= total_len {
        let resp = format!(
            "HTTP/1.1 416 Range Not Satisfiable\r\nAccess-Control-Allow-Origin: *\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = writer.write_all(resp.as_bytes()).await;
        return Ok(());
    }

    let final_end = client_req_end
        .map(|e| e.min(total_len - 1))
        .unwrap_or(total_len - 1)
        .max(client_start);
    let response_len = final_end - client_start + 1;

    let header_buf = if is_range_req {
        format!(
            "HTTP/1.1 206 Partial Content\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Accept-Ranges: bytes\r\n\
             Content-Type: {content_type}\r\n\
             Content-Range: bytes {client_start}-{final_end}/{total_len}\r\n\
             Content-Length: {response_len}\r\n\
             Cache-Control: no-store\r\n\
             Connection: close\r\n\r\n"
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Accept-Ranges: bytes\r\n\
             Content-Type: {content_type}\r\n\
             Content-Length: {response_len}\r\n\
             Cache-Control: no-store\r\n\
             Connection: close\r\n\r\n"
        )
    };

    writer.write_all(header_buf.as_bytes()).await?;
    if method.eq_ignore_ascii_case("HEAD") {
        let _ = writer.flush().await;
        return Ok(());
    }

    // Stream chunk #1 bytes into the socket
    let mut bytes_sent: u64 = 0;
    {
        let mut body_stream = first_upstream.bytes_stream();
        while let Some(chunk_res) = body_stream.next().await {
            match chunk_res {
                Ok(bytes) => {
                    let remaining = (response_len - bytes_sent) as usize;
                    if remaining == 0 {
                        break;
                    }
                    let slice = if bytes.len() > remaining {
                        &bytes[..remaining]
                    } else {
                        &bytes[..]
                    };
                    if writer.write_all(slice).await.is_err() {
                        return Ok(()); // Client closed socket (e.g. seek/pause)
                    }
                    bytes_sent += slice.len() as u64;
                }
                Err(_) => return Ok(()),
            }
        }
    }

    // Continuously stream remaining 512 KB bounded chunks inside the SAME HTTP response until `final_end`
    while bytes_sent < response_len {
        let next_start = client_start + bytes_sent;
        let next_end = (next_start + PROXY_CHUNK_BYTES - 1).min(final_end);
        let next_range = format!("bytes={next_start}-{next_end}");

        let chunk_resp = match client
            .get(&active_stream.url)
            .header("User-Agent", active_stream.user_agent.as_str())
            .header("Range", next_range.as_str())
            .send()
            .await
        {
            Ok(r) if r.status().is_success() || r.status().as_u16() == 206 => r,
            _ => {
                // Transparently refresh googlevideo URL if it expired mid-song!
                cache.lock().unwrap().remove(&video_id);
                let Ok(fresh) = get_or_resolve_audio_inner(&client, &cache, &video_id).await else {
                    break;
                };
                active_stream = fresh;
                let Ok(r) = client
                    .get(&active_stream.url)
                    .header("User-Agent", active_stream.user_agent.as_str())
                    .header("Range", next_range.as_str())
                    .send()
                    .await
                else {
                    break;
                };
                if !r.status().is_success() && r.status().as_u16() != 206 {
                    break;
                }
                r
            }
        };

        let mut chunk_bytes_read: u64 = 0;
        let mut body_stream = chunk_resp.bytes_stream();
        while let Some(chunk_res) = body_stream.next().await {
            match chunk_res {
                Ok(bytes) => {
                    let remaining = (response_len - bytes_sent) as usize;
                    if remaining == 0 {
                        break;
                    }
                    let slice = if bytes.len() > remaining {
                        &bytes[..remaining]
                    } else {
                        &bytes[..]
                    };
                    if writer.write_all(slice).await.is_err() {
                        return Ok(());
                    }
                    bytes_sent += slice.len() as u64;
                    chunk_bytes_read += slice.len() as u64;
                }
                Err(_) => return Ok(()),
            }
        }
        if chunk_bytes_read == 0 {
            break;
        }
    }

    let _ = writer.flush().await;
    Ok(())
}

const PROXY_CHUNK_BYTES: u64 = 512 * 1024;

pub fn parse_client_range(range_header: Option<&str>) -> (bool, u64, Option<u64>) {
    if let Some(raw) = range_header {
        if let Some(spec) = raw.trim().strip_prefix("bytes=") {
            let first = spec.split(',').next().unwrap_or("").trim();
            if let Some((start_s, end_s)) = first.split_once('-') {
                let start = start_s.trim().parse::<u64>().unwrap_or(0);
                let end = end_s.trim().parse::<u64>().ok();
                return (true, start, end);
            }
        }
    }
    (false, 0, None)
}

pub fn compute_upstream_chunk_end(start: u64, client_end: Option<u64>, content_length: u64) -> u64 {
    let max_end = if content_length > 0 {
        content_length - 1
    } else {
        u64::MAX
    };
    let capped = start.saturating_add(PROXY_CHUNK_BYTES - 1).min(max_end);
    match client_end {
        Some(ce) => ce.min(capped).max(start),
        None => capped,
    }
}

pub fn parse_total_from_content_range(header: &str) -> Option<u64> {
    header.rsplit_once('/')?.1.trim().parse::<u64>().ok()
}

async fn fetch_youtube_audio_stream(
    client: &reqwest::Client,
    video_id: &str,
) -> anyhow::Result<CachedAudioStream> {
    // Only use clients verified to stream full songs WITHOUT YouTube's 1 MB PO-Token cutoff.
    // (Note: IOS 20.x without a PO token hard-blocks with 403 after 1 MB -> causes MEDIA_ERR_NETWORK;
    // when ANDROID_VR returns LOGIN_REQUIRED, resolve_track_stream seamlessly switches to Official YouTube IFrame!)
    let clients = [
        (
            ANDROID_VR_160_UA,
            json!({
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
                "context": {
                    "client": {
                        "clientName": "ANDROID_VR",
                        "clientVersion": "1.60.19",
                        "androidSdkVersion": 32,
                        "hl": "en",
                        "gl": "US"
                    }
                }
            }),
        ),
        (
            ANDROID_VR_165_UA,
            json!({
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true,
                "context": {
                    "client": {
                        "clientName": "ANDROID_VR",
                        "clientVersion": "1.65.10",
                        "deviceMake": "Oculus",
                        "deviceModel": "Quest 3",
                        "androidSdkVersion": 32,
                        "hl": "en",
                        "gl": "US"
                    }
                }
            }),
        ),
    ];

    let mut last_err = "No playable audio format found".to_string();

    for (ua, payload) in clients {
        let resp = client
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", ua)
            .json(&payload)
            .timeout(Duration::from_secs(12))
            .send()
            .await;

        let Ok(r) = resp else {
            continue;
        };
        if !r.status().is_success() {
            last_err = format!("HTTP {}", r.status());
            continue;
        }
        let Ok(v) = r.json::<Value>().await else {
            continue;
        };

        let status = v
            .pointer("/playabilityStatus/status")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if status != "OK" {
            let reason = v
                .pointer("/playabilityStatus/reason")
                .and_then(|x| x.as_str())
                .unwrap_or("Unavailable");
            if !status.is_empty() {
                last_err = format!("{status}: {reason}");
            }
            continue;
        }

        let title = v
            .pointer("/videoDetails/title")
            .and_then(|x| x.as_str())
            .unwrap_or("Unknown Track")
            .to_string();
        let artist = v
            .pointer("/videoDetails/author")
            .and_then(|x| x.as_str())
            .unwrap_or("Unknown Artist")
            .trim_end_matches(" - Topic")
            .to_string();
        let duration_seconds = v
            .pointer("/videoDetails/lengthSeconds")
            .and_then(|x| x.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let thumbnail_url = v
            .pointer("/videoDetails/thumbnail/thumbnails")
            .and_then(|x| x.as_array())
            .and_then(|arr| arr.last())
            .and_then(|t| t.get("url"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string())
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));

        let Some(formats) = v
            .pointer("/streamingData/adaptiveFormats")
            .and_then(|x| x.as_array())
        else {
            continue;
        };

        // Pick highest-quality audio stream (Edge WebView2 natively plays both audio/webm Opus and audio/mp4 AAC!)
        let mut candidates: Vec<(i32, u64, String, String, u64)> = Vec::new();
        for f in formats {
            let Some(url) = f.get("url").and_then(|x| x.as_str()) else {
                continue;
            };
            let mime = f
                .get("mimeType")
                .and_then(|x| x.as_str())
                .unwrap_or_default();
            if !mime.starts_with("audio/") {
                continue;
            }
            let bitrate = f.get("bitrate").and_then(|x| x.as_u64()).unwrap_or(0);
            let clen = f
                .get("contentLength")
                .and_then(|x| x.as_str())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let tier = if bitrate >= 96_000 { 2 } else { 1 };
            let clean_mime = mime.split(';').next().unwrap_or("audio/mp4").to_string();
            candidates.push((tier, bitrate, url.to_string(), clean_mime, clen));
        }

        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        if let Some((_, _, url, mime_type, content_length)) = candidates.into_iter().next() {
            return Ok(CachedAudioStream {
                url,
                user_agent: ua.to_string(),
                mime_type,
                content_length,
                title,
                artist,
                duration_seconds,
                thumbnail_url,
                fetched_at: Instant::now(),
            });
        }
    }

    anyhow::bail!("Could not resolve playable audio stream for '{video_id}': {last_err}")
}

fn playlists_file_path(paths: &LauncherPaths) -> PathBuf {
    paths.root.join("music_playlists.json")
}

pub fn load_music_playlists(paths: &LauncherPaths) -> Vec<MusicPlaylist> {
    let p = playlists_file_path(paths);
    fs::read_to_string(&p)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<MusicPlaylist>>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_music_playlists(
    paths: &LauncherPaths,
    playlists: &[MusicPlaylist],
) -> anyhow::Result<()> {
    let p = playlists_file_path(paths);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&p, serde_json::to_string_pretty(playlists)?)?;
    Ok(())
}

pub fn create_custom_playlist(
    paths: &LauncherPaths,
    name: &str,
) -> anyhow::Result<Vec<MusicPlaylist>> {
    let clean = name.trim();
    if clean.is_empty() {
        anyhow::bail!("Playlist name cannot be empty");
    }
    let mut playlists = load_music_playlists(paths);
    playlists.insert(
        0,
        MusicPlaylist {
            id: uuid::Uuid::new_v4().to_string(),
            name: clean.to_string(),
            source: "custom".to_string(),
            source_url: None,
            author: Some("GoLauncher".to_string()),
            cover_url: None,
            tracks: vec![],
            updated_at: chrono::Utc::now().to_rfc3339(),
        },
    );
    save_music_playlists(paths, &playlists)?;
    Ok(playlists)
}

pub fn delete_music_playlist(
    paths: &LauncherPaths,
    playlist_id: &str,
) -> anyhow::Result<Vec<MusicPlaylist>> {
    let mut playlists = load_music_playlists(paths);
    playlists.retain(|p| p.id != playlist_id);
    save_music_playlists(paths, &playlists)?;
    Ok(playlists)
}

pub fn add_track_to_playlist(
    paths: &LauncherPaths,
    playlist_id: &str,
    track: MusicTrack,
) -> anyhow::Result<Vec<MusicPlaylist>> {
    let mut playlists = load_music_playlists(paths);
    let Some(pl) = playlists.iter_mut().find(|p| p.id == playlist_id) else {
        anyhow::bail!("Playlist not found");
    };
    if !pl.tracks.iter().any(|t| t.id == track.id) {
        if pl.cover_url.is_none() {
            pl.cover_url = track.thumbnail_url.clone();
        }
        pl.tracks.push(track);
        pl.updated_at = chrono::Utc::now().to_rfc3339();
    }
    save_music_playlists(paths, &playlists)?;
    Ok(playlists)
}

pub fn remove_track_from_playlist(
    paths: &LauncherPaths,
    playlist_id: &str,
    track_id: &str,
) -> anyhow::Result<Vec<MusicPlaylist>> {
    let mut playlists = load_music_playlists(paths);
    if let Some(pl) = playlists.iter_mut().find(|p| p.id == playlist_id) {
        pl.tracks.retain(|t| t.id != track_id);
        pl.updated_at = chrono::Utc::now().to_rfc3339();
    }
    save_music_playlists(paths, &playlists)?;
    Ok(playlists)
}

/// Resolves a track to a localhost proxy audio stream URL (and auto-matches Spotify tracks to YouTube Music!).
pub async fn resolve_track_stream(
    client: &reqwest::Client,
    proxy: &MusicAudioProxy,
    paths: &LauncherPaths,
    track: &MusicTrack,
    playlist_id: Option<&str>,
) -> anyhow::Result<MusicStreamResult> {
    let port = proxy.ensure_started(client.clone()).await?;

    let video_id = if let Some(yt_id) = track.youtube_id.as_deref().filter(|s| !s.is_empty()) {
        yt_id.to_string()
    } else {
        let query = if track.artist.trim().is_empty() {
            track.title.clone()
        } else {
            format!("{} {}", track.title, track.artist)
        };
        let matches = search_music_tracks(client, &query).await?;
        let matched = matches
            .into_iter()
            .find_map(|m| m.youtube_id)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Could not find a playable YouTube Music match for '{} - {}'",
                    track.title,
                    track.artist
                )
            })?;

        // Cache resolved YouTube ID back onto the saved playlist track so future plays are instant!
        if let Some(pl_id) = playlist_id {
            let mut playlists = load_music_playlists(paths);
            if let Some(pl) = playlists.iter_mut().find(|p| p.id == pl_id) {
                if let Some(saved) = pl.tracks.iter_mut().find(|t| t.id == track.id) {
                    saved.youtube_id = Some(matched.clone());
                    let _ = save_music_playlists(paths, &playlists);
                }
            }
        }
        matched
    };

    match proxy.get_or_resolve_audio(client, &video_id).await {
        Ok(info) => Ok(MusicStreamResult {
            youtube_id: video_id.clone(),
            playback_mode: "audio".to_string(),
            stream_url: format!("http://127.0.0.1:{port}/stream?v={video_id}"),
            mime_type: info.mime_type,
            title: if track.title.is_empty() {
                info.title
            } else {
                track.title.clone()
            },
            artist: if track.artist.is_empty() {
                info.artist
            } else {
                track.artist.clone()
            },
            duration_seconds: if track.duration_seconds > 0 {
                track.duration_seconds
            } else {
                info.duration_seconds
            },
            thumbnail_url: track.thumbnail_url.clone().or(info.thumbnail_url),
            fallback_embed_url: format!("https://www.youtube.com/embed/{video_id}?autoplay=1"),
        }),
        Err(_) => {
            // Seamless full-length fallback via Official YouTube IFrame Player API (zero 1MB cutoff, bypasses ANDROID_VR LOGIN_REQUIRED!)
            Ok(MusicStreamResult {
                youtube_id: video_id.clone(),
                playback_mode: "embed".to_string(),
                stream_url: String::new(),
                mime_type: "text/html".to_string(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                duration_seconds: track.duration_seconds,
                thumbnail_url: track
                    .thumbnail_url
                    .clone()
                    .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))),
                fallback_embed_url: format!("https://www.youtube.com/embed/{video_id}?autoplay=1"),
            })
        }
    }
}

/// Upserts a playlist into `music_playlists.json` (preserving cached `youtube_id` mappings on refresh!).
pub fn upsert_saved_playlist(
    paths: &LauncherPaths,
    mut imported: MusicPlaylist,
) -> anyhow::Result<MusicPlaylist> {
    let mut playlists = load_music_playlists(paths);
    if let Some(existing) = playlists.iter_mut().find(|p| {
        p.id == imported.id
            || (p.source_url.is_some() && p.source_url == imported.source_url)
    }) {
        // Preserve already-resolved YouTube IDs for Spotify tracks so playback stays instant
        let old_yt_map: HashMap<String, String> = existing
            .tracks
            .iter()
            .filter_map(|t| t.youtube_id.as_ref().map(|y| (t.id.clone(), y.clone())))
            .collect();
        for tr in &mut imported.tracks {
            if tr.youtube_id.is_none() {
                if let Some(cached_yt) = old_yt_map.get(&tr.id) {
                    tr.youtube_id = Some(cached_yt.clone());
                }
            }
        }
        existing.name = imported.name.clone();
        existing.author = imported.author.clone();
        existing.cover_url = imported.cover_url.clone();
        existing.tracks = imported.tracks.clone();
        existing.updated_at = imported.updated_at.clone();
        let updated = existing.clone();
        save_music_playlists(paths, &playlists)?;
        return Ok(updated);
    }

    playlists.insert(0, imported.clone());
    save_music_playlists(paths, &playlists)?;
    Ok(imported)
}

/// Imports a playlist, album, or single track from YouTube Music, YouTube, or Spotify URL!
/// Automatically uses signed-in Spotify or YouTube Music sessions to access Private playlists too.
pub async fn import_music_url(
    app: Option<&tauri::AppHandle>,
    db: &Database,
    client: &reqwest::Client,
    paths: &LauncherPaths,
    raw_url: &str,
) -> anyhow::Result<MusicPlaylist> {
    let url = raw_url.trim();
    if url.is_empty() {
        anyhow::bail!("Please paste a YouTube Music, YouTube, or Spotify link");
    }

    if url.contains("open.spotify.com/collection/tracks") {
        return fetch_spotify_authenticated_playlist(app, db, client, paths, "liked").await;
    }

    let imported = match detect_music_url(url) {
        Some(ParsedMusicUrl::Spotify { kind, id }) => {
            if kind == "playlist" && get_spotify_access_token(db).is_some() {
                if let Ok(pl) =
                    fetch_spotify_authenticated_playlist(app, db, client, paths, &id).await
                {
                    return Ok(pl);
                }
            }
            fetch_spotify_embed(client, &kind, &id, url).await?
        }
        Some(ParsedMusicUrl::YouTubePlaylist { list_id }) => {
            if get_ytm_auth_headers(db).is_some() {
                if let Ok(pl) = fetch_ytm_authenticated_playlist(
                    app,
                    db,
                    client,
                    paths,
                    &list_id,
                    None,
                    None,
                )
                .await
                {
                    return Ok(pl);
                }
            }
            fetch_youtube_playlist(client, &list_id, url).await?
        }
        Some(ParsedMusicUrl::YouTubeVideo { video_id }) => {
            fetch_youtube_single_track_playlist(client, &video_id, url).await?
        }
        None => {
            anyhow::bail!(
                "Unsupported link. Paste a YouTube Music playlist/song URL or a Spotify playlist/album/track URL."
            );
        }
    };

    upsert_saved_playlist(paths, imported)
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParsedMusicUrl {
    Spotify { kind: String, id: String },
    YouTubePlaylist { list_id: String },
    YouTubeVideo { video_id: String },
}

pub fn detect_music_url(url: &str) -> Option<ParsedMusicUrl> {
    let clean = url.trim();
    // Spotify: https://open.spotify.com/playlist/<id> or /intl-th/playlist/<id> or spotify:playlist:<id>
    if let Ok(re) = Regex::new(
        r"(?i)(?:open\.spotify\.com/(?:embed/|intl-[a-z]{2}/)?|spotify:)(playlist|album|track)[/:]([a-zA-Z0-9]+)",
    ) {
        if let Some(caps) = re.captures(clean) {
            return Some(ParsedMusicUrl::Spotify {
                kind: caps[1].to_lowercase(),
                id: caps[2].to_string(),
            });
        }
    }

    // YouTube / YouTube Music playlist: ?list=... or &list=...
    if (clean.contains("youtube.com") || clean.contains("youtu.be")) && clean.contains("list=") {
        if let Ok(re) = Regex::new(r"[?&]list=([a-zA-Z0-9_\-]+)") {
            if let Some(caps) = re.captures(clean) {
                return Some(ParsedMusicUrl::YouTubePlaylist {
                    list_id: caps[1].to_string(),
                });
            }
        }
    }

    // Single YouTube / YouTube Music video
    if let Ok(re) = Regex::new(
        r"(?i)(?:youtu\.be/|youtube\.com/(?:watch\?.*v=|shorts/|embed/))([a-zA-Z0-9_\-]{11})",
    ) {
        if let Some(caps) = re.captures(clean) {
            return Some(ParsedMusicUrl::YouTubeVideo {
                video_id: caps[1].to_string(),
            });
        }
    }

    None
}

async fn fetch_spotify_embed(
    client: &reqwest::Client,
    kind: &str,
    id: &str,
    original_url: &str,
) -> anyhow::Result<MusicPlaylist> {
    let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
    let html = client
        .get(&embed_url)
        .header("User-Agent", BROWSER_UA)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .text()
        .await?;

    let re = Regex::new(r#"<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#)?;
    let caps = re.captures(&html).ok_or_else(|| {
        anyhow::anyhow!("Could not read public Spotify metadata (make sure the playlist is Public)")
    })?;
    let next_data: Value = serde_json::from_str(&caps[1])?;
    let entity = next_data
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| anyhow::anyhow!("Spotify playlist is private or unavailable"))?;

    let name = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("Spotify Playlist")
        .to_string();
    let author = entity
        .get("subtitle")
        .and_then(|v| v.as_str())
        .map(|s| s.replace('\u{a0}', " "))
        .filter(|s| !s.trim().is_empty());
    let cover_url = entity
        .pointer("/coverArt/sources")
        .or_else(|| entity.pointer("/visualIdentity/image"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    let mut tracks = Vec::new();
    if let Some(list) = entity.get("trackList").and_then(|v| v.as_array()) {
        for item in list {
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }
            let artist = item
                .get("subtitle")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .replace('\u{a0}', " ")
                .trim()
                .to_string();
            let dur_ms = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
            let dur_sec = dur_ms / 1000;
            let uri = item
                .get("uri")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let track_id = uri.rsplit(':').next().unwrap_or(uri);
            let track_url = if !track_id.is_empty() {
                format!("https://open.spotify.com/track/{track_id}")
            } else {
                original_url.to_string()
            };

            tracks.push(MusicTrack {
                id: format!("sp_{}", if track_id.is_empty() { uuid::Uuid::new_v4().to_string() } else { track_id.to_string() }),
                title,
                artist,
                duration_text: format_duration_secs(dur_sec),
                duration_seconds: dur_sec,
                thumbnail_url: cover_url.clone(),
                source: "spotify".to_string(),
                youtube_id: None,
                source_url: track_url,
            });
        }
    } else if kind == "track" {
        let dur_ms = entity.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
        let dur_sec = dur_ms / 1000;
        let artist_str = entity
            .get("artists")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .or_else(|| author.clone())
            .unwrap_or_default();

        tracks.push(MusicTrack {
            id: format!("sp_{id}"),
            title: name.clone(),
            artist: artist_str,
            duration_text: format_duration_secs(dur_sec),
            duration_seconds: dur_sec,
            thumbnail_url: cover_url.clone(),
            source: "spotify".to_string(),
            youtube_id: None,
            source_url: original_url.to_string(),
        });
    }

    if tracks.is_empty() {
        anyhow::bail!("No tracks found in Spotify link (check that the playlist is Public)");
    }

    Ok(MusicPlaylist {
        id: format!("spotify_{kind}_{id}"),
        name,
        source: "spotify".to_string(),
        source_url: Some(original_url.to_string()),
        author,
        cover_url,
        tracks,
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
}

async fn fetch_youtube_single_track_playlist(
    client: &reqwest::Client,
    video_id: &str,
    original_url: &str,
) -> anyhow::Result<MusicPlaylist> {
    let (title, artist, duration_seconds, thumbnail_url) =
        match fetch_youtube_audio_stream(client, video_id).await {
            Ok(info) => (
                info.title,
                info.artist,
                info.duration_seconds,
                info.thumbnail_url,
            ),
            Err(_) => {
                // Fallback to YouTube oEmbed metadata for LOGIN_REQUIRED videos
                let oembed_url = format!(
                    "https://www.youtube.com/oembed?url=https://www.youtube.com/watch?v={video_id}&format=json"
                );
                let v = client
                    .get(&oembed_url)
                    .header("User-Agent", BROWSER_UA)
                    .timeout(Duration::from_secs(10))
                    .send()
                    .await?
                    .json::<Value>()
                    .await?;
                (
                    v.get("title")
                        .and_then(|x| x.as_str())
                        .unwrap_or("YouTube Track")
                        .to_string(),
                    v.get("author_name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("YouTube")
                        .trim_end_matches(" - Topic")
                        .to_string(),
                    0u64,
                    v.get("thumbnail_url")
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))),
                )
            }
        };

    let track = MusicTrack {
        id: format!("yt_{video_id}"),
        title: title.clone(),
        artist: artist.clone(),
        duration_text: format_duration_secs(duration_seconds),
        duration_seconds,
        thumbnail_url: thumbnail_url.clone(),
        source: "youtube".to_string(),
        youtube_id: Some(video_id.to_string()),
        source_url: original_url.to_string(),
    };
    Ok(MusicPlaylist {
        id: format!("yt_track_{video_id}"),
        name: title,
        source: "youtube".to_string(),
        source_url: Some(original_url.to_string()),
        author: Some(artist),
        cover_url: thumbnail_url,
        tracks: vec![track],
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
}

async fn fetch_youtube_playlist(
    client: &reqwest::Client,
    list_id: &str,
    original_url: &str,
) -> anyhow::Result<MusicPlaylist> {
    let browse_id = if list_id.starts_with("VL") {
        list_id.to_string()
    } else {
        format!("VL{list_id}")
    };

    // 1. Try YouTube Music WEB_REMIX browse first (works for both YT Music & standard YT playlists!)
    let mut title = String::new();
    let mut author: Option<String> = None;
    let mut cover_url: Option<String> = None;
    let mut tracks: Vec<MusicTrack> = Vec::new();
    let mut seen = HashSet::new();

    if let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
        .header("User-Agent", BROWSER_UA)
        .header("Origin", "https://music.youtube.com")
        .json(&json!({
            "browseId": browse_id,
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241201.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        }))
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if let Ok(v) = resp.json::<Value>().await {
            if let Some(t) = extract_ytm_header_title(&v) {
                title = t;
            }
            if let Some(c) = extract_ytm_header_thumb(&v) {
                cover_url = Some(c);
            }
            collect_ytm_items(&v, &mut tracks, &mut seen);
        }
    }

    // 2. Fallback: Standard YouTube WEB browse (`playlistVideoRenderer`)
    if tracks.is_empty() {
        if let Ok(resp) = client
            .post("https://www.youtube.com/youtubei/v1/browse?prettyPrint=false")
            .header("User-Agent", BROWSER_UA)
            .json(&json!({
                "browseId": browse_id,
                "context": {
                    "client": {
                        "clientName": "WEB",
                        "clientVersion": "2.20241201.00.00",
                        "hl": "en",
                        "gl": "US"
                    }
                }
            }))
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            if let Ok(v) = resp.json::<Value>().await {
                if title.is_empty() {
                    if let Some(t) = v
                        .pointer("/metadata/playlistMetadataRenderer/title")
                        .and_then(|x| x.as_str())
                    {
                        title = t.to_string();
                    }
                }
                if author.is_none() {
                    author = v
                        .pointer("/microformat/microformatDataRenderer/title")
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string());
                }
                collect_yt_playlist_video_renderers(&v, &mut tracks, &mut seen);
            }
        }
    }

    if tracks.is_empty() {
        anyhow::bail!(
            "No tracks found in this YouTube/YouTube Music playlist. Make sure the playlist is Public or Unlisted."
        );
    }

    if cover_url.is_none() {
        cover_url = tracks.first().and_then(|t| t.thumbnail_url.clone());
    }
    if title.trim().is_empty() {
        title = format!("YouTube Playlist ({list_id})");
    }

    Ok(MusicPlaylist {
        id: format!("yt_pl_{list_id}"),
        name: title,
        source: "youtube".to_string(),
        source_url: Some(original_url.to_string()),
        author,
        cover_url,
        tracks,
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// Searches YouTube Music (with fallback to standard YouTube) for playable songs.
pub async fn search_music_tracks(
    client: &reqwest::Client,
    query: &str,
) -> anyhow::Result<Vec<MusicTrack>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(vec![]);
    }

    let mut tracks = Vec::new();
    let mut seen = HashSet::new();

    // 1. YouTube Music WEB_REMIX Search
    if let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("User-Agent", BROWSER_UA)
        .header("Origin", "https://music.youtube.com")
        .json(&json!({
            "query": q,
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241201.01.00",
                    "hl": "en",
                    "gl": "US"
                }
            }
        }))
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        if let Ok(v) = resp.json::<Value>().await {
            collect_ytm_items(&v, &mut tracks, &mut seen);
        }
    }

    // 2. Fallback to standard YouTube search if fewer than 3 tracks found
    if tracks.len() < 3 {
        if let Ok(resp) = client
            .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("User-Agent", BROWSER_UA)
            .json(&json!({
                "query": q,
                "context": {
                    "client": {
                        "clientName": "WEB",
                        "clientVersion": "2.20241201.00.00",
                        "hl": "en",
                        "gl": "US"
                    }
                }
            }))
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            if let Ok(v) = resp.json::<Value>().await {
                collect_yt_video_renderers(&v, &mut tracks, &mut seen);
            }
        }
    }

    tracks.truncate(30);
    Ok(tracks)
}

pub fn extract_runs_text_pub(val: &Value) -> String {
    extract_runs_text(val)
}

pub fn extract_ytm_header_title_pub(v: &Value) -> Option<String> {
    extract_ytm_header_title(v)
}

pub fn extract_ytm_header_thumb_pub(v: &Value) -> Option<String> {
    extract_ytm_header_thumb(v)
}

pub fn collect_ytm_items_pub(v: &Value, out: &mut Vec<MusicTrack>, seen: &mut HashSet<String>) {
    collect_ytm_items(v, out, seen)
}

fn extract_runs_text(val: &Value) -> String {
    if let Some(s) = val.get("simpleText").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    if let Some(runs) = val.get("runs").and_then(|x| x.as_array()) {
        return runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .collect::<String>();
    }
    String::new()
}

fn extract_ytm_header_title(v: &Value) -> Option<String> {
    for ptr in [
        "/header/musicDetailHeaderRenderer/title",
        "/header/musicResponsiveHeaderRenderer/title",
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer/title",
    ] {
        if let Some(node) = v.pointer(ptr) {
            let t = extract_runs_text(node);
            if !t.trim().is_empty() {
                return Some(t.trim().to_string());
            }
        }
    }
    None
}

fn extract_ytm_header_thumb(v: &Value) -> Option<String> {
    for ptr in [
        "/header/musicDetailHeaderRenderer/thumbnail/croppedSquareThumbnailRenderer/thumbnail/thumbnails",
        "/header/musicResponsiveHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails",
    ] {
        if let Some(arr) = v.pointer(ptr).and_then(|x| x.as_array()) {
            if let Some(url) = arr.last().and_then(|t| t.get("url")).and_then(|u| u.as_str()) {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn collect_ytm_items(v: &Value, out: &mut Vec<MusicTrack>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_ytm_item(item) {
                    if let Some(ref vid) = track.youtube_id {
                        if seen.insert(vid.clone()) {
                            out.push(track);
                        }
                    }
                }
            }
            for child in map.values() {
                collect_ytm_items(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_ytm_items(child, out, seen);
            }
        }
        _ => {}
    }
}

fn parse_ytm_item(item: &Value) -> Option<MusicTrack> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        })
        .or_else(|| {
            item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(|x| x.as_str())?
        .to_string();

    if video_id.len() != 11 {
        return None;
    }

    let flex = item.get("flexColumns").and_then(|x| x.as_array())?;
    let title = flex
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(extract_runs_text)
        .unwrap_or_default()
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }

    let sub_text = flex
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
        .map(extract_runs_text)
        .unwrap_or_default();

    let mut artist = String::new();
    let mut duration_text = String::new();

    for part in sub_text.split('•') {
        let p = part.trim();
        if p.is_empty()
            || p.eq_ignore_ascii_case("song")
            || p.eq_ignore_ascii_case("video")
            || p.contains("plays")
            || p.contains("views")
        {
            continue;
        }
        if parse_duration_text(p) > 0 && p.contains(':') {
            duration_text = p.to_string();
        } else if artist.is_empty() {
            artist = p.to_string();
        }
    }

    if duration_text.is_empty() {
        if let Some(fixed) = item.get("fixedColumns").and_then(|x| x.as_array()) {
            for col in fixed {
                if let Some(txt) = col
                    .pointer("/musicResponsiveListItemFixedColumnRenderer/text")
                    .map(extract_runs_text)
                {
                    let trimmed = txt.trim();
                    if parse_duration_text(trimmed) > 0 {
                        duration_text = trimmed.to_string();
                        break;
                    }
                }
            }
        }
    }

    let duration_seconds = parse_duration_text(&duration_text);
    let thumbnail_url = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));

    Some(MusicTrack {
        id: format!("yt_{video_id}"),
        title,
        artist: if artist.is_empty() {
            "YouTube Music".to_string()
        } else {
            artist
        },
        duration_text: if duration_text.is_empty() {
            format_duration_secs(duration_seconds)
        } else {
            duration_text
        },
        duration_seconds,
        thumbnail_url,
        source: "youtube".to_string(),
        youtube_id: Some(video_id.clone()),
        source_url: format!("https://music.youtube.com/watch?v={video_id}"),
    })
}

fn collect_yt_playlist_video_renderers(
    v: &Value,
    out: &mut Vec<MusicTrack>,
    seen: &mut HashSet<String>,
) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("playlistVideoRenderer") {
                if let Some(vid) = r.get("videoId").and_then(|x| x.as_str()) {
                    if vid.len() == 11 && seen.insert(vid.to_string()) {
                        let title = r.get("title").map(extract_runs_text).unwrap_or_default();
                        let artist = r
                            .get("shortBylineText")
                            .map(extract_runs_text)
                            .unwrap_or_else(|| "YouTube".to_string());
                        let dur_text = r
                            .get("lengthText")
                            .map(extract_runs_text)
                            .unwrap_or_default();
                        let dur_secs = r
                            .get("lengthSeconds")
                            .and_then(|x| x.as_str())
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or_else(|| parse_duration_text(&dur_text));
                        if !title.trim().is_empty() {
                            out.push(MusicTrack {
                                id: format!("yt_{vid}"),
                                title: title.trim().to_string(),
                                artist: artist.trim_end_matches(" - Topic").to_string(),
                                duration_text: if dur_text.is_empty() {
                                    format_duration_secs(dur_secs)
                                } else {
                                    dur_text
                                },
                                duration_seconds: dur_secs,
                                thumbnail_url: Some(format!(
                                    "https://i.ytimg.com/vi/{vid}/hqdefault.jpg"
                                )),
                                source: "youtube".to_string(),
                                youtube_id: Some(vid.to_string()),
                                source_url: format!("https://music.youtube.com/watch?v={vid}"),
                            });
                        }
                    }
                }
            }
            for child in map.values() {
                collect_yt_playlist_video_renderers(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_yt_playlist_video_renderers(child, out, seen);
            }
        }
        _ => {}
    }
}

fn collect_yt_video_renderers(v: &Value, out: &mut Vec<MusicTrack>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("videoRenderer") {
                if let Some(vid) = r.get("videoId").and_then(|x| x.as_str()) {
                    if vid.len() == 11 && seen.insert(vid.to_string()) {
                        let title = r.get("title").map(extract_runs_text).unwrap_or_default();
                        let artist = r
                            .get("ownerText")
                            .or_else(|| r.get("longBylineText"))
                            .map(extract_runs_text)
                            .unwrap_or_else(|| "YouTube".to_string());
                        let dur_text = r
                            .get("lengthText")
                            .map(extract_runs_text)
                            .unwrap_or_default();
                        let dur_secs = parse_duration_text(&dur_text);
                        if !title.trim().is_empty() {
                            out.push(MusicTrack {
                                id: format!("yt_{vid}"),
                                title: title.trim().to_string(),
                                artist: artist.trim_end_matches(" - Topic").to_string(),
                                duration_text: if dur_text.is_empty() {
                                    format_duration_secs(dur_secs)
                                } else {
                                    dur_text
                                },
                                duration_seconds: dur_secs,
                                thumbnail_url: Some(format!(
                                    "https://i.ytimg.com/vi/{vid}/hqdefault.jpg"
                                )),
                                source: "youtube".to_string(),
                                youtube_id: Some(vid.to_string()),
                                source_url: format!("https://music.youtube.com/watch?v={vid}"),
                            });
                        }
                    }
                }
            }
            for child in map.values() {
                collect_yt_video_renderers(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_yt_video_renderers(child, out, seen);
            }
        }
        _ => {}
    }
}

pub fn parse_duration_text(text: &str) -> u64 {
    let parts: Vec<u64> = text
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    match parts.len() {
        2 => parts[0] * 60 + parts[1],
        3 => parts[0] * 3600 + parts[1] * 60 + parts[2],
        _ => 0,
    }
}

pub fn format_duration_secs(secs: u64) -> String {
    if secs == 0 {
        return "--:--".to_string();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_music_urls() {
        assert_eq!(
            detect_music_url("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc"),
            Some(ParsedMusicUrl::Spotify {
                kind: "playlist".into(),
                id: "37i9dQZF1DXcBWIGoYBM5M".into()
            })
        );
        assert_eq!(
            detect_music_url("https://music.youtube.com/playlist?list=PL4fGSI1pDJn6puJdseH2Rt9sMvt9E2M4i"),
            Some(ParsedMusicUrl::YouTubePlaylist {
                list_id: "PL4fGSI1pDJn6puJdseH2Rt9sMvt9E2M4i".into()
            })
        );
        assert_eq!(
            detect_music_url("https://youtu.be/dQw4w9WgXcQ"),
            Some(ParsedMusicUrl::YouTubeVideo {
                video_id: "dQw4w9WgXcQ".into()
            })
        );
    }

    #[test]
    fn test_duration_parsing_and_formatting() {
        assert_eq!(parse_duration_text("3:45"), 225);
        assert_eq!(parse_duration_text("1:02:03"), 3723);
        assert_eq!(format_duration_secs(225), "3:45");
        assert_eq!(format_duration_secs(3723), "1:02:03");
    }

    #[test]
    fn test_bounded_range_prevents_open_ended_403() {
        assert_eq!(parse_client_range(Some("bytes=0-")), (true, 0, None));
        assert_eq!(parse_client_range(Some("bytes=100-500")), (true, 100, Some(500)));
        assert_eq!(parse_client_range(None), (false, 0, None));

        // Upstream chunk MUST always be capped to 512 KB so googlevideo never returns 403
        assert_eq!(compute_upstream_chunk_end(0, None, 4_743_790), 524_287);
        assert_eq!(compute_upstream_chunk_end(4_700_000, None, 4_743_790), 4_743_789);
        assert_eq!(compute_upstream_chunk_end(0, Some(1023), 4_743_790), 1023);
        assert_eq!(parse_total_from_content_range("bytes 0-524287/4743790"), Some(4_743_790));
    }
}
