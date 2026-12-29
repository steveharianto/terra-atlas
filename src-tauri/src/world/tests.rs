use std::path::PathBuf;

use super::analyzer::analyze_world;
use crate::assets::discovery::AssetPaths;
use crate::assets::sprites::SpriteStore;
use crate::parsers::twld::apply_twld;
use crate::parsers::wld::parse_wld;

#[test]
fn analyze_real_world_if_provided() {
    let Ok(wld_str) = std::env::var("TERRA_ATLAS_TEST_WLD") else {
        eprintln!("Skipping analysis test: TERRA_ATLAS_TEST_WLD not set");
        return;
    };
    let wld_path = PathBuf::from(&wld_str);
    let twld_path = wld_path.with_extension("twld");

    let mut world = parse_wld(&wld_path).expect("parse_wld failed");
    if twld_path.exists() {
        apply_twld(&twld_path, &mut world).expect("apply_twld failed");
    }

    // Verify Calamity metadata & lab bounds
    if let Some(cal) = &world.calamity {
        assert!(!cal.lab_centers.is_empty(), "expected Calamity lab centers");
        for (name, lx, ly) in &cal.lab_centers {
            assert!(
                *lx >= 0 && *lx < world.header.width as i32 && *ly >= 0 && *ly < world.header.height as i32,
                "Lab {name} out of bounds: ({lx}, {ly})"
            );
        }
        eprintln!(
            "CALAMITY OK: {} downed flags, {} labs: {:?}",
            cal.downed_flags.len(),
            cal.lab_centers.len(),
            cal.lab_centers
        );
    }

    // Verify world analysis
    let analysis = analyze_world(&world);
    assert!(!analysis.biomes.is_empty(), "expected detected biomes");
    for pair in analysis.biomes.windows(2) {
        assert!(
            pair[0].center_x <= pair[1].center_x,
            "biomes not sorted left-to-right: {} ({}) > {} ({})",
            pair[0].name,
            pair[0].center_x,
            pair[1].name,
            pair[1].center_x
        );
    }
    assert!(!analysis.markers.is_empty(), "expected markers");
    assert!(!analysis.bosses.is_empty(), "expected bosses");

    eprintln!(
        "ANALYSIS OK: {} biomes ({:?}) | {} markers | {} bosses ({} downed)",
        analysis.biomes.len(),
        analysis.biomes.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
        analysis.markers.len(),
        analysis.bosses.len(),
        analysis.bosses.iter().filter(|b| b.downed).count()
    );

    // Verify chest items & icon extraction
    let sample_chest = world.chests.iter().find(|c| !c.items.is_empty()).expect("expected non-empty chest");
    let keys: Vec<String> = sample_chest.items.iter().take(5).map(|i| i.icon_key.clone()).collect();
    let paths = AssetPaths::discover();
    let sprites = SpriteStore::load_for_world(&world, &paths);
    let icons = sprites.get_item_icons(&keys);
    assert!(!icons.is_empty(), "expected at least one decoded item icon PNG");
    eprintln!(
        "CHEST OK: chest #{} ({}, {}) has {} items | extracted {}/{} sample icons",
        sample_chest.index,
        sample_chest.x,
        sample_chest.y,
        sample_chest.items.len(),
        icons.len(),
        keys.len()
    );

    // Verify Magic Storage TileEntity parsing & icon extraction
    if !world.magic_storage.is_empty() {
        let ms = &world.magic_storage[0];
        assert!(ms.unit_count > 0, "expected linked TEStorageUnit(s)");
        assert!(!ms.items.is_empty(), "expected aggregated items in Magic Storage");
        let ms_keys: Vec<String> = ms.items.iter().take(6).map(|i| i.icon_key.clone()).collect();
        let ms_icons = sprites.get_item_icons(&ms_keys);
        assert!(!ms_icons.is_empty(), "expected decoded Magic Storage item icons");
        eprintln!(
            "MAGIC STORAGE OK: '{}' at ({}, {}) | {} units, {} unique items, {} total stack | {}/{} icons",
            ms.name,
            ms.heart_x,
            ms.heart_y,
            ms.unit_count,
            ms.items.len(),
            ms.total_stack,
            ms_icons.len(),
            ms_keys.len()
        );
    }

    // Verify v0.1.1 texture fixes: .twld frame byte order & Magic Storage tile sprites (not item icons)
    if let Some(cell) = world.tile_at(1053, 2304) {
        if let Some(name) = world.tile_display_name(cell.tile_id) {
            if name == "CalamityMod:AshenChest" {
                assert_eq!(cell.frame_x, 18, "AshenChest (1053,2304) frame_x should be 18");
                assert_eq!(cell.frame_y, 18, "AshenChest (1053,2304) frame_y should be 18");
                eprintln!("FRAME ORDER OK: AshenChest (1053,2304) -> frame=({}, {})", cell.frame_x, cell.frame_y);
            }
        }
    }
    for (idx, m) in world.mod_tiles.iter().enumerate() {
        if m.mod_name == "MagicStorage" && m.name == "StorageHeart" {
            let s = sprites.mod_tiles.get(&idx).expect("expected StorageHeart tile sprite");
            assert_eq!((s.width, s.height), (36, 36), "StorageHeart should be 36x36 tile sheet, not 32x32 item icon");
            eprintln!("MAGIC STORAGE SPRITE OK: StorageHeart -> {}x{}", s.width, s.height);
        }
        if m.mod_name == "MagicStorage" && m.name == "StorageUnit" {
            let s = sprites.mod_tiles.get(&idx).expect("expected StorageUnit tile sprite");
            assert_eq!((s.width, s.height), (216, 360), "StorageUnit should be 216x360 tile sheet, not 32x32 item icon");
            eprintln!("MAGIC STORAGE SPRITE OK: StorageUnit -> {}x{}", s.width, s.height);
        }
    }
}

