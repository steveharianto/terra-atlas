pub mod discovery;
pub mod sprites;
pub mod tmod;
pub mod xnb;

#[cfg(test)]
mod tests;

/// Decoded RGBA8 sprite sheet (un-premultiplied alpha).
#[derive(Clone, Debug)]
pub struct SpriteSheet {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl SpriteSheet {
    /// Sample a dominant opaque RGB color for zoomed-out minimap overview rendering.
    pub fn dominant_color(&self) -> Option<[u8; 3]> {
        let mut r_sum: u64 = 0;
        let mut g_sum: u64 = 0;
        let mut b_sum: u64 = 0;
        let mut count: u64 = 0;

        // Sample primarily from the top-left 64x64 area (first frame(s)) for speed & relevance.
        let max_x = self.width.min(64) as usize;
        let max_y = self.height.min(64) as usize;
        let stride = self.width as usize;

        for y in 0..max_y {
            for x in 0..max_x {
                let off = (y * stride + x) * 4;
                if off + 3 >= self.rgba.len() {
                    continue;
                }
                let a = self.rgba[off + 3];
                if a >= 180 {
                    r_sum += self.rgba[off] as u64;
                    g_sum += self.rgba[off + 1] as u64;
                    b_sum += self.rgba[off + 2] as u64;
                    count += 1;
                }
            }
        }

        // Fallback: scan entire sheet if top-left corner was fully transparent.
        if count == 0 {
            for px in self.rgba.chunks_exact(4) {
                if px[3] >= 128 {
                    r_sum += px[0] as u64;
                    g_sum += px[1] as u64;
                    b_sum += px[2] as u64;
                    count += 1;
                }
            }
        }

        if count == 0 {
            None
        } else {
            Some([
                (r_sum / count) as u8,
                (g_sum / count) as u8,
                (b_sum / count) as u8,
            ])
        }
    }
}

/// Convert premultiplied RGBA8 pixels in-place to straight alpha.
#[inline]
pub fn unpremultiply_rgba(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as u16;
            px[0] = ((px[0] as u16 * 255 + af / 2) / af).min(255) as u8;
            px[1] = ((px[1] as u16 * 255 + af / 2) / af).min(255) as u8;
            px[2] = ((px[2] as u16 * 255 + af / 2) / af).min(255) as u8;
        }
    }
}
