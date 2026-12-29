# Terra Atlas

A fast, lightweight desktop **Terraria + tModLoader** world map viewer built with **Tauri v2** (Rust + TypeScript/Vite). View entire worlds with zero fog of war, exact sprites extracted directly from your local game and mod files, biome navigation, boss progression, structure markers, chest contents, and Magic Storage networks.

> **Disclaimer:** Terra Atlas is an unofficial fan-made tool and is not affiliated with or endorsed by Re-Logic, tModLoader, Calamity Mod, or Magic Storage. **No copyrighted game assets, mod assets, or world saves are bundled in this repository.** All sprites are extracted dynamically at runtime from your own locally installed Terraria and tModLoader mods.

## Features

- **Drag-and-drop & auto-scan loading:** Drop a `.wld` file (with its matching `.twld` for modded worlds) directly onto the window, or pick from auto-detected worlds in `Documents\My Games\Terraria\tModLoader\Worlds` and vanilla `Worlds`.
- **Full map, no fog, dual-LOD rendering:**
  - Smooth pan and cursor-anchored zoom across Large (`8400×2400`, ~20M tiles) worlds.
  - **Overview LOD (`< 4 px/tile`):** crisp 1 px/tile map rendered in parallel with `rayon`.
  - **Sprite LOD (`≥ 4 px/tile`):** streamed `32×32` tile chunks (`512×512` RGBA8) using exact vanilla `.xnb` and modded `.tmod`/`.rawimg`/`.png` sprites with `frameX`/`frameY` and 4-neighbor auto-framing.
- **Hover tooltip:** Exact `(X, Y)` coordinates, depth layer (`Space` / `Surface` / `Underground` / `Cavern` / `Underworld`), vanilla or modded tile/wall names, liquid type, chest info, and Magic Storage heart info.
- **Biomes & Calamity metadata:**
  - Detects vanilla and Calamity biomes (`Sulphurous Sea`, `Abyss`, `Sunken Sea`, `Brimstone Crag`, `Astral Infection`) sorted left-to-right by center X with click-to-pan/zoom navigation.
  - Reads Calamity `MiscWorldStateSystem` lab coordinates (all 6 Draedon Labs) and `DownedBossSystem` flags.
- **Fixed markers & boss progression:**
  - World Spawn, Dungeon, Lihzahrd Altar (Golem), Bee Hive Larvae (Queen Bee), Crimson Hearts / Shadow Orbs, Plantera's Bulbs, Demon/Crimson Altars, Draedon Labs, Planetoids, and Magic Storage Hearts.
  - Vanilla + Calamity boss progression checklist with biome/summon notes for bosses without fixed tile coordinates.
- **Chests & Magic Storage inspector:**
  - Searchable sidebar across all chests and Magic Storage networks (filter by chest name, item name, or mod).
  - Click any chest pin or Magic Storage Heart to open the inspector with **exact vanilla and modded item icons**, stack counts, and prefixes.
- **Local sprite cache & configurable paths:** Extracted sprites are cached locally under `%LOCALAPPDATA%\terra-atlas\cache` (never inside the repo). Auto-detected Steam/Terraria/Workshop paths can be overridden or cache-cleared via **Settings**.

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `R` or `0` | Reset view (fit entire world) |
| `S` | Jump to World Spawn |
| `B` | Toggle left sidebar |
| `+` / `=` / `-` | Zoom in / out |
| `Esc` | Close inspector drawer or settings modal |

## Build & Run (Windows)

### Prerequisites
- [Node.js](https://nodejs.org/) (v20+ recommended)
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- Microsoft Edge WebView2 Runtime (preinstalled on Windows 10/11)

### Development
```powershell
npm install
npm run tauri dev
```

### Production Build
```powershell
npm run build
npm run tauri build
```

### Tests
```powershell
# CI mode (no personal world required; local-file tests skip gracefully)
cd src-tauri
cargo test --release

# Optional: run full integration tests against your own world
$env:TERRA_ATLAS_TEST_WLD = "C:\path\to\YourWorld.wld"
cargo test --release -- --nocapture
```

## Project Structure

```text
terra-atlas/
├── src/                  # TypeScript + Vite frontend (map canvas, sidebar, inspector UI)
├── src-tauri/
│   └── src/
│       ├── assets/       # Steam/mod discovery, .xnb decoder, .tmod/.rawimg extractor, cache
│       ├── parsers/      # Binary .wld and GZip NBT .twld parsers
│       ├── render/       # Parallel overview bitmap and 32x32 sprite chunk renderers
│       ├── world/        # Packed TileCell model, vanilla tables, biome/marker/boss analyzer
│       ├── discovery.rs  # World folder auto-scanner
│       └── lib.rs        # Tauri v2 commands & state
├── .github/workflows/    # Windows CI build & test workflow
├── LICENSE               # MIT License
└── README.md
```

## License

Released under the [MIT License](LICENSE).
