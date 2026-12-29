use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use flate2::read::GzDecoder;
use thiserror::Error;

use crate::world::vanilla_data::{vanilla_item_name, vanilla_prefix_name};
use crate::world::{
    format_pascal_case, CalamityMetadata, ChestItem, ModEntry, WorldData, MOD_TILE_BASE,
    MOD_WALL_BASE,
};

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
    fn as_f64(&self) -> Option<f64> {
        match self {
            NbtValue::Byte(v) => Some(*v as f64),
            NbtValue::Short(v) => Some(*v as f64),
            NbtValue::Int(v) => Some(*v as f64),
            NbtValue::Float(v) => Some(*v as f64),
            NbtValue::Double(v) => Some(*v),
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

/// Apply tModLoader `.twld` modded tile/wall overlay, modded chest items, and Calamity metadata.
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

    // 1. Extract usedMods from 0header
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

    // 2. Apply modded tiles & walls
    if let Some(tiles_tag) = root.get("tiles").and_then(NbtValue::as_compound) {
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

    // 3. Overlay modded chest items (preserves exact icons, names, stacks, prefixes)
    if let Some(chest_list) = root.get("chests").and_then(NbtValue::as_list) {
        let mut by_pos: HashMap<(i32, i32), usize> = HashMap::with_capacity(world.chests.len());
        for (i, c) in world.chests.iter().enumerate() {
            by_pos.insert((c.x, c.y), i);
        }

        for chest_tag in chest_list {
            let Some(cm) = chest_tag.as_compound() else {
                continue;
            };
            let cx = cm.get("x").and_then(NbtValue::as_i32).unwrap_or(-1);
            let cy = cm.get("y").and_then(NbtValue::as_i32).unwrap_or(-1);
            let Some(&chest_idx) = by_pos.get(&(cx, cy)) else {
                continue;
            };
            let Some(items_tag) = cm.get("items").and_then(NbtValue::as_list) else {
                continue;
            };
            let chest = &mut world.chests[chest_idx];

            for item_tag in items_tag {
                let Some(im) = item_tag.as_compound() else {
                    continue;
                };
                let slot = im.get("slot").and_then(NbtValue::as_i32).unwrap_or(-1);
                if slot < 0 || slot >= 40 {
                    continue;
                }
                let slot_u8 = slot as u8;
                let mod_name = im
                    .get("mod")
                    .and_then(NbtValue::as_str)
                    .unwrap_or("Terraria")
                    .to_string();
                let stack = im.get("stack").and_then(NbtValue::as_i32).unwrap_or(1);

                let prefix = if let Some(mp) = im.get("modPrefix").and_then(NbtValue::as_compound) {
                    mp.get("name").and_then(NbtValue::as_str).map(format_pascal_case)
                } else {
                    im.get("prefix")
                        .and_then(NbtValue::as_i32)
                        .and_then(|p| vanilla_prefix_name(p as u8))
                        .map(ToString::to_string)
                };

                let parsed = if mod_name == "Terraria" {
                    let id = im.get("id").and_then(NbtValue::as_i32).unwrap_or(0);
                    if id <= 0 {
                        continue;
                    }
                    let display = vanilla_item_name(id);
                    ChestItem {
                        slot: slot_u8,
                        mod_name,
                        item_id: Some(id),
                        item_name: display.clone(),
                        display_name: display,
                        stack,
                        prefix,
                        icon_key: format!("v:{id}"),
                    }
                } else {
                    let name = im
                        .get("name")
                        .and_then(NbtValue::as_str)
                        .unwrap_or("Unknown")
                        .to_string();
                    let display = format_pascal_case(&name);
                    let icon_key = format!("m:{mod_name}:{name}");
                    ChestItem {
                        slot: slot_u8,
                        mod_name,
                        item_id: None,
                        item_name: name,
                        display_name: display,
                        stack,
                        prefix,
                        icon_key,
                    }
                };

                if let Some(existing) = chest.items.iter_mut().find(|it| it.slot == slot_u8) {
                    *existing = parsed;
                } else {
                    chest.items.push(parsed);
                }
            }
            chest.items.sort_by_key(|it| it.slot);
        }
    }

    // 4. Extract CalamityMod metadata (DownedBossSystem + MiscWorldStateSystem)
    if let Some(mod_data) = root.get("modData").and_then(NbtValue::as_list) {
        let mut cal = CalamityMetadata::default();
        let mut found_cal = false;

        for entry in mod_data {
            let Some(m) = entry.as_compound() else {
                continue;
            };
            if m.get("mod").and_then(NbtValue::as_str) != Some("CalamityMod") {
                continue;
            }
            found_cal = true;
            let sys_name = m.get("name").and_then(NbtValue::as_str).unwrap_or("");
            let Some(data) = m.get("data").and_then(NbtValue::as_compound) else {
                continue;
            };

            match sys_name {
                "DownedBossSystem" => {
                    if let Some(flags) = data.get("downedFlags").and_then(NbtValue::as_list) {
                        cal.downed_flags = flags
                            .iter()
                            .filter_map(|v| v.as_str().map(ToString::to_string))
                            .collect();
                    }
                }
                "MiscWorldStateSystem" => {
                    cal.sulph_sea_y_start = data.get("SulphSeaYStart").and_then(NbtValue::as_i32);
                    cal.astral_y_start = data.get("AstralYStart").and_then(NbtValue::as_i32);
                    cal.abyss_chasm_bottom = data.get("abyssChasmBottom").and_then(NbtValue::as_i32);
                    if let Some(downed) = data.get("downed").and_then(NbtValue::as_list) {
                        cal.abyss_side_left = Some(
                            downed.iter().any(|v| v.as_str() == Some("abyssSide")),
                        );
                    }
                    let lab_keys = [
                        ("SunkenSeaLabCenter", "Sunken Sea Lab"),
                        ("PlanetoidLabCenter", "Planetoid Lab"),
                        ("JungleLabCenter", "Jungle Lab"),
                        ("HellLabCenter", "Underworld Lab"),
                        ("IceLabCenter", "Ice Lab"),
                        ("CavernLabCenter", "Cavern Lab"),
                    ];
                    for (key, label) in lab_keys {
                        if let Some(pos) = data.get(key).and_then(NbtValue::as_compound) {
                            let px = pos.get("x").and_then(NbtValue::as_f64).unwrap_or(0.0);
                            let py = pos.get("y").and_then(NbtValue::as_f64).unwrap_or(0.0);
                            if px > 0.0 && py > 0.0 {
                                // MiscWorldStateSystem stores lab centers in world pixels -> divide by 16 for tiles.
                                cal.lab_centers.push((
                                    label.to_string(),
                                    (px / 16.0).round() as i32,
                                    (py / 16.0).round() as i32,
                                ));
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if found_cal {
            world.calamity = Some(cal);
        }
    }

    world.has_twld = true;
    Ok(())
}
