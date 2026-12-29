use serde::Serialize;

pub const NO_TILE: u16 = u16::MAX;
pub const MOD_TILE_BASE: u16 = 10_000;
pub const MOD_WALL_BASE: u16 = 10_000;

pub const LIQUID_NONE: u8 = 0;
pub const LIQUID_WATER: u8 = 1;
pub const LIQUID_LAVA: u8 = 2;
pub const LIQUID_HONEY: u8 = 3;
pub const LIQUID_SHIMMER: u8 = 4;

/// Compact per-tile representation (12 bytes).
/// For an 8400x2400 world (~20.16M tiles), the full grid takes ~242 MB.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TileCell {
    /// `u16::MAX` = empty, `0..10000` = vanilla tile ID, `>= 10000` = `MOD_TILE_BASE + index`
    pub tile_id: u16,
    /// `0` = empty, `1..10000` = vanilla wall ID, `>= 10000` = `MOD_WALL_BASE + index`
    pub wall_id: u16,
    pub frame_x: i16,
    pub frame_y: i16,
    pub liquid_amount: u8,
    pub liquid_type: u8,
    pub tile_color: u8,
    pub wall_color: u8,
}

impl TileCell {
    #[inline]
    pub const fn empty() -> Self {
        Self {
            tile_id: NO_TILE,
            wall_id: 0,
            frame_x: 0,
            frame_y: 0,
            liquid_amount: 0,
            liquid_type: LIQUID_NONE,
            tile_color: 0,
            wall_color: 0,
        }
    }

    #[inline]
    pub fn has_tile(&self) -> bool {
        self.tile_id != NO_TILE
    }

    #[inline]
    pub fn has_wall(&self) -> bool {
        self.wall_id != 0
    }

