use std::collections::HashSet;

use crate::world::{
    BiomeRegion, BossStatus, MapMarker, WorldAnalysis, WorldData, LIQUID_SHIMMER, MOD_TILE_BASE,
    MOD_WALL_BASE,
};

#[derive(Default)]
struct BiomeAccum {
    count: u64,
    sum_x: u64,
    sum_y: u64,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl BiomeAccum {
    fn new() -> Self {
        Self {
            count: 0,
            sum_x: 0,
            sum_y: 0,
            min_x: i32::MAX,
            min_y: i32::MAX,
            max_x: 0,
            max_y: 0,
        }
    }

    #[inline]
    fn add(&mut self, x: i32, y: i32) {
        self.count += 1;
        self.sum_x += x as u64;
        self.sum_y += y as u64;
        if x < self.min_x {
            self.min_x = x;
        }
        if x > self.max_x {
            self.max_x = x;
        }
        if y < self.min_y {
            self.min_y = y;
        }
        if y > self.max_y {
            self.max_y = y;
        }
    }

    fn into_region(
        self,
        id: &str,
        name: &str,
        category: &str,
        color: [u8; 3],
        is_modded: bool,
        min_count: u64,
    ) -> Option<BiomeRegion> {
        if self.count < min_count {
            return None;
        }
        Some(BiomeRegion {
            id: id.to_string(),
            name: name.to_string(),
            category: category.to_string(),
            color,
            center_x: (self.sum_x / self.count) as i32,
            center_y: (self.sum_y / self.count) as i32,
            min_x: self.min_x,
            min_y: self.min_y,
            max_x: self.max_x,
            max_y: self.max_y,
            is_modded,
        })
    }
}

fn push_dedup(list: &mut Vec<(i32, i32)>, x: i32, y: i32, radius: i32) {
    if list
        .iter()
        .any(|&(ex, ey)| (ex - x).abs() <= radius && (ey - y).abs() <= radius)
    {
        return;
    }
    list.push((x, y));
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ModBiomeTag {
    SulphSea,
    Abyss,
    SunkenSea,
    BrimstoneCrag,
    Astral,
    Planetoid,
}

fn classify_mod_entry(mod_name: &str, name: &str) -> Option<ModBiomeTag> {
    if mod_name != "CalamityMod" {
        return None;
    }
    let l = name.to_ascii_lowercase();
    if l.contains("sulphur") || l.contains("acidwood") {
        Some(ModBiomeTag::SulphSea)
    } else if l.contains("abyss") || l.contains("voidstone") || l.contains("scorchedremains") || l.contains("plantymush") {
        Some(ModBiomeTag::Abyss)
    } else if l.contains("eutrophic") || l.contains("navystone") || l.contains("seaprism") || l.contains("sunkensea") {
        Some(ModBiomeTag::SunkenSea)
    } else if l.contains("brimstone") || l.contains("charred") || l.contains("scorched") {
        Some(ModBiomeTag::BrimstoneCrag)
    } else if l.contains("astral") || l.contains("novae") || l.contains("celestialremains") {
        Some(ModBiomeTag::Astral)
    } else if l.contains("exodium") {
        Some(ModBiomeTag::Planetoid)
    } else {
        None
    }
}

pub fn analyze_world(world: &WorldData) -> WorldAnalysis {
    let w = world.header.width as usize;
    let h = world.header.height as usize;
    let surface = world.header.surface_layer as i32;
    let underworld_y = (h as i32) - 200;

    // Precompute Calamity tile/wall classification tables for fast O(1) lookup.
    let mod_tile_tags: Vec<Option<ModBiomeTag>> = world
        .mod_tiles
        .iter()
        .map(|m| classify_mod_entry(&m.mod_name, &m.name))
        .collect();
    let mod_wall_tags: Vec<Option<ModBiomeTag>> = world
        .mod_walls
        .iter()
        .map(|m| classify_mod_entry(&m.mod_name, &m.name))
        .collect();

    let mut snow = BiomeAccum::new();
    let mut desert = BiomeAccum::new();
    let mut jungle = BiomeAccum::new();
    let mut evil = BiomeAccum::new();
    let mut hallow = BiomeAccum::new();
    let mut dungeon = BiomeAccum::new();
    let mut temple = BiomeAccum::new();
    let mut mushroom = BiomeAccum::new();
    let mut aether = BiomeAccum::new();
    let mut sulph_sea = BiomeAccum::new();
    let mut abyss = BiomeAccum::new();
    let mut sunken_sea = BiomeAccum::new();
    let mut brimstone = BiomeAccum::new();
    let mut astral = BiomeAccum::new();

    let mut lihzahrd_altars = Vec::new();
    let mut bee_larvae = Vec::new();
    let mut evil_orbs = Vec::new();
    let mut plantera_bulbs = Vec::new();
    let mut demon_altars = Vec::new();
    let mut planetoids = Vec::new();

    // Fast single-pass scan: exact marker coords + subsampled (step 4) biome accumulation.
    for y in 0..h {
        let yi = y as i32;
        let row = &world.tiles[y * w..(y + 1) * w];
        let sample_y = (y & 3) == 0;

        for (x, cell) in row.iter().enumerate() {
            let xi = x as i32;
            let tid = cell.tile_id;

            // Fixed structure & boss markers (exact every tile)
            match tid {
                237 => push_dedup(&mut lihzahrd_altars, xi, yi, 6),
                231 => push_dedup(&mut bee_larvae, xi, yi, 6),
                31 => push_dedup(&mut evil_orbs, xi, yi, 6),
                238 => push_dedup(&mut plantera_bulbs, xi, yi, 6),
                26 => push_dedup(&mut demon_altars, xi, yi, 6),
                _ => {}
            }

            if tid >= MOD_TILE_BASE {
                if let Some(Some(ModBiomeTag::Planetoid)) =
                    mod_tile_tags.get((tid - MOD_TILE_BASE) as usize)
                {
                    if yi < (surface as f64 * 0.48) as i32 {
                        push_dedup(&mut planetoids, xi, yi, 40);
                    }
                }
            }

            if !sample_y || (x & 3) != 0 {
                continue;
            }

            // Shimmer / Aether detection
            if cell.liquid_type == LIQUID_SHIMMER || tid == 657 || tid == 658 {
                aether.add(xi, yi);
            }

            if cell.has_tile() {
                if tid >= MOD_TILE_BASE {
                    if let Some(Some(tag)) = mod_tile_tags.get((tid - MOD_TILE_BASE) as usize) {
                        match tag {
                            ModBiomeTag::SulphSea => sulph_sea.add(xi, yi),
                            ModBiomeTag::Abyss => abyss.add(xi, yi),
                            ModBiomeTag::SunkenSea => sunken_sea.add(xi, yi),
                            ModBiomeTag::BrimstoneCrag => brimstone.add(xi, yi),
                            ModBiomeTag::Astral => astral.add(xi, yi),
                            ModBiomeTag::Planetoid => {}
                        }
                    }
                } else {
                    match tid {
                        147 | 161 | 162 | 224 => snow.add(xi, yi),
                        53 | 396 | 397 | 404 if x > 400 && x + 400 < w => desert.add(xi, yi),
                        60 | 59 => jungle.add(xi, yi),
                        23 | 25 | 112 | 163 | 199 | 200 | 203 | 234 | 398 | 399 | 400 | 401 => {
                            evil.add(xi, yi)
                        }
                        109 | 116 | 117 | 164 | 402 | 403 => hallow.add(xi, yi),
                        41 | 43 | 44 | 481 | 482 | 483 => dungeon.add(xi, yi),
                        226 => temple.add(xi, yi),
                        70 => mushroom.add(xi, yi),
                        _ => {}
                    }
                }
            } else if cell.has_wall() && cell.wall_id >= MOD_WALL_BASE {
                if let Some(Some(tag)) = mod_wall_tags.get((cell.wall_id - MOD_WALL_BASE) as usize) {
                    match tag {
                        ModBiomeTag::SulphSea => sulph_sea.add(xi, yi),
                        ModBiomeTag::Abyss => abyss.add(xi, yi),
                        ModBiomeTag::SunkenSea => sunken_sea.add(xi, yi),
                        ModBiomeTag::BrimstoneCrag => brimstone.add(xi, yi),
                        ModBiomeTag::Astral => astral.add(xi, yi),
                        ModBiomeTag::Planetoid => {}
                    }
                }
            }
        }
    }

    // Build biome list
    let mut biomes: Vec<BiomeRegion> = Vec::new();
    let ocean_y = (surface - 30).max(120);
    let abyss_left = world
        .calamity
        .as_ref()
        .and_then(|c| c.abyss_side_left)
        .unwrap_or(false);

    // West & East Oceans (unless replaced by Calamity Sulphurous Sea)
    let has_sulph = sulph_sea.count >= 40;
    if !(has_sulph && abyss_left) {
        biomes.push(BiomeRegion {
            id: "ocean_west".into(),
            name: "West Ocean".into(),
            category: "Vanilla".into(),
            color: [54, 152, 232],
            center_x: 200,
            center_y: ocean_y,
            min_x: 0,
            min_y: 0,
            max_x: 380,
            max_y: surface + 180,
            is_modded: false,
        });
    }
    if !(has_sulph && !abyss_left) {
        biomes.push(BiomeRegion {
            id: "ocean_east".into(),
            name: "East Ocean".into(),
            category: "Vanilla".into(),
            color: [54, 152, 232],
            center_x: (w as i32) - 200,
            center_y: ocean_y,
            min_x: (w as i32) - 380,
            min_y: 0,
            max_x: w as i32,
            max_y: surface + 180,
            is_modded: false,
        });
    }

    biomes.push(BiomeRegion {
        id: "forest_spawn".into(),
        name: "Forest (Spawn)".into(),
        category: "Vanilla".into(),
        color: [66, 204, 98],
        center_x: world.header.spawn_x,
        center_y: world.header.spawn_y,
        min_x: world.header.spawn_x - 300,
        min_y: world.header.spawn_y - 200,
        max_x: world.header.spawn_x + 300,
        max_y: world.header.spawn_y + 120,
        is_modded: false,
    });

    if let Some(r) = snow.into_region("snow", "Snow / Tundra", "Vanilla", [158, 214, 240], false, 200)
    {
        biomes.push(r);
    }
    if let Some(r) = desert.into_region("desert", "Desert", "Vanilla", [224, 198, 108], false, 200) {
        biomes.push(r);
    }
    if let Some(r) = jungle.into_region("jungle", "Jungle", "Vanilla", [122, 204, 48], false, 250) {
        biomes.push(r);
    }
    let (evil_id, evil_name, evil_col) = if world.header.is_crimson {
        ("crimson", "Crimson", [214, 72, 72])
    } else {
        ("corruption", "Corruption", [148, 112, 218])
    };
    if let Some(r) = evil.into_region(evil_id, evil_name, "Vanilla", evil_col, false, 80) {
        biomes.push(r);
    }
    if let Some(r) = hallow.into_region("hallow", "Hallow", "Vanilla", [92, 208, 242], false, 60) {
        biomes.push(r);
    }
    if let Some(r) = dungeon.into_region("dungeon", "Dungeon", "Vanilla", [92, 118, 152], false, 60) {
        biomes.push(r);
    }
    if let Some(r) =
        temple.into_region("temple", "Lihzahrd Temple", "Vanilla", [198, 108, 36], false, 40)
    {
        biomes.push(r);
    }
    if let Some(r) =
        mushroom.into_region("mushroom", "Glowing Mushroom", "Vanilla", [98, 134, 255], false, 30)
    {
        biomes.push(r);
    }
    if let Some(r) =
        aether.into_region("aether", "Aether (Shimmer)", "Vanilla", [222, 148, 255], false, 8)
    {
        biomes.push(r);
    }

    biomes.push(BiomeRegion {
        id: "underworld".into(),
        name: "Underworld".into(),
        category: "Vanilla".into(),
        color: [232, 82, 52],
        center_x: (w / 2) as i32,
        center_y: underworld_y + 90,
        min_x: 0,
        min_y: underworld_y,
        max_x: w as i32,
        max_y: h as i32,
        is_modded: false,
    });

    // Calamity biomes
    if let Some(r) =
        sulph_sea.into_region("sulph_sea", "Sulphurous Sea", "Calamity", [164, 208, 86], true, 40)
    {
        biomes.push(r);
    }
    if let Some(r) = abyss.into_region("abyss", "Abyss", "Calamity", [58, 92, 148], true, 40) {
        biomes.push(r);
    }
    if let Some(r) =
        sunken_sea.into_region("sunken_sea", "Sunken Sea", "Calamity", [72, 198, 208], true, 40)
    {
        biomes.push(r);
    }
    if let Some(r) = brimstone.into_region(
        "brimstone_crag",
        "Brimstone Crag",
        "Calamity",
        [208, 68, 72],
        true,
        40,
    ) {
        biomes.push(r);
    }
    if let Some(r) =
        astral.into_region("astral", "Astral Infection", "Calamity", [198, 108, 232], true, 25)
    {
        biomes.push(r);
    }

    // Order biomes left-to-right by center X
    biomes.sort_by_key(|b| b.center_x);

    // Helper to look up biome center coordinates
    let biome_pos = |id: &str| -> Option<(i32, i32)> {
        biomes.iter().find(|b| b.id == id).map(|b| (b.center_x, b.center_y))
    };

    // Build fixed worldgen markers
    let mut markers: Vec<MapMarker> = Vec::new();
    markers.push(MapMarker {
        id: "spawn".into(),
        name: "World Spawn".into(),
        category: "Spawn".into(),
        detail: "Player spawn point".into(),
        x: world.header.spawn_x,
        y: world.header.spawn_y,
        color: [86, 230, 128],
    });
    if world.header.dungeon_x >= 0 && world.header.dungeon_y >= 0 {
        markers.push(MapMarker {
            id: "dungeon_entrance".into(),
            name: "Dungeon (Skeletron)".into(),
            category: "Dungeon".into(),
            detail: "Talk to the Old Man at night to summon Skeletron".into(),
            x: world.header.dungeon_x,
            y: world.header.dungeon_y,
            color: [98, 148, 224],
        });
    }

    for (i, &(x, y)) in lihzahrd_altars.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("lihzahrd_altar_{i}"),
            name: "Lihzahrd Altar (Golem)".into(),
            category: "Boss Spawn".into(),
            detail: "Use Lihzahrd Power Cell to summon Golem".into(),
            x,
            y,
            color: [248, 168, 42],
        });
    }
    for (i, &(x, y)) in bee_larvae.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("larva_{i}"),
            name: "Bee Hive Larva".into(),
            category: "Boss Spawn".into(),
            detail: "Breaking summons Queen Bee".into(),
            x,
            y,
            color: [255, 220, 64],
        });
    }
    let orb_label = if world.header.is_crimson {
        "Crimson Heart"
    } else {
        "Shadow Orb"
    };
    let orb_detail = if world.header.is_crimson {
        "Every 3rd broken summons Brain of Cthulhu"
    } else {
        "Every 3rd broken summons Eater of Worlds"
    };
    for (i, &(x, y)) in evil_orbs.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("orb_{i}"),
            name: orb_label.into(),
            category: "Orbs / Hearts".into(),
            detail: orb_detail.into(),
            x,
            y,
            color: if world.header.is_crimson {
                [235, 78, 92]
            } else {
                [172, 102, 232]
            },
        });
    }
    for (i, &(x, y)) in plantera_bulbs.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("bulb_{i}"),
            name: "Plantera's Bulb".into(),
            category: "Boss Spawn".into(),
            detail: "Breaking summons Plantera".into(),
            x,
            y,
            color: [248, 96, 196],
        });
    }
    let altar_name = if world.header.is_crimson {
        "Crimson Altar"
    } else {
        "Demon Altar"
    };
    for (i, &(x, y)) in demon_altars.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("altar_{i}"),
            name: altar_name.into(),
            category: "Altar".into(),
            detail: "Crafting station & Hardmode ore blessing".into(),
            x,
            y,
            color: [192, 92, 212],
        });
    }

    if let Some(cal) = &world.calamity {
        for (i, (label, lx, ly)) in cal.lab_centers.iter().enumerate() {
            markers.push(MapMarker {
                id: format!("draedon_lab_{i}"),
                name: label.clone(),
                category: "Draedon Lab".into(),
                detail: "Calamity Bio-Center Lab (MiscWorldStateSystem)".into(),
                x: *lx,
                y: *ly,
                color: [72, 224, 240],
            });
        }
    }
    for (i, &(x, y)) in planetoids.iter().enumerate() {
        markers.push(MapMarker {
            id: format!("planetoid_{i}"),
            name: format!("Planetoid #{}", i + 1),
            category: "Planetoid".into(),
            detail: "Calamity space planetoid cluster".into(),
            x,
            y,
            color: [148, 228, 210],
        });
    }

    for ms in &world.magic_storage {
        markers.push(MapMarker {
            id: format!("magic_storage_{}", ms.index),
            name: ms.name.clone(),
            category: "Magic Storage".into(),
            detail: format!("{} storage unit(s) · {} unique item(s)", ms.unit_count, ms.items.len()),
            x: ms.heart_x,
            y: ms.heart_y,
            color: [178, 128, 255],
        });
    }

    // Build boss progression checklist (Vanilla + Calamity)
    let vb = &world.header.vanilla_bosses;
    let mut bosses: Vec<BossStatus> = Vec::new();
    let add_boss = |list: &mut Vec<BossStatus>,
                    id: &str,
                    name: &str,
                    mod_name: &str,
                    downed: bool,
                    note: &str,
                    target: Option<(i32, i32)>| {
        list.push(BossStatus {
            id: id.into(),
            name: name.into(),
            mod_name: mod_name.into(),
            downed,
            note: note.into(),
            target_x: target.map(|p| p.0),
            target_y: target.map(|p| p.1),
        });
    };

    let evil_target = evil_orbs.first().copied().or_else(|| biome_pos(evil_id));
    let larva_target = bee_larvae.first().copied().or_else(|| biome_pos("jungle"));
    let bulb_target = plantera_bulbs.first().copied().or_else(|| biome_pos("jungle"));
    let altar_target = lihzahrd_altars.first().copied().or_else(|| biome_pos("temple"));

    add_boss(&mut bosses, "v_king_slime", "King Slime", "Terraria", vb.downed_slime_king, "Slime Crown / Slime Rain (outer thirds)", Some((world.header.spawn_x, world.header.spawn_y)));
    add_boss(&mut bosses, "v_eoc", "Eye of Cthulhu", "Terraria", vb.downed_boss_1, "Suspicious Looking Eye at night", Some((world.header.spawn_x, world.header.spawn_y)));
    add_boss(&mut bosses, "v_evil", if world.header.is_crimson { "Brain of Cthulhu" } else { "Eater of Worlds" }, "Terraria", vb.downed_boss_2, &format!("Break 3 {orb_label}s"), evil_target);
    add_boss(&mut bosses, "v_queen_bee", "Queen Bee", "Terraria", vb.downed_queen_bee, "Jungle Bee Hive Larva / Abeemination", larva_target);
    add_boss(&mut bosses, "v_skeletron", "Skeletron", "Terraria", vb.downed_boss_3, "Fixed: Dungeon entrance (Old Man at night)", Some((world.header.dungeon_x, world.header.dungeon_y)));
    add_boss(&mut bosses, "v_wof", "Wall of Flesh", "Terraria", vb.hard_mode, "Biome: Underworld (Guide Voodoo Doll)", biome_pos("underworld"));
    add_boss(&mut bosses, "v_twins", "The Twins", "Terraria", vb.downed_mech_boss_2, "Mechanical Eye at night (Hardmode)", None);
    add_boss(&mut bosses, "v_destroyer", "The Destroyer", "Terraria", vb.downed_mech_boss_1, "Mechanical Worm at night (Hardmode)", None);
    add_boss(&mut bosses, "v_prime", "Skeletron Prime", "Terraria", vb.downed_mech_boss_3, "Mechanical Skull at night (Hardmode)", None);
    add_boss(&mut bosses, "v_plantera", "Plantera", "Terraria", vb.downed_plant_boss, "Underground Jungle (Plantera's Bulb)", bulb_target);
    add_boss(&mut bosses, "v_golem", "Golem", "Terraria", vb.downed_golem_boss, "Fixed: Lihzahrd Altar (Power Cell)", altar_target);

    let has_calamity = world.calamity.is_some()
        || world.used_mods.iter().any(|m| m == "CalamityMod");
    if has_calamity {
        let flags: HashSet<&str> = world
            .calamity
            .as_ref()
            .map(|c| c.downed_flags.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();

        let cal_defs: &[(&str, &str, &str, &str, Option<&str>)] = &[
            ("c_ds", "Desert Scourge", "desertScourge", "Biome: Desert (Desert Medallion)", Some("desert")),
            ("c_crabulon", "Crabulon", "crabulon", "Biome: Glowing Mushroom (Decapodita Sprout)", Some("mushroom")),
            ("c_evil", "Hive Mind / Perforators", "perforator", "Biome: Evil (summon / spawn)", Some(evil_id)),
            ("c_hive", "The Hive Mind", "hiveMind", "Biome: Corruption", Some("corruption")),
            ("c_slime_god", "The Slime God", "slimeGod", "Overloaded Sludge", None),
            ("c_cryogen", "Cryogen", "cryogen", "Biome: Snow / Tundra (Cryo Key)", Some("snow")),
            ("c_aquatic", "Aquatic Scourge", "aquaticScourge", "Biome: Sulphurous Sea", Some("sulph_sea")),
            ("c_brimstone", "Brimstone Elemental", "brimstoneElemental", "Biome: Brimstone Crag", Some("brimstone_crag")),
            ("c_cal_clone", "Calamitas Clone", "calamitasClone", "Eye of Desolation at night", None),
            ("c_leviathan", "Leviathan & Anahita", "leviathan", "Biome: Ocean", Some("ocean_east")),
            ("c_astrum_aureus", "Astrum Aureus", "astrumAureus", "Biome: Astral Infection (Astral Chunk)", Some("astral")),
            ("c_pbg", "Plaguebringer Goliath", "plaguebringerGoliath", "Biome: Jungle (Abombination)", Some("jungle")),
            ("c_ravager", "Ravager", "ravager", "Death Whistle", None),
            ("c_astrum_deus", "Astrum Deus", "starGod", "Biome: Astral Infection (Titan Heart)", Some("astral")),
            ("c_guardians", "Profaned Guardians", "guardians", "Biome: Hallow / Underworld", Some("underworld")),
            ("c_dragonfolly", "Dragonfolly", "dragonfolly", "Biome: Jungle (Exotic Pheromones)", Some("jungle")),
            ("c_providence", "Providence", "providence", "Biome: Hallow or Underworld (Profaned Core)", Some("underworld")),
            ("c_polterghast", "Polterghast", "polterghast", "Biome: Dungeon (Necroplasmic Beacon)", Some("dungeon")),
            ("c_old_duke", "The Old Duke", "oldDuke", "Biome: Sulphurous Sea (Acid Rain)", Some("sulph_sea")),
            ("c_dog", "Devourer of Gods", "DoG", "Cosmic Worm", None),
            ("c_yharon", "Yharon, Dragon of Rebirth", "yharon", "Biome: Jungle (Blessed Phoenix Egg)", Some("jungle")),
            ("c_exo_mechs", "Exo Mechs", "exoMechs", "Codebreaker (Draedon Labs)", None),
            ("c_scal", "Supreme Witch, Calamitas", "calamitas", "Altar of the Accursed (Ashes of Calamity)", None),
        ];

        for &(id, name, flag, note, b_id) in cal_defs {
            if id == "c_hive" && world.header.is_crimson {
                continue;
            }
            if id == "c_evil" && !world.header.is_crimson {
                continue;
            }
            let target = b_id.and_then(|bid| biome_pos(bid));
            add_boss(&mut bosses, id, name, "CalamityMod", flags.contains(flag), note, target);
        }
    }

    WorldAnalysis {
        biomes,
        markers,
        bosses,
    }
}
