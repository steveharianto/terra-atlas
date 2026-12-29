use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use byteorder::{LittleEndian, ReadBytesExt};
use lzxd::{Lzxd, WindowSize};
use thiserror::Error;

use crate::assets::{unpremultiply_rgba, SpriteSheet};

#[derive(Error, Debug)]
pub enum XnbError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid XNB magic header")]
    InvalidMagic,
    #[error("Unsupported XNB version: {0} (expected 5)")]
    UnsupportedVersion(u8),
    #[error("Unsupported XNB compression flags: 0x{0:02x}")]
    UnsupportedFlags(u8),
    #[error("LZX decompression failed: {0}")]
    Lzx(String),
    #[error("LZ4 decompression failed: {0}")]
    Lz4(String),
    #[error("Invalid UTF-8 in XNB reader name")]
    InvalidUtf8,
    #[error("XNB contains no primary object")]
    EmptyObject,
    #[error("Unsupported Texture2D surface format: {0}")]
    UnsupportedFormat(i32),
    #[error("Unexpected end of Texture2D data")]
    TruncatedData,
}

fn read_7bit_int<R: Read>(r: &mut R) -> Result<usize, XnbError> {
    let mut val: usize = 0;
    let mut shift: u32 = 0;
    loop {
        let b = r.read_u8()?;
        val |= ((b & 0x7F) as usize) << shift;
        if (b & 0x80) == 0 {
            return Ok(val);
        }
        shift += 7;
        if shift > 28 {
            return Err(XnbError::InvalidUtf8);
        }
    }
}

fn read_7bit_string<R: Read>(r: &mut R) -> Result<String, XnbError> {
    let len = read_7bit_int(r)?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|_| XnbError::InvalidUtf8)
}

fn decompress_lzx(src: &[u8], decompressed_size: usize) -> Result<Vec<u8>, XnbError> {
    let mut lzx = Lzxd::new(WindowSize::KB64);
    let mut out = Vec::with_capacity(decompressed_size);
    let mut pos = 0usize;

    while pos < src.len() && out.len() < decompressed_size {
        if pos + 2 > src.len() {
            break;
        }
        let hi = src[pos] as usize;
        let lo = src[pos + 1] as usize;
        pos += 2;

        let (frame_size, block_size) = if hi == 0xFF {
            if pos + 3 > src.len() {
                return Err(XnbError::Lzx("truncated extended frame header".into()));
            }
            let fs = (lo << 8) | (src[pos] as usize);
            let bs = ((src[pos + 1] as usize) << 8) | (src[pos + 2] as usize);
            pos += 3;
            (fs, bs)
        } else {
            (0x8000, (hi << 8) | lo)
        };

        if block_size == 0 || frame_size == 0 {
            break;
        }
        if pos + block_size > src.len() {
            return Err(XnbError::Lzx("truncated LZX block payload".into()));
        }

        let target = frame_size.min(decompressed_size - out.len());
        let chunk = lzx
            .decompress_next(&src[pos..pos + block_size], target)
            .map_err(|e| XnbError::Lzx(format!("{e:?}")))?;
        out.extend_from_slice(chunk);
        pos += block_size;
    }

    Ok(out)
}

