use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use flate2::read::GzDecoder;
use thiserror::Error;

use crate::world::{ModEntry, WorldData, MOD_TILE_BASE, MOD_WALL_BASE};

#[derive(Error, Debug)]
pub enum TwldError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid NBT tag type {0} at offset {1}")]
    UnknownTag(u8, u64),
    #[error("Invalid UTF-8 string in .twld NBT")]
    InvalidUtf8,
    #[error("Unexpected root tag type {0} (expected Compound 10)")]
    InvalidRoot(u8),
    #[error("tileData cursor mismatch: consumed {actual} of {expected} bytes")]
    TileDataMismatch { actual: usize, expected: usize },
    #[error("wallData cursor mismatch: consumed {actual} of {expected} bytes")]
    WallDataMismatch { actual: usize, expected: usize },
}

#[derive(Debug)]
#[allow(dead_code)]
enum NbtValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<NbtValue>),
    Compound(HashMap<String, NbtValue>),
    IntArray(Vec<i32>),
}

impl NbtValue {
    fn as_compound(&self) -> Option<&HashMap<String, NbtValue>> {
        match self {
            NbtValue::Compound(m) => Some(m),
            _ => None,
        }
    }
    fn as_list(&self) -> Option<&[NbtValue]> {
        match self {
            NbtValue::List(v) => Some(v),
            _ => None,
        }
    }
    fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            NbtValue::ByteArray(b) => Some(b),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            NbtValue::String(s) => Some(s),
            _ => None,
        }
    }
    fn as_i32(&self) -> Option<i32> {
        match self {
            NbtValue::Byte(v) => Some(*v as i32),
            NbtValue::Short(v) => Some(*v as i32),
            NbtValue::Int(v) => Some(*v),
            _ => None,
        }
    }
}

fn read_nbt_string(cur: &mut Cursor<&[u8]>) -> Result<String, TwldError> {
    let len = cur.read_u16::<BigEndian>()? as usize;
    let mut buf = vec![0u8; len];
    cur.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| TwldError::InvalidUtf8)
}

fn read_nbt_payload(cur: &mut Cursor<&[u8]>, tag: u8) -> Result<NbtValue, TwldError> {
    match tag {
        1 => Ok(NbtValue::Byte(cur.read_i8()?)),
        2 => Ok(NbtValue::Short(cur.read_i16::<BigEndian>()?)),
        3 => Ok(NbtValue::Int(cur.read_i32::<BigEndian>()?)),
        4 => Ok(NbtValue::Long(cur.read_i64::<BigEndian>()?)),
        5 => Ok(NbtValue::Float(cur.read_f32::<BigEndian>()?)),
        6 => Ok(NbtValue::Double(cur.read_f64::<BigEndian>()?)),
        7 => {
            let len = cur.read_i32::<BigEndian>()? as usize;
            let mut buf = vec![0u8; len];
            cur.read_exact(&mut buf)?;
            Ok(NbtValue::ByteArray(buf))
        }
        8 => Ok(NbtValue::String(read_nbt_string(cur)?)),
        9 => {
            let elem_tag = cur.read_u8()?;
            let len = cur.read_i32::<BigEndian>()? as usize;
            let mut items = Vec::with_capacity(len);
            for _ in 0..len {
                items.push(read_nbt_payload(cur, elem_tag)?);
            }
            Ok(NbtValue::List(items))
        }
        10 => {
            let mut map = HashMap::new();
            loop {
                let child_tag = cur.read_u8()?;
                if child_tag == 0 {
                    break;
                }
                let key = read_nbt_string(cur)?;
                let val = read_nbt_payload(cur, child_tag)?;
                map.insert(key, val);
            }
            Ok(NbtValue::Compound(map))
        }
        11 => {
            let len = cur.read_i32::<BigEndian>()? as usize;
            let mut items = Vec::with_capacity(len);
            for _ in 0..len {
                items.push(cur.read_i32::<BigEndian>()?);
            }
            Ok(NbtValue::IntArray(items))
        }
        other => Err(TwldError::UnknownTag(other, cur.position().saturating_sub(1))),
    }
}

