use crate::discord::{unix_now, DiscordRpcManager, GamePresenceState};
use crate::launcher::fabric::prepare_fabric_or_quilt;
use crate::launcher::forge::prepare_forge_or_neoforge;
use crate::launcher::vanilla::{
    evaluate_rules, extract_natives_for_version, maven_to_rel_path, prepare_vanilla_version,
};
use crate::models::{
    CrashReportAdvice, GameLogEvent, GameProfile, LauncherSettings, ModLoaderType, PlayerAccount,
    QuickPlayTarget,
};
use crate::paths::LauncherPaths;
use crate::performance::{
    build_performance_jvm_args, configure_gpu_and_driver_env, detect_hardware_profile,
    filter_non_conflicting_user_jvm_args, PerformanceSessionGuard,
};
use crate::runtime::downloader::emit_progress;
use crate::runtime::java_manager::{ensure_java_runtime, required_java_major};
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[allow(clippy::too_many_arguments)]
pub async fn launch_profile_process(
    app: AppHandle,
    client: reqwest::Client,
    paths: LauncherPaths,
    profile: GameProfile,
    account: PlayerAccount,
    settings: LauncherSettings,
    quick_play: Option<QuickPlayTarget>,
    running_pids: Arc<Mutex<HashMap<String, u32>>>,
    user_stopped_set: Arc<Mutex<HashSet<String>>>,
    discord: Arc<DiscordRpcManager>,
    on_playtime: Arc<dyn Fn(u64) + Send + Sync>,
) -> anyhow::Result<()> {
    let game_dir = paths.ensure_profile_dirs(&profile.slug)?;
    let natives_dir = game_dir.join("natives");
    let concurrency = settings.max_concurrent_downloads.clamp(16, 96);

    discord.set_game_presence(GamePresenceState {
        profile_name: profile.name.clone(),
        game_version: profile.game_version.clone(),
        loader: profile.loader.as_str().to_string(),
        mod_count: profile.mod_count,
        icon_url: profile.icon.clone(),
        sub_status: "Launching".to_string(),
        started_unix: unix_now(),
    });

    emit_progress(
        &app,
        "launch-init",
        &format!("Launching {}", profile.name),
        "Checking Java Runtime...",
        5,
        100,
        false,
        None,
    );

    // 1. Prepare Vanilla base files first so we can read Mojang's exact `javaVersion.majorVersion` (e.g. Java 25 for 26.4.1!)
    let vanilla_json = prepare_vanilla_version(
        &app,
        &client,
        &paths,
        &profile.game_version,
        concurrency,
    )
    .await?;

    // 2. Ensure required Java runtime (8 / 17 / 21 / 25)
    let resolved_java_major = vanilla_json
        .pointer("/javaVersion/majorVersion")
        .and_then(|v| v.as_u64())
        .map(|m| m as u32)
        .unwrap_or_else(|| required_java_major(&profile.game_version));

    let java_exe = if let Some(ref custom) = profile.java_path.as_ref().filter(|s| !s.is_empty()) {
        PathBuf::from(custom)
    } else {
        ensure_java_runtime(&app, &client, &paths, resolved_java_major).await?
    };

    // 3. Prepare Modloader & merge Version JSON
    let (_resolved_loader_ver, effective_json) = match profile.loader {
        ModLoaderType::Vanilla => (None, vanilla_json),
        ModLoaderType::Fabric | ModLoaderType::Quilt => {
            let (ver, merged) = prepare_fabric_or_quilt(
                &app,
                &client,
                &paths,
                &profile.loader,
                &profile.game_version,
                profile.loader_version.as_deref(),
                &vanilla_json,
                concurrency,
            )
            .await?;
            (Some(ver), merged)
        }
        ModLoaderType::Neoforge | ModLoaderType::Forge => {
            let (ver, merged) = prepare_forge_or_neoforge(
                &app,
                &client,
                &paths,
                &java_exe,
                &profile.loader,
                &profile.game_version,
                profile.loader_version.as_deref(),
                &vanilla_json,
                concurrency,
            )
            .await?;
            (Some(ver), merged)
        }
    };

    // 4. Extract DLL natives
    emit_progress(
        &app,
        "launch-natives",
        &format!("Launching {}", profile.name),
        "Extracting native libraries & starting JVM...",
        95,
        100,
        false,
        None,
    );
    extract_natives_for_version(&effective_json, &paths.shared_libraries, &natives_dir)?;

    // 5. Build Classpath
    let classpath = build_classpath(&effective_json, &paths, &profile.game_version);

    // 6. Build JVM & Game Arguments
    let main_class = effective_json
        .get("mainClass")
        .and_then(|v| v.as_str())
        .unwrap_or("net.minecraft.client.main.Main")
        .to_string();

    let asset_index_id = effective_json
        .pointer("/assetIndex/id")
        .or_else(|| effective_json.get("assets"))
        .and_then(|v| v.as_str())
        .unwrap_or("legacy")
        .to_string();

    let vars = build_launch_variables(
        &profile,
        &account,
        &paths,
        &game_dir,
        &natives_dir,
        &classpath,
        &asset_index_id,
    );

    let mut full_args: Vec<String> = Vec::new();
    let mut perf_console_notes: Vec<String> = Vec::new();

    // Memory & Custom JVM flags (Pure OS + HotSpot C2 JIT + Zero-Barrier GC when Performance Mode is enabled;
    // NEVER modifies game options.txt, resolution, visuals, or mods!)
    let requested_mem_mb = if profile.memory_mb >= 1024 {
        profile.memory_mb
    } else {
        settings.default_memory_mb.max(2048)
    };

    let extra_jvm = profile
        .jvm_args
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&settings.custom_jvm_args);

    if settings.performance_mode {
        let hw = detect_hardware_profile();
        let gc_profile = settings.perf_gc_profile.as_str();

        let (xmx_mb, xms_mb, perf_flags) =
            build_performance_jvm_args(resolved_java_major, requested_mem_mb, &hw, gc_profile);
        full_args.extend(perf_flags);
        full_args.extend(filter_non_conflicting_user_jvm_args(extra_jvm));

        perf_console_notes.push(format!(
            "[GoLauncher Performance Mode] Active [{} | {} tier | {} | {}C/{}T | {} MB RAM] -> Heap {}M-{}M, Java {}, C2 JIT + LWJGL NoChecks=true (game settings & visuals untouched)",
            gc_profile.to_uppercase(),
            hw.tier.to_uppercase(),
            hw.cpu_name,
            hw.physical_cores,
            hw.logical_cores,
            hw.total_ram_mb,
            xms_mb,
            xmx_mb,
            resolved_java_major
        ));
    } else {
        full_args.push(format!("-Xmx{requested_mem_mb}M"));
        full_args.push(format!("-Xms{}M", (requested_mem_mb / 2).clamp(512, 2048)));
        for flag in extra_jvm.split_whitespace() {
            full_args.push(flag.to_string());
        }
    }

    // Version JSON JVM arguments (modern 1.13+ & Forge/NeoForge module flags!)
    if let Some(jvm_arr) = effective_json
        .pointer("/arguments/jvm")
        .and_then(|v| v.as_array())
    {
        for entry in jvm_arr {
            append_resolved_arg_entry(entry, &vars, &mut full_args);
        }
    } else {
        // Legacy <= 1.12.2 default JVM flags
        full_args.push(format!(
            "-Djava.library.path={}",
            natives_dir.to_string_lossy()
        ));
        full_args.push("-cp".to_string());
        full_args.push(classpath.clone());
    }

    // Ensure -cp is present if child JSON didn't include it
    if !full_args.iter().any(|a| a == "-cp" || a == "-classpath") {
        full_args.push("-cp".to_string());
        full_args.push(classpath);
    }

    full_args.push(main_class);

    // Game arguments
    if let Some(game_arr) = effective_json
        .pointer("/arguments/game")
        .and_then(|v| v.as_array())
    {
        for entry in game_arr {
            append_resolved_arg_entry(entry, &vars, &mut full_args);
        }
    } else if let Some(legacy_args) = effective_json
        .get("minecraftArguments")
        .and_then(|v| v.as_str())
    {
        for token in legacy_args.split_whitespace() {
            full_args.push(substitute_vars(token, &vars));
        }
    }

    // Optional Quick Play directly into a Singleplayer World or Multiplayer Server!
    let mut initial_sub_status = "In Game".to_string();
    if let Some(qp) = quick_play {
        let val = qp.value.trim();
        if !val.is_empty() {
            if qp.kind == "world" {
                initial_sub_status = format!("Singleplayer ({val})");
                full_args.push("--quickPlaySingleplayer".to_string());
                full_args.push(val.to_string());
            } else if qp.kind == "server" {
                initial_sub_status = format!("Multiplayer ({val})");
                if supports_modern_quick_play(&profile.game_version) {
                    full_args.push("--quickPlayMultiplayer".to_string());
                    full_args.push(val.to_string());
                } else {
                    let (host, port) = val.split_once(':').unwrap_or((val, "25565"));
                    full_args.push("--server".to_string());
                    full_args.push(host.to_string());
                    full_args.push("--port".to_string());
                    full_args.push(port.to_string());
                }
            }
        }
    }

    // 7. Spawn Minecraft Java process & stream logs + Smart Crash Analyzer
    let _ = app.emit(
        "game-status",
        serde_json::json!({
            "profileId": profile.id,
            "status": "running",
            "profileName": profile.name
        }),
    );

    let mut cmd = Command::new(&java_exe);
    cmd.current_dir(&game_dir)
        .args(&full_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if settings.performance_mode {
        configure_gpu_and_driver_env(&mut cmd, &java_exe);
        perf_console_notes.push(
            "[GoLauncher Performance Mode] Registered High-Performance GPU preference & OpenGL threaded shader cache".to_string(),
        );
    }

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000); // Hide raw console window; Go Launcher streams live logs!
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            discord.clear_game_presence();
            return Err(anyhow::anyhow!(
                "Failed to start Java process ({:?}): {e}",
                java_exe
            ));
        }
    };

    let perf_guard = if settings.performance_mode {
        let guard = PerformanceSessionGuard::activate(
            &app,
            child.id(),
            settings.perf_minimize_launcher,
            settings.perf_throttle_background,
        );
        for note in &guard.applied_notes {
            perf_console_notes.push(format!("[GoLauncher Performance Mode] {note}"));
        }
        Some(guard)
    } else {
        None
    };

    discord.set_game_presence(GamePresenceState {
        profile_name: profile.name.clone(),
        game_version: profile.game_version.clone(),
        loader: profile.loader.as_str().to_string(),
        mod_count: profile.mod_count,
        icon_url: profile.icon.clone(),
        sub_status: initial_sub_status,
        started_unix: unix_now(),
    });

    let started_at = Instant::now();
    user_stopped_set.lock().unwrap().remove(&profile.id);
    if let Some(pid) = child.id() {
        running_pids.lock().unwrap().insert(profile.id.clone(), pid);
    }

    emit_progress(
        &app,
        "launch-done",
        &format!("{} Started", profile.name),
        if settings.performance_mode {
            "Minecraft is running (Performance Mode Active)"
        } else {
            "Minecraft is running"
        },
        100,
        100,
        true,
        None,
    );

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let profile_id = profile.id.clone();

    // Shared recent log buffer for Smart Crash Analyzer
    let recent_logs = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    for note in perf_console_notes {
        record_and_emit_log(&app, &profile_id, &note, false, &recent_logs);
    }

    if let Some(out) = stdout {
        let app_c = app.clone();
        let pid_c = profile_id.clone();
        let logs_c = std::sync::Arc::clone(&recent_logs);
        let discord_c = Arc::clone(&discord);
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                detect_discord_status_from_log(&line, &discord_c);
                record_and_emit_log(&app_c, &pid_c, &line, false, &logs_c);
            }
        });
    }

    if let Some(err) = stderr {
        let app_c = app.clone();
        let pid_c = profile_id.clone();
        let logs_c = std::sync::Arc::clone(&recent_logs);
        tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                record_and_emit_log(&app_c, &pid_c, &line, true, &logs_c);
            }
        });
    }

    // Monitor exit asynchronously without blocking IPC
    let app_exit = app.clone();
    let profile_for_crash = profile.clone();
    let discord_exit = Arc::clone(&discord);
    tokio::spawn(async move {
        let status = child.wait().await;
        if let Some(guard) = perf_guard {
            guard.restore(&app_exit);
        }
        discord_exit.clear_game_presence();
        let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
        let elapsed_secs = started_at.elapsed().as_secs();

        running_pids.lock().unwrap().remove(&profile_for_crash.id);
        let was_stopped_by_user = user_stopped_set
            .lock()
            .unwrap()
            .remove(&profile_for_crash.id);

        on_playtime(elapsed_secs);

        let _ = app_exit.emit(
            "game-status",
            serde_json::json!({
                "profileId": profile_for_crash.id,
                "status": "stopped",
                "exitCode": code,
                "elapsedSeconds": elapsed_secs
            }),
        );

        if code != 0 && !was_stopped_by_user {
            let collected = recent_logs.lock().unwrap().join("\n");
            let advice = analyze_crash_log(&profile_for_crash, code, &collected);
            let _ = app_exit.emit("game-crash", advice);
        }
    });

    Ok(())
}

