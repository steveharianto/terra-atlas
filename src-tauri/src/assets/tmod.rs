use std::collections::HashMap;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, ReadBytesExt};
use flate2::read::DeflateDecoder;
use thiserror::Error;

use crate::assets::{unpremultiply_rgba, SpriteSheet};

#[derive(Error, Debug)]
pub enum TmodError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid .tmod magic header")]
    InvalidMagic,
    #[error("Invalid UTF-8 in .tmod archive")]
    InvalidUtf8,
    #[error("Invalid .rawimg header or truncated data")]
    InvalidRawImg,
    #[error("PNG decode error: {0}")]
    Png(String),
    #[error("Unsupported sprite format: {0}")]
    UnsupportedFormat(String),
}

#[derive(Clone, Debug)]
pub struct TmodHeader {
    pub tml_version: String,
    pub mod_name: String,
    pub mod_version: String,
}

#[derive(Clone, Debug)]
pub struct TmodEntry {
    pub path: String,
    pub offset: u64,
    pub uncompressed_len: usize,
    pub compressed_len: usize,
    pub is_rawimg: bool,
}

pub struct TmodArchive {
    pub path: PathBuf,
    #[allow(dead_code)]
    pub header: TmodHeader,
    /// Lookup by `(category, lowercase_basename)` e.g. `("tiles", "voidstone")`.
    by_cat_name: HashMap<(String, String), TmodEntry>,
    /// Lookup for non-item entries (e.g. `Components/StorageHeart.rawimg`) so tile/wall lookups never grab item icons.
    by_non_item_name: HashMap<String, TmodEntry>,
    /// Fallback lookup by `lowercase_basename` (used for item lookups).
    by_name: HashMap<String, TmodEntry>,
}

fn read_7bit_string<R: Read>(r: &mut R) -> Result<String, TmodError> {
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
            return Err(TmodError::InvalidUtf8);
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| TmodError::InvalidUtf8)
}

pub fn read_tmod_header(path: &Path) -> Result<TmodHeader, TmodError> {
    let mut f = File::open(path)?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)?;
    if &magic != b"TMOD" {
        return Err(TmodError::InvalidMagic);
    }
    let tml_version = read_7bit_string(&mut f)?;
    // Skip SHA1 (20) + signature (256) + dataLength (4)
    f.seek(SeekFrom::Current(20 + 256 + 4))?;
    let mod_name = read_7bit_string(&mut f)?;
    let mod_version = read_7bit_string(&mut f)?;
    Ok(TmodHeader {
        tml_version,
        mod_name,
        mod_version,
    })
}

fn is_ignored_suffix(stem_lower: &str) -> bool {
    stem_lower.ends_with("_glow")
        || stem_lower.ends_with("_mask")
        || stem_lower.ends_with("_highlight")
        || stem_lower.ends_with("_alt")
}

fn classify_category(norm_lower: &str) -> Option<&'static str> {
    // Check path segments carefully (e.g. "content/tiles/abyss/voidstone.rawimg")
    let parts: Vec<&str> = norm_lower.split('/').collect();
    if parts.len() < 2 {
        return None;
    }
    for seg in &parts[..parts.len() - 1] {
        match *seg {
            "tiles" | "tile" => return Some("tiles"),
            "walls" | "wall" => return Some("walls"),
            "items" | "item" => return Some("items"),
            _ => {}
        }
    }
    None
}

impl TmodArchive {
    pub fn open(path: &Path) -> Result<Self, TmodError> {
        let mut f = File::open(path)?;
        let mut magic = [0u8; 4];
        f.read_exact(&mut magic)?;
        if &magic != b"TMOD" {
            return Err(TmodError::InvalidMagic);
        }
        let tml_version = read_7bit_string(&mut f)?;
        f.seek(SeekFrom::Current(20 + 256 + 4))?;
        let mod_name = read_7bit_string(&mut f)?;
        let mod_version = read_7bit_string(&mut f)?;
        let file_count = f.read_i32::<LittleEndian>()? as usize;

        let mut raw_entries = Vec::with_capacity(file_count);
        for _ in 0..file_count {
            let entry_path = read_7bit_string(&mut f)?;
            let uncomp = f.read_i32::<LittleEndian>()? as usize;
            let comp = f.read_i32::<LittleEndian>()? as usize;
            raw_entries.push((entry_path, uncomp, comp));
        }

        let mut cur_offset = f.stream_position()?;
        let mut by_cat_name: HashMap<(String, String), TmodEntry> = HashMap::new();
        let mut by_non_item_name: HashMap<String, TmodEntry> = HashMap::new();
        let mut by_name: HashMap<String, TmodEntry> = HashMap::new();

        for (entry_path, uncomp, comp) in raw_entries {
            let offset = cur_offset;
            cur_offset += comp as u64;

            let norm = entry_path.replace('\\', "/");
            let norm_lower = norm.to_ascii_lowercase();
            let (is_rawimg, stem_lower) = if let Some(s) = norm_lower.strip_suffix(".rawimg") {
                (true, s)
            } else if let Some(s) = norm_lower.strip_suffix(".png") {
                (false, s)
            } else {
                continue;
            };

            let basename = stem_lower.rsplit('/').next().unwrap_or(stem_lower);
            if is_ignored_suffix(basename) {
                continue;
            }

            let entry = TmodEntry {
                path: norm,
                offset,
                uncompressed_len: uncomp,
                compressed_len: comp,
                is_rawimg,
            };

            let cat_opt = classify_category(&norm_lower);
            if let Some(cat) = cat_opt {
                let key = (cat.to_string(), basename.to_string());
                // Prefer `.rawimg` over `.png` if both somehow exist
                if !by_cat_name.contains_key(&key) || is_rawimg {
                    by_cat_name.insert(key, entry.clone());
                }
            }
            if cat_opt != Some("items") {
                if !by_non_item_name.contains_key(basename) || is_rawimg {
                    by_non_item_name.insert(basename.to_string(), entry.clone());
                }
            }
            if !by_name.contains_key(basename) {
                by_name.insert(basename.to_string(), entry);
            }
        }

        Ok(Self {
            path: path.to_path_buf(),
            header: TmodHeader {
                tml_version,
                mod_name,
                mod_version,
            },
            by_cat_name,
            by_non_item_name,
            by_name,
        })
    }