/// Apply tModLoader `.twld` modded tile/wall overlay and metadata onto a parsed `WorldData`.
pub fn apply_twld(path: &Path, world: &mut WorldData) -> Result<(), TwldError> {
    let file = File::open(path)?;
    let mut decoder = GzDecoder::new(file);
    let mut raw = Vec::new();
    decoder.read_to_end(&mut raw)?;

    let mut cur = Cursor::new(raw.as_slice());
    let root_tag = cur.read_u8()?;
    if root_tag != 10 {
        return Err(TwldError::InvalidRoot(root_tag));
    }
    let _root_name = read_nbt_string(&mut cur)?;
    let root = match read_nbt_payload(&mut cur, 10)? {
        NbtValue::Compound(m) => m,
        _ => return Err(TwldError::InvalidRoot(root_tag)),
    };

    // Extract usedMods from 0header
    if let Some(used_mods) = root
        .get("0header")
        .and_then(NbtValue::as_compound)
        .and_then(|h| h.get("usedMods"))
        .and_then(NbtValue::as_list)
    {
        world.used_mods = used_mods
            .iter()
            .filter_map(|v| v.as_str().map(ToString::to_string))
            .collect();
    }

    if let Some(tiles_tag) = root.get("tiles").and_then(NbtValue::as_compound) {
        // Build tileMap: save_type -> (mod_tile_index, framed)
        let mut tile_map: HashMap<u16, (usize, bool)> = HashMap::new();
        if let Some(entries) = tiles_tag.get("tileMap").and_then(NbtValue::as_list) {
            for entry in entries {
                if let Some(m) = entry.as_compound() {
                    let value = m.get("value").and_then(NbtValue::as_i32).unwrap_or(0) as u16;
                    let mod_name = m
                        .get("mod")
                        .and_then(NbtValue::as_str)
                        .unwrap_or("Unknown")
                        .to_string();
                    let name = m
                        .get("name")
                        .and_then(NbtValue::as_str)
                        .unwrap_or("Unknown")
                        .to_string();
                    let framed = m.get("framed").and_then(NbtValue::as_i32).unwrap_or(0) != 0;
                    let idx = world.mod_tiles.len();
                    world.mod_tiles.push(ModEntry {
                        mod_name,
                        name,
                        framed,
                    });
                    tile_map.insert(value, (idx, framed));
                }
            }
        }

        // Build wallMap: save_type -> mod_wall_index
        let mut wall_map: HashMap<u16, usize> = HashMap::new();
        if let Some(entries) = tiles_tag.get("wallMap").and_then(NbtValue::as_list) {
            for entry in entries {
                if let Some(m) = entry.as_compound() {
                    let value = m.get("value").and_then(NbtValue::as_i32).unwrap_or(0) as u16;
                    let mod_name = m
                        .get("mod")
                        .and_then(NbtValue::as_str)
                        .unwrap_or("Unknown")
                        .to_string();
                    let name = m
                        .get("name")
                        .and_then(NbtValue::as_str)
                        .unwrap_or("Unknown")
                        .to_string();
                    let idx = world.mod_walls.len();
                    world.mod_walls.push(ModEntry {
                        mod_name,
                        name,
                        framed: false,
                    });
                    wall_map.insert(value, idx);
                }
            }
        }

        let width = world.header.width as usize;
        let height = world.header.height as usize;

        // Apply tileData (column-major)
        if let Some(tile_bytes) = tiles_tag.get("tileData").and_then(NbtValue::as_bytes) {
            let mut tc = Cursor::new(tile_bytes);
            for x in 0..width {
                for y in 0..height {
                    let save_type = tc.read_u16::<LittleEndian>()?;
                    if save_type == 0 {
                        continue;
                    }
                    let cell = &mut world.tiles[y * width + x];
                    if let Some(&(idx, framed)) = tile_map.get(&save_type) {
                        cell.tile_id = MOD_TILE_BASE + idx as u16;
                        if framed {
                            cell.frame_x = tc.read_i16::<LittleEndian>()?;
                            cell.frame_y = tc.read_i16::<LittleEndian>()?;
                        }
                        cell.tile_color = tc.read_u8()?;
                    } else {
                        // Unknown saveType: skip paint byte at minimum
                        cell.tile_color = tc.read_u8()?;
                    }
                }
            }
            let actual = tc.position() as usize;
            if actual != tile_bytes.len() {
                return Err(TwldError::TileDataMismatch {
                    actual,
                    expected: tile_bytes.len(),
                });
            }
        }

        // Apply wallData (column-major)
        if let Some(wall_bytes) = tiles_tag.get("wallData").and_then(NbtValue::as_bytes) {
            let mut wc = Cursor::new(wall_bytes);
            for x in 0..width {
                for y in 0..height {
                    let save_type = wc.read_u16::<LittleEndian>()?;
                    if save_type == 0 {
                        continue;
                    }
                    let cell = &mut world.tiles[y * width + x];
                    if let Some(&idx) = wall_map.get(&save_type) {
                        cell.wall_id = MOD_WALL_BASE + idx as u16;
                    }
                    cell.wall_color = wc.read_u8()?;
                }
            }
            let actual = wc.position() as usize;
            if actual != wall_bytes.len() {
                return Err(TwldError::WallDataMismatch {
                    actual,
                    expected: wall_bytes.len(),
                });
            }
        }
    }

    world.has_twld = true;
    Ok(())
}
