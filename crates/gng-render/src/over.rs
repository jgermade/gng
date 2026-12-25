//! The screens after the last life: the name, the ranking and the book that counts.

use crate::Frame;
use gng_core::{Game, OverView, Phase};
use gng_rom::{sprite::Part, Palette, Rom};

/// The golden frame, in the front layer of the level with the map of the world.
const FRAME_CAMERA: (i32, i32) = (768, -16);
/// Palettes of the book and of the word over it, and where the second one is.
const BOOK: usize = 3;
const WORD: usize = 5;
const WORD_COLORS: u32 = 0x8_8220;
/// "CONTINUE", in tiles side by side.
const LETTERS: std::ops::RangeInclusive<u16> = 0x1F10..=0x1F17;
const LETTERS_AT: (i32, i32) = (128, 64);
/// Half of the book. The other half is its reflection.
const COVER: Block = (144, 112, 0x1D40, (3, 3));
const OTHER_COVER: i32 = 192;
/// The page that turns, from right to left.
const PAGES: [Block; 4] = [
    (192, 112, 0x1D45, (2, 3)),
    (184, 112, 0x1D47, (1, 3)),
    (160, 112, 0x1D43, (2, 3)),
    (184, 128, 0x3F, (1, 1)),
];
/// The numbers from 0 to 9, whole and as the page takes them away.
const NUMBERS: [Block; 10] = [
    (200, 120, 0xE08, (2, 2)),
    (208, 120, 0xE58, (1, 2)),
    (200, 120, 0xE26, (2, 2)),
    (200, 120, 0xE24, (2, 2)),
    (200, 120, 0xE22, (2, 2)),
    (200, 120, 0xE20, (2, 2)),
    (200, 120, 0xE06, (2, 2)),
    (200, 120, 0xE04, (2, 2)),
    (200, 120, 0xE02, (2, 2)),
    (200, 120, 0xE00, (2, 2)),
];
const TAKEN: [Block; 10] = [
    // The last one stays.
    NUMBERS[0],
    (200, 112, 0xE6F, (1, 2)),
    (192, 112, 0x1D2A, (2, 2)),
    (192, 112, 0x1D28, (2, 2)),
    (192, 112, 0x1DD6, (2, 2)),
    (192, 112, 0xE2E, (2, 2)),
    (192, 112, 0xE2C, (2, 2)),
    (192, 112, 0xE2A, (2, 2)),
    (192, 112, 0xE28, (2, 2)),
    (192, 112, 0xE0A, (2, 2)),
];

/// Palettes of the sprites that burn, and of the letters that remain.
const FIRE: usize = 16;
const EMBERS: usize = 1;
/// The flames of "GAME OVER": the first one, how far the next one is, and how much later it comes.
const FLAMES: [u16; 3] = [0x122A, 0x122C, 0xB9B];
const FLAMES_AT: (i32, i32) = (112, 80);
const FLAMES_APART: (i32, u32) = (32, 4);
/// When the first flame comes, and each of its pictures ends.
const FLAME_TIMES: [u32; 4] = [6, 13, 21, 29];
/// Each letter: left, when it takes the place of a flame, two pictures of 4 frames where it burns,
/// and the clean one. Burning they are two tiles high.
const OVER: [(i32, u32, [u16; 2], u16); 8] = [
    (120, 29, [0xCE3, 0xCE3], 0x1F77),
    (136, 33, [0xCE4, 0xD7B], 0x1F78),
    (152, 33, [0xCE5, 0xD02], 0x1F79),
    (168, 37, [0xCE7, 0x1EA6], 0x1F7A),
    (200, 41, [0xCC6, 0x1EA7], 0x1F7B),
    (216, 41, [0xCC7, 0x1EA8], 0x1F7C),
    (232, 45, [0xCE7, 0x1EA6], 0x1F7A),
    // The original forgets the first picture of this one.
    (248, 49, [0x1EC6, 0x1EC6], 0x1F7E),
];
const OVER_TOP: i32 = 72;
/// The screen is black in the last frames.
const OVER_ENDS: u32 = 194;

/// Left and top on the screen, first tile, and how many there are to each side.
type Block = (i32, i32, u16, (u8, u8));