    #[inline]
    pub fn has_liquid(&self) -> bool {
        self.liquid_type != LIQUID_NONE && self.liquid_amount > 0
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEntry {
    pub mod_name: String,
    pub name: String,
    pub framed: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChestItem {
    pub slot: u8,
    pub mod_name: String,
    pub item_id: Option<i32>,
    pub item_name: String,
    pub display_name: String,
    pub stack: i32,
    pub prefix: Option<String>,
    pub icon_key: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChestData {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub items: Vec<ChestItem>,
}

impl ChestData {
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChestSummaryLite {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub item_count: usize,
    pub item_names: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagicStorageNetwork {
    pub index: usize,
    pub name: String,
    pub heart_x: i32,
    pub heart_y: i32,
    pub unit_count: usize,
    pub total_stack: u64,
    pub items: Vec<ChestItem>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MagicStorageSummary {
    pub index: usize,
    pub name: String,
    pub heart_x: i32,
    pub heart_y: i32,
    pub unit_count: usize,
    pub unique_items: usize,
    pub total_stack: u64,
    pub item_names: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VanillaBossFlags {
    pub downed_boss_1: bool,      // Eye of Cthulhu
    pub downed_boss_2: bool,      // EoW / BoC
    pub downed_boss_3: bool,      // Skeletron
    pub downed_queen_bee: bool,   // Queen Bee
    pub downed_mech_boss_1: bool, // Destroyer
    pub downed_mech_boss_2: bool, // Twins
    pub downed_mech_boss_3: bool, // Skeletron Prime
    pub downed_plant_boss: bool,  // Plantera
    pub downed_golem_boss: bool,  // Golem
    pub downed_slime_king: bool,  // King Slime
    pub hard_mode: bool,          // Wall of Flesh
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalamityMetadata {
    pub downed_flags: Vec<String>,
    /// `(lab_name, tile_x, tile_y)` converted from world pixels (divided by 16).
    pub lab_centers: Vec<(String, i32, i32)>,
    pub sulph_sea_y_start: Option<i32>,
    pub astral_y_start: Option<i32>,
    pub abyss_chasm_bottom: Option<i32>,
    pub abyss_side_left: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BiomeRegion {
    pub id: String,
    pub name: String,
    pub category: String,
    pub color: [u8; 3],
    pub center_x: i32,
    pub center_y: i32,
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub is_modded: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapMarker {
    pub id: String,
    pub name: String,
    pub category: String,
    pub detail: String,
    pub x: i32,
    pub y: i32,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BossStatus {
    pub id: String,
    pub name: String,
    pub mod_name: String,
    pub downed: bool,
    pub note: String,
    pub target_x: Option<i32>,
    pub target_y: Option<i32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldAnalysis {
    pub biomes: Vec<BiomeRegion>,
    pub markers: Vec<MapMarker>,
    pub bosses: Vec<BossStatus>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldHeader {
    pub name: String,
    pub seed: String,
    pub version: i32,
    pub world_id: i32,
    pub width: u32,
    pub height: u32,
    pub game_mode: i32,
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub dungeon_x: i32,
    pub dungeon_y: i32,
    pub surface_layer: f64,
    pub rock_layer: f64,
    pub is_crimson: bool,
    pub vanilla_bosses: VanillaBossFlags,
}

pub struct WorldData {
    pub header: WorldHeader,
    /// Row-major grid of length `width * height`, indexed `y * width + x`.
    pub tiles: Vec<TileCell>,
    /// Vanilla `tileFrameImportant` bitset parsed from `.wld` header.
    pub frame_important: Vec<bool>,
    pub mod_tiles: Vec<ModEntry>,
    pub mod_walls: Vec<ModEntry>,
    pub chests: Vec<ChestData>,
    pub magic_storage: Vec<MagicStorageNetwork>,
    pub used_mods: Vec<String>,
    pub calamity: Option<CalamityMetadata>,
    pub has_twld: bool,
}

impl WorldData {
    #[inline]
    pub fn tile_at(&self, x: u32, y: u32) -> Option<&TileCell> {
        if x >= self.header.width || y >= self.header.height {
            return None;
        }
        let idx = (y as usize) * (self.header.width as usize) + (x as usize);
        self.tiles.get(idx)
    }

    pub fn depth_layer(&self, y: u32) -> &'static str {
        let yf = y as f64;
        let surface = self.header.surface_layer;
        let rock = self.header.rock_layer;
        let underworld = (self.header.height as f64) - 200.0;
        if yf < surface * 0.35 {
            "Space"
        } else if yf < surface {
            "Surface"
        } else if yf < rock {
            "Underground"
        } else if yf < underworld {
            "Cavern"
        } else {
            "Underworld"
        }
    }

    pub fn tile_display_name(&self, tile_id: u16) -> Option<String> {
        if tile_id == NO_TILE {
            None
        } else if tile_id >= MOD_TILE_BASE {
            let idx = (tile_id - MOD_TILE_BASE) as usize;
            self.mod_tiles
                .get(idx)
                .map(|m| format!("{}:{}", m.mod_name, m.name))
                .or_else(|| Some(format!("ModTile #{idx}")))
        } else {
            Some(crate::world::vanilla_data::vanilla_tile_name(tile_id))
        }
    }

    pub fn wall_display_name(&self, wall_id: u16) -> Option<String> {
        if wall_id == 0 {
            None
        } else if wall_id >= MOD_WALL_BASE {
            let idx = (wall_id - MOD_WALL_BASE) as usize;
            self.mod_walls
                .get(idx)
                .map(|m| format!("{}:{}", m.mod_name, m.name))
                .or_else(|| Some(format!("ModWall #{idx}")))
        } else {
            Some(crate::world::vanilla_data::vanilla_wall_name(wall_id))
        }
    }

    pub fn chest_at(&self, x: u32, y: u32) -> Option<&ChestData> {
        let xi = x as i32;
        let yi = y as i32;
        self.chests
            .iter()
            .find(|c| (xi == c.x || xi == c.x + 1) && (yi == c.y || yi == c.y + 1))
    }

    pub fn magic_storage_at(&self, x: u32, y: u32) -> Option<&MagicStorageNetwork> {
        let xi = x as i32;
        let yi = y as i32;
        self.magic_storage
            .iter()
            .find(|m| (xi == m.heart_x || xi == m.heart_x + 1) && (yi == m.heart_y || yi == m.heart_y + 1))
    }

    pub fn game_mode_label(&self) -> &'static str {
        match self.header.game_mode {
            0 => "Classic",
            1 => "Expert",
            2 => "Master",
            3 => "Journey",
            _ => "Unknown",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSummary {
    pub name: String,
    pub seed: String,
    pub version: i32,
    pub width: u32,
    pub height: u32,
    pub game_mode: String,
    pub is_crimson: bool,
    pub has_twld: bool,
    pub mod_tile_count: usize,
    pub mod_wall_count: usize,
    pub chest_count: usize,
    pub used_mods: Vec<String>,
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub surface_layer: f64,
    pub rock_layer: f64,
    pub load_ms: u64,
    pub sprite_stats: crate::assets::sprites::SpriteStats,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileHoverInfo {
    pub x: u32,
    pub y: u32,
    pub depth_layer: String,
    pub tile_name: Option<String>,
    pub wall_name: Option<String>,
    pub liquid_name: Option<String>,
    pub chest_index: Option<usize>,
    pub chest_name: Option<String>,
    pub chest_items: Option<usize>,
    pub storage_name: Option<String>,
    pub storage_items: Option<usize>,
    pub tile_is_modded: bool,
    pub wall_is_modded: bool,
}

pub fn liquid_name(liquid_type: u8) -> Option<&'static str> {
    match liquid_type {
        LIQUID_WATER => Some("Water"),
        LIQUID_LAVA => Some("Lava"),
        LIQUID_HONEY => Some("Honey"),
        LIQUID_SHIMMER => Some("Shimmer"),
        _ => None,
    }
}

/// Convert PascalCase identifiers like `AbyssalTreasure` into `Abyssal Treasure`.
pub fn format_pascal_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 6);
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).map(|n| n.is_ascii_lowercase()).unwrap_or(false);
            if prev.is_ascii_lowercase() || (prev.is_ascii_uppercase() && next_lower) {
                out.push(' ');
            }
        }
        out.push(c);
    }
    out
}
