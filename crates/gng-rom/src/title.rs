//! Colors of the logo on the title screen. Each of its three palettes follows a script: steps
//! of three bytes (frames, colors, palette number) and a jump back, then a table of colors.

use crate::{Palette, Rom};

/// Palettes of the backdrop that the logo uses.
pub const LOGO_PALETTES: [usize; 3] = [3, 4, 5];
const SCRIPTS: [u32; 3] = [0x6_9446, 0x6_9834, 0x6_9C22];
const STEP: u32 = 3;
const JUMP: u8 = 0x80;
/// Enough for any script. Only a damaged ROM has more.
const MAX_STEPS: u32 = 100;

impl Rom {
    /// Colors of one of the [`LOGO_PALETTES`], `time` frames after the flash begins.
    pub fn logo_palette(&self, which: usize, mut time: u32) -> Palette {
        let script = SCRIPTS[which];
        let step = |i: u32| script + i * STEP;
        let length = (0..MAX_STEPS)
            .find(|i| self.u8(step(*i)) == JUMP)
            .unwrap_or(MAX_STEPS);
        let table = step(length) + 2;
        let first = u32::from(self.u8(step(length) + 1)) / STEP;
        // Each step lasts one frame more than its number.
        let frames = |i: u32| u32::from(self.u8(step(i))) + 1;
        let whole: u32 = (0..length).map(frames).sum();
        let again: u32 = (first..length).map(frames).sum();
        if time >= whole && again > 0 {
            time = whole - again + (time - whole) % again;
        }
        let mut current = 0;
        while current + 1 < length && time >= frames(current) {
            time -= frames(current);
            current += 1;
        }
        let colors = u32::from(self.u8(step(current) + 1));
        self.palette(table + u32::from(self.u16(table + 2 * colors)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_repeats_from_its_jump() {
        let mut p = vec![0; 0x10_0000];
        let at = SCRIPTS[0] as usize;
        // Colors 0 for two frames, then 1 for one frame and 2 for three, again and again.
        p[at..at + 11].copy_from_slice(&[1, 0, 3, 0, 1, 3, 2, 2, 3, JUMP, 3]);
        for i in 0..3 {
            let table = at + 11;
            p[table + 2 * i + 1] = 6 + 32 * i as u8;
            p[table + 6 + 32 * i..][..2].copy_from_slice(&[0xF0, i as u8]);
        }
        let rom = Rom::from_regions(p, &[]);
        let seen: Vec<u8> = (0..11).map(|t| rom.logo_palette(0, t)[0][2] / 17).collect();
        assert_eq!(seen, [0, 0, 1, 2, 2, 2, 1, 2, 2, 2, 1]);
    }
}
