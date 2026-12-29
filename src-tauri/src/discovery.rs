use std::fs;
use std::path::PathBuf;

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldFileEntry {
    pub name: String,
    pub source: String,
    pub wld_path: String,
    pub twld_path: Option<String>,
    pub size_bytes: u64,
    pub has_twld: bool,
}

/// Auto-scan standard Terraria and tModLoader world directories under the user's Documents folder.
/// Never hardcodes any user-specific paths.
pub fn scan_worlds() -> Vec<WorldFileEntry> {
    let mut results = Vec::new();
    let Some(docs) = dirs::document_dir() else {
        return results;
    };

    let search_dirs = [
        (
            "tModLoader",
            docs.join("My Games")
                .join("Terraria")
                .join("tModLoader")
                .join("Worlds"),
        ),
        ("Vanilla", docs.join("My Games").join("Terraria").join("Worlds")),
    ];

    for (source, dir) in search_dirs {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            if ext.as_deref() != Some("wld") {
                continue;
            }
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("World")
                .to_string();
            let twld_candidate = path.with_extension("twld");
            let twld_path = twld_candidate
                .is_file()
                .then(|| twld_candidate.to_string_lossy().into_owned());
            let has_twld = twld_path.is_some();

            results.push(WorldFileEntry {
                name: stem,
                source: source.to_string(),
                wld_path: path.to_string_lossy().into_owned(),
                twld_path,
                size_bytes,
                has_twld,
            });
        }
    }

    results.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    results
}
