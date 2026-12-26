<div align="center">

<img src="public/golauncher-icon.png" alt="GoLauncher Logo" width="112" height="112" />

# GoLauncher

**Unified Minecraft Launcher — All Mods, Modpacks & Modloaders in One Place**  
*พัฒนาโดย Tonnam Studio • รวมมอดทุกแหล่งและทุก Modloader ไว้ในที่เดียว*

[![Version](https://img.shields.io/badge/version-1.0.2-10b981?style=for-the-badge)](https://github.com/TonnamStudio/GoLauncher)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0ea5e9?style=for-the-badge)](installer/GoLauncher_1.0.2_x64-setup.exe)
[![Built With](https://img.shields.io/badge/Tauri%20v2-Rust%20%2B%20React%2019-f59e0b?style=for-the-badge)](https://v2.tauri.app/)

[**⬇ Download GoLauncher 1.0.2 Setup (.exe)**](https://github.com/TonnamStudio/GoLauncher/raw/main/installer/GoLauncher_1.0.2_x64-setup.exe) · [**GitHub Releases**](https://github.com/TonnamStudio/GoLauncher/releases) · [**Report Issue**](https://github.com/TonnamStudio/GoLauncher/issues)

</div>

---

## ✨ Overview

**GoLauncher** is a fast, lightweight, all-in-one Minecraft Launcher built with **Tauri v2 (Rust)** and **React 19**, combining the streamlined two-pane workflow of **CurseForge** and **Prism Launcher** without bloat.

**GoLauncher** คือ Minecraft Launcher ความเร็วสูงที่พัฒนาด้วย **Rust + Tauri v2** ออกแบบให้ใช้งานง่ายแบบ 2 หน้าต่าง (คล้าย CurseForge ผสม Prism Launcher) รองรับการค้นหาและลงมอดข้ามค่ายพร้อมกันทุกแหล่ง รองรับทุก Modloader ล็อกอินไอดีแท้ Microsoft ในคลิกเดียว แสดงสถานะบน Discord และมีระบบอัปเดตตัวโปรแกรมอัตโนมัติผ่าน GitHub

---

## 🚀 Key Features

| Feature | Description |
| :--- | :--- |
| **🌐 Unified Content Hub** | Search and install **Mods, Modpacks, Resource Packs, Shaders, Worlds & Datapacks** from **Modrinth + CurseForge + GitHub Releases** simultaneously with Cross-Platform Deduplication and version selection. |
| **🔗 Cross-Source Dependencies** | Automatically resolves and installs required mod dependencies across platforms. |
| **⚙️ Every Modloader & Version** | Native launch engine for **Vanilla, Fabric, Quilt, NeoForge, and Forge** — from legacy `1.8.9` / `1.12.2` to `1.21.x` and **Minecraft `26.x+`**. |
| **☕ Auto-Java Runtime Manager** | Automatically detects or installs **Java 8, Java 17, Java 21, and Java 25** (Eclipse Adoptium Temurin) matched to each Minecraft version. |
| **📦 Prism & Modpack Importer** | Import Modrinth `.mrpack`, CurseForge `.zip`, or existing **Prism Launcher / MultiMC** instances in one click — preserving custom icons, memory settings, and embedded `.jar` mod icons. |
| **🔐 1-Click Microsoft & Offline Auth** | Sign in with your official Microsoft account via native popup (zero Client ID setup required), or create deterministic UUID v3 Offline profiles. |
| **🎮 Discord Rich Presence** | Live Discord status showing your active GoLauncher workspace, installed mod count, modpack icon, and whether you are playing Singleplayer or Multiplayer. |
| **⚡ 64-Thread Async Downloader** | High-speed parallel downloader with `SHA-1` / `SHA-512` verification, CurseForge `Murmur2` fingerprinting, and live `MB/s` speed telemetry. |
| **🛠️ Smart Crash Analyzer** | Real-time game log console that diagnoses missing dependencies, Java mismatches, Mixin conflicts, and `OutOfMemoryError` with one-click fixes. |
| **🔄 1-Click Self-Updater** | Built-in GitHub auto-updater downloads new releases and restarts GoLauncher hands-free. |

---

## 📥 Installation

1. Download [**`GoLauncher_1.0.2_x64-setup.exe`**](https://github.com/TonnamStudio/GoLauncher/raw/main/installer/GoLauncher_1.0.2_x64-setup.exe) (or grab the latest installer from [**Releases**](https://github.com/TonnamStudio/GoLauncher/releases)).
2. Run the setup installer — GoLauncher installs per-user with zero admin hassle and creates Desktop & Start Menu shortcuts.
3. Future updates can be installed directly inside GoLauncher with a single click via the **Update** button in the bottom-left sidebar.

---

## 🛠️ Tech Stack

- **Backend / Core Engine**: Rust (`tokio`, `reqwest` with `rustls`, `rusqlite` bundled WAL SQLite, `zip`, `sha1`/`sha2`, Windows Named Pipe Discord IPC)
- **Desktop Framework**: Tauri v2 (`WebView2`)
- **Frontend**: React 19, TypeScript, Zustand, Tailwind CSS v4, Lucide Icons

---

## 💻 Building from Source

### Prerequisites
- **Node.js** 20+
- **Rust** (`stable` toolchain)

### Commands
```powershell
# Install frontend dependencies
npm.cmd install

# Start in development mode (hot-reload)
npm.cmd run tauri dev

# Run Rust backend unit tests
cargo test --manifest-path src-tauri/Cargo.toml --lib

# Build optimized Windows installers (.exe & .msi)
npx.cmd tauri build
```

Built installers are output to:
- `src-tauri/target/release/bundle/nsis/GoLauncher_<version>_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/GoLauncher_<version>_x64_en-US.msi`

---

## 🔄 Publishing Updates (Maintainers)

GoLauncher checks **both** `version.json` on the `main` branch and **GitHub Releases**:

1. Update `"version"` in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Build the new installer with `npx.cmd tauri build` and copy it to `release-installer/`.
3. Run `./publish-to-github-folder.ps1` to sync `version.json`, `README.md`, and `installer/GoLauncher_<version>_x64-setup.exe` into the GitHub repo folder, then **Commit & Push** via GitHub Desktop (or push a `v*` tag to trigger `.github/workflows/release.yml`).

---

## 📄 License

Distributed under the license specified in [`LICENSE`](LICENSE).  
Crafted by **Tonnam Studio**.
