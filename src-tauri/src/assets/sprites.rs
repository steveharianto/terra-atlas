use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use serde::Serialize;

use crate::assets::discovery::{find_tmod_files, AssetPaths};
use crate::assets::tmod::TmodArchive;
use crate::assets::xnb::decode_xnb_texture;
use crate::assets::SpriteSheet;
use crate::world::vanilla_data::modded_fallback_color;
use crate::world::{WorldData, MOD_TILE_BASE, MOD_WALL_BASE};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpriteStats {
    pub vanilla_tiles_loaded: usize,
    pub vanilla_tiles_total: usize,
    pub vanilla_walls_loaded: usize,
    pub vanilla_walls_total: usize,
    pub mod_tiles_loaded: usize,
    pub mod_tiles_total: usize,
    pub mod_walls_loaded: usize,
    pub mod_walls_total: usize,
}

pub struct SpriteStore {
    pub vanilla_tiles: HashMap<u16, SpriteSheet>,
    pub vanilla_walls: HashMap<u16, SpriteSheet>,
    pub mod_tiles: HashMap<usize, SpriteSheet>,
    pub mod_walls: HashMap<usize, SpriteSheet>,
    pub mod_tile_colors: Vec<[u8; 3]>,
    pub mod_wall_colors: Vec<[u8; 3]>,
    pub stats: SpriteStats,
}

fn cache_file_key(prefix: &str, src_path: &Path) -> String {
    let meta = fs::metadata(src_path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe: String = prefix
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    format!("{safe}_{mtime}_{size}.rgba")
}

fn read_cached_sprite(path: &Path) -> Option<SpriteSheet> {
    let mut buf = Vec::new();
    File::open(path).ok()?.read_to_end(&mut buf).ok()?;
    if buf.len() < 8 {
        return None;
    }
    let width = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let height = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let expected = (width as usize) * (height as usize) * 4;
    if buf.len() != 8 + expected {
        return None;
    }
    Some(SpriteSheet {
        width,
        height,
        rgba: buf[8..].to_vec(),
    })
}

fn write_cached_sprite(path: &Path, sheet: &SpriteSheet) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(mut f) = File::create(path) else {
        return;
    };
    let _ = f.write_all(&sheet.width.to_le_bytes());
    let _ = f.write_all(&sheet.height.to_le_bytes());
    let _ = f.write_all(&sheet.rgba);
}

pub fn clear_cache_dir(cache_dir: &Path) -> Result<u64, String> {
    let sprites_dir = cache_dir.join("sprites");
    if !sprites_dir.exists() {
        return Ok(0);
    }
    let count = count_files(&sprites_dir);
    fs::remove_dir_all(&sprites_dir).map_err(|e| format!("Failed to clear cache: {e}"))?;
    Ok(count)
}

fn count_files(dir: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0u64;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            n += count_files(&p);
        } else {
            n += 1;
        }
    }
    n
}

impl SpriteStore {
    pub fn empty(world: &WorldData) -> Self {
        let mod_tile_colors = world
            .mod_tiles
            .iter()
            .map(|m| modded_fallback_color(&m.mod_name, &m.name))
            .collect();
        let mod_wall_colors = world
            .mod_walls
            .iter()
            .map(|m| {
                let c = modded_fallback_color(&m.mod_name, &m.name);
                [
                    (c[0] as u16 * 55 / 100) as u8,
                    (c[1] as u16 * 55 / 100) as u8,
                    (c[2] as u16 * 55 / 100) as u8,
                ]
            })
            .collect();
        Self {
            vanilla_tiles: HashMap::new(),
            vanilla_walls: HashMap::new(),
            mod_tiles: HashMap::new(),
            mod_walls: HashMap::new(),
            mod_tile_colors,
            mod_wall_colors,
            stats: SpriteStats::default(),
        }
    }

