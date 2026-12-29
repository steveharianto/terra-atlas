use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::assets::tmod::read_tmod_header;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetPaths {
    pub terraria_images: Option<PathBuf>,
    pub local_mods: Option<PathBuf>,
    pub workshop_mods: Option<PathBuf>,
    pub cache_dir: PathBuf,
}

impl AssetPaths {
    pub fn discover() -> Self {
        let libs = discover_steam_libraries();

        let terraria_images = libs
            .iter()
            .map(|l| l.join("steamapps").join("common").join("Terraria").join("Content").join("Images"))
            .find(|p| p.is_dir());

        let workshop_mods = libs
            .iter()
            .map(|l| l.join("steamapps").join("workshop").join("content").join("1281930"))
            .find(|p| p.is_dir());

        let local_mods = dirs::document_dir()
            .map(|d| d.join("My Games").join("Terraria").join("tModLoader").join("Mods"))
            .filter(|p| p.is_dir());

        let cache_dir = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from(".cache"))
            .join("terra-atlas")
            .join("cache");

        Self {
            terraria_images,
            local_mods,
            workshop_mods,
            cache_dir,
        }
    }
}

fn discover_steam_libraries() -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let candidates = [
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
    ];

    for root in candidates {
        if !root.is_dir() {
            continue;
        }
        push_unique(&mut libs, root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for lib in parse_vdf_paths(&content) {
                let p = PathBuf::from(lib);
                if p.is_dir() {
                    push_unique(&mut libs, p);
                }
            }
        }
    }
    libs
}

fn push_unique(list: &mut Vec<PathBuf>, p: PathBuf) {
    let norm = p.to_string_lossy().to_ascii_lowercase();
    if !list
        .iter()
        .any(|e| e.to_string_lossy().to_ascii_lowercase() == norm)
    {
        list.push(p);
    }
}

fn parse_vdf_paths(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("\"path\"") {
            continue;
        }
        let rest = &trimmed[6..].trim();
        if let Some(stripped) = rest.strip_prefix('"') {
            if let Some(end) = stripped.rfind('"') {
                let val = stripped[..end].replace("\\\\", "\\");
                if !val.is_empty() {
                    out.push(val);
                }
            }
        }
    }
    out
}

#[derive(Clone, Debug)]
struct TmodCandidate {
    path: PathBuf,
    mod_version: Vec<u32>,
    tml_version: Vec<u32>,
    mtime: SystemTime,
}

fn parse_version_tuple(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<u32>().ok())
        .collect()
}

fn is_newer(a: &TmodCandidate, b: &TmodCandidate) -> bool {
    if a.mod_version != b.mod_version {
        return a.mod_version > b.mod_version;
    }
    if a.tml_version != b.tml_version {
        return a.tml_version > b.tml_version;
    }
    a.mtime > b.mtime
}

fn collect_tmods_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_tmods_recursive(&p, depth + 1, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("tmod"))
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

/// Discover all `.tmod` files across local Mods and Steam Workshop `1281930`,
/// picking the newest version per mod name.
pub fn find_tmod_files(paths: &AssetPaths) -> HashMap<String, PathBuf> {
    let mut raw_paths = Vec::new();
    if let Some(dir) = &paths.local_mods {
        collect_tmods_recursive(dir, 0, &mut raw_paths);
    }
    if let Some(dir) = &paths.workshop_mods {
        collect_tmods_recursive(dir, 0, &mut raw_paths);
    }

    let mut best: HashMap<String, TmodCandidate> = HashMap::new();
    for path in raw_paths {
        let Ok(header) = read_tmod_header(&path) else {
            continue;
        };
        let mtime = fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let candidate = TmodCandidate {
            path,
            mod_version: parse_version_tuple(&header.mod_version),
            tml_version: parse_version_tuple(&header.tml_version),
            mtime,
        };
        let key = header.mod_name;
        match best.get(&key) {
            Some(existing) if !is_newer(&candidate, existing) => {}
            _ => {
                best.insert(key, candidate);
            }
        }
    }

    best.into_iter().map(|(k, v)| (k, v.path)).collect()
}
