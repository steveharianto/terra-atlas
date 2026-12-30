<div align="center">

<h1>Terra Atlas</h1>

<p><strong>View your entire Terraria, tModLoader &amp; Calamity world — no fog of war.</strong></p>

<p>
  <a href="https://github.com/steveharianto/terra-atlas/releases/latest">
    <img src="https://img.shields.io/badge/Download_for_Windows-Latest_Release-1f6feb?style=for-the-badge" alt="Download for Windows" />
  </a>
</p>

<p>
  <a href="#screenshots">Screenshots</a> ·
  <a href="#how-to-use">How to Use</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="#for-developers">For Developers</a>
</p>

</div>

---

## Screenshots

<table>
  <tr>
    <th align="center" width="50%">Full World Overview &amp; Biomes</th>
    <th align="center" width="50%">Zoomed-In Sprites (Vanilla + Magic Storage)</th>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/app-overview.png" alt="Terra Atlas full world overview with biome sidebar and markers" width="100%" />
    </td>
    <td align="center">
      <img src="docs/screenshots/sprites-base.png" alt="Zoomed-in exact sprites showing Spawn Base, wood walls, platforms, and Magic Storage" width="100%" />
    </td>
  </tr>
  <tr>
    <th align="center" width="50%">Calamity Mod Draedon Lab</th>
    <th align="center" width="50%">Terraria 1.4.5 Vanilla World</th>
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

## What It Does

- **Works with modded worlds (`.twld`)** — unlike most map viewers, Calamity biomes (`Abyss`, `Sunken Sea`, `Sulphurous Sea`, `Brimstone Crag`, `Astral Infection`) and modded blocks actually show up.
- **Find anything fast** — pins all **6 Draedon Labs**, **Spawn**, **Dungeon**, **Temple**, **Hives**, **Plantera's Bulbs**, **Altars**, **Planetoids**, and **Magic Storage Hearts** (plus **Shimmer** with no fog of war).
- **Search your chests & Magic Storage** — filter items across every chest and Magic Storage network with item icons, stacks, and prefixes.
- **Real in-game sprites** — zooms smoothly from the whole world down to exact vanilla and modded sprites loaded from your own installed game.
- **Supports Terraria 1.4.4 & 1.4.5** — read-only and never modifies your world save.

---

## How to Use

1. Download the latest Windows installer from **[Releases](https://github.com/steveharianto/terra-atlas/releases/latest)**.
2. Run **Terra Atlas** (if Windows SmartScreen shows a warning, click *More info → Run anyway* — the app is unsigned and open source).
3. Pick a world from the auto-detected list, or drag and drop any `.wld` file onto the window (if you have a `.twld` with the same name in the same folder, it loads automatically).

**Shortcuts:** `R` / `0` Fit world · `S` Jump to Spawn · `B` Toggle sidebar · `+` / `-` Zoom · `Esc` Close panel

---

## FAQ

**Is there a map viewer for Terraria Calamity Mod (`.twld`) worlds?**  
Yes. Terra Atlas reads both vanilla `.wld` and tModLoader `.twld` files directly, so Calamity biomes, Draedon Labs, and modded blocks render properly with sprites from your local mods.

**How is Terra Atlas different from TerraMap or TEdit?**  
TerraMap and TEdit focus on vanilla `.wld` files, leaving modded tiles and structures blank. Terra Atlas is a read-only desktop viewer built for both vanilla (1.4.4 & 1.4.5) and modded tModLoader worlds, including searchable Magic Storage and chest inspection.

**Can it help find Draedon Labs (like the Sunken Sea Lab) and Shimmer?**  
Yes. All 6 Draedon Labs are pinned automatically, and the entire map is revealed with no fog so you can find the Aether/Shimmer, Dungeon, Temple, hives, and Planetoids right away.

**Is it safe for my world save?**  
Yes. Terra Atlas is strictly read-only and never edits `.wld` or `.twld` files. No copyrighted game assets, mod assets, or world saves are bundled in this repo.

---

## For Developers

<details>
<summary>Build from source, technical details &amp; project structure</summary>

### Tech Stack
- **Backend:** Rust, Tauri v2, `rayon` parallel overview rendering, binary `.wld` (`v279` / `v329`) and GZip NBT `.twld` parsers
- **Frontend:** TypeScript, Vite, dual-LOD canvas (`< 4 px/tile` overview, `≥ 4 px/tile` streamed `32×32` sprite chunks)
- **Sprite Cache:** `%LOCALAPPDATA%\terra-atlas\cache` (configurable paths in Settings)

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
cd src-tauri
cargo test --release

# Optional: full integration test against a local world
$env:TERRA_ATLAS_TEST_WLD = "C:\path\to\YourWorld.wld"
cargo test --release -- --nocapture
```

### Project Structure
```text
terra-atlas/
├── docs/screenshots/     # README showcase screenshots
├── src/                  # TypeScript + Vite frontend
├── src-tauri/src/
│   ├── assets/           # Steam/mod discovery, .xnb / .tmod / .rawimg extractor, cache
│   ├── parsers/          # Binary .wld (1.4.4 & 1.4.5) and GZip NBT .twld parsers
│   ├── render/           # Parallel overview bitmap & 32x32 sprite chunk renderers
│   ├── world/            # TileCell model, biome/marker/boss analyzer
│   ├── discovery.rs      # World folder auto-scanner
│   └── lib.rs            # Tauri v2 commands & state
├── .github/workflows/    # Windows CI build & test workflow
├── LICENSE               # MIT License
└── README.md
```

</details>

---

*Unofficial fan-made tool — not affiliated with Re-Logic, tModLoader, Calamity Mod, or Magic Storage. Released under the [MIT License](LICENSE).*
