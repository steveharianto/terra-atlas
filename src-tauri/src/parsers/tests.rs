use std::path::PathBuf;
use std::time::Instant;

use super::twld::apply_twld;
use super::wld::parse_wld;
use crate::render::overview::build_overview_rgba;

#[test]
fn parse_real_world_if_provided() {
    let Ok(wld_str) = std::env::var("TERRA_ATLAS_TEST_WLD") else {
        eprintln!("Skipping integration test: TERRA_ATLAS_TEST_WLD not set");
        return;
    };
    let wld_path = PathBuf::from(&wld_str);
    let twld_path = wld_path.with_extension("twld");

    let t0 = Instant::now();
    let mut world = parse_wld(&wld_path).expect("parse_wld failed");
    let wld_ms = t0.elapsed().as_millis();
    assert!(world.header.width > 0 && world.header.height > 0);
    assert!(world.header.version >= 270);

    let t1 = Instant::now();
    if twld_path.exists() {
        apply_twld(&twld_path, &mut world).expect("apply_twld failed");
        assert!(world.has_twld);
        assert!(!world.mod_tiles.is_empty(), "expected modded tiles from .twld");
        assert!(!world.mod_walls.is_empty(), "expected modded walls from .twld");
    }
    let twld_ms = t1.elapsed().as_millis();

    let t2 = Instant::now();
    let rgba = build_overview_rgba(&world, None);
    let render_ms = t2.elapsed().as_millis();
    assert_eq!(
        rgba.len(),
        (world.header.width as usize) * (world.header.height as usize) * 4
    );

    eprintln!(
        "OK: '{}' ({}x{}, v{}, {} chests, {} mod tiles, {} mod walls) | wld={}ms twld={}ms overview={}ms",
        world.header.name,
        world.header.width,
        world.header.height,
        world.header.version,
        world.chests.len(),
        world.mod_tiles.len(),
        world.mod_walls.len(),
        wld_ms,
        twld_ms,
        render_ms,
    );
}
