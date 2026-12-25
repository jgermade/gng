//! The title screen: the logo comes down, flashes and gets its colors.

use crate::{shade, Frame};
use gng_core::{Game, LIGHT};
use gng_rom::title::LOGO_PALETTES;

/// Place of the logo in the back layer of the last level, once it stops.
const LOGO: (i32, i32) = (768, -16);
/// It comes down this many pixels, two per frame.
const FALL: i32 = 112;
/// Frames until the flash.
const FLASH: u32 = 75;
/// Colors while it falls: only the letters are not black.
const FALLING_PALETTES: [u32; 3] = [0x8584, 0x85A4, 0x8584];

/// The blood on the letters loses and gets back half of its light, again and again. This is
/// the frame when it begins, the frames of each degree, and its colors.
const PULSE: u32 = FLASH + 310;
const DEGREE: u32 = 6;
const BLOOD: [usize; 3] = [1, 2, 7];

fn pulse(time: u32) -> u32 {
    match time.checked_sub(PULSE).map(|t| t / DEGREE % 16) {
        None => LIGHT,
        Some(degree @ ..=7) => LIGHT - degree,
        Some(degree) => degree,
    }
}

impl Frame {
    pub(crate) fn title(&mut self, game: &Game) {
        let (rom, world) = (game.rom(), game.world());
        // The first frame of the phase is number one.
        let time = game.phase_time().saturating_sub(1);
        let mut palettes = world.back_palettes;
        for (i, palette) in LOGO_PALETTES.into_iter().enumerate() {
            palettes[palette] = match time.checked_sub(FLASH) {
                None => rom.palette(FALLING_PALETTES[i]),
                Some(time) => rom.logo_palette(i, time),
            };
        }
        for color in BLOOD {
            shade(&mut palettes[LOGO_PALETTES[0]][color], pulse(time));
        }
        let above = (FALL - 2 * time.min(FALL as u32) as i32).max(0);
        self.layer(
            (LOGO.0, LOGO.1 - above),
            32,
            &palettes,
            |x, y| world.back_tile(x, y),
            |c, r| rom.tile32_row(c, r),
        );
        if let Some(ranking) = game.title_ranking() {
            self.message(rom, &ranking, &world.text_palettes);
            self.title_footer(game);
        } else if above == 0 {
            self.title_text(game, ((time + 9) / 16).is_multiple_of(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blood_loses_half_of_its_light_and_recovers() {
        let at = |t| pulse(PULSE + t);
        assert_eq!([at(0), at(6), at(42), at(53)], [15, 14, 8, 8]);
        assert_eq!([at(54), at(90), at(96), at(102)], [9, 15, 15, 14]);
        assert_eq!(pulse(0), 15);
    }
}
