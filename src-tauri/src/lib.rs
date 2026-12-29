mod discovery;
mod parsers;
mod render;
mod world;

use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, State};

use crate::discovery::WorldFileEntry;
use crate::parsers::{twld::apply_twld, wld::parse_wld};
use crate::render::overview::build_overview_rgba;
use crate::world::{
    liquid_name, TileHoverInfo, WorldData, WorldSummary, MOD_TILE_BASE, MOD_WALL_BASE,
};

struct AppState {
    world: RwLock<Option<Arc<WorldData>>>,
    overview: RwLock<Option<Vec<u8>>>,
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
async fn load_world(
    app: AppHandle,
    state: State<'_, AppState>,
    wld_path: String,
    twld_path: Option<String>,
) -> Result<WorldSummary, String> {
    let app_clone = app.clone();
    let (world, overview, load_ms) = tauri::async_runtime::spawn_blocking(move || {
        let start = Instant::now();
        let wld = PathBuf::from(&wld_path);
        let twld = twld_path
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(|| {
                let sibling = wld.with_extension("twld");
                sibling.is_file().then_some(sibling)
            });

        emit_progress(&app_clone, "Parsing .wld world data...", 15);
        let mut world = parse_wld(&wld).map_err(|e| format!("Failed to parse .wld: {e}"))?;

        if let Some(twld_file) = twld {
            emit_progress(&app_clone, "Parsing .twld modded tile overlay...", 45);
            apply_twld(&twld_file, &mut world)
                .map_err(|e| format!("Failed to parse .twld: {e}"))?;
        }

        emit_progress(&app_clone, "Rendering 1px/tile world overview...", 75);
        let overview = build_overview_rgba(&world);

        emit_progress(&app_clone, "Ready", 100);
        let load_ms = start.elapsed().as_millis() as u64;
        Ok::<_, String>((world, overview, load_ms))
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
    };

    *state.world.write().unwrap() = Some(Arc::new(world));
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
fn inspect_tile(state: State<'_, AppState>, x: u32, y: u32) -> Option<TileHoverInfo> {
    let guard = state.world.read().unwrap();
    let world = guard.as_ref()?;
    let cell = world.tile_at(x, y)?;
    let chest = world.chest_at(x, y);

    Some(TileHoverInfo {
        x,
        y,
        depth_layer: world.depth_layer(y).to_string(),
        tile_name: world.tile_display_name(cell.tile_id),
        wall_name: world.wall_display_name(cell.wall_id),
        liquid_name: liquid_name(cell.liquid_type).map(ToString::to_string),
        chest_name: chest.map(|c| {
            if c.name.is_empty() {
                format!("Chest #{}", c.index)
            } else {
                c.name.clone()
            }
        }),
        chest_items: chest.map(|c| c.item_count),
        tile_is_modded: cell.has_tile() && cell.tile_id >= MOD_TILE_BASE,
        wall_is_modded: cell.has_wall() && cell.wall_id >= MOD_WALL_BASE,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            world: RwLock::new(None),
            overview: RwLock::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            scan_worlds,
            load_world,
            get_overview,
            inspect_tile,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Terra Atlas");
}
