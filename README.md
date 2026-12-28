# Minecrust

A lightweight Minecraft launcher for Windows built with Rust, Tauri 2, and React.

![Minecrust screenshot](docs/screenshot.jpg)

I wanted a launcher that opens fast, stays out of the way while playing, and handles vanilla plus modded setups without Electron bloat.

## Download

Grab the latest `minecrust.exe` from [Releases](https://github.com/ayush019z/minecrust/releases) (Windows 10/11 x64). Windows 11 already includes WebView2.

## What works

- **Instances** — create, duplicate, delete, and manage separate game folders, RAM limits, and Java runtimes. Right-click any card for quick actions.
- **Always up to date** — pulls Mojang's `version_manifest_v2.json` on startup and keeps your unplayed default `Latest Release` instance synced to the newest release.
- **Mod loaders** — auto-installs **Fabric**, **NeoForge**, and **Forge** alongside vanilla, with SHA-1 verification on Mojang downloads.
- **Modrinth browser** — search and install mods, shaders, and resource packs filtered to the selected instance's version and loader. Also lists and deletes files in `mods/`, `shaderpacks/`, and `resourcepacks/`.
- **Java management** — detects local JDK installs on Windows and can download Eclipse Temurin (JDK 8, 17, or 21) into `%APPDATA%\minecrust\java` without admin privileges.
- **Accounts** — offline mode out of the box, plus Microsoft Device Code OAuth (requires your own Azure Entra ID app Client ID with public client flows enabled). Includes a draggable 3D skin viewer via `skinview3d`.
- **Console & Settings** — live stdout/stderr stream, one-click log copy, and an option to hide the launcher while Minecraft is running.

## Data location

Everything is stored under `%APPDATA%\minecrust\`:

- `instances/` — isolated game directories
- `versions/`, `libraries/`, `assets/` — shared Mojang cache
- `loaders/` — downloaded NeoForge / Forge installer JARs
- `java/` — managed Temurin JDKs
- `instances.json`, `settings.json`, `auth.json` — local config and session state

## Build from source

Requirements on Windows:
- Rust (MSVC toolchain) + Visual Studio C++ Build Tools
- Node.js 20+
- WebView2 runtime (built into Windows 11)

```powershell
npm install
npm run tauri build -- --no-bundle
```

For development:

```powershell
npm run tauri dev
```

## Notes

- Tested on Windows 10/11 x64.
- Not affiliated with Mojang or Microsoft. Minecraft is a trademark of Mojang AB.

## License

MIT