/// Decode a vanilla Terraria `.xnb` Texture2D into an RGBA8 `SpriteSheet` (straight alpha).
pub fn decode_xnb_texture(path: &Path) -> Result<SpriteSheet, XnbError> {
    let mut raw = Vec::new();
    File::open(path)?.read_to_end(&mut raw)?;
    if raw.len() < 10 || &raw[0..3] != b"XNB" {
        return Err(XnbError::InvalidMagic);
    }
    let version = raw[4];
    if version != 5 {
        return Err(XnbError::UnsupportedVersion(version));
    }
    let flags = raw[5];

    let payload: Vec<u8> = if (flags & 0x80) != 0 {
        if raw.len() < 14 {
            return Err(XnbError::TruncatedData);
        }
        let decompressed_size = u32::from_le_bytes([raw[10], raw[11], raw[12], raw[13]]) as usize;
        decompress_lzx(&raw[14..], decompressed_size)?
    } else if (flags & 0x40) != 0 {
        if raw.len() < 14 {
            return Err(XnbError::TruncatedData);
        }
        let decompressed_size = u32::from_le_bytes([raw[10], raw[11], raw[12], raw[13]]) as usize;
        lz4_flex::block::decompress(&raw[14..], decompressed_size)
            .map_err(|e| XnbError::Lz4(e.to_string()))?
    } else if flags == 0 {
        raw[10..].to_vec()
    } else {
        return Err(XnbError::UnsupportedFlags(flags));
    };

    let mut cur = Cursor::new(payload.as_slice());

    // Skip type readers
    let reader_count = read_7bit_int(&mut cur)?;
    for _ in 0..reader_count {
        let _reader_name = read_7bit_string(&mut cur)?;
        let _reader_ver = cur.read_i32::<LittleEndian>()?;
    }

    let _shared_resource_count = read_7bit_int(&mut cur)?;
    let primary_type = read_7bit_int(&mut cur)?;
    if primary_type == 0 {
        return Err(XnbError::EmptyObject);
    }

    let surface_format = cur.read_i32::<LittleEndian>()?;
    let width = cur.read_u32::<LittleEndian>()?;
    let height = cur.read_u32::<LittleEndian>()?;
    let _mip_count = cur.read_u32::<LittleEndian>()?;
    let data_size = cur.read_u32::<LittleEndian>()? as usize;

    let pos = cur.position() as usize;
    if pos + data_size > payload.len() {
        return Err(XnbError::TruncatedData);
    }
    let data = &payload[pos..pos + data_size];

    let mut rgba = match surface_format {
        0 => {
            // Color (RGBA8888)
            let expected = (width as usize) * (height as usize) * 4;
            if data.len() < expected {
                return Err(XnbError::TruncatedData);
            }
            data[..expected].to_vec()
        }
        4 => decode_dxt1(data, width, height)?,
        5 => decode_dxt3(data, width, height)?,
        6 => decode_dxt5(data, width, height)?,
        other => return Err(XnbError::UnsupportedFormat(other)),
    };

    unpremultiply_rgba(&mut rgba);

    Ok(SpriteSheet {
        width,
        height,
        rgba,
    })
}

fn rgb565_to_rgb8(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 0x1F) as u8;
    let g = ((c >> 5) & 0x3F) as u8;
    let b = (c & 0x1F) as u8;
    [
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    ]
}

fn decode_dxt_color_block(block: &[u8], out: &mut [[u8; 4]; 16], dxt1_alpha: bool) {
    let c0 = u16::from_le_bytes([block[0], block[1]]);
    let c1 = u16::from_le_bytes([block[2], block[3]]);
    let p0 = rgb565_to_rgb8(c0);
    let p1 = rgb565_to_rgb8(c1);
    let mut palette = [[0u8; 4]; 4];
    palette[0] = [p0[0], p0[1], p0[2], 255];
    palette[1] = [p1[0], p1[1], p1[2], 255];
    if c0 > c1 || !dxt1_alpha {
        palette[2] = [
            ((2 * p0[0] as u16 + p1[0] as u16) / 3) as u8,
            ((2 * p0[1] as u16 + p1[1] as u16) / 3) as u8,
            ((2 * p0[2] as u16 + p1[2] as u16) / 3) as u8,
            255,
        ];
        palette[3] = [
            ((p0[0] as u16 + 2 * p1[0] as u16) / 3) as u8,
            ((p0[1] as u16 + 2 * p1[1] as u16) / 3) as u8,
            ((p0[2] as u16 + 2 * p1[2] as u16) / 3) as u8,
            255,
        ];
    } else {
        palette[2] = [
            ((p0[0] as u16 + p1[0] as u16) / 2) as u8,
            ((p0[1] as u16 + p1[1] as u16) / 2) as u8,
            ((p0[2] as u16 + p1[2] as u16) / 2) as u8,
            255,
        ];
        palette[3] = [0, 0, 0, 0];
    }
    let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    for i in 0..16 {
        let idx = ((bits >> (i * 2)) & 0x3) as usize;
        out[i] = palette[idx];
    }
}