fn detect_discord_status_from_log(line: &str, discord: &DiscordRpcManager) {
    if let Some((_, rest)) = line.split_once("Connecting to ") {
        let host = rest
            .split(',')
            .next()
            .unwrap_or(rest)
            .trim()
            .trim_end_matches('.');
        if !host.is_empty() && host.len() <= 48 {
            discord.update_game_sub_status(format!("Multiplayer ({host})"));
        }
    } else if line.contains("Starting integrated minecraft server") {
        discord.update_game_sub_status("Singleplayer World".to_string());
    } else if line.contains("Stopping server") && line.contains("IntegratedServer") {
        discord.update_game_sub_status("In Main Menu".to_string());
    }
}

fn supports_modern_quick_play(mc_version: &str) -> bool {
    let v = mc_version.trim();
    if v.starts_with("23w") || v.starts_with("24w") || v.starts_with("25w") || v.starts_with("26") {
        return true;
    }
    let parts: Vec<&str> = v.split(['.', '-']).collect();
    if parts.len() >= 2 {
        if let Ok(first) = parts[0].parse::<u32>() {
            if first >= 26 {
                return true;
            }
            if first == 1 {
                if let Ok(minor) = parts[1].parse::<u32>() {
                    return minor >= 20;
                }
            }
        }
    }
    false
}