    pub fn find_sprite(&self, category: &str, name: &str) -> Option<&TmodEntry> {
        let cat = category.to_ascii_lowercase();
        let key_name = name.to_ascii_lowercase();
        let candidates: Vec<&str> = {
            let mut v = vec![key_name.as_str()];
            if let Some(s) = key_name.strip_suffix("unsafe") {
                if !s.is_empty() {
                    v.push(s);
                }
            }
            if let Some(s) = key_name.strip_suffix("tile") {
                if !s.is_empty() {
                    v.push(s);
                }
            }
            v
        };

        for cand in &candidates {
            if let Some(e) = self.by_cat_name.get(&(cat.clone(), (*cand).to_string())) {
                return Some(e);
            }
        }
        if cat == "tiles" || cat == "walls" {
            for cand in &candidates {
                if let Some(e) = self.by_non_item_name.get(*cand) {
                    return Some(e);
                }
            }
            return None;
        }
        for cand in &candidates {
            if let Some(e) = self.by_name.get(*cand) {
                return Some(e);
            }
        }
        None
    }

    pub fn extract_sprite(&self, entry: &TmodEntry) -> Result<SpriteSheet, TmodError> {
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(entry.offset))?;
        let mut comp_buf = vec![0u8; entry.compressed_len];
        f.read_exact(&mut comp_buf)?;

        let data = if entry.compressed_len == entry.uncompressed_len {
            comp_buf
        } else {
            let mut dec = DeflateDecoder::new(comp_buf.as_slice());
            let mut out = Vec::with_capacity(entry.uncompressed_len);
            dec.read_to_end(&mut out)?;
            out
        };

        if entry.is_rawimg {
            if data.len() < 12 {
                return Err(TmodError::InvalidRawImg);
            }
            let mut cur = Cursor::new(data.as_slice());
            let _version = cur.read_i32::<LittleEndian>()?;
            let width = cur.read_u32::<LittleEndian>()?;
            let height = cur.read_u32::<LittleEndian>()?;
            let expected = (width as usize) * (height as usize) * 4;
            if data.len() < 12 + expected {
                return Err(TmodError::InvalidRawImg);
            }
            let mut rgba = data[12..12 + expected].to_vec();
            unpremultiply_rgba(&mut rgba);
            Ok(SpriteSheet {
                width,
                height,
                rgba,
            })
        } else if entry.path.to_ascii_lowercase().ends_with(".png") {
            let decoder = png::Decoder::new(Cursor::new(data.as_slice()));
            let mut reader = decoder
                .read_info()
                .map_err(|e| TmodError::Png(e.to_string()))?;
            let mut buf = vec![0u8; reader.output_buffer_size()];
            let info = reader
                .next_frame(&mut buf)
                .map_err(|e| TmodError::Png(e.to_string()))?;
            let raw = &buf[..info.buffer_size()];
            let rgba = match info.color_type {
                png::ColorType::Rgba => raw.to_vec(),
                png::ColorType::Rgb => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for px in raw.chunks_exact(3) {
                        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    out
                }
                png::ColorType::GrayscaleAlpha => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for px in raw.chunks_exact(2) {
                        out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                    }
                    out
                }
                png::ColorType::Grayscale => {
                    let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
                    for &g in raw {
                        out.extend_from_slice(&[g, g, g, 255]);
                    }
                    out
                }
                other => {
                    return Err(TmodError::Png(format!("unsupported color type {other:?}")));
                }
            };
            Ok(SpriteSheet {
                width: info.width,
                height: info.height,
                rgba,
            })
        } else {
            Err(TmodError::UnsupportedFormat(entry.path.clone()))
        }
    }
}
