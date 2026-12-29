use crate::assets::sprites::SpriteStore;
use crate::assets::SpriteSheet;
use crate::render::overview::depth_background;
use crate::world::vanilla_data::{vanilla_tile_color, vanilla_wall_color};
use crate::world::{
    WorldData, LIQUID_HONEY, LIQUID_LAVA, LIQUID_SHIMMER, LIQUID_WATER, MOD_TILE_BASE, MOD_WALL_BASE,
};

pub const CHUNK_SIZE: u32 = 32;
pub const TILE_PX: u32 = 16;

/// Render a `chunk_size x chunk_size` tile chunk at 16 px/tile (512x512 RGBA8 for CHUNK_SIZE=32).
pub fn render_chunk_rgba(
    world: &WorldData,
    sprites: &SpriteStore,
    chunk_x: u32,
    chunk_y: u32,
    chunk_size: u32,
) -> Vec<u8> {
    let out_w = (chunk_size * TILE_PX) as usize;
    let out_h = (chunk_size * TILE_PX) as usize;
    let mut buf = vec![0u8; out_w * out_h * 4];

    let start_tx = chunk_x * chunk_size;
    let start_ty = chunk_y * chunk_size;
    let surface = world.header.surface_layer;
    let rock = world.header.rock_layer;
    let underworld = (world.header.height as f64) - 200.0;

    for ly in 0..chunk_size {
        let ty = start_ty + ly;
        let bg = depth_background(ty as f64, surface, rock, underworld);
        let dst_y0 = (ly * TILE_PX) as usize;

        for lx in 0..chunk_size {
            let tx = start_tx + lx;
            let dst_x0 = (lx * TILE_PX) as usize;

            // 1. Background fill
            fill_rect(&mut buf, out_w, dst_x0, dst_y0, 16, 16, bg);

            let Some(cell) = world.tile_at(tx, ty) else {
                continue;
            };

            // 2. Wall layer (slightly darkened so foreground tiles pop clearly)
            if cell.has_wall() {
                if let Some(ws) = sprites.get_wall_sprite(cell.wall_id) {
                    let (sx, sy) = pick_wall_frame(ws, tx, ty);
                    blit_sprite_tinted(&mut buf, out_w, ws, sx, sy, dst_x0, dst_y0, 184);
                } else {
                    let wc = if cell.wall_id >= MOD_WALL_BASE {
                        sprites
                            .mod_wall_colors
                            .get((cell.wall_id - MOD_WALL_BASE) as usize)
                            .copied()
                            .unwrap_or([60, 60, 72])
                    } else {
                        vanilla_wall_color(cell.wall_id)
                    };
                    fill_rect(&mut buf, out_w, dst_x0, dst_y0, 16, 16, wc);
                }
            }

            // 3. Foreground tile layer
            if cell.has_tile() {
                if let Some(ts) = sprites.get_tile_sprite(cell.tile_id) {
                    let is_framed = if cell.tile_id >= MOD_TILE_BASE {
                        world
                            .mod_tiles
                            .get((cell.tile_id - MOD_TILE_BASE) as usize)
                            .map(|m| m.framed)
                            .unwrap_or(false)
                    } else {
                        world
                            .frame_important
                            .get(cell.tile_id as usize)
                            .copied()
                            .unwrap_or(false)
                    };

                    let (sx, sy) = if is_framed {
                        let fx = cell.frame_x.max(0) as u32;
                        let fy = cell.frame_y.max(0) as u32;
                        clamp_frame(ts, fx, fy)
                    } else {
                        pick_auto_frame(world, ts, tx, ty)
                    };

                    blit_sprite_tinted(&mut buf, out_w, ts, sx, sy, dst_x0, dst_y0, 255);
                } else {
                    let tc = if cell.tile_id >= MOD_TILE_BASE {
                        sprites
                            .mod_tile_colors
                            .get((cell.tile_id - MOD_TILE_BASE) as usize)
                            .copied()
                            .unwrap_or([180, 100, 200])
                    } else {
                        vanilla_tile_color(cell.tile_id)
                    };
                    draw_bordered_placeholder(&mut buf, out_w, dst_x0, dst_y0, tc);
                }
            }

            // 4. Liquid overlay
            if cell.has_liquid() {
                let (lr, lg, lb, alpha) = match cell.liquid_type {
                    LIQUID_WATER => (24u16, 118u16, 224u16, 138u16),
                    LIQUID_LAVA => (252u16, 78u16, 16u16, 205u16),
                    LIQUID_HONEY => (246u16, 184u16, 24u16, 190u16),
                    LIQUID_SHIMMER => (224u16, 142u16, 255u16, 200u16),
                    _ => (0, 0, 0, 0),
                };
                if alpha > 0 {
                    let h = (((cell.liquid_amount as u32) * 16 + 127) / 255).clamp(1, 16) as usize;
                    let y_start = dst_y0 + (16 - h);
                    blend_rect(&mut buf, out_w, dst_x0, y_start, 16, h, [lr, lg, lb], alpha);
                }
            }
        }
    }

    buf
}

#[inline]
fn has_solid_neighbor(world: &WorldData, x: i64, y: i64) -> bool {
    if x < 0 || y < 0 || x >= world.header.width as i64 || y >= world.header.height as i64 {
        return true;
    }
    world
        .tile_at(x as u32, y as u32)
        .map(|c| c.has_tile())
        .unwrap_or(false)
}

#[inline]
fn clamp_frame(sheet: &SpriteSheet, fx: u32, fy: u32) -> (u32, u32) {
    if sheet.width <= 16 && sheet.height <= 16 {
        return (0, 0);
    }
    let sx = if fx + 16 <= sheet.width { fx } else { 0 };
    let sy = if fy + 16 <= sheet.height { fy } else { 0 };
    (sx, sy)
}

