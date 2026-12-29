use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use byteorder::{LittleEndian, ReadBytesExt};
use thiserror::Error;

use crate::world::vanilla_data::{vanilla_item_name, vanilla_prefix_name};
use crate::world::{
    ChestData, ChestItem, TileCell, VanillaBossFlags, WorldData, WorldHeader, LIQUID_HONEY,
    LIQUID_LAVA, LIQUID_NONE, LIQUID_SHIMMER, LIQUID_WATER,
};

#[derive(Error, Debug)]
pub enum WldError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid .wld magic header (expected 'relogic')")]
    InvalidMagic,
    #[error("Invalid UTF-8 string in .wld file")]
    InvalidUtf8,
    #[error("Unsupported .wld file type: {0} (expected 2)")]
    InvalidFileType(u8),
    #[error("Missing section offsets in .wld header (found {0})")]
    MissingSections(usize),
    #[error("Tile section mismatch: cursor at {actual}, expected {expected}")]
    TileSectionMismatch { actual: u64, expected: u64 },
}

fn read_7bit_string<R: Read>(r: &mut R) -> Result<String, WldError> {
    let mut len: usize = 0;
    let mut shift: u32 = 0;
    loop {
        let b = r.read_u8()?;
        len |= ((b & 0x7F) as usize) << shift;
        if (b & 0x80) == 0 {
            break;
        }
        shift += 7;
        if shift > 28 {
            return Err(WldError::InvalidUtf8);
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| WldError::InvalidUtf8)
}

fn read_bool<R: Read>(r: &mut R) -> Result<bool, WldError> {
    Ok(r.read_u8()? != 0)
}

pub fn parse_wld(path: &Path) -> Result<WorldData, WldError> {
    let mut data = Vec::new();
    File::open(path)?.read_to_end(&mut data)?;
    let mut cur = Cursor::new(data.as_slice());

    // === File Format Header ===
    let version = cur.read_i32::<LittleEndian>()?;
    let mut magic = [0u8; 7];
    cur.read_exact(&mut magic)?;
    if &magic != b"relogic" {
        return Err(WldError::InvalidMagic);
    }
    let file_type = cur.read_u8()?;
    if file_type != 2 {
        return Err(WldError::InvalidFileType(file_type));
    }
    let _revision = cur.read_u32::<LittleEndian>()?;
    let _favorite = cur.read_u64::<LittleEndian>()?;

    let section_count = cur.read_i16::<LittleEndian>()? as usize;
    if section_count < 3 {
        return Err(WldError::MissingSections(section_count));
    }
    let mut section_offsets = Vec::with_capacity(section_count);
    for _ in 0..section_count {
        section_offsets.push(cur.read_i32::<LittleEndian>()? as u64);
    }

    let importance_count = cur.read_i16::<LittleEndian>()? as usize;
    let importance_bytes = (importance_count + 7) / 8;
    let mut importance_buf = vec![0u8; importance_bytes];
    cur.read_exact(&mut importance_buf)?;
    let mut frame_important = Vec::with_capacity(importance_count);
    for i in 0..importance_count {
        let byte = importance_buf[i / 8];
        let bit = (byte >> (i % 8)) & 1;
        frame_important.push(bit != 0);
    }

    // === Section 0: Header ===
    cur.seek(SeekFrom::Start(section_offsets[0]))?;
    let name = read_7bit_string(&mut cur)?;
    let seed = if version >= 179 {
        read_7bit_string(&mut cur)?
    } else {
        String::new()
    };
    if version >= 179 {
        let _world_gen_version = cur.read_u64::<LittleEndian>()?;
    }
    if version >= 181 {
        let mut _guid = [0u8; 16];
        cur.read_exact(&mut _guid)?;
    }
    let world_id = cur.read_i32::<LittleEndian>()?;
    // left, right, top, bottom in world pixels
    let _left = cur.read_i32::<LittleEndian>()?;
    let _right = cur.read_i32::<LittleEndian>()?;
    let _top = cur.read_i32::<LittleEndian>()?;
    let _bottom = cur.read_i32::<LittleEndian>()?;

    let max_tiles_y = cur.read_i32::<LittleEndian>()?;
    let max_tiles_x = cur.read_i32::<LittleEndian>()?;
    let width = max_tiles_x as u32;
    let height = max_tiles_y as u32;

    let game_mode = if version >= 209 {
        cur.read_i32::<LittleEndian>()?
    } else {
        if read_bool(&mut cur)? { 1 } else { 0 }
    };
    if version >= 222 {
        let _drunk = read_bool(&mut cur)?;
    }
    if version >= 227 {
        let _get_good = read_bool(&mut cur)?;
    }
    if version >= 238 {
        let _tenth = read_bool(&mut cur)?;
    }
    if version >= 239 {
        let _dont_starve = read_bool(&mut cur)?;
    }
    if version >= 241 {
        let _not_the_bees = read_bool(&mut cur)?;
    }
    if version >= 249 {
        let _remix = read_bool(&mut cur)?;
    }
    if version >= 266 {
        let _no_traps = read_bool(&mut cur)?;
    }
    if version >= 267 {
        let _zenith = read_bool(&mut cur)?;
    }
    // Terraria 1.4.5 (v280+) added 9 bytes of secret-seed / world-option flags before creation_time.
    if version >= 280 {
        let mut _v145_flags = [0u8; 9];
        cur.read_exact(&mut _v145_flags)?;
    }
    if version >= 141 {
        let _creation_time = cur.read_i64::<LittleEndian>()?;
    }
    let _moon_type = cur.read_u8()?;
    for _ in 0..3 {
        let _ = cur.read_i32::<LittleEndian>()?; // treeX
    }
    for _ in 0..4 {
        let _ = cur.read_i32::<LittleEndian>()?; // treeStyle
    }
    for _ in 0..3 {
        let _ = cur.read_i32::<LittleEndian>()?; // caveBackX
    }
    for _ in 0..4 {
        let _ = cur.read_i32::<LittleEndian>()?; // caveBackStyle
    }
    let _ice_back_style = cur.read_i32::<LittleEndian>()?;
    let _jungle_back_style = cur.read_i32::<LittleEndian>()?;
    let _hell_back_style = cur.read_i32::<LittleEndian>()?;
    let spawn_x = cur.read_i32::<LittleEndian>()?;
    let spawn_y = cur.read_i32::<LittleEndian>()?;
    let surface_layer = cur.read_f64::<LittleEndian>()?;
    let rock_layer = cur.read_f64::<LittleEndian>()?;
    let _temp_time = cur.read_f64::<LittleEndian>()?;
    let _day_time = read_bool(&mut cur)?;
    let _moon_phase = cur.read_i32::<LittleEndian>()?;
    let _blood_moon = read_bool(&mut cur)?;
    let _eclipse = read_bool(&mut cur)?;
    let dungeon_x = cur.read_i32::<LittleEndian>()?;
    let dungeon_y = cur.read_i32::<LittleEndian>()?;
    let is_crimson = read_bool(&mut cur)?;

    // Vanilla boss/progression flags (WorldFile.SaveWorldHeader order)
    let downed_boss_1 = read_bool(&mut cur)?; // Eye of Cthulhu
    let downed_boss_2 = read_bool(&mut cur)?; // EoW / BoC
    let downed_boss_3 = read_bool(&mut cur)?; // Skeletron
    let downed_queen_bee = read_bool(&mut cur)?;
    let downed_mech_boss_1 = read_bool(&mut cur)?; // Destroyer
    let downed_mech_boss_2 = read_bool(&mut cur)?; // Twins
    let downed_mech_boss_3 = read_bool(&mut cur)?; // Skeletron Prime
    let _downed_mech_boss_any = read_bool(&mut cur)?;
    let downed_plant_boss = read_bool(&mut cur)?; // Plantera
    let downed_golem_boss = read_bool(&mut cur)?; // Golem
    let downed_slime_king = if version >= 118 {
        read_bool(&mut cur)?
    } else {
        false
    };
    let _saved_goblin = read_bool(&mut cur)?;
    let _saved_wizard = read_bool(&mut cur)?;
    let _saved_mech = read_bool(&mut cur)?;
    let _downed_goblins = read_bool(&mut cur)?;
    let _downed_clown = read_bool(&mut cur)?;
    let _downed_frost = read_bool(&mut cur)?;
    let _downed_pirates = read_bool(&mut cur)?;
    let _shadow_orb_smashed = read_bool(&mut cur)?;
    let _spawn_meteor = read_bool(&mut cur)?;
    let _shadow_orb_count = cur.read_u8()?;
    let _altar_count = cur.read_i32::<LittleEndian>()?;
    let hard_mode = read_bool(&mut cur)?;

    let vanilla_bosses = VanillaBossFlags {
        downed_boss_1,
        downed_boss_2,
        downed_boss_3,
        downed_queen_bee,
        downed_mech_boss_1,
        downed_mech_boss_2,
        downed_mech_boss_3,
        downed_plant_boss,
        downed_golem_boss,
        downed_slime_king,
        hard_mode,
    };

    let header = WorldHeader {
        name,
        seed,
        version,
        world_id,
        width,
        height,
        game_mode,
        spawn_x,
        spawn_y,
        dungeon_x,
        dungeon_y,
        surface_layer,
        rock_layer,
        is_crimson,
        vanilla_bosses,
    };

    // === Section 1: Tiles (column-major on disk -> row-major in memory) ===
    cur.seek(SeekFrom::Start(section_offsets[1]))?;
    let total_tiles = (width as usize) * (height as usize);
    let mut tiles = vec![TileCell::empty(); total_tiles];
    let w_usize = width as usize;
    let h_usize = height as usize;

    for x in 0..w_usize {
        let mut y = 0usize;
        while y < h_usize {
            let b1 = cur.read_u8()?;
            let mut b3 = 0u8;
            if (b1 & 0x01) != 0 {
                let b2 = cur.read_u8()?;
                if (b2 & 0x01) != 0 {
                    b3 = cur.read_u8()?;
                    if version >= 269 && (b3 & 0x01) != 0 {
                        let _b4 = cur.read_u8()?;
                    }
                }
            }

            let mut cell = TileCell::empty();

            // Active tile
            if (b1 & 0x02) != 0 {
                let tile_id = if (b1 & 0x20) != 0 {
                    cur.read_u16::<LittleEndian>()?
                } else {
                    cur.read_u8()? as u16
                };
                cell.tile_id = tile_id;

                if frame_important.get(tile_id as usize).copied().unwrap_or(false) {
                    cell.frame_x = cur.read_i16::<LittleEndian>()?;
                    cell.frame_y = cur.read_i16::<LittleEndian>()?;
                }

                if (b3 & 0x08) != 0 {
                    cell.tile_color = cur.read_u8()?;
                }
            }

            // Wall
            if (b1 & 0x04) != 0 {
                cell.wall_id = cur.read_u8()? as u16;
                if (b3 & 0x10) != 0 {
                    cell.wall_color = cur.read_u8()?;
                }
            }

            // Liquid
            let liq = (b1 & 0x18) >> 3;
            if liq != 0 {
                cell.liquid_amount = cur.read_u8()?;
                cell.liquid_type = if (b3 & 0x80) != 0 {
                    LIQUID_SHIMMER
                } else {
                    match liq {
                        1 => LIQUID_WATER,
                        2 => LIQUID_LAVA,
                        3 => LIQUID_HONEY,
                        _ => LIQUID_NONE,
                    }
                };
            }

            // Wall high byte (1.4.0+ / v >= 222)
            if version >= 222 && (b3 & 0x40) != 0 {
                let wall_hi = cur.read_u8()? as u16;
                cell.wall_id |= wall_hi << 8;
            }

            // RLE repeat count
            let rle = match (b1 & 0xC0) >> 6 {
                0 => 0usize,
                1 => cur.read_u8()? as usize,
                _ => cur.read_u16::<LittleEndian>()? as usize,
            };

            let end_y = (y + 1 + rle).min(h_usize);
            for yy in y..end_y {
                tiles[yy * w_usize + x] = cell;
            }
            y = end_y;
        }
    }

    let actual_pos = cur.position();
    if actual_pos != section_offsets[2] {
        return Err(WldError::TileSectionMismatch {
            actual: actual_pos,
            expected: section_offsets[2],
        });
    }

    // === Section 2: Chests ===
    cur.seek(SeekFrom::Start(section_offsets[2]))?;
    let chest_count = cur.read_i16::<LittleEndian>()? as usize;
    let global_max_items = if version < 294 {
        Some(cur.read_i16::<LittleEndian>()? as usize)
    } else {
        None
    };
    let mut chests = Vec::with_capacity(chest_count);
    for idx in 0..chest_count {
        let cx = cur.read_i32::<LittleEndian>()?;
        let cy = cur.read_i32::<LittleEndian>()?;
        let cname = read_7bit_string(&mut cur)?;
        let max_items = match global_max_items {
            Some(m) => m,
            None => cur.read_i32::<LittleEndian>()? as usize,
        };
        let mut items = Vec::new();
        for slot in 0..max_items {
            let stack = cur.read_i16::<LittleEndian>()?;
            if stack > 0 {
                let net_id = cur.read_i32::<LittleEndian>()?;
                let prefix_id = cur.read_u8()?;
                if net_id > 0 && slot < max_items.min(255) {
                    let display = vanilla_item_name(net_id);
                    items.push(ChestItem {
                        slot: slot as u8,
                        mod_name: "Terraria".to_string(),
                        item_id: Some(net_id),
                        item_name: display.clone(),
                        display_name: display,
                        stack: stack as i32,
                        prefix: vanilla_prefix_name(prefix_id).map(ToString::to_string),
                        icon_key: format!("v:{net_id}"),
                    });
                }
            }
        }
        chests.push(ChestData {
            index: idx,
            x: cx,
            y: cy,
            name: cname,
            items,
        });
    }

    Ok(WorldData {
        header,
        tiles,
        frame_important,
        mod_tiles: Vec::new(),
        mod_walls: Vec::new(),
        chests,
        magic_storage: Vec::new(),
        used_mods: Vec::new(),
        calamity: None,
        has_twld: false,
    })
}
