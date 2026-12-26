# GoLauncher 1.0 — Unified Minecraft Launcher

**GoLauncher 1.0** is an all-in-one Minecraft Launcher built with **Tauri v2 (Rust) + React 19 + TypeScript + Tailwind CSS v4 + SQLite** featuring a sleek **CurseForge × Prism Launcher** two-pane workflow.

## Key Features
- **Unified Content Hub**: Search and install Mods, Modpacks (`.mrpack` & CurseForge `.zip` with version selection), Resource Packs, Shaders, Worlds, and Datapacks from **Modrinth + CurseForge + GitHub Releases** simultaneously with Cross-Platform Deduplication.
- **Cross-Source Dependency Resolver**: Automatically downloads required mod dependencies across platforms.
- **All Modloaders & Versions**: Full support for **Vanilla, Fabric, Quilt, NeoForge, and Forge** across legacy and latest Minecraft releases (including **Minecraft 26.x+** with automatic **Java 25** installation).
- **Prism Launcher / MultiMC Importer**: Import existing instances (including custom icons, modloaders, memory settings, and `.jar` mod icons/metadata) in one click.
- **1-Click Microsoft Popup Login & Offline Mode**: Sign in with Microsoft out-of-the-box with zero Client ID configuration, or create deterministic UUID v3 offline accounts.
- **GitHub Releases Auto-Updater**: Automatically checks `TonnamStudio/GoLauncher` GitHub Releases on startup and downloads/launches newer Windows installers in one click.

## Building Installers (`GoLauncher 1.0`)
```powershell
npx.cmd tauri build
```
Produces:
- `src-tauri\target\release\bundle\nsis\GoLauncher_1.0.0_x64-setup.exe`
- `src-tauri\target\release\bundle\msi\GoLauncher_1.0.0_x64_en-US.msi`

## Publishing Auto-Updates via GitHub
1. Bump `"version"` in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` (e.g. `1.0.1`).
2. Commit and push a version tag:
   ```powershell
   git add .
   git commit -m "Release GoLauncher v1.0.1"
   git tag v1.0.1
   git push origin main --tags
   ```
3. `.github/workflows/release.yml` will automatically build the Windows NSIS Setup `.exe` & `.msi` and publish them to **GitHub Releases**, or you can manually upload `GoLauncher_1.0.1_x64-setup.exe` to a new GitHub Release tagged `v1.0.1`.
