use serde_json::{json, Value};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Public fallback Discord Application ID (CraftPresence-compatible) paired with Discord's
/// `activity.name = "GoLauncher"` override so Rich Presence works out-of-the-box with zero setup.
/// Users may also supply their own custom Discord Application Client ID in Settings.
pub const DEFAULT_DISCORD_CLIENT_ID: &str = "450485984333660181";

pub const GOLAUNCHER_PUBLIC_ICON_URL: &str =
    "https://raw.githubusercontent.com/TonnamStudio/GoLauncher/main/public/golauncher-icon.png";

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
    pub fn start(initial_enabled: bool, initial_client_id: String) -> Self {
        let (tx, rx) = mpsc::channel::<DiscordCmd>();
        thread::Builder::new()
            .name("golauncher-discord-rpc".into())
            .spawn(move || run_discord_worker(rx, initial_enabled, initial_client_id))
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

fn effective_client_id(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 15 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        trimmed
    } else {
        DEFAULT_DISCORD_CLIENT_ID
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
                    // OP_FRAME (1) with evt == "READY" means handshake succeeded!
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
) -> Value {
    let pid = std::process::id();
    let version_label = format!("GoLauncher {}", env!("CARGO_PKG_VERSION"));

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
                "large_text": format!("{} (MC {})", g.profile_name, g.game_version),
                "small_image": GOLAUNCHER_PUBLIC_ICON_URL,
                "small_text": version_label
            })
        } else {
            json!({
                "large_image": GOLAUNCHER_PUBLIC_ICON_URL,
                "large_text": format!("{} — {}", version_label, g.profile_name)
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
            "assets": assets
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
                "small_image": GOLAUNCHER_PUBLIC_ICON_URL,
                "small_text": version_label
            })
        } else {
            json!({
                "large_image": GOLAUNCHER_PUBLIC_ICON_URL,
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
            "assets": assets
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

fn run_discord_worker(rx: Receiver<DiscordCmd>, mut enabled: bool, mut raw_client_id: String) {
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
            Ok(cmd) => {
                match cmd {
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
                }
            }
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
                let payload =
                    build_activity_payload(launcher_started_unix, &ui_state, game_state.as_ref());
                if write_ipc_frame(&mut active_pipe, 1, &payload).is_ok()
                    && read_ipc_frame(&mut active_pipe).is_ok()
                {
                    pipe = Some(active_pipe);
                    dirty = false;
                } else {
                    // Pipe broken (Discord closed/restarted); will silently reconnect
                    pipe = None;
                }
            }
        }
    }
}
