mod assets;
mod discovery;
mod parsers;
mod render;
mod world;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};

use crate::assets::discovery::AssetPaths;
use crate::assets::sprites::{clear_cache_dir, SpriteStore};
use crate::discovery::WorldFileEntry;
use crate::parsers::{twld::apply_twld, wld::parse_wld};
use crate::render::chunks::{render_chunk_rgba, CHUNK_SIZE};
use crate::render::overview::build_overview_rgba;
use crate::world::analyzer::analyze_world;
use crate::world::{
    liquid_name, ChestData, ChestSummaryLite, MagicStorageNetwork, MagicStorageSummary,
    TileHoverInfo, WorldAnalysis, WorldData, WorldSummary, MOD_TILE_BASE, MOD_WALL_BASE,
};

struct AppState {
    world: RwLock<Option<Arc<WorldData>>>,
    sprites: RwLock<Option<Arc<SpriteStore>>>,
    analysis: RwLock<Option<Arc<WorldAnalysis>>>,
    overview: RwLock<Option<Vec<u8>>>,
    asset_paths: RwLock<AssetPaths>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoadProgress {
    stage: String,
    percent: u8,
}

fn emit_progress(app: &AppHandle, stage: &str, percent: u8) {
    let _ = app.emit(
        "load-progress",
        LoadProgress {
            stage: stage.to_string(),
            percent,
        },
    );
}

#[tauri::command]
fn scan_worlds() -> Vec<WorldFileEntry> {
    discovery::scan_worlds()
}

#[tauri::command]
fn get_initial_world() -> Option<String> {
    let arg = std::env::args().nth(1)?;
    let p = PathBuf::from(&arg);
    if p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("wld"))
            .unwrap_or(false)
    {
        Some(arg)
    } else {
        None
    }
}

#[tauri::command]
fn get_asset_paths(state: State<'_, AppState>) -> AssetPaths {
    state.asset_paths.read().unwrap().clone()
}

#[tauri::command]
fn set_asset_paths(
    state: State<'_, AppState>,
    terraria_images: Option<String>,
    local_mods: Option<String>,
    workshop_mods: Option<String>,
) -> AssetPaths {
    let mut paths = state.asset_paths.write().unwrap();
    paths.terraria_images = terraria_images
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    paths.local_mods = local_mods
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    paths.workshop_mods = workshop_mods
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    paths.clone()
}

#[tauri::command]
fn clear_sprite_cache(state: State<'_, AppState>) -> Result<u64, String> {
    let cache_dir = state.asset_paths.read().unwrap().cache_dir.clone();
    clear_cache_dir(&cache_dir)
}

#[tauri::command]
async fn load_world(
    app: AppHandle,
    state: State<'_, AppState>,
    wld_path: String,
    twld_path: Option<String>,
) -> Result<WorldSummary, String> {
    let app_clone = app.clone();
    let asset_paths = state.asset_paths.read().unwrap().clone();

    let (world, sprites, analysis, overview, load_ms) =
        tauri::async_runtime::spawn_blocking(move || {
            let start = Instant::now();
            let wld = PathBuf::from(&wld_path);
            let twld = twld_path
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .or_else(|| {
                    let sibling = wld.with_extension("twld");
                    sibling.is_file().then_some(sibling)
                });

            emit_progress(&app_clone, "Parsing .wld world data...", 12);
            let mut world = parse_wld(&wld).map_err(|e| format!("Failed to parse .wld: {e}"))?;

            if let Some(twld_file) = twld {
                emit_progress(&app_clone, "Parsing .twld modded overlay & metadata...", 32);
                apply_twld(&twld_file, &mut world)
                    .map_err(|e| format!("Failed to parse .twld: {e}"))?;
            }

            emit_progress(&app_clone, "Analyzing biomes, markers & bosses...", 50);
            let analysis = analyze_world(&world);

            emit_progress(&app_clone, "Extracting vanilla & modded sprites...", 66);
            let sprites = SpriteStore::load_for_world(&world, &asset_paths);

            emit_progress(&app_clone, "Rendering 1px/tile world overview...", 86);
            let overview = build_overview_rgba(&world, Some(&sprites));

            emit_progress(&app_clone, "Ready", 100);
            let load_ms = start.elapsed().as_millis() as u64;
            Ok::<_, String>((world, sprites, analysis, overview, load_ms))
        })
        .await
        .map_err(|e| format!("Background task failed: {e}"))??;

    let summary = WorldSummary {
        name: world.header.name.clone(),
        seed: world.header.seed.clone(),
        version: world.header.version,
        width: world.header.width,
        height: world.header.height,
        game_mode: world.game_mode_label().to_string(),
        is_crimson: world.header.is_crimson,
        has_twld: world.has_twld,
        mod_tile_count: world.mod_tiles.len(),
        mod_wall_count: world.mod_walls.len(),
        chest_count: world.chests.len(),
        used_mods: world.used_mods.clone(),
        spawn_x: world.header.spawn_x,
        spawn_y: world.header.spawn_y,
        surface_layer: world.header.surface_layer,
        rock_layer: world.header.rock_layer,
        load_ms,
        sprite_stats: sprites.stats.clone(),
    };

    *state.world.write().unwrap() = Some(Arc::new(world));
    *state.sprites.write().unwrap() = Some(Arc::new(sprites));
    *state.analysis.write().unwrap() = Some(Arc::new(analysis));
    *state.overview.write().unwrap() = Some(overview);

    Ok(summary)
}

