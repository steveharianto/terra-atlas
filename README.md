<div align="center">

<h1>🗺️ Terra Atlas</h1>

<p><strong>Explore every block, chest, and lab. Leave the fog of war behind.</strong></p>

<p>
  <a href="https://github.com/steveharianto/terra-atlas/releases/latest">
    <img src="https://img.shields.io/github/v/release/steveharianto/terra-atlas?style=for-the-badge&color=0096ff&label=RELEASE" alt="Release" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/steveharianto/terra-atlas?style=for-the-badge&color=4caf50" alt="License" />
  </a>
  <a href="https://github.com/steveharianto/terra-atlas/actions/workflows/ci.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/steveharianto/terra-atlas/ci.yml?branch=main&style=for-the-badge&label=CI" alt="CI" />
  </a>
  <img src="https://img.shields.io/badge/PLATFORM-WINDOWS%20x64-6c5ce7?style=for-the-badge" alt="Platform Windows x64" />
  <img src="https://img.shields.io/badge/BUILT%20WITH-TAURI%20v2-24c8db?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri v2" />
</p>

<p>
  <img src="https://img.shields.io/badge/Terraria-1.4.4%20%26%201.4.5-3ecf6e?style=flat-square" alt="Terraria 1.4.4 & 1.4.5" />
  <img src="https://img.shields.io/badge/tModLoader-Supported-f5a623?style=flat-square" alt="tModLoader" />
  <img src="https://img.shields.io/badge/Calamity%20Mod-Biomes%20%26%20Labs-e74c3c?style=flat-square" alt="Calamity Mod" />
  <img src="https://img.shields.io/badge/Magic%20Storage-TileEntity%20Inspector-b980ff?style=flat-square" alt="Magic Storage" />
  <img src="https://img.shields.io/badge/Rust-Backend-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/TypeScript-Frontend-3178c6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
</p>

<p>
  A fast, lightweight desktop <strong>Terraria + tModLoader</strong> world map viewer with exact sprites extracted dynamically from your local game and mods.
</p>

<p>
  <a href="https://github.com/steveharianto/terra-atlas/releases/latest"><strong>⬇️ Download</strong></a> ·
  <a href="#screenshots"><strong>🖼️ Screenshots</strong></a> ·
  <a href="#features"><strong>✨ Features</strong></a> ·
  <a href="#build--run-windows"><strong>🛠️ Build & Run</strong></a> ·
  <a href="#keyboard-shortcuts"><strong>⌨️ Shortcuts</strong></a>
</p>

</div>

---

## Screenshots

<table>
  <tr>
    <th align="center" width="50%">Full World Overview &amp; Biome Navigation</th>
    <th align="center" width="50%">Zoomed-In Exact Sprites (Vanilla + Magic Storage)</th>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/app-overview.png" alt="Terra Atlas desktop app showing full world overview, biome sidebar, and markers" width="100%" />
    </td>
    <td align="center">
      <img src="docs/screenshots/sprites-base.png" alt="Zoomed-in exact sprites showing Spawn Base, wood walls, platforms, and Magic Storage" width="100%" />
    </td>
  </tr>
  <tr>
    <th align="center" width="50%">Calamity Mod Planetoid Lab Sprites</th>
    <th align="center" width="50%">Terraria 1.4.5 (v329) Vanilla World Support</th>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/sprites-lab.png" alt="Calamity Mod Planetoid Lab rendered with exact extracted sprites" width="100%" />
    </td>
    <td align="center">
      <img src="docs/screenshots/overview-vanilla.png" alt="Full Terraria 1.4.5.8 vanilla Large world overview" width="100%" />
    </td>
  </tr>
</table>

---

## Features

- **Drag-and-drop, CLI & auto-scan loading:** Drop a `.wld` (+ optional `.twld`), pass a `.wld` path on launch (`terra-atlas.exe world.wld`), or pick from auto-detected worlds in `Documents\My Games\Terraria\tModLoader\Worlds` and vanilla `Worlds`.
- **Automatic Terraria 1.4.4 (`v279`) & 1.4.5 (`v329`) support:** Detects world format version automatically from bytes `0..4`, including 1.4.5 header flags and per-chest slot counts.
- **Full map, no fog, dual-LOD rendering:**
  - Smooth pan and cursor-anchored zoom across Large (`8400×2400`, ~20M tiles) worlds.
  - **Overview LOD (`< 4 px/tile`):** crisp 1 px/tile map rendered in parallel with `rayon`.
  - **Sprite LOD (`≥ 4 px/tile`):** streamed `32×32` tile chunks (`512×512` RGBA8) using exact vanilla `.xnb` and modded `.tmod`/`.rawimg`/`.png` sprites with `frameX`/`frameY`, `+8px` wall interior cores, `frame_important` handling, and 4-neighbor auto-framing.