fn record_and_emit_log(
    app: &AppHandle,
    profile_id: &str,
    line: &str,
    is_stderr: bool,
    buffer: &std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) {
    let level = if line.contains("/ERROR]") || line.contains("Exception") || is_stderr && line.contains("Error") {
        "ERROR"
    } else if line.contains("/WARN]") {
        "WARN"
    } else {
        "INFO"
    };

    {
        let mut guard = buffer.lock().unwrap();
        if guard.len() >= 400 {
            guard.remove(0);
        }
        guard.push(line.to_string());
    }

    let _ = app.emit(
        "game-log",
        GameLogEvent {
            profile_id: profile_id.to_string(),
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            level: level.to_string(),
            line: line.to_string(),
        },
    );
}

fn build_classpath(ver_json: &Value, paths: &LauncherPaths, mc_version: &str) -> String {
    let mut entries = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Some(libs) = ver_json.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs {
            if !evaluate_rules(lib.get("rules")) {
                continue;
            }
            let name = lib.get("name").and_then(|v| v.as_str()).unwrap_or_default();
            if name.contains("natives-windows-arm64")
                || name.contains("natives-windows-x86")
                || name.contains("natives-linux")
                || name.contains("natives-macos")
                || name.contains("natives-osx")
            {
                continue;
            }

            let rel = lib
                .pointer("/downloads/artifact/path")
                .and_then(|v| v.as_str())
                .map(PathBuf::from)
                .or_else(|| maven_to_rel_path(name));

            if let Some(r) = rel {
                let full = paths.shared_libraries.join(r);
                let s = full.to_string_lossy().to_string();
                if full.exists() && seen.insert(s.clone()) {
                    entries.push(s);
                }
            }
        }
    }

    let client_jar = paths
        .shared_versions
        .join(mc_version)
        .join(format!("{mc_version}.jar"));
    entries.push(client_jar.to_string_lossy().to_string());

    entries.join(";")
}

