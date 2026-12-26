use serde_json::{json, Value};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Public fallback Discord Application ID (CraftPresence-compatible) paired with Discord's
/// `activity.name = "GoLauncher"` override so Rich Presence works out-of-the-box with zero setup.
/// Users can also create their own "GoLauncher" app at discord.com/developers/applications and
/// paste its Client ID in Settings for a full dedicated Discord Game Profile & Activity card!
pub const DEFAULT_DISCORD_CLIENT_ID: &str = "450485984333660181";

pub const GOLAUNCHER_PUBLIC_ICON_URL: &str =
    "https://raw.githubusercontent.com/TonnamStudio/GoLauncher/main/public/golauncher-icon.png";

pub const GOLAUNCHER_GITHUB_URL: &str = "https://github.com/TonnamStudio/GoLauncher";
pub const GOLAUNCHER_RELEASES_URL: &str = "https://github.com/TonnamStudio/GoLauncher/releases";

#[derive(Debug, Clone)]
pub struct GamePresenceState {
    pub profile_name: String,
    pub game_version: String,
    pub loader: String,
    pub mod_count: usize,
    pub icon_url: Option<String>,
    pub sub_status: String,
    pub started_unix: i64,
}

#[derive(Debug, Clone)]
pub struct UiPresenceState {
    pub details: String,
    pub state: String,
    pub icon_url: Option<String>,
}

enum DiscordCmd {
    Configure {
        enabled: bool,
        client_id: String,
    },
    SetUi(UiPresenceState),
    SetGame(GamePresenceState),
    UpdateGameSubStatus(String),
    ClearGame,
    RefreshAssets,
}

pub struct DiscordRpcManager {
    tx: Mutex<Sender<DiscordCmd>>,
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl DiscordRpcManager {
    pub fn start(
        initial_enabled: bool,
        initial_client_id: String,
        http: reqwest::Client,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<DiscordCmd>();
        let public_icon_ready = Arc::new(AtomicBool::new(false));

        // Background probe: checks whether `GOLAUNCHER_PUBLIC_ICON_URL` is publicly reachable (200 OK).
        // Before the GitHub repo is made Public, it stays `false` so Discord uses a clean verified icon
        // instead of a broken `[ ? ]` placeholder; as soon as the repo is Public, it flips to `true`
        // and immediately refreshes Discord with the real green-blue `G` GoLauncher icon!
        let icon_flag_probe = Arc::clone(&public_icon_ready);
        let tx_probe = tx.clone();
        thread::Builder::new()
            .name("golauncher-discord-icon-probe".into())
            .spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(async move {
                        loop {
                            if let Ok(resp) = http.head(GOLAUNCHER_PUBLIC_ICON_URL).send().await {
                                if resp.status().is_success() {
                                    if !icon_flag_probe.swap(true, Ordering::SeqCst) {
                                        let _ = tx_probe.send(DiscordCmd::RefreshAssets);
                                    }
                                    break;
                                }
                            }
                            tokio::time::sleep(Duration::from_secs(45)).await;
                        }
                    });
                }
            })
            .ok();

        let icon_flag_worker = Arc::clone(&public_icon_ready);
        thread::Builder::new()
            .name("golauncher-discord-rpc".into())
            .spawn(move || {
                run_discord_worker(rx, initial_enabled, initial_client_id, icon_flag_worker)
            })
            .ok();

        Self {
            tx: Mutex::new(tx),
        }
    }

    fn send(&self, cmd: DiscordCmd) {
        if let Ok(guard) = self.tx.lock() {
            let _ = guard.send(cmd);
        }
    }

    pub fn configure(&self, enabled: bool, client_id: &str) {
        self.send(DiscordCmd::Configure {
            enabled,
            client_id: client_id.trim().to_string(),
        });
    }

    pub fn set_ui_presence(&self, details: String, state: String, icon_url: Option<String>) {
        self.send(DiscordCmd::SetUi(UiPresenceState {
            details,
            state,
            icon_url,
        }));
    }

    pub fn set_game_presence(&self, game: GamePresenceState) {
        self.send(DiscordCmd::SetGame(game));
    }

    pub fn update_game_sub_status(&self, sub_status: String) {
        self.send(DiscordCmd::UpdateGameSubStatus(sub_status));
    }

    pub fn clear_game_presence(&self) {
        self.send(DiscordCmd::ClearGame);
    }
}

