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
}
