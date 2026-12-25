//! The screens after the last life: the name, the ranking and the book that counts.

use crate::Frame;
use gng_core::{Game, OverView};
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

/// Left and top on the screen, first tile, and how many there are to each side.
type Block = (i32, i32, u16, (u8, u8));

impl Frame {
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