#[test]
#[ignore = "Manual README screenshot generator (requires TERRA_ATLAS_TEST_WLD & TERRA_ATLAS_VANILLA_WLD)"]
fn generate_readme_screenshots() {
    use std::fs::{self, File};
    use std::io::BufWriter;
    use std::path::Path;
    use crate::render::chunks::{render_chunk_rgba, CHUNK_SIZE, TILE_PX};
    use crate::render::overview::build_overview_rgba;
    use crate::world::WorldData;

    fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let file = File::create(path).unwrap();
        let w = BufWriter::new(file);
        let mut enc = png::Encoder::new(w, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(rgba).unwrap();
    }

    fn render_region_2x(
        world: &WorldData,
        sprites: &SpriteStore,
        tx0: u32,
        ty0: u32,
        tw: u32,
        th: u32,
    ) -> (u32, u32, Vec<u8>) {
        let min_cx = tx0 / CHUNK_SIZE;
        let max_cx = (tx0 + tw - 1) / CHUNK_SIZE;
        let min_cy = ty0 / CHUNK_SIZE;
        let max_cy = (ty0 + th - 1) / CHUNK_SIZE;
        let chunk_px = (CHUNK_SIZE * TILE_PX) as usize;
        let mut chunks = std::collections::HashMap::new();
        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                chunks.insert((cx, cy), render_chunk_rgba(world, sprites, cx, cy, CHUNK_SIZE));
            }
        }
        let src_w = (tw * TILE_PX) as usize;
        let src_h = (th * TILE_PX) as usize;
        let scale = 2usize;
        let out_w = src_w * scale;
        let out_h = src_h * scale;
        let mut out = vec![0u8; out_w * out_h * 4];
        let base_px = (tx0 * TILE_PX) as usize;
        let base_py = (ty0 * TILE_PX) as usize;
        for py in 0..src_h {
            let gy = base_py + py;
            let cy = (gy / chunk_px) as u32;
            let ly = gy % chunk_px;
            for px in 0..src_w {
                let gx = base_px + px;
                let cx = (gx / chunk_px) as u32;
                let lx = gx % chunk_px;
                let buf = &chunks[&(cx, cy)];
                let soff = (ly * chunk_px + lx) * 4;
                let rgba = &buf[soff..soff + 4];
                for dy in 0..scale {
                    for dx in 0..scale {
                        let doff = ((py * scale + dy) * out_w + (px * scale + dx)) * 4;
                        out[doff..doff + 4].copy_from_slice(rgba);
                    }
                }
            }
        }
        (out_w as u32, out_h as u32, out)
    }

    let out_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs").join("screenshots");
    let paths = AssetPaths::discover();

    if let Ok(wld_str) = std::env::var("TERRA_ATLAS_TEST_WLD") {
        let wld_path = PathBuf::from(&wld_str);
        let twld_path = wld_path.with_extension("twld");
        let mut world = parse_wld(&wld_path).expect("parse modded wld failed");
        if twld_path.exists() {
            apply_twld(&twld_path, &mut world).expect("apply twld failed");
        }
        let sprites = SpriteStore::load_for_world(&world, &paths);

        // 1. Spawn Base + Magic Storage (exact 2x nearest-neighbor sprites)
        let (bw, bh, base_rgba) = render_region_2x(&world, &sprites, 4176, 410, 44, 28);
        save_png(&out_dir.join("sprites-base.png"), bw, bh, &base_rgba);

        // 2. Calamity Planetoid Lab (exact 2x nearest-neighbor sprites)
        let (lw, lh, lab_rgba) = render_region_2x(&world, &sprites, 4118, 102, 50, 34);
        save_png(&out_dir.join("sprites-lab.png"), lw, lh, &lab_rgba);
        eprintln!("Saved sprites-base.png ({bw}x{bh}) and sprites-lab.png ({lw}x{lh})");
    }

    if let Ok(vanilla_str) = std::env::var("TERRA_ATLAS_VANILLA_WLD") {
        let vpath = PathBuf::from(&vanilla_str);
        let vworld = parse_wld(&vpath).expect("parse vanilla wld failed");
        let vsprites = SpriteStore::load_for_world(&vworld, &paths);
        let full = build_overview_rgba(&vworld, Some(&vsprites));
        let fw = vworld.header.width as usize;
        let fh = vworld.header.height as usize;
        let step = 6usize;
        let ow = fw / step;
        let oh = fh / step;
        let mut down = vec![0u8; ow * oh * 4];
        for y in 0..oh {
            for x in 0..ow {
                let mut r = 0u32;
                let mut g = 0u32;
                let mut b = 0u32;
                let cnt = (step * step) as u32;
                for dy in 0..step {
                    for dx in 0..step {
                        let off = ((y * step + dy) * fw + (x * step + dx)) * 4;
                        r += full[off] as u32;
                        g += full[off + 1] as u32;
                        b += full[off + 2] as u32;
                    }
                }
                let doff = (y * ow + x) * 4;
                down[doff] = (r / cnt) as u8;
                down[doff + 1] = (g / cnt) as u8;
                down[doff + 2] = (b / cnt) as u8;
                down[doff + 3] = 255;
            }
        }
        save_png(&out_dir.join("overview-vanilla.png"), ow as u32, oh as u32, &down);
        eprintln!("Saved overview-vanilla.png ({ow}x{oh})");
    }
}