fn write_dxt_block(rgba: &mut [u8], width: usize, height: usize, bx: usize, by: usize, px: &[[u8; 4]; 16]) {
    for row in 0..4 {
        let y = by * 4 + row;
        if y >= height {
            continue;
        }
        for col in 0..4 {
            let x = bx * 4 + col;
            if x >= width {
                continue;
            }
            let off = (y * width + x) * 4;
            rgba[off..off + 4].copy_from_slice(&px[row * 4 + col]);
        }
    }
}

fn decode_dxt1(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, XnbError> {
    let w = width as usize;
    let h = height as usize;
    let bw = (w + 3) / 4;
    let bh = (h + 3) / 4;
    if data.len() < bw * bh * 8 {
        return Err(XnbError::TruncatedData);
    }
    let mut rgba = vec![0u8; w * h * 4];
    let mut px = [[0u8; 4]; 16];
    let mut off = 0usize;
    for by in 0..bh {
        for bx in 0..bw {
            decode_dxt_color_block(&data[off..off + 8], &mut px, true);
            write_dxt_block(&mut rgba, w, h, bx, by, &px);
            off += 8;
        }
    }
    Ok(rgba)
}

fn decode_dxt3(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, XnbError> {
    let w = width as usize;
    let h = height as usize;
    let bw = (w + 3) / 4;
    let bh = (h + 3) / 4;
    if data.len() < bw * bh * 16 {
        return Err(XnbError::TruncatedData);
    }
    let mut rgba = vec![0u8; w * h * 4];
    let mut px = [[0u8; 4]; 16];
    let mut off = 0usize;
    for by in 0..bh {
        for bx in 0..bw {
            let abits = u64::from_le_bytes(data[off..off + 8].try_into().unwrap());
            decode_dxt_color_block(&data[off + 8..off + 16], &mut px, false);
            for i in 0..16 {
                let a4 = ((abits >> (i * 4)) & 0xF) as u8;
                px[i][3] = a4 | (a4 << 4);
            }
            write_dxt_block(&mut rgba, w, h, bx, by, &px);
            off += 16;
        }
    }
    Ok(rgba)
}

fn decode_dxt5(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, XnbError> {
    let w = width as usize;
    let h = height as usize;
    let bw = (w + 3) / 4;
    let bh = (h + 3) / 4;
    if data.len() < bw * bh * 16 {
        return Err(XnbError::TruncatedData);
    }
    let mut rgba = vec![0u8; w * h * 4];
    let mut px = [[0u8; 4]; 16];
    let mut off = 0usize;
    for by in 0..bh {
        for bx in 0..bw {
            let a0 = data[off] as u16;
            let a1 = data[off + 1] as u16;
            let mut ap = [0u8; 8];
            ap[0] = a0 as u8;
            ap[1] = a1 as u8;
            if a0 > a1 {
                for i in 1..=6 {
                    ap[1 + i] = (((7 - i) as u16 * a0 + i as u16 * a1) / 7) as u8;
                }
            } else {
                for i in 1..=4 {
                    ap[1 + i] = (((5 - i) as u16 * a0 + i as u16 * a1) / 5) as u8;
                }
                ap[6] = 0;
                ap[7] = 255;
            }
            let mut abits = 0u64;
            for i in 0..6 {
                abits |= (data[off + 2 + i] as u64) << (i * 8);
            }
            decode_dxt_color_block(&data[off + 8..off + 16], &mut px, false);
            for i in 0..16 {
                px[i][3] = ap[((abits >> (i * 3)) & 0x7) as usize];
            }
            write_dxt_block(&mut rgba, w, h, bx, by, &px);
            off += 16;
        }
    }
    Ok(rgba)
}