- **Hover tooltip:** Exact `(X, Y)` coordinates, depth layer (`Space` / `Surface` / `Underground` / `Cavern` / `Underworld`), vanilla or modded tile/wall names, liquid type, chest info, and Magic Storage heart info.
- **Biomes & Calamity metadata:**
  - Detects vanilla and Calamity biomes (`Sulphurous Sea`, `Abyss`, `Sunken Sea`, `Brimstone Crag`, `Astral Infection`) sorted left-to-right by center X with click-to-pan/zoom navigation.
  - Reads Calamity `MiscWorldStateSystem` lab coordinates (all 6 Draedon Labs) and `DownedBossSystem` flags.
- **Fixed markers & boss progression:**
  - World Spawn, Dungeon, Lihzahrd Altar (Golem), Bee Hive Larvae (Queen Bee), Crimson Hearts / Shadow Orbs, Plantera's Bulbs, Demon/Crimson Altars, Draedon Labs, Planetoids, and Magic Storage Hearts.
  - Vanilla + Calamity boss progression checklist with biome/summon notes for bosses without fixed tile coordinates.
- **Chests & Magic Storage inspector:**
  - Searchable sidebar across all chests and Magic Storage networks (filter by name, item, or mod).
  - Click any chest pin or Magic Storage Heart to open the inspector with **exact vanilla and modded item icons**, stack counts, and prefixes.
- **Local sprite cache & configurable paths:** Extracted sprites are cached locally under `%LOCALAPPDATA%\terra-atlas\cache` (never inside the repo). Auto-detected Steam/Terraria/Workshop paths can be overridden or cache-cleared via **Settings**.

> **Disclaimer:** Terra Atlas is an unofficial fan-made tool and is not affiliated with or endorsed by Re-Logic, tModLoader, Calamity Mod, or Magic Storage. **No copyrighted game assets, mod assets, or world saves are bundled in this repository.** All sprites are extracted dynamically at runtime from your own locally installed Terraria and tModLoader mods.

---

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `R` or `0` | Reset view (fit entire world) |
| `S` | Jump to World Spawn |
| `B` | Toggle left sidebar |
| `+` / `=` / `-` | Zoom in / out |
| `Esc` | Close inspector drawer or settings modal |

---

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

### Production Build & Installer
```powershell
npm run build
npm run tauri build
```
The Windows single-file NSIS installer is written to `src-tauri\target\release\bundle\nsis\`.

### Tests
```powershell
# CI mode (no personal world required; local-file tests skip gracefully)
cd src-tauri
cargo test --release

# Optional: run full integration tests against your own world
$env:TERRA_ATLAS_TEST_WLD = "C:\path\to\YourWorld.wld"
cargo test --release -- --nocapture
```

---

## Project Structure

```text
terra-atlas/
├── docs/screenshots/     # README showcase screenshots
├── src/                  # TypeScript + Vite frontend (map canvas, sidebar, inspector UI)
├── src-tauri/
│   └── src/
│       ├── assets/       # Steam/mod discovery, .xnb decoder, .tmod/.rawimg extractor, cache
│       ├── parsers/      # Binary .wld (1.4.4 & 1.4.5) and GZip NBT .twld parsers
│       ├── render/       # Parallel overview bitmap and 32x32 sprite chunk renderers
│       ├── world/        # Packed TileCell model, vanilla tables, biome/marker/boss analyzer
│       ├── discovery.rs  # World folder auto-scanner
│       └── lib.rs        # Tauri v2 commands & state
├── .github/workflows/    # Windows CI build & test workflow
├── LICENSE               # MIT License
└── README.md
```

---

## FAQ

**Is there a map viewer for Terraria Calamity Mod (`.twld`) worlds?**  
Yes. Terra Atlas reads both vanilla `.wld` and tModLoader `.twld` files directly, so Calamity biomes (`Abyss`, `Sunken Sea`, `Sulphurous Sea`, `Brimstone Crag`, `Astral Infection`), all 6 Draedon Labs, and modded blocks render with exact sprites extracted from your local mods.

**How is Terra Atlas different from TerraMap or TEdit?**  
TerraMap and TEdit focus on vanilla `.wld` files, which leaves modded blocks and structures blank. Terra Atlas is a read-only desktop viewer built specifically for both vanilla (1.4.4 & 1.4.5) and modded tModLoader worlds, including searchable Magic Storage Heart and chest inspection.

**Can Terra Atlas find Draedon Labs (including the Sunken Sea Lab) and Shimmer?**  
Yes. It parses Calamity's `MiscWorldStateSystem` lab coordinates to pin all 6 Draedon Labs automatically and reveals the full world without fog of war so you can locate the Aether/Shimmer, Dungeon, Temple, hives, and Planetoids immediately.

**Does Terra Atlas modify my world or bundle copyrighted game assets?**  
No. It is strictly read-only and extracts sprites dynamically from your own locally installed Terraria and tModLoader mods.

---

## License

Released under the [MIT License](LICENSE).
