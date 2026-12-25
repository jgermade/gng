//! Tile and palette decoding.

use crate::Rom;

pub type Rgb = [u8; 3];
pub type Palette = [Rgb; 16];

/// Pixel value that is never drawn.
pub const TRANSPARENT: u8 = 15;

/// Expands planar 4bpp data: each group of four bytes holds eight pixels, plane 0 first.
pub(crate) fn decode(gfx: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(gfx.len() * 2);
    for planes in gfx.as_chunks::<4>().0 {
        for bit in (0..8).rev() {
            out.push((0..4).fold(0, |px, p| px | (planes[p] >> bit & 1) << p));
        }
    }
    out
}

/// CPS-1 color word: 4 bits each of brightness, red, green and blue.
pub(crate) fn color(word: u16) -> Rgb {
    let bright = 0x0F + (u32::from(word >> 12) << 1);
    let channel = |shift: u16| (u32::from(word >> shift & 0xF) * 0x11 * bright / 0x2D) as u8;
    [channel(8), channel(4), channel(0)]
}

impl Rom {
    fn row(&self, start: usize, len: usize) -> &[u8] {
        self.pixels
            .get(start..start + len)
            .unwrap_or(&[TRANSPARENT; 32][..len])
    }

    /// Row `y` of an 8x8 tile (text layer). These tiles sit in the left half of 16-pixel rows.
    pub fn tile8_row(&self, code: u16, y: usize) -> &[u8] {
        self.row(usize::from(code) * 128 + y * 16, 8)
    }

    /// Row `y` of a 16x16 tile (sprites and level foreground).
    pub fn tile16_row(&self, code: u16, y: usize) -> &[u8] {
        self.row(usize::from(code) * 256 + y * 16, 16)
    }

    /// Row `y` of a 32x32 tile (backdrop).
    pub fn tile32_row(&self, code: u16, y: usize) -> &[u8] {
        self.row(usize::from(code) * 1024 + y * 32, 32)
    }

    /// Translates a sprite tile code to its graphics bank.
    pub fn sprite_tile(code: u16) -> u16 {
        if (0x1000..0x2000).contains(&code) {
            code + 0x4000
        } else {
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planes_combine_least_significant_first_and_leftmost_pixel_is_the_high_bit() {
        assert_eq!(decode(&[0x80, 0, 0, 0x01]), [1, 0, 0, 0, 0, 0, 0, 8]);
        assert_eq!(decode(&[0xFF; 4]), [15; 8]);
    }

    #[test]
    fn color_brightness_scales_channels() {
        assert_eq!(color(0xFFFF), [255, 255, 255]);
        assert_eq!(color(0xF000), [0, 0, 0]);
        assert_eq!(color(0x0F00), [85, 0, 0]);
    }

    #[test]
    fn out_of_range_tiles_are_transparent() {
        let rom = Rom::from_regions(vec![], &[]);
        assert_eq!(rom.tile32_row(0xFFFF, 31), [TRANSPARENT; 32]);
    }
}