fn is_custom_client_id(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed.len() >= 15
        && trimmed.chars().all(|c| c.is_ascii_digit())
        && trimmed != DEFAULT_DISCORD_CLIENT_ID
}

fn effective_client_id(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 15 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        trimmed
    } else {
        DEFAULT_DISCORD_CLIENT_ID
    }
}

/// Resolves the primary GoLauncher icon key/URL so Discord NEVER renders a broken `[ ? ]` image:
/// 1. If `GOLAUNCHER_PUBLIC_ICON_URL` is live (HTTP 200 on GitHub), use the real GoLauncher `G` PNG URL.
/// 2. Else if the user supplied their own Discord App Client ID (with `"golauncher"` asset uploaded), use `"golauncher"`.
/// 3. Else use `"grass"` (verified built-in asset `1100499148987449457` on the fallback Discord App).
fn resolve_launcher_icon_asset(public_icon_ready: bool, custom_app: bool) -> &'static str {
    if public_icon_ready {
        GOLAUNCHER_PUBLIC_ICON_URL
    } else if custom_app {
        "golauncher"
    } else {
        "grass"
    }
}

fn write_ipc_frame(pipe: &mut std::fs::File, opcode: u32, payload: &Value) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let mut buf = Vec::with_capacity(8 + bytes.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(&bytes);
    pipe.write_all(&buf)?;
    pipe.flush()
}

fn read_ipc_frame(pipe: &mut std::fs::File) -> std::io::Result<(u32, Vec<u8>)> {
    let mut hdr = [0u8; 8];
    pipe.read_exact(&mut hdr)?;
    let opcode = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len > 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Discord IPC frame too large",
        ));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    Ok((opcode, body))
}

fn try_connect_discord_pipe(client_id: &str) -> Option<std::fs::File> {
    for idx in 0..10 {
        let pipe_path = format!(r"\\.\pipe\discord-ipc-{idx}");
        if let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&pipe_path) {
            let handshake = json!({
                "v": 1,
                "client_id": client_id
            });
            if write_ipc_frame(&mut file, 0, &handshake).is_ok() {
                if let Ok((op, body)) = read_ipc_frame(&mut file) {
                    if op == 1 {
                        let text = String::from_utf8_lossy(&body);
                        if !text.contains("\"code\":4000") {
                            return Some(file);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn build_activity_payload(
    launcher_started_unix: i64,
    ui: &UiPresenceState,
    game: Option<&GamePresenceState>,
    public_icon_ready: bool,
    custom_app: bool,
) -> Value {
    let pid = std::process::id();
    let version_label = format!("GoLauncher v{}", env!("CARGO_PKG_VERSION"));
    let launcher_icon = resolve_launcher_icon_asset(public_icon_ready, custom_app);

    let buttons = json!([
        {
            "label": "Download GoLauncher",
            "url": GOLAUNCHER_GITHUB_URL
        },
        {
            "label": "Releases & Updates",
            "url": GOLAUNCHER_RELEASES_URL
        }
    ]);

    let activity = if let Some(g) = game {
        let loader_cap = {
            let mut ch = g.loader.chars();
            match ch.next() {
                None => "Vanilla".to_string(),
                Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
            }
        };
        let mods_part = if g.mod_count > 0 {
            format!(" • {} Mods", g.mod_count)
        } else {
            String::new()
        };
        let state_text = format!(
            "{} • MC {} ({}{})",
            g.sub_status, g.game_version, loader_cap, mods_part
        );

        let custom_https_icon = g
            .icon_url
            .as_deref()
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"));

        let assets = if let Some(ext_icon) = custom_https_icon {
            json!({
                "large_image": ext_icon,
                "large_text": format!("{} • Minecraft {} ({})", g.profile_name, g.game_version, loader_cap),
                "small_image": launcher_icon,
                "small_text": version_label
            })
        } else if !custom_app && public_icon_ready {
            json!({
                "large_image": launcher_icon,
                "large_text": format!("{} — {}", version_label, g.profile_name),
                "small_image": "grass",
                "small_text": format!("Minecraft {} ({})", g.game_version, loader_cap)
            })
        } else {
            json!({
                "large_image": launcher_icon,
                "large_text": format!("{} — {} (MC {})", version_label, g.profile_name, g.game_version)
            })
        };

        json!({
            "name": "GoLauncher",
            "type": 0,
            "details": format!("Playing {}", g.profile_name),
            "state": state_text,
            "timestamps": {
                "start": g.started_unix
            },
            "assets": assets,
            "buttons": buttons
        })
    } else {
        let custom_https_icon = ui
            .icon_url
            .as_deref()
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"));

        let assets = if let Some(ext_icon) = custom_https_icon {
            json!({
                "large_image": ext_icon,
                "large_text": ui.details,
                "small_image": launcher_icon,
                "small_text": version_label
            })
        } else if !custom_app && public_icon_ready {
            json!({
                "large_image": launcher_icon,
                "large_text": format!("{} — Unified Minecraft Launcher", version_label),
                "small_image": "grass",
                "small_text": "Modrinth • CurseForge • GitHub"
            })
        } else {
            json!({
                "large_image": launcher_icon,
                "large_text": format!("{} — Unified Minecraft Launcher", version_label)
            })
        };

        json!({
            "name": "GoLauncher",
            "type": 0,
            "details": ui.details,
            "state": ui.state,
            "timestamps": {
                "start": launcher_started_unix
            },
            "assets": assets,
            "buttons": buttons
        })
    };

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": activity
        },
        "nonce": uuid::Uuid::new_v4().to_string()
    })
}

fn build_clear_payload() -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": Value::Null
        },
        "nonce": uuid::Uuid::new_v4().to_string()
    })
}