fn build_launch_variables(
    profile: &GameProfile,
    account: &PlayerAccount,
    paths: &LauncherPaths,
    game_dir: &Path,
    natives_dir: &Path,
    classpath: &str,
    asset_index_id: &str,
) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let uuid_nodash = account.uuid.replace('-', "");
    let token = account
        .access_token
        .clone()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "0".to_string());
    let user_type = if account.account_type == "microsoft" {
        "msa"
    } else {
        "legacy"
    };

    m.insert("auth_player_name".into(), account.username.clone());
    m.insert("version_name".into(), profile.game_version.clone());
    m.insert("game_directory".into(), game_dir.to_string_lossy().into());
    m.insert(
        "assets_root".into(),
        paths.shared_assets.to_string_lossy().into(),
    );
    m.insert(
        "game_assets".into(),
        paths.shared_assets.to_string_lossy().into(),
    );
    m.insert("assets_index_name".into(), asset_index_id.to_string());
    m.insert("auth_uuid".into(), uuid_nodash);
    m.insert("auth_access_token".into(), token.clone());
    m.insert("auth_session".into(), token);
    m.insert("clientid".into(), "0".into());
    m.insert("auth_xuid".into(), "0".into());
    m.insert("user_type".into(), user_type.into());
    m.insert("user_properties".into(), "{}".into());
    m.insert(
        "version_type".into(),
        format!("GoLauncher/{}", profile.loader.as_str()),
    );
    m.insert(
        "natives_directory".into(),
        natives_dir.to_string_lossy().into(),
    );
    m.insert("launcher_name".into(), "GoLauncher".into());
    m.insert("launcher_version".into(), env!("CARGO_PKG_VERSION").into());
    m.insert("classpath".into(), classpath.to_string());
    // Required by NeoForge / modern Forge module path JVM arguments!
    m.insert(
        "library_directory".into(),
        paths.shared_libraries.to_string_lossy().into(),
    );
    m.insert("classpath_separator".into(), ";".into());
    m
}

