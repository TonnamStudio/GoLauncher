<div align="center">

<img src="public/golauncher-icon.png" alt="GoLauncher Logo" width="112" height="112" />

# GoLauncher

**Unified Minecraft Launcher — All Mods, Modpacks, Modloaders & Cloud Sync in One Place**  
*Built by Tonnam Studio*

[![Version](https://img.shields.io/badge/version-1.2.0-10b981?style=for-the-badge)](https://github.com/TonnamStudio/GoLauncher)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0ea5e9?style=for-the-badge)](installer/GoLauncher_1.2.0_x64-setup.exe)
[![Built With](https://img.shields.io/badge/Tauri%20v2-Rust%20%2B%20React%2019-f59e0b?style=for-the-badge)](https://v2.tauri.app/)
[![Companion App](https://img.shields.io/badge/Android-GoLauncher%20Mobile-8b5cf6?style=for-the-badge)](https://github.com/TonnamStudio/GoLauncher-Mobile)
[![Support](https://img.shields.io/badge/Support-Donate%20%E2%9D%A4-ec4899?style=for-the-badge)](https://ezdn.link/tonnamlnwza007)

[**⬇ Download GoLauncher 1.2.0 Setup (.exe)**](https://github.com/TonnamStudio/GoLauncher/raw/main/installer/GoLauncher_1.2.0_x64-setup.exe) · [**GitHub Releases**](https://github.com/TonnamStudio/GoLauncher/releases) · [**GoLauncher Mobile (Android)**](https://github.com/TonnamStudio/GoLauncher-Mobile) · [**💖 Support / Donate THB Only**](https://ezdn.link/tonnamlnwza007) · [**Report an Issue**](https://github.com/TonnamStudio/GoLauncher/issues)

</div>

---

## ✨ Overview

**GoLauncher** is a fast, lightweight, all-in-one Minecraft: Java Edition Launcher built with **Tauri v2 (Rust)** and **React 19**. It combines the clean two-pane workflow of **CurseForge** and **Prism Launcher** with **1-Click Google Drive Cloud Sync**, letting you seamlessly sync your installations, mods, configs, map data, and worlds across **PC ↔ PC** and **PC ↔ Android** (with [GoLauncher Mobile](https://github.com/TonnamStudio/GoLauncher-Mobile)).

---

## 🚀 Key Features

| Feature | Description |
| :--- | :--- |
| **⚡ Performance Mode (Zero-Visual-Loss Optimizer)** | One-click Performance Mode switch in the sidebar & Settings engineered to push older/low-end laptops (such as 1st-gen Intel Core i5) and desktops to maximum FPS — **without downloading any mods and without changing any in-game graphics or resolution settings**. Locks Windows NT Kernel timer to `0.5 ms`, switches to Ultimate/High Performance Power Plan, disables Windows EcoQoS Power Throttling & Xbox Game Bar DVR, boosts Minecraft JVM to `HIGH_PRIORITY_CLASS`, enables extreme HotSpot C2 JIT (`AlwaysActAsServerClassMachine`, `-DontCompileHugeMethods`, `TrustFinalNonStaticFields`, `UseVectorCmov`, `MaxInlineLevel=15`), uses Zero-Barrier `ParallelGC` (or Generational ZGC) + `LWJGL NoChecks`, registers High-Performance GPU + disables DWM Fullscreen Optimizations, and temporarily throttles & trims RAM of background apps (Chrome/Edge/Discord/OneDrive/WebView2). Every OS setting is cleanly restored when Minecraft exits. |
| **👕 3D Skin & Cape Manager** | Interactive 360° 3D Minecraft character viewer (Classic 4px & Slim 3px models + live Cape rendering), direct `.png` skin upload & official Mojang Cape switcher, username skin importer, and local Skin Wardrobe. |
| **🛡️ Pre-Launch Mod Conflict Checker** | Scans `fabric.mod.json`, `quilt.mod.json`, `neoforge.mods.toml`, `mods.toml`, and nested JiJ JARs before launching to catch mod conflicts (`breaks`), missing mandatory dependencies, and loader mismatches with 1-click Disable or Install fixes. |
| **🌍 Live Server Status & 1-Click Join** | Native Minecraft Server List Ping (TCP + DNS SRV) displaying real-time Online/Offline status, player counts, ping latency (ms), server favicon, and MOTD directly inside each installation with 1-click Join. |
| **☁️ 1-Click Google Drive Cloud Sync** | Sign in with Google in one click and sync installations to `My Drive / GoLauncher Sync` across **PC ↔ PC** and **PC ↔ Mobile**. Smart Sync packs your manifest, game settings (`options.txt`, `servers.dat`, `hotbar.nbt`), mod configs, mod data (Xaero's Map/Waypoints, JourneyMap, VoxelMap, schematics, etc.), custom local mods, and optional Worlds (`saves/`), while re-downloading Modrinth/CurseForge mods directly from official CDNs to save 90%+ Drive space. |
| **🌐 Unified Content Hub** | Search and install **Mods, Modpacks, Resource Packs, Shaders, Worlds & Datapacks** from **Modrinth + CurseForge + GitHub Releases** simultaneously with Cross-Platform Deduplication and specific version selection. |
| **🔗 Cross-Source Dependencies** | Automatically resolves and downloads required mod dependencies across platforms. |
| **⚙️ Every Modloader & Version** | Native launch engine for **Vanilla, Fabric, Quilt, NeoForge, and Forge** — supporting legacy `1.8.9` / `1.12.2` through `1.21.x` and **Minecraft `26.x+`**. |
| **☕ Auto-Java Runtime Manager** | Automatically detects or downloads **Java 8, Java 17, Java 21, and Java 25** (Eclipse Adoptium Temurin) matched to each Minecraft version. |
| **📦 Prism & Modpack Importer** | Import Modrinth `.mrpack`, CurseForge `.zip`, or existing **Prism Launcher / MultiMC** instances in one click — preserving custom icons, RAM allocation, and embedded `.jar` mod icons. |
| **🔐 1-Click Microsoft & Offline Auth** | Sign in with an official Microsoft account via native popup (zero Client ID setup required), or create deterministic UUID v3 Offline accounts. |
| **🎮 Discord Rich Presence** | Live Discord status displaying your active GoLauncher workspace, installed mod count, modpack icon, and Singleplayer or Multiplayer server activity. |
| **⚡ 64-Thread Async Downloader** | High-speed parallel downloader with `SHA-1` / `SHA-512` verification, CurseForge `Murmur2` fingerprinting, and real-time `MB/s` speed telemetry. |
| **🛠️ Smart Crash Analyzer** | Live game log console that diagnoses missing dependencies, Java version mismatches, Mixin conflicts, and `OutOfMemoryError` with actionable one-click fixes. |
| **🔄 1-Click Self-Updater** | Built-in GitHub auto-updater downloads new releases and restarts GoLauncher hands-free. |

---

## ☁️ How Cloud Sync (PC ↔ PC & PC ↔ Mobile) Works

1. Open the **Cloud Sync** tab in the left sidebar and click **Sign in with Google**.
2. Click **Upload** (or **Update Cloud**) on any installation — toggle **Include Worlds** if you also want to sync your `saves/` folder.
3. On another PC running **GoLauncher** or an Android phone running [**GoLauncher Mobile**](https://github.com/TonnamStudio/GoLauncher-Mobile), sign in with the same Google account and click **Download / Sync Down**.
4. GoLauncher automatically restores your settings, mod configs, map/waypoint data, servers, custom mods, and worlds, while preserving each device's own RAM and renderer settings!

---

## 📥 Installation

1. Download [**`GoLauncher_1.2.0_x64-setup.exe`**](https://github.com/TonnamStudio/GoLauncher/raw/main/installer/GoLauncher_1.2.0_x64-setup.exe) (or grab the latest installer from [**Releases**](https://github.com/TonnamStudio/GoLauncher/releases)).
2. Run the setup executable — GoLauncher installs per-user with no admin friction and creates Desktop & Start Menu shortcuts automatically.
3. Future updates can be installed directly inside GoLauncher in a single click using the **Update** button in the bottom-left sidebar.

---

## 🛠️ Tech Stack

- **Core Engine (Backend)**: Rust (`tokio`, `reqwest` with `rustls`, `rusqlite` bundled WAL SQLite, `zip`, `sha1`/`sha2`, Google OAuth 2.0 PKCE + Drive v3 Resumable Upload API, Windows Named Pipe Discord IPC)
- **Desktop Runtime**: Tauri v2 (`WebView2`)
- **Frontend UI**: React 19, TypeScript, Zustand, Tailwind CSS v4, Lucide Icons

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
# (Optional: set GOLAUNCHER_GOOGLE_CLIENT_ID & GOLAUNCHER_GOOGLE_CLIENT_SECRET for built-in 1-click Google Drive Sync)
npx.cmd tauri build
```

Compiled installers are generated at:
- `src-tauri/target/release/bundle/nsis/GoLauncher_<version>_x64-setup.exe`
- `src-tauri/target/release/bundle/msi/GoLauncher_<version>_x64_en-US.msi`

---

## 🔄 Publishing Updates (Maintainers)

GoLauncher checks **both** `version.json` on the `main` branch and **GitHub Releases**:

1. Bump `"version"` in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Build the new installer via `npx.cmd tauri build` and copy it to `release-installer/`.
3. Run `./publish-to-github-folder.ps1` to automatically update `version.json`, `README.md`, and `installer/GoLauncher_<version>_x64-setup.exe` in the GitHub repository folder, then **Commit & Push** via GitHub Desktop (or push a `v*` tag to trigger `.github/workflows/release.yml`).

---

## 💖 Support the Developer

If you enjoy using **GoLauncher** and want to support ongoing development, performance improvements, and cross-platform updates:

[![Support Tonnam Studio](https://img.shields.io/badge/Support%20on%20EZDonate-tonnamlnwza007-ec4899?style=for-the-badge&logo=heart)](https://ezdn.link/tonnamlnwza007)

👉 **Donate / Support here:** https://ezdn.link/tonnamlnwza007

---

## 📄 License

Distributed under the license specified in [`LICENSE`](LICENSE).  
Crafted by **Tonnam Studio**.
