use crate::models::{
    ContentType, GameProfile, InstalledContent, LauncherSettings, ModLoaderType, PlayerAccount,
};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;
use sysinfo::System;

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn open(db_path: &Path, data_dir_str: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS profiles (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 slug TEXT NOT NULL UNIQUE,
                 game_version TEXT NOT NULL,
                 loader TEXT NOT NULL,
                 loader_version TEXT,
                 preset_tag TEXT,
                 icon TEXT,
                 memory_mb INTEGER NOT NULL DEFAULT 4096,
                 jvm_args TEXT,
                 java_path TEXT,
                 last_played TEXT,
                 created_at TEXT NOT NULL,
                 playtime_seconds INTEGER NOT NULL DEFAULT 0,
                 sort_order INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS accounts (
                 id TEXT PRIMARY KEY,
                 username TEXT NOT NULL,
                 uuid TEXT NOT NULL,
                 account_type TEXT NOT NULL,
                 access_token TEXT,
                 refresh_token TEXT,
                 expires_at INTEGER,
                 skin_url TEXT,
                 is_active INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS installed_content (
                 id TEXT PRIMARY KEY,
                 profile_id TEXT NOT NULL,
                 content_type TEXT NOT NULL,
                 name TEXT NOT NULL,
                 file_name TEXT NOT NULL,
                 version_name TEXT NOT NULL,
                 source TEXT NOT NULL,
                 source_project_id TEXT,
                 source_version_id TEXT,
                 sha512 TEXT,
                 murmur2 INTEGER,
                 icon_url TEXT,
                 author TEXT,
                 modified_at TEXT,
                 enabled INTEGER NOT NULL DEFAULT 1,
                 FOREIGN KEY(profile_id) REFERENCES profiles(id) ON DELETE CASCADE
             );",
        )?;
        // Seamless migrations for existing databases
        let _ = conn.execute("ALTER TABLE installed_content ADD COLUMN modified_at TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE profiles ADD COLUMN playtime_seconds INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE profiles ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute("ALTER TABLE profiles ADD COLUMN sync_uuid TEXT", []);
        let _ = conn.execute(
            "UPDATE profiles SET sync_uuid = id WHERE sync_uuid IS NULL OR sync_uuid = ''",
            [],
        );
        let _ = conn.execute("ALTER TABLE profiles ADD COLUMN group_name TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE profiles ADD COLUMN auto_backup_worlds INTEGER NOT NULL DEFAULT 0",
            [],
        );

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.ensure_defaults(data_dir_str)?;
        Ok(db)
    }

    fn ensure_defaults(&self, data_dir_str: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();

        // Seed default settings if empty (only refresh RAM, not all processes/disks, for <5ms startup!)
        let mut sys = System::new();
        sys.refresh_memory();
        let total_mb = (sys.total_memory() / (1024 * 1024)) as u32;
        let recommended_mb = ((total_mb / 2).clamp(2048, 8192) / 512) * 512;

        let defaults = [
            ("default_memory_mb", recommended_mb.to_string()),
            ("max_concurrent_downloads", "48".to_string()),
            (
                "curseforge_api_key",
                std::env::var("CURSEFORGE_API_KEY").unwrap_or_default(),
            ),
            (
                "microsoft_client_id",
                std::env::var("MICROSOFT_CLIENT_ID").unwrap_or_default(),
            ),
            ("close_on_launch", "false".to_string()),
            ("auto_install_dependencies", "true".to_string()),
            ("enable_discord_rpc", "true".to_string()),
            ("discord_client_id", String::new()),
            (
                "custom_jvm_args",
                "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC".to_string(),
            ),
            ("data_dir", data_dir_str.to_string()),
            ("performance_mode", "false".to_string()),
            ("perf_gc_profile", "max_fps".to_string()),
            ("perf_throttle_background", "true".to_string()),
            ("perf_minimize_launcher", "true".to_string()),
        ];

        for (k, v) in defaults {
            conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?1, ?2)",
                params![k, v],
            )?;
        }

        // Do not seed any preset profiles; users create or import their own Installations (CurseForge / Prism style)

        // Seed a default Offline account if none exist so user can test immediately
        let account_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        if account_count == 0 {
            let username = "Player";
            let offline_uuid = crate_offline_uuid(username);
            conn.execute(
                "INSERT INTO accounts (id, username, uuid, account_type, is_active)
                 VALUES (?1, ?2, ?3, 'offline', 1)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    username,
                    offline_uuid,
                ],
            )?;
        }

        Ok(())
    }

    pub fn get_settings(&self) -> anyhow::Result<LauncherSettings> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;

        let mut map = std::collections::HashMap::new();
        for r in rows.flatten() {
            map.insert(r.0, r.1);
        }

        let mut sys = System::new();
        sys.refresh_memory();
        let total_system_memory_mb = ((sys.total_memory() / (1024 * 1024)) as u32).max(4096);

        Ok(LauncherSettings {
            default_memory_mb: map
                .get("default_memory_mb")
                .and_then(|v| v.parse().ok())
                .unwrap_or(4096),
            max_concurrent_downloads: map
                .get("max_concurrent_downloads")
                .and_then(|v| v.parse().ok())
                .unwrap_or(48),
            curseforge_api_key: map.get("curseforge_api_key").cloned().unwrap_or_default(),
            microsoft_client_id: map.get("microsoft_client_id").cloned().unwrap_or_default(),
            close_on_launch: map
                .get("close_on_launch")
                .map(|v| v == "true")
                .unwrap_or(false),
            auto_install_dependencies: map
                .get("auto_install_dependencies")
                .map(|v| v != "false")
                .unwrap_or(true),
            enable_discord_rpc: map
                .get("enable_discord_rpc")
                .map(|v| v != "false")
                .unwrap_or(true),
            discord_client_id: map.get("discord_client_id").cloned().unwrap_or_default(),
            custom_jvm_args: map.get("custom_jvm_args").cloned().unwrap_or_default(),
            data_dir: map.get("data_dir").cloned().unwrap_or_default(),
            total_system_memory_mb,
            performance_mode: map
                .get("performance_mode")
                .map(|v| v == "true")
                .unwrap_or(false),
            perf_gc_profile: map
                .get("perf_gc_profile")
                .cloned()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "max_fps".to_string()),
            perf_throttle_background: map
                .get("perf_throttle_background")
                .map(|v| v != "false")
                .unwrap_or(true),
            perf_minimize_launcher: map
                .get("perf_minimize_launcher")
                .map(|v| v != "false")
                .unwrap_or(true),
        })
    }

    pub fn save_settings(&self, s: &LauncherSettings) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        let entries = [
            ("default_memory_mb", s.default_memory_mb.to_string()),
            (
                "max_concurrent_downloads",
                s.max_concurrent_downloads.to_string(),
            ),
            ("curseforge_api_key", s.curseforge_api_key.clone()),
            ("microsoft_client_id", s.microsoft_client_id.clone()),
            ("close_on_launch", s.close_on_launch.to_string()),
            (
                "auto_install_dependencies",
                s.auto_install_dependencies.to_string(),
            ),
            ("enable_discord_rpc", s.enable_discord_rpc.to_string()),
            ("discord_client_id", s.discord_client_id.clone()),
            ("custom_jvm_args", s.custom_jvm_args.clone()),
            ("performance_mode", s.performance_mode.to_string()),
            ("perf_gc_profile", s.perf_gc_profile.clone()),
            (
                "perf_throttle_background",
                s.perf_throttle_background.to_string(),
            ),
            (
                "perf_minimize_launcher",
                s.perf_minimize_launcher.to_string(),
            ),
        ];
        for (k, v) in entries {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        Ok(())
    }

    pub fn get_raw_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get::<_, String>(0),
        )
        .ok()
    }

    pub fn set_raw_setting(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_profile_by_sync_uuid(&self, sync_uuid: &str) -> Option<GameProfile> {
        let profiles = self.list_profiles().ok()?;
        profiles
            .into_iter()
            .find(|p| p.sync_uuid.as_deref() == Some(sync_uuid) || p.id == sync_uuid)
    }

    pub fn set_profile_sync_uuid(&self, profile_id: &str, sync_uuid: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE profiles SET sync_uuid = ?1 WHERE id = ?2",
            params![sync_uuid, profile_id],
        )?;
        Ok(())
    }

    pub fn list_profiles(&self) -> anyhow::Result<Vec<GameProfile>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT p.id, p.name, p.slug, p.game_version, p.loader, p.loader_version, p.preset_tag,
                    p.icon, p.memory_mb, p.jvm_args, p.java_path, p.last_played, p.created_at,
                    COALESCE(p.playtime_seconds, 0), COALESCE(p.sort_order, 0),
                    (SELECT COUNT(*) FROM installed_content ic WHERE ic.profile_id = p.id AND ic.content_type = 'mod') as mod_count,
                    COALESCE(NULLIF(p.sync_uuid, ''), p.id) as sync_uuid,
                    p.group_name,
                    COALESCE(p.auto_backup_worlds, 0)
             FROM profiles p
             ORDER BY p.sort_order ASC, COALESCE(p.last_played, p.created_at) DESC",
        )?;
        let iter = stmt.query_map([], |row| {
            let loader_str: String = row.get(4)?;
            Ok(GameProfile {
                id: row.get(0)?,
                name: row.get(1)?,
                slug: row.get(2)?,
                game_version: row.get(3)?,
                loader: ModLoaderType::from_str_lossy(&loader_str),
                loader_version: row.get(5)?,
                preset_tag: row.get(6)?,
                icon: row.get(7)?,
                memory_mb: row.get(8)?,
                jvm_args: row.get(9)?,
                java_path: row.get(10)?,
                last_played: row.get(11)?,
                created_at: row.get(12)?,
                playtime_seconds: row.get::<_, i64>(13)?.max(0) as u64,
                sort_order: row.get(14)?,
                mod_count: row.get::<_, i64>(15)? as usize,
                sync_uuid: row.get(16)?,
                group_name: row.get(17)?,
                auto_backup_worlds: row.get::<_, i64>(18).unwrap_or(0) != 0,
            })
        })?;
        Ok(iter.filter_map(Result::ok).collect())
    }

    pub fn set_profile_group(
        &self,
        id: &str,
        group_name: Option<String>,
    ) -> anyhow::Result<GameProfile> {
        let clean = group_name
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty());
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE profiles SET group_name = ?1 WHERE id = ?2",
                params![clean, id],
            )?;
        }
        self.get_profile(id)
    }

    pub fn set_profile_auto_backup(
        &self,
        id: &str,
        enabled: bool,
    ) -> anyhow::Result<GameProfile> {
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE profiles SET auto_backup_worlds = ?1 WHERE id = ?2",
                params![if enabled { 1 } else { 0 }, id],
            )?;
        }
        self.get_profile(id)
    }

    pub fn get_profile(&self, id: &str) -> anyhow::Result<GameProfile> {
        let profiles = self.list_profiles()?;
        profiles
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| anyhow::anyhow!("Installation not found ({id})"))
    }

    pub fn create_profile(
        &self,
        name: &str,
        game_version: &str,
        loader: ModLoaderType,
        loader_version: Option<String>,
        preset_tag: Option<String>,
        icon: Option<String>,
        memory_mb: u32,
    ) -> anyhow::Result<GameProfile> {
        let id = uuid::Uuid::new_v4().to_string();
        let base_slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let clean_slug = if base_slug.is_empty() {
            format!("profile-{}", &id[..8])
        } else {
            format!("{}-{}", base_slug, &id[..6])
        };
        let now = chrono::Utc::now().to_rfc3339();

        {
            let conn = self.conn.lock().unwrap();
            let min_order: i64 = conn
                .query_row("SELECT COALESCE(MIN(sort_order), 0) - 1 FROM profiles", [], |r| {
                    r.get(0)
                })
                .unwrap_or(0);
            conn.execute(
                "INSERT INTO profiles (id, name, slug, game_version, loader, loader_version, preset_tag, icon, memory_mb, created_at, sort_order, sync_uuid)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    id,
                    name,
                    clean_slug,
                    game_version,
                    loader.as_str(),
                    loader_version,
                    preset_tag,
                    icon,
                    memory_mb,
                    now,
                    min_order,
                    id
                ],
            )?;
        }
        self.get_profile(&id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_profile_full(
        &self,
        id: &str,
        name: &str,
        game_version: &str,
        loader: ModLoaderType,
        loader_version: Option<String>,
        icon: Option<String>,
        memory_mb: u32,
        jvm_args: Option<String>,
        java_path: Option<String>,
    ) -> anyhow::Result<GameProfile> {
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "UPDATE profiles
                 SET name = ?1, game_version = ?2, loader = ?3, loader_version = ?4,
                     icon = COALESCE(?5, icon), memory_mb = ?6, jvm_args = ?7, java_path = ?8
                 WHERE id = ?9",
                params![
                    name,
                    game_version,
                    loader.as_str(),
                    loader_version,
                    icon,
                    memory_mb,
                    jvm_args,
                    java_path,
                    id
                ],
            )?;
        }
        self.get_profile(id)
    }

    pub fn touch_profile_last_played(&self, id: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE profiles SET last_played = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn add_profile_playtime(&self, id: &str, elapsed_secs: u64) -> anyhow::Result<()> {
        if elapsed_secs == 0 {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE profiles SET playtime_seconds = COALESCE(playtime_seconds, 0) + ?1 WHERE id = ?2",
            params![elapsed_secs as i64, id],
        )?;
        Ok(())
    }

    pub fn reorder_profiles(&self, ordered_ids: &[String]) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        for (idx, pid) in ordered_ids.iter().enumerate() {
            conn.execute(
                "UPDATE profiles SET sort_order = ?1 WHERE id = ?2",
                params![idx as i64, pid],
            )?;
        }
        Ok(())
    }

    pub fn delete_profile(&self, id: &str) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let slug: Option<String> = conn
            .query_row("SELECT slug FROM profiles WHERE id = ?1", params![id], |r| {
                r.get(0)
            })
            .ok();
        conn.execute("DELETE FROM profiles WHERE id = ?1", params![id])?;
        Ok(slug)
    }

    pub fn list_accounts(&self) -> anyhow::Result<Vec<PlayerAccount>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, username, uuid, account_type, access_token, refresh_token, expires_at, skin_url, is_active
             FROM accounts ORDER BY is_active DESC, username ASC",
        )?;
        let iter = stmt.query_map([], |row| {
            Ok(PlayerAccount {
                id: row.get(0)?,
                username: row.get(1)?,
                uuid: row.get(2)?,
                account_type: row.get(3)?,
                access_token: row.get(4)?,
                refresh_token: row.get(5)?,
                expires_at: row.get(6)?,
                skin_url: row.get(7)?,
                is_active: row.get::<_, i64>(8)? != 0,
            })
        })?;
        Ok(iter.filter_map(Result::ok).collect())
    }

    pub fn upsert_account(&self, acc: &PlayerAccount) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        if acc.is_active {
            conn.execute("UPDATE accounts SET is_active = 0", [])?;
        }
        conn.execute(
            "INSERT INTO accounts (id, username, uuid, account_type, access_token, refresh_token, expires_at, skin_url, is_active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               username = excluded.username,
               uuid = excluded.uuid,
               access_token = excluded.access_token,
               refresh_token = excluded.refresh_token,
               expires_at = excluded.expires_at,
               skin_url = excluded.skin_url,
               is_active = excluded.is_active",
            params![
                acc.id,
                acc.username,
                acc.uuid,
                acc.account_type,
                acc.access_token,
                acc.refresh_token,
                acc.expires_at,
                acc.skin_url,
                if acc.is_active { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn set_active_account(&self, id: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("UPDATE accounts SET is_active = 0", [])?;
        conn.execute("UPDATE accounts SET is_active = 1 WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn delete_account(&self, id: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_installed_content(&self, profile_id: &str) -> anyhow::Result<Vec<InstalledContent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, profile_id, content_type, name, file_name, version_name, source,
                    source_project_id, source_version_id, sha512, murmur2, icon_url, author, modified_at, enabled
             FROM installed_content
             WHERE profile_id = ?1
             ORDER BY name COLLATE NOCASE ASC",
        )?;
        let iter = stmt.query_map(params![profile_id], |row| {
            let ct: String = row.get(2)?;
            Ok(InstalledContent {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                content_type: ContentType::from_str_lossy(&ct),
                name: row.get(3)?,
                file_name: row.get(4)?,
                version_name: row.get(5)?,
                source: row.get(6)?,
                source_project_id: row.get(7)?,
                source_version_id: row.get(8)?,
                sha512: row.get(9)?,
                murmur2: row.get::<_, Option<i64>>(10)?.map(|v| v as u32),
                icon_url: row.get(11)?,
                author: row.get(12)?,
                modified_at: row.get(13)?,
                enabled: row.get::<_, i64>(14)? != 0,
                has_update: false,
                latest_version_id: None,
                latest_version_name: None,
                latest_source: None,
            })
        })?;
        Ok(iter.filter_map(Result::ok).collect())
    }

    pub fn upsert_installed_content(&self, item: &InstalledContent) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        // Replace existing record if same profile + project_id or same file_name
        if let Some(pid) = &item.source_project_id {
            conn.execute(
                "DELETE FROM installed_content WHERE profile_id = ?1 AND source = ?2 AND source_project_id = ?3",
                params![item.profile_id, item.source, pid],
            )?;
        }
        conn.execute(
            "DELETE FROM installed_content WHERE profile_id = ?1 AND file_name = ?2",
            params![item.profile_id, item.file_name],
        )?;

        conn.execute(
            "INSERT INTO installed_content
             (id, profile_id, content_type, name, file_name, version_name, source, source_project_id, source_version_id, sha512, murmur2, icon_url, author, modified_at, enabled)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                item.id,
                item.profile_id,
                item.content_type.as_str(),
                item.name,
                item.file_name,
                item.version_name,
                item.source,
                item.source_project_id,
                item.source_version_id,
                item.sha512,
                item.murmur2.map(|v| v as i64),
                item.icon_url,
                item.author,
                item.modified_at,
                if item.enabled { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn update_installed_enabled(
        &self,
        id: &str,
        file_name: &str,
        enabled: bool,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE installed_content SET file_name = ?1, enabled = ?2 WHERE id = ?3",
            params![file_name, if enabled { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete_installed_content(&self, id: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM installed_content WHERE id = ?1", params![id])?;
        Ok(())
    }
}

pub fn crate_offline_uuid(username: &str) -> String {
    use md5::{Digest, Md5};
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    // Set UUID v3 (MD5) bits per Mojang standard
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(bytes).to_string()
}