#[tauri::command]
fn get_overview(state: State<'_, AppState>) -> Result<Response, String> {
    let guard = state.overview.read().unwrap();
    match guard.as_ref() {
        Some(bytes) => Ok(Response::new(bytes.clone())),
        None => Err("No world loaded".to_string()),
    }
}

#[tauri::command]
fn get_world_analysis(state: State<'_, AppState>) -> Result<WorldAnalysis, String> {
    let guard = state.analysis.read().unwrap();
    guard
        .as_ref()
        .map(|a| (**a).clone())
        .ok_or_else(|| "No world loaded".to_string())
}

#[tauri::command]
fn get_chests(state: State<'_, AppState>) -> Result<Vec<ChestSummaryLite>, String> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref().ok_or_else(|| "No world loaded".to_string())?;
    Ok(world
        .chests
        .iter()
        .map(|c| ChestSummaryLite {
            index: c.index,
            x: c.x,
            y: c.y,
            name: if c.name.is_empty() {
                format!("Chest #{}", c.index)
            } else {
                c.name.clone()
            },
            item_count: c.item_count(),
            item_names: c
                .items
                .iter()
                .map(|i| format!("{} {}", i.mod_name, i.display_name))
                .collect(),
        })
        .collect())
}

#[tauri::command]
fn get_chest_detail(state: State<'_, AppState>, index: usize) -> Result<ChestData, String> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref().ok_or_else(|| "No world loaded".to_string())?;
    world
        .chests
        .get(index)
        .cloned()
        .ok_or_else(|| format!("Chest #{index} not found"))
}

#[tauri::command]
fn get_magic_storage(state: State<'_, AppState>) -> Result<Vec<MagicStorageSummary>, String> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref().ok_or_else(|| "No world loaded".to_string())?;
    Ok(world
        .magic_storage
        .iter()
        .map(|m| MagicStorageSummary {
            index: m.index,
            name: m.name.clone(),
            heart_x: m.heart_x,
            heart_y: m.heart_y,
            unit_count: m.unit_count,
            unique_items: m.items.len(),
            total_stack: m.total_stack,
            item_names: m
                .items
                .iter()
                .map(|i| format!("{} {}", i.mod_name, i.display_name))
                .collect(),
        })
        .collect())
}

#[tauri::command]
fn get_magic_storage_detail(
    state: State<'_, AppState>,
    index: usize,
) -> Result<MagicStorageNetwork, String> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref().ok_or_else(|| "No world loaded".to_string())?;
    world
        .magic_storage
        .get(index)
        .cloned()
        .ok_or_else(|| format!("Magic Storage network #{index} not found"))
}

#[tauri::command]
async fn get_item_icons(
    state: State<'_, AppState>,
    keys: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let sprites = state
        .sprites
        .read()
        .unwrap()
        .clone()
        .ok_or_else(|| "Sprites not loaded".to_string())?;
    tauri::async_runtime::spawn_blocking(move || sprites.get_item_icons(&keys))
        .await
        .map_err(|e| format!("Icon extraction failed: {e}"))
}

#[tauri::command]
async fn render_chunk(
    state: State<'_, AppState>,
    chunk_x: u32,
    chunk_y: u32,
) -> Result<Response, String> {
    let world = state
        .world
        .read()
        .unwrap()
        .clone()
        .ok_or_else(|| "No world loaded".to_string())?;
    let sprites = state
        .sprites
        .read()
        .unwrap()
        .clone()
        .ok_or_else(|| "Sprites not loaded".to_string())?;

    let bytes = tauri::async_runtime::spawn_blocking(move || {
        render_chunk_rgba(&world, &sprites, chunk_x, chunk_y, CHUNK_SIZE)
    })
    .await
    .map_err(|e| format!("Chunk render failed: {e}"))?;

    Ok(Response::new(bytes))
}

#[tauri::command]
fn inspect_tile(state: State<'_, AppState>, x: u32, y: u32) -> Option<TileHoverInfo> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref()?;
    let cell = world.tile_at(x, y)?;
    let chest = world.chest_at(x, y);
    let storage = world.magic_storage_at(x, y);

    Some(TileHoverInfo {
        x,
        y,
        depth_layer: world.depth_layer(y).to_string(),
        tile_name: world.tile_display_name(cell.tile_id),
        wall_name: world.wall_display_name(cell.wall_id),
        liquid_name: liquid_name(cell.liquid_type).map(ToString::to_string),
        chest_index: chest.map(|c| c.index),
        chest_name: chest.map(|c| {
            if c.name.is_empty() {
                format!("Chest #{}", c.index)
            } else {
                c.name.clone()
            }
        }),
        chest_items: chest.map(|c| c.item_count()),
        storage_name: storage.map(|s| s.name.clone()),
        storage_items: storage.map(|s| s.items.len()),
        tile_is_modded: cell.has_tile() && cell.tile_id >= MOD_TILE_BASE,
        wall_is_modded: cell.has_wall() && cell.wall_id >= MOD_WALL_BASE,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let asset_paths = AssetPaths::discover();
    tauri::Builder::default()
        .manage(AppState {
            world: RwLock::new(None),
            sprites: RwLock::new(None),
            analysis: RwLock::new(None),
            overview: RwLock::new(None),
            asset_paths: RwLock::new(asset_paths),
        })
        .invoke_handler(tauri::generate_handler![
            scan_worlds,
            get_initial_world,
            load_world,
            get_overview,
            get_world_analysis,
            get_chests,
            get_chest_detail,
            get_magic_storage,
            get_magic_storage_detail,
            get_item_icons,
            render_chunk,
            inspect_tile,
            get_asset_paths,
            set_asset_paths,
            clear_sprite_cache,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Terra Atlas");
}