/// "GAME OVER" at a time: its parts, from front to back, with their palettes.
fn burning(time: u32) -> Vec<(Block, usize)> {
    let mut parts = Vec::new();
    for (i, x) in (0..5).zip((FLAMES_AT.0..).step_by(FLAMES_APART.0 as usize)) {
        let late = i * FLAMES_APART.1;
        let picture = FLAME_TIMES.iter().filter(|t| time >= *t + late).count();
        if let Some(code) = picture.checked_sub(1).and_then(|p| FLAMES.get(p)) {
            parts.push(((x, FLAMES_AT.1, *code, (2, 2)), FIRE));
        }
    }
    for (x, begins, burns, clean) in OVER {
        let ends = if begins == 49 { 53 } else { begins + 8 };
        if time >= ends {
            parts.push(((x, OVER_TOP + 16, clean, (1, 1)), EMBERS));
        } else if time >= begins {
            let code = burns[(time - begins) as usize / 4];
            parts.push(((x, OVER_TOP, code, (1, 2)), FIRE));
        }
    }
    parts
}

impl Frame {
    /// The letters that burn over the stage after the last life.
    pub(crate) fn game_over(&mut self, game: &Game) {
        for (block, palette) in burning(game.phase_time()).into_iter().rev() {
            let palettes = &game.level().sprite_palettes;
            self.block(game.rom(), block, palette, false, palettes);
        }
    }

    /// Whether they are already gone, and the stage with them.
    pub(crate) fn is_burnt(game: &Game) -> bool {
        game.phase() == Phase::GameOver && game.phase_time() >= OVER_ENDS
    }

    pub(crate) fn after_game(&mut self, game: &Game) {
        let (rom, world) = (game.rom(), game.world());
        match game.over_view() {
            None => {}
            Some(OverView::Framed(text)) => {
                self.layer(
                    FRAME_CAMERA,
                    16,
                    &world.front_palettes,
                    |x, y| world.front_tile(x, y),
                    |c, r| rom.tile16_row(c, r),
                );
                self.message(rom, &text, &world.text_palettes);
            }
            Some(OverView::Book { text, page, number }) => {
                let mut palettes = world.sprite_palettes;
                palettes[WORD] = rom.palette(WORD_COLORS);
                if text {
                    for (i, code) in (0..).zip(LETTERS) {
                        let at = (LETTERS_AT.0 + i * 16, LETTERS_AT.1, code, (1, 1));
                        self.block(rom, at, WORD, false, &palettes);
                    }
                }
                self.block(rom, COVER, BOOK, false, &palettes);
                let other = (OTHER_COVER, COVER.1, COVER.2, COVER.3);
                self.block(rom, other, BOOK, true, &palettes);
                if let Some(page) = page {
                    self.block(rom, PAGES[page], BOOK, false, &palettes);
                }
                if let Some((number, taken)) = number {
                    let from = if taken { TAKEN } else { NUMBERS };
                    self.block(rom, from[usize::from(number)], BOOK, false, &palettes);
                }
            }
        }
    }

    fn block(
        &mut self,
        rom: &Rom,
        (x, y, code, (w, h)): Block,
        palette: usize,
        flip_x: bool,
        palettes: &[Palette; 32],
    ) {
        let part = Part {
            x: 0,
            y: 0,
            w,
            h,
            code,
            palette: palette as u8,
            flip_x,
            flip_y: false,
        };
        self.part(rom, x, y, part, false, palettes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_over_burns_letter_by_letter() {
        let codes = |time| -> Vec<u16> { burning(time).iter().map(|(b, _)| b.2).collect() };
        assert!(codes(5).is_empty());
        assert_eq!(codes(6), [0x122A]);
        assert_eq!(codes(22), [0xB9B, 0x122C, 0x122C, 0x122A, 0x122A]);
        assert_eq!(codes(33)[..3], [0xB9B, 0xB9B, 0x122C]);
        assert_eq!(codes(33)[3..], [0xCE3, 0xCE4, 0xCE5]);
        let clean: Vec<_> = OVER.iter().map(|l| l.3).collect();
        assert_ne!(codes(52), clean);
        assert_eq!(codes(53), clean);
    }
}
