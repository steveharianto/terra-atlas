use std::path::PathBuf;
use std::time::Instant;

use super::discovery::{find_tmod_files, AssetPaths};
use super::sprites::SpriteStore;
use super::tmod::TmodArchive;
use super::xnb::decode_xnb_texture;
use crate::parsers::twld::apply_twld;
use crate::parsers::wld::parse_wld;
use crate::render::chunks::{render_chunk_rgba, CHUNK_SIZE};

#[test]
fn decode_vanilla_xnb_if_available() {
    let paths = AssetPaths::discover();
    let Some(images) = paths.terraria_images else {
        eprintln!("Skipping XNB test: Terraria Content/Images not found");
        return;
    };

    for name in ["Tiles_0.xnb", "Wall_1.xnb", "Item_1.xnb"] {
        let p = images.join(name);
        if !p.is_file() {
            continue;
        }
        let sheet = decode_xnb_texture(&p).unwrap_or_else(|e| panic!("Failed to decode {name}: {e}"));
        assert!(sheet.width > 0 && sheet.height > 0);
        assert_eq!(sheet.rgba.len(), (sheet.width * sheet.height * 4) as usize);
        let opaque = sheet.rgba.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(opaque > 0, "{name} decoded all transparent pixels");
        eprintln!("XNB OK: {name} -> {}x{} ({} visible px)", sheet.width, sheet.height, opaque);
    }
}

#[test]
fn decode_tmod_rawimg_if_available() {
    let paths = AssetPaths::discover();
    let tmods = find_tmod_files(&paths);
    let Some(calamity_path) = tmods.get("CalamityMod") else {
        eprintln!("Skipping tmod test: CalamityMod.tmod not found");
        return;
    };

    let archive = TmodArchive::open(calamity_path).expect("Failed to open CalamityMod.tmod");
    let entry = archive
        .find_sprite("tiles", "Voidstone")
        .or_else(|| archive.find_sprite("items", "CounterScarf"))
        .expect("Expected sample Calamity sprite not found");
    let sheet = archive
        .extract_sprite(entry)
        .expect("Failed to extract Calamity sprite");
    assert!(sheet.width > 0 && sheet.height > 0);
    eprintln!(
        "TMOD OK: {} v{} (tML {}) | {} -> {}x{}",
        archive.header.mod_name,
        archive.header.mod_version,
        archive.header.tml_version,
        entry.path,
        sheet.width,
        sheet.height
    );
}

#[test]
fn load_sprites_and_render_chunk_if_provided() {
    let Ok(wld_str) = std::env::var("TERRA_ATLAS_TEST_WLD") else {
        eprintln!("Skipping sprite integration test: TERRA_ATLAS_TEST_WLD not set");
        return;
    };
    let wld_path = PathBuf::from(&wld_str);
    let twld_path = wld_path.with_extension("twld");

    let mut world = parse_wld(&wld_path).expect("parse_wld failed");
    if twld_path.exists() {
        apply_twld(&twld_path, &mut world).expect("apply_twld failed");
    }

    let paths = AssetPaths::discover();
    let t0 = Instant::now();
    let sprites = SpriteStore::load_for_world(&world, &paths);
    let sprite_ms = t0.elapsed().as_millis();

    let spawn_cx = (world.header.spawn_x.max(0) as u32) / CHUNK_SIZE;
    let spawn_cy = (world.header.spawn_y.max(0) as u32) / CHUNK_SIZE;
    let t1 = Instant::now();
    let chunk = render_chunk_rgba(&world, &sprites, spawn_cx, spawn_cy, CHUNK_SIZE);
    let chunk_ms = t1.elapsed().as_millis();

    assert_eq!(chunk.len(), (CHUNK_SIZE * 16 * CHUNK_SIZE * 16 * 4) as usize);
    eprintln!(
        "SPRITES OK in {}ms | vanilla tiles {}/{}, vanilla walls {}/{}, mod tiles {}/{}, mod walls {}/{} | spawn chunk rendered in {}ms",
        sprite_ms,
        sprites.stats.vanilla_tiles_loaded,
        sprites.stats.vanilla_tiles_total,
        sprites.stats.vanilla_walls_loaded,
        sprites.stats.vanilla_walls_total,
        sprites.stats.mod_tiles_loaded,
        sprites.stats.mod_tiles_total,
        sprites.stats.mod_walls_loaded,
        sprites.stats.mod_walls_total,
        chunk_ms
    );
}