    pub fn load_for_world(world: &WorldData, paths: &AssetPaths) -> Self {
        let mut store = Self::empty(world);
        let sprites_cache = paths.cache_dir.join("sprites").join("v1");
        let vanilla_cache = sprites_cache.join("vanilla");

        // 1. Collect unique vanilla tile/wall IDs actually present in the world using rayon.
        let (used_tiles, used_walls) = world
            .tiles
            .par_chunks(16_384)
            .fold(
                || ([false; 1024], [false; 1024]),
                |(mut ut, mut uw), chunk| {
                    for cell in chunk {
                        if cell.has_tile() && cell.tile_id < MOD_TILE_BASE {
                            if let Some(slot) = ut.get_mut(cell.tile_id as usize) {
                                *slot = true;
                            }
                        }
                        if cell.has_wall() && cell.wall_id < MOD_WALL_BASE {
                            if let Some(slot) = uw.get_mut(cell.wall_id as usize) {
                                *slot = true;
                            }
                        }
                    }
                    (ut, uw)
                },
            )
            .reduce(
                || ([false; 1024], [false; 1024]),
                |(mut at, mut aw), (bt, bw)| {
                    for i in 0..1024 {
                        at[i] |= bt[i];
                        aw[i] |= bw[i];
                    }
                    (at, aw)
                },
            );

        let tile_ids: Vec<u16> = used_tiles
            .iter()
            .enumerate()
            .filter_map(|(i, &u)| u.then_some(i as u16))
            .collect();
        let wall_ids: Vec<u16> = used_walls
            .iter()
            .enumerate()
            .filter_map(|(i, &u)| u.then_some(i as u16))
            .collect();

        store.stats.vanilla_tiles_total = tile_ids.len();
        store.stats.vanilla_walls_total = wall_ids.len();
        store.stats.mod_tiles_total = world.mod_tiles.len();
        store.stats.mod_walls_total = world.mod_walls.len();

        // 2. Load vanilla XNB sprites in parallel (using local disk cache).
        if let Some(images_dir) = &paths.terraria_images {
            let loaded_tiles: Vec<(u16, SpriteSheet)> = tile_ids
                .par_iter()
                .filter_map(|&id| {
                    let xnb_path = images_dir.join(format!("Tiles_{id}.xnb"));
                    if !xnb_path.is_file() {
                        return None;
                    }
                    let cpath = vanilla_cache.join(cache_file_key(&format!("t_{id}"), &xnb_path));
                    if let Some(cached) = read_cached_sprite(&cpath) {
                        return Some((id, cached));
                    }
                    let sheet = decode_xnb_texture(&xnb_path).ok()?;
                    write_cached_sprite(&cpath, &sheet);
                    Some((id, sheet))
                })
                .collect();
            store.stats.vanilla_tiles_loaded = loaded_tiles.len();
            store.vanilla_tiles = loaded_tiles.into_iter().collect();

            let loaded_walls: Vec<(u16, SpriteSheet)> = wall_ids
                .par_iter()
                .filter_map(|&id| {
                    let xnb_path = images_dir.join(format!("Wall_{id}.xnb"));
                    if !xnb_path.is_file() {
                        return None;
                    }
                    let cpath = vanilla_cache.join(cache_file_key(&format!("w_{id}"), &xnb_path));
                    if let Some(cached) = read_cached_sprite(&cpath) {
                        return Some((id, cached));
                    }
                    let sheet = decode_xnb_texture(&xnb_path).ok()?;
                    write_cached_sprite(&cpath, &sheet);
                    Some((id, sheet))
                })
                .collect();
            store.stats.vanilla_walls_loaded = loaded_walls.len();
            store.vanilla_walls = loaded_walls.into_iter().collect();
        }

        // 3. Load referenced modded sprites from `.tmod` archives.
        let mut needed_mods: HashSet<String> = HashSet::new();
        for m in world.mod_tiles.iter().chain(world.mod_walls.iter()) {
            needed_mods.insert(m.mod_name.clone());
        }

        if !needed_mods.is_empty() {
            let tmod_map: HashMap<String, PathBuf> = find_tmod_files(paths);
            let archives: HashMap<String, TmodArchive> = needed_mods
                .into_par_iter()
                .filter_map(|mod_name| {
                    let path = tmod_map.get(&mod_name)?;
                    let archive = TmodArchive::open(path).ok()?;
                    Some((mod_name, archive))
                })
                .collect();

            let mod_tile_results: Vec<(usize, SpriteSheet)> = world
                .mod_tiles
                .par_iter()
                .enumerate()
                .filter_map(|(idx, m)| {
                    let archive = archives.get(&m.mod_name)?;
                    let entry = archive.find_sprite("tiles", &m.name)?;
                    let mod_cache = sprites_cache.join("mods").join(&m.mod_name);
                    let cpath = mod_cache.join(cache_file_key(
                        &format!("t_{}", m.name),
                        &archive.path,
                    ));
                    if let Some(cached) = read_cached_sprite(&cpath) {
                        return Some((idx, cached));
                    }
                    let sheet = archive.extract_sprite(entry).ok()?;
                    write_cached_sprite(&cpath, &sheet);
                    Some((idx, sheet))
                })
                .collect();

            for (idx, sheet) in mod_tile_results {
                if let Some(dom) = sheet.dominant_color() {
                    store.mod_tile_colors[idx] = dom;
                }
                store.mod_tiles.insert(idx, sheet);
            }
            store.stats.mod_tiles_loaded = store.mod_tiles.len();

            let mod_wall_results: Vec<(usize, SpriteSheet)> = world
                .mod_walls
                .par_iter()
                .enumerate()
                .filter_map(|(idx, m)| {
                    let archive = archives.get(&m.mod_name)?;
                    let entry = archive.find_sprite("walls", &m.name)?;
                    let mod_cache = sprites_cache.join("mods").join(&m.mod_name);
                    let cpath = mod_cache.join(cache_file_key(
                        &format!("w_{}", m.name),
                        &archive.path,
                    ));
                    if let Some(cached) = read_cached_sprite(&cpath) {
                        return Some((idx, cached));
                    }
                    let sheet = archive.extract_sprite(entry).ok()?;
                    write_cached_sprite(&cpath, &sheet);
                    Some((idx, sheet))
                })
                .collect();

            for (idx, sheet) in mod_wall_results {
                if let Some(dom) = sheet.dominant_color() {
                    store.mod_wall_colors[idx] = [
                        (dom[0] as u16 * 60 / 100) as u8,
                        (dom[1] as u16 * 60 / 100) as u8,
                        (dom[2] as u16 * 60 / 100) as u8,
                    ];
                }
                store.mod_walls.insert(idx, sheet);
            }
            store.stats.mod_walls_loaded = store.mod_walls.len();
        }

        store
    }

    #[inline]
    pub fn get_tile_sprite(&self, tile_id: u16) -> Option<&SpriteSheet> {
        if tile_id >= MOD_TILE_BASE {
            self.mod_tiles.get(&((tile_id - MOD_TILE_BASE) as usize))
        } else {
            self.vanilla_tiles.get(&tile_id)
        }
    }

    #[inline]
    pub fn get_wall_sprite(&self, wall_id: u16) -> Option<&SpriteSheet> {
        if wall_id >= MOD_WALL_BASE {
            self.mod_walls.get(&((wall_id - MOD_WALL_BASE) as usize))
        } else {
            self.vanilla_walls.get(&wall_id)
        }
    }
}
