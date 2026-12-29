use rayon::prelude::*;

use crate::assets::sprites::SpriteStore;
use crate::world::vanilla_data::{vanilla_tile_color, vanilla_wall_color};
use crate::world::{
    WorldData, LIQUID_HONEY, LIQUID_LAVA, LIQUID_SHIMMER, LIQUID_WATER, MOD_TILE_BASE, MOD_WALL_BASE,
};

/// Build a 1 px/tile RGBA overview bitmap (width * height * 4 bytes) using rayon.
pub fn build_overview_rgba(world: &WorldData, sprites: Option<&SpriteStore>) -> Vec<u8> {
    let width = world.header.width as usize;
    let height = world.header.height as usize;
    let surface = world.header.surface_layer;
    let rock = world.header.rock_layer;
    let underworld = (height as f64) - 200.0;

    let fallback_store;
    let active_colors = match sprites {
        Some(s) => s,
        None => {
            fallback_store = SpriteStore::empty(world);
            &fallback_store
        }
    };
    let mod_tile_colors = &active_colors.mod_tile_colors;
    let mod_wall_colors = &active_colors.mod_wall_colors;

    let mut rgba = vec![0u8; width * height * 4];
    let row_bytes = width * 4;

    rgba.par_chunks_mut(row_bytes)
        .enumerate()
        .for_each(|(y, out_row)| {
            let bg = depth_background(y as f64, surface, rock, underworld);
            let tile_row = &world.tiles[y * width..(y + 1) * width];

            for (x, cell) in tile_row.iter().enumerate() {
                let mut rgb = bg;

                if cell.has_wall() {
                    let wc = if cell.wall_id >= MOD_WALL_BASE {
                        mod_wall_colors
                            .get((cell.wall_id - MOD_WALL_BASE) as usize)
                            .copied()
                            .unwrap_or([60, 60, 72])
                    } else {
                        vanilla_wall_color(cell.wall_id)
                    };
                    rgb = wc;
                }

                if cell.has_tile() {
                    rgb = if cell.tile_id >= MOD_TILE_BASE {
                        mod_tile_colors
                            .get((cell.tile_id - MOD_TILE_BASE) as usize)
                            .copied()
                            .unwrap_or([180, 100, 200])
                    } else {
                        vanilla_tile_color(cell.tile_id)
                    };
                }

                if cell.has_liquid() {
                    let (lr, lg, lb, alpha) = match cell.liquid_type {
                        LIQUID_WATER => (24u16, 118u16, 224u16, 145u16),
                        LIQUID_LAVA => (252u16, 78u16, 16u16, 210u16),
                        LIQUID_HONEY => (246u16, 184u16, 24u16, 195u16),
                        LIQUID_SHIMMER => (224u16, 142u16, 255u16, 205u16),
                        _ => (0, 0, 0, 0),
                    };
                    if alpha > 0 {
                        let inv = 255 - alpha;
                        rgb = [
                            ((rgb[0] as u16 * inv + lr * alpha) / 255) as u8,
                            ((rgb[1] as u16 * inv + lg * alpha) / 255) as u8,
                            ((rgb[2] as u16 * inv + lb * alpha) / 255) as u8,
                        ];
                    }
                }

                let off = x * 4;
                out_row[off] = rgb[0];
                out_row[off + 1] = rgb[1];
                out_row[off + 2] = rgb[2];
                out_row[off + 3] = 255;
            }
        });

    rgba
}

#[inline]
pub fn depth_background(y: f64, surface: f64, rock: f64, underworld: f64) -> [u8; 3] {
    if y < surface {
        let t = (y / surface.max(1.0)).clamp(0.0, 1.0);
        [
            lerp_u8(20, 132, t),
            lerp_u8(26, 178, t),
            lerp_u8(54, 242, t),
        ]
    } else if y < rock {
        [68, 48, 36]
    } else if y < underworld {
        [38, 38, 46]
    } else {
        [34, 18, 22]
    }
}

#[inline]
fn lerp_u8(a: u8, b: u8, t: f64) -> u8 {
    (a as f64 + (b as f64 - a as f64) * t).round() as u8
}
