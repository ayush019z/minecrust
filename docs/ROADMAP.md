# Minecrust Draft Roadmap (`v0.3.0`)

Planned ideas to implement next (not yet built):

## 1. Discord Rich Presence
- Show live Discord activity while Minecrust or Minecraft is running (e.g. `Playing Minecraft 1.21.1 · TalonMC Cobblemon` with elapsed playtime).
- Add a toggle in **Settings** (`Show Discord status`).
- Rust crate option: `discord-rich-presence` (gracefully no-ops when Discord isn't running).

## 2. Biome Themes
- Switchable accent palette + Lantern Hero mood in **Settings** (persisted in `settings.json`):
  - **Overworld** — emerald grass + warm torchlight (current default)
  - **Nether** — crimson + basalt ember glow
  - **End** — amethyst + void dust
  - **Lush Cave** — moss + glowberry amber

## 3. CurseForge `.zip` Modpack Import
- Support importing locally downloaded CurseForge `.zip` modpacks via drag-and-drop alongside `.mrpack`.
- Parse `manifest.json` inside the ZIP, resolve Minecraft version & loader (`fabric` / `neoforge` / `forge`), download compatible files where publicly accessible, and extract `overrides/`.
- Note: CurseForge's API requires a free API key for downloading files by `projectID`/`fileID`; support entering a key in Settings or importing via Modrinth-mirrored matches.

## 4. Mod Conflict / Duplicate Detector
- Flag duplicate JARs or missing required dependencies (e.g. Fabric API) before launching.

## 5. Shader Preset Switcher
- Toggle installed shaders (BSL, Complementary, etc.) on/off directly from the Inspector without opening the game.

## 6. Memory & GC Preset Picker
- One-click presets (`Low-end 2GB`, `Balanced 4GB`, `Modded 6GB`, `Aikar's Flags`) so users don't have to edit JVM flags manually.

## 7. Import from Official / Modrinth / Prism
- Detect existing instances on disk and import them into Minecrust in one click.

## 8. Resource Pack & Shader Drag-and-Drop
- Drop `.zip` resource packs or shader packs directly onto an instance card to install them into the right folder.

## 9. Portable Mode
- Store launcher data in a `data/` folder beside `minecrust.exe` when a `portable` marker file is present (or toggle in Settings).

## 10. Mod Profiles / Toggle Groups
- Enable or disable groups of mods together (e.g. `PvP HUD`, `Recording`, `Light Performance`) without deleting JARs (using `.disabled` suffix toggling).

## 11. Export Instance as `.mrpack`
- Bundle a custom instance's mods, loader metadata, and config overrides into a shareable `.mrpack` file to send to friends.