fn append_resolved_arg_entry(
    entry: &Value,
    vars: &HashMap<String, String>,
    out: &mut Vec<String>,
) {
    if let Some(s) = entry.as_str() {
        out.push(substitute_vars(s, vars));
        return;
    }
    if !evaluate_rules(entry.get("rules")) {
        return;
    }
    if let Some(val) = entry.get("value") {
        if let Some(s) = val.as_str() {
            out.push(substitute_vars(s, vars));
        } else if let Some(arr) = val.as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    out.push(substitute_vars(s, vars));
                }
            }
        }
    }
}

fn substitute_vars(raw: &str, vars: &HashMap<String, String>) -> String {
    let mut s = raw.to_string();
    for (k, v) in vars {
        let pat = format!("${{{k}}}");
        if s.contains(&pat) {
            s = s.replace(&pat, v);
        }
    }
    s
}

/// Smart Crash Analyzer: Parses Minecraft / Fabric / Forge / NeoForge stack traces into actionable English diagnoses!
pub fn analyze_crash_log(
    profile: &GameProfile,
    exit_code: i32,
    logs: &str,
) -> CrashReportAdvice {
    if let Ok(re) = Regex::new(r"requires .*? of ([a-zA-Z0-9_\- ]+).*?which is missing") {
        if let Some(caps) = re.captures(logs) {
            let missing_mod = caps[1].trim().to_string();
            let clean_query = if missing_mod == "fabric" || missing_mod == "fabric-api" {
                "Fabric API".to_string()
            } else {
                missing_mod.clone()
            };
            return CrashReportAdvice {
                profile_id: profile.id.clone(),
                exit_code,
                summary: format!("Missing Required Dependency: '{clean_query}'"),
                detail: format!(
                    "A mod in '{}' requires '{}', which is not currently installed.",
                    profile.name, missing_mod
                ),
                suggested_mod_query: Some(clean_query.clone()),
                suggested_action: Some(format!("Search and install {clean_query}")),
            };
        }
    }

    if let Ok(re) = Regex::new(r"Missing or unsupported mandatory dependencies:\s*Mod ID:\s*'([^']+)'") {
        if let Some(caps) = re.captures(logs) {
            let mod_id = caps[1].trim().to_string();
            return CrashReportAdvice {
                profile_id: profile.id.clone(),
                exit_code,
                summary: format!("Forge/NeoForge Missing Mandatory Dependency: '{mod_id}'"),
                detail: format!(
                    "One of your installed mods requires mod ID '{mod_id}' to start."
                ),
                suggested_mod_query: Some(mod_id.clone()),
                suggested_action: Some(format!("Search for '{mod_id}' in Add Content")),
            };
        }
    }

    if logs.contains("java.lang.OutOfMemoryError") {
        return CrashReportAdvice {
            profile_id: profile.id.clone(),
            exit_code,
            summary: "Java Out of Memory (OutOfMemoryError)".into(),
            detail: format!(
                "This installation currently allocates {} MB RAM. Try increasing memory allocation to at least {} MB in Version & Settings.",
                profile.memory_mb,
                (profile.memory_mb + 2048).min(12288)
            ),
            suggested_mod_query: None,
            suggested_action: Some("Increase RAM allocation in Installation Settings".into()),
        };
    }

    if logs.contains("UnsupportedClassVersionError") {
        return CrashReportAdvice {
            profile_id: profile.id.clone(),
            exit_code,
            summary: "Java Version Mismatch (UnsupportedClassVersionError)".into(),
            detail: "One of your mods was compiled for a newer Java runtime (e.g. a Minecraft 1.21 mod placed inside a 1.20.1 installation).".into(),
            suggested_mod_query: None,
            suggested_action: Some("Check your recently added mods for version compatibility".into()),
        };
    }

    if logs.contains("MixinApplyError") || logs.contains("MixinTransformerError") {
        return CrashReportAdvice {
            profile_id: profile.id.clone(),
            exit_code,
            summary: "Mod Mixin Conflict Detected".into(),
            detail: "Two or more mods are conflicting while patching the same game class, or a mod was built for a different Minecraft version / modloader.".into(),
            suggested_mod_query: None,
            suggested_action: Some("Try disabling recently installed mods in the Mods tab".into()),
        };
    }

    let tail: Vec<&str> = logs.lines().rev().take(12).collect();
    let mut tail_rev = tail;
    tail_rev.reverse();

    CrashReportAdvice {
        profile_id: profile.id.clone(),
        exit_code,
        summary: format!("Game exited unexpectedly (Exit Code: {exit_code})"),
        detail: if tail_rev.is_empty() {
            "No additional error output was captured.".into()
        } else {
            tail_rev.join("\n")
        },
        suggested_mod_query: None,
        suggested_action: Some("Inspect the console log below to identify the failing mod".into()),
    }
}
