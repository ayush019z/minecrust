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