fn run_discord_worker(
    rx: Receiver<DiscordCmd>,
    mut enabled: bool,
    mut raw_client_id: String,
    public_icon_ready: Arc<AtomicBool>,
) {
    let launcher_started_unix = unix_now();
    let mut ui_state = UiPresenceState {
        details: "In GoLauncher".to_string(),
        state: "Browsing Installations".to_string(),
        icon_url: None,
    };
    let mut game_state: Option<GamePresenceState> = None;
    let mut pipe: Option<std::fs::File> = None;
    let mut dirty = true;
    let mut last_connect_attempt = Instant::now() - Duration::from_secs(10);

    loop {
        match rx.recv_timeout(Duration::from_secs(4)) {
            Ok(cmd) => match cmd {
                DiscordCmd::Configure {
                    enabled: next_en,
                    client_id: next_id,
                } => {
                    let id_changed =
                        effective_client_id(&raw_client_id) != effective_client_id(&next_id);
                    raw_client_id = next_id;
                    if !next_en && enabled {
                        if let Some(ref mut p) = pipe {
                            let _ = write_ipc_frame(p, 1, &build_clear_payload());
                        }
                        pipe = None;
                    } else if id_changed {
                        pipe = None;
                    }
                    enabled = next_en;
                    dirty = true;
                }
                DiscordCmd::SetUi(next_ui) => {
                    ui_state = next_ui;
                    if game_state.is_none() {
                        dirty = true;
                    }
                }
                DiscordCmd::SetGame(next_game) => {
                    game_state = Some(next_game);
                    dirty = true;
                }
                DiscordCmd::UpdateGameSubStatus(sub) => {
                    if let Some(ref mut g) = game_state {
                        if g.sub_status != sub {
                            g.sub_status = sub;
                            dirty = true;
                        }
                    }
                }
                DiscordCmd::ClearGame => {
                    if game_state.take().is_some() {
                        dirty = true;
                    }
                }
                DiscordCmd::RefreshAssets => {
                    dirty = true;
                }
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if !enabled {
            continue;
        }

        if pipe.is_none() && last_connect_attempt.elapsed() >= Duration::from_secs(5) {
            last_connect_attempt = Instant::now();
            let cid = effective_client_id(&raw_client_id);
            pipe = try_connect_discord_pipe(cid);
            if pipe.is_some() {
                dirty = true;
            }
        }

        if dirty {
            if let Some(mut active_pipe) = pipe.take() {
                let icon_ready = public_icon_ready.load(Ordering::SeqCst);
                let custom_app = is_custom_client_id(&raw_client_id);
                let payload = build_activity_payload(
                    launcher_started_unix,
                    &ui_state,
                    game_state.as_ref(),
                    icon_ready,
                    custom_app,
                );
                if write_ipc_frame(&mut active_pipe, 1, &payload).is_ok()
                    && read_ipc_frame(&mut active_pipe).is_ok()
                {
                    pipe = Some(active_pipe);
                    dirty = false;
                } else {
                    pipe = None;
                }
            }
        }
    }
}
