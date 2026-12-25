//! What happens after the fifth stage without the weapon that hurts the last boss: an old man
//! appears and sends Arthur back. The first time a lady tells him how to find it. Everything
//! depends on the frame only.

use crate::intro::LIGHT;
use gng_rom::{level::Tile, Letter, Rom};

/// Frames between two degrees of light.
const DEGREE: u32 = 8;
const FADE: u32 = DEGREE * LIGHT;
/// When the old man begins to appear, and when he speaks.
const MAN: u32 = 2;
const MAN_SPEAKS: u32 = 172;
/// The same for the lady, after the old man begins to go.
const LADY: u32 = 141;
const LADY_SPEAKS: u32 = LADY + FADE + 60;
/// Frames for each letter, and after the last one.
const LETTER: u32 = 6;
const RESTS: [u32; 2] = [90, 30];
/// Frames in the dark at the end, after each of them.
const DARK: [u32; 2] = [21, 61];

/// Messages in the ROM, and palettes of the pictures.
const TEXTS: [u32; 2] = [0x913C, 0x92FA];
const PALETTES: [u32; 2] = [0xAD12, 0xAD32];
/// Size of the tiles of the pictures.
pub const TILE: i32 = 32;
/// Tiles of the pictures, from the left of the screen and from the top.
const MAN_TILES: [[u16; 7]; 5] = [
    [0, 0, 0x202, 0x203, 0x218, 0x219, 0],
    [0, 0x205, 0x206, 0x207, 0x21C, 0x21D, 0],
    [0x208, 0x209, 0x20A, 0x20B, 0x21A, 0x21B, 0x21E],
    [0x20C, 0x20D, 0x20E, 0x20F, 0x230, 0x231, 0x232],
    [0x200, 0x201, 0x204, 0x21F, 0x233, 0x234, 0x237],
];
const LADY_TILES: [[u16; 4]; 3] = [
    [0, 0x254, 0x255, 0],
    [0x238, 0x239, 0x23A, 0x23B],
    [0x23C, 0x23D, 0x23E, 0x23F],
];
const MAN_AT: (usize, usize) = (5, 2);
const LADY_AT: (usize, usize) = (7, 3);
/// The tiles of this size begin here.
const FIRST_TILE: u16 = 0x1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Who {
    Man,
    Lady,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    who: Who,
    /// Light on the place, and on the picture and the text, up to [`LIGHT`].
    pub place: u32,
    pub light: u32,
    pub text: Vec<Letter>,
}

impl View {
    /// Tile of the picture at a column and a row of the screen.
    pub fn tile(&self, column: usize, row: usize) -> Tile {
        let find = |(left, top): (usize, usize), rows: &[&[u16]]| {
            let codes = rows.get(row.checked_sub(top)?)?;
            codes.get(column.checked_sub(left)?).copied()
        };
        let code = match self.who {
            Who::Man => find(MAN_AT, &MAN_TILES.each_ref().map(|r| &r[..])),
            Who::Lady => find(LADY_AT, &LADY_TILES.each_ref().map(|r| &r[..])),
        };
        match code {
            None | Some(0) => Tile::EMPTY,
            Some(code) => Tile {
                code: FIRST_TILE + code,
                attr: 0,
            },
        }
    }

    /// Address of the palette of the picture.
    pub fn palette(&self) -> u32 {
        PALETTES[self.who as usize]
    }
}

/// When both begin to go. Some versions of the ROM could have other texts.
fn goes(rom: &Rom) -> [u32; 2] {
    let [man, lady] = TEXTS.map(|at| rom.message(at).len() as u32 * LETTER);
    let man = MAN_SPEAKS + man + RESTS[0];
    [man, man + LADY_SPEAKS + lady + RESTS[1]]
}

/// Light of something that comes in a moment and goes in another one.
fn light(time: u32, comes: u32, goes: u32) -> u32 {
    let degrees = |since: u32| {
        time.checked_sub(since)
            .map_or(0, |t| (t / DEGREE + 1).min(LIGHT))
    };
    degrees(comes) - degrees(goes)
}

pub fn view(rom: &Rom, time: u32) -> View {
    let [man, lady] = goes(rom);
    let (who, comes, speaks, goes) = if time < man + LADY {
        (Who::Man, MAN, MAN_SPEAKS, man)
    } else {
        (Who::Lady, man + LADY, man + LADY_SPEAKS, lady)
    };
    let mut text = rom.message(TEXTS[who as usize]);
    text.truncate(
        time.checked_sub(speaks)
            .map_or(0, |t| (t / LETTER + 1) as usize),
    );
    View {
        who,
        place: LIGHT - light(time, MAN, u32::MAX),
        light: light(time, comes, goes),
        text,
    }
}

/// The lady comes only the first time.
pub fn is_over(rom: &Rom, time: u32, first: bool) -> bool {
    let i = usize::from(first);
    time >= goes(rom)[i] + FADE + DARK[i]
}

/// Time to jump to when a button is pressed: when who speaks begins to go.
pub fn skip(rom: &Rom, time: u32) -> u32 {
    let [man, lady] = goes(rom);
    match time {
        t if t < MAN + FADE => t,
        t if t < man => man,
        t if t < man + LADY + FADE => t,
        t => t.max(lady),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_gets_dark_while_the_old_man_appears() {
        let rom = Rom::from_regions(Vec::new(), &[]);
        let lights = |t| {
            let view = view(&rom, t);
            (view.place, view.light)
        };
        assert_eq!(
            [1, 2, 10, 114].map(lights),
            [(15, 0), (14, 1), (13, 2), (0, 15)]
        );
        // Nobody says anything here.
        let [man, lady] = goes(&rom);
        assert_eq!(
            [man - 1, man, man + 112].map(lights),
            [(0, 15), (0, 14), (0, 0)]
        );
        assert_eq!(view(&rom, man + LADY - 1).who, Who::Man);
        assert_eq!(view(&rom, man + LADY).who, Who::Lady);
        assert!(is_over(&rom, man + 141, false) && !is_over(&rom, man + 141, true));
        assert!(is_over(&rom, lady + 181, true) && !is_over(&rom, lady + 180, true));
        assert_eq!(skip(&rom, 200), man);
        assert_eq!(skip(&rom, man + LADY + FADE), lady);
    }

    #[test]
    fn pictures_are_at_the_right_of_the_screen() {
        let view = view(&Rom::from_regions(Vec::new(), &[]), 200);
        assert_eq!(view.tile(5, 4).code, 0x1208);
        assert_eq!(view.tile(5, 2), Tile::EMPTY);
        assert_eq!(view.tile(4, 4), Tile::EMPTY);
        assert_eq!(view.tile(11, 6).code, 0x1237);
        assert_eq!(view.tile(12, 6), Tile::EMPTY);
    }
}