fn pick_wall_frame(sheet: &SpriteSheet, tx: u32, ty: u32) -> (u32, u32) {
    // Terraria wall sheets use 32x32 cells on a 36px stride; the solid 16x16 wall core sits at (+8, +8).
    let sx = 36 + ((tx + ty) % 3) * 36 + 8;
    let sy = 36 + 8;
    if sx + 16 <= sheet.width && sy + 16 <= sheet.height {
        (sx, sy)
    } else if 36 + 8 + 16 <= sheet.width && 36 + 8 + 16 <= sheet.height {
        (36 + 8, 36 + 8)
    } else if sheet.width >= 24 && sheet.height >= 24 {
        (8, 8)
    } else {
        (0, 0)
    }
}

fn pick_auto_frame(world: &WorldData, sheet: &SpriteSheet, tx: u32, ty: u32) -> (u32, u32) {
    let xi = tx as i64;
    let yi = ty as i64;
    let up = has_solid_neighbor(world, xi, yi - 1);
    let down = has_solid_neighbor(world, xi, yi + 1);
    let left = has_solid_neighbor(world, xi - 1, yi);
    let right = has_solid_neighbor(world, xi + 1, yi);

    let (fx, fy) = match (up, down, left, right) {
        (true, true, true, true) => (18 + ((tx + ty) % 3) * 18, 18),
        (false, true, true, true) => (18 + (tx % 3) * 18, 0),
        (true, false, true, true) => (18 + (tx % 3) * 18, 36),
        (true, true, false, true) => (0, (ty % 3) * 18),
        (true, true, true, false) => (72, (ty % 3) * 18),
        (false, true, false, true) => (0, 54),
        (false, true, true, false) => (18, 54),
        (true, false, false, true) => (0, 72),
        (true, false, true, false) => (18, 72),
        _ => (162, 54),
    };
    clamp_frame(sheet, fx, fy)
}

#[inline]
fn fill_rect(buf: &mut [u8], stride: usize, x0: usize, y0: usize, w: usize, h: usize, rgb: [u8; 3]) {
    for y in y0..y0 + h {
        let row = y * stride * 4;
        for x in x0..x0 + w {
            let off = row + x * 4;
            buf[off] = rgb[0];
            buf[off + 1] = rgb[1];
            buf[off + 2] = rgb[2];
            buf[off + 3] = 255;
        }
    }
}

#[inline]
fn blend_rect(
    buf: &mut [u8],
    stride: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    rgb: [u16; 3],
    alpha: u16,
) {
    let inv = 255 - alpha;
    for y in y0..y0 + h {
        let row = y * stride * 4;
        for x in x0..x0 + w {
            let off = row + x * 4;
            buf[off] = ((buf[off] as u16 * inv + rgb[0] * alpha) / 255) as u8;
            buf[off + 1] = ((buf[off + 1] as u16 * inv + rgb[1] * alpha) / 255) as u8;
            buf[off + 2] = ((buf[off + 2] as u16 * inv + rgb[2] * alpha) / 255) as u8;
        }
    }
}

#[inline]
fn draw_bordered_placeholder(buf: &mut [u8], stride: usize, x0: usize, y0: usize, rgb: [u8; 3]) {
    let border = [
        (rgb[0] as u16 * 65 / 100) as u8,
        (rgb[1] as u16 * 65 / 100) as u8,
        (rgb[2] as u16 * 65 / 100) as u8,
    ];
    for dy in 0..16usize {
        let row = (y0 + dy) * stride * 4;
        for dx in 0..16usize {
            let c = if dx == 0 || dx == 15 || dy == 0 || dy == 15 {
                border
            } else {
                rgb
            };
            let off = row + (x0 + dx) * 4;
            buf[off] = c[0];
            buf[off + 1] = c[1];
            buf[off + 2] = c[2];
            buf[off + 3] = 255;
        }
    }
}

#[inline]
fn blit_sprite_tinted(
    buf: &mut [u8],
    dst_stride: usize,
    sheet: &SpriteSheet,
    sx: u32,
    sy: u32,
    dst_x0: usize,
    dst_y0: usize,
    tint_mul: u16,
) {
    let sw = sheet.width as usize;
    let sh = sheet.height as usize;
    let sx = sx as usize;
    let sy = sy as usize;
    let copy_w = 16usize.min(sw.saturating_sub(sx));
    let copy_h = 16usize.min(sh.saturating_sub(sy));

    for dy in 0..copy_h {
        let src_row = (sy + dy) * sw * 4;
        let dst_row = (dst_y0 + dy) * dst_stride * 4;
        for dx in 0..copy_w {
            let soff = src_row + (sx + dx) * 4;
            let sa = sheet.rgba[soff + 3] as u16;
            if sa == 0 {
                continue;
            }
            let sr = (sheet.rgba[soff] as u16 * tint_mul) / 255;
            let sg = (sheet.rgba[soff + 1] as u16 * tint_mul) / 255;
            let sb = (sheet.rgba[soff + 2] as u16 * tint_mul) / 255;
            let doff = dst_row + (dst_x0 + dx) * 4;
            if sa == 255 {
                buf[doff] = sr as u8;
                buf[doff + 1] = sg as u8;
                buf[doff + 2] = sb as u8;
                buf[doff + 3] = 255;
            } else {
                let inv = 255 - sa;
                buf[doff] = ((buf[doff] as u16 * inv + sr * sa) / 255) as u8;
                buf[doff + 1] = ((buf[doff + 1] as u16 * inv + sg * sa) / 255) as u8;
                buf[doff + 2] = ((buf[doff + 2] as u16 * inv + sb * sa) / 255) as u8;
                buf[doff + 3] = 255;
            }
        }
    }
}
