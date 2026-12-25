//! Moving parts of the second stage that are not in its maps: quicksand, water, and the fires of
//! the town. Positions, timings and the addresses of the drawings were found in the original.

use gng_rom::{level::Tile, Palette, Rom};

/// Tile codes in the ROM are relative to the bank of their layer.
const TEXT_BANK: u16 = 0x2000;
const FRONT_BANK: u16 = 0x2000;
const BACK_BANK: u16 = 0x1000;

/// A rectangle of tiles stored by columns, one frame after another.
pub struct Patch {
    /// Address of the first tile of the first frame, and bytes from one frame to the next.
    pub first: u32,
    pub step: u32,
    pub rows: i32,
    pub bank: u16,
}

impl Patch {
    pub fn tile(&self, rom: &Rom, frame: u32, column: i32, row: i32) -> Tile {
        let at = self.first + frame * self.step + (column * self.rows + row) as u32 * 4;
        Tile {
            code: rom.u16(at).wrapping_add(self.bank),
            attr: rom.u16(at + 2),
        }
    }
}

const FIRST_HOUSE: Patch = Patch {
    first: 0x6_0210,
    step: 0x24,
    rows: 2,
    bank: BACK_BANK,
};
/// The rest of the town, 19 tiles wide and repeated.
const HOUSES: Patch = Patch {
    first: 0x6_0284,
    step: 0x180,
    rows: 5,
    bank: BACK_BANK,
};
const CEILING_END: Patch = Patch {
    first: 0x5_B802,
    step: 0x1C,
    rows: 3,
    bank: FRONT_BANK,
};
/// The flames of the door that the boss comes out of.
const DOOR: Patch = Patch {
    first: 0x5_711C,
    step: 0x304,
    rows: 16,
    bank: TEXT_BANK,
};
/// The same flames while they go out.
const DYING_DOOR: Patch = Patch {
    first: 0x5_7A74,
    step: 0x384,
    rows: 16,
    bank: TEXT_BANK,
};
const DYING_FRAMES: u32 = 4;
/// Left edge and top of the door, and columns of its flames.
const DOOR_AT: (i32, i32) = (6416, 416);
const DOOR_COLUMNS: i32 = 12;
/// Colors of the small tiles in this stage.
pub const FLAME_PALETTES: u32 = 0x8_0200;
/// Where there is lava instead of ground, and how high it gets.
const LAVA: std::ops::Range<i32> = 5264..5848;
const LAVA_TOP: i32 = 304;
const LAVA_ROWS: i32 = 4;

/// Backdrop tile at a pixel of the backdrop, if it moves.
pub fn back_tile(rom: &Rom, tile: Tile, x: i32, y: i32, time: u32) -> Tile {
    let frame = time / 10 % 3;
    let water = match tile.code {
        0x113C => Some([0x113C, 0x113D, 0x113E]),
        0x1142 => Some([0x1142, 0x1143, 0x1146]),
        _ => None,
    };
    if let Some(codes) = water {
        return Tile {
            code: codes[frame as usize],
            ..tile
        };
    }
    match (x / 32, y / 32) {
        (c @ 72..=75, r @ 7..=8) => FIRST_HOUSE.tile(rom, frame, c - 72, 8 - r),
        (c @ 76..=113, r @ 7..=11) => HOUSES.tile(rom, frame, (c - 76) % 19, 11 - r),
        _ => tile,
    }
}

/// Front tile at a world pixel, if it moves: the fire above the town and its windows.
pub fn front_tile(rom: &Rom, tile: Tile, x: i32, y: i32, time: u32) -> Tile {
    let (column, row) = (x / 16, y / 16);
    let frame = time / 5;
    match (column, row) {
        (294..=295, 28..=30) => CEILING_END.tile(rom, frame % 6, column - 294, 30 - row),
        (296.., 28..=30) => {
            // Groups of single columns and wide flames, each group two frames behind.
            const WIDE: [u16; 6] = [0x28E0, 0x28E2, 0x28E4, 0x28E6, 0x29E0, 0x29E2];
            let at = column - 296;
            let group = (at / 4) as u32;
            let phase = |ahead| ((frame + 2 + ahead + group * 4) % 6) as usize;
            let code = match at % 4 {
                0 => 0x28C0 + phase(0) as u16,
                1 => 0x28C0 + phase(1) as u16,
                side => WIDE[phase(0)] + side as u16 - 2,
            };
            Tile {
                code: code + (30 - row) as u16 * 8,
                attr: 0x1E,
            }
        }
        (303 | 304 | 341 | 342 | 346 | 347, 25..=27) if !frame.is_multiple_of(3) => {
            let side = if column == 341 || column == 303 || column == 346 {
                0
            } else {
                1
            };
            Tile {
                code: 0x29C0 + (frame % 3 - 1) as u16 * 2 + side + (27 - row) as u16 * 8,
                attr: 0x12,
            }
        }
        _ => tile,
    }
}

/// Small tiles in front of the level: left edge and top in world pixels, and tile.
/// `shown` are the edges of the screen, and `open` the time since the door opened, if it did.
pub fn flames(rom: &Rom, shown: (i32, i32), time: u32, open: Option<u32>) -> Vec<(i32, i32, Tile)> {
    let mut out = Vec::new();
    let frame = time / 5;
    let columns = (shown.0 / 8)..=(shown.1 / 8);
    for column in columns {
        let x = column * 8;
        if LAVA.contains(&x) {
            const BASES: [u16; 6] = [0x2280, 0x2284, 0x2288, 0x228C, 0x22C0, 0x22C4];
            for row in 0..LAVA_ROWS {
                let code = BASES[(frame % 6) as usize] + (column % 4) as u16 + row as u16 * 16;
                out.push((x, LAVA_TOP - row * 8, Tile { code, attr: 0 }));
            }
        }
        let part = column - DOOR_AT.0 / 8;
        let (patch, step) = match open {
            Some(time) if time / 5 >= DYING_FRAMES => continue,
            Some(time) => (&DYING_DOOR, time / 5),
            None => (&DOOR, frame % 3),
        };
        if (0..DOOR_COLUMNS).contains(&part) {
            out.extend((0..DOOR.rows).map(|row| {
                let tile = patch.tile(rom, step, part, row);
                (x, DOOR_AT.1 - row * 8, tile)
            }));
        }
    }
    out
}

/// Quicksand flows by rotating groups of four colors.
pub fn flow(palettes: &mut [Palette; 32], time: u32) {
    let turn = (time / 4 % 4) as usize;
    for (i, palette) in palettes[23..27].iter_mut().enumerate() {
        palette[1..5].rotate_left(turn);
        palette[6..10].rotate_left(turn);
        if i % 2 == 1 {
            palette[11..15].rotate_left(turn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_colors_come_back_after_a_turn() {
        let mut palettes = [[[0; 3]; 16]; 32];
        for (i, color) in palettes[24].iter_mut().enumerate() {
            *color = [i as u8; 3];
        }
        let still = palettes;
        flow(&mut palettes, 4);
        assert_eq!(palettes[24][1], [2; 3]);
        assert_eq!((palettes[24][5], palettes[24][11]), ([5; 3], [12; 3]));
        let mut turned = still;
        flow(&mut turned, 16);
        assert_eq!(turned, still);
    }

    #[test]
    fn the_ceiling_moves_every_five_frames() {
        let rom = Rom::from_regions(vec![0; 0x10_0000], &[]);
        let at = |time| front_tile(&rom, Tile::EMPTY, 300 * 16, 30 * 16, time).code;
        assert_eq!(at(0), at(4));
        assert_ne!(at(4), at(5));
        assert_eq!(at(0), at(30));
        assert_eq!(front_tile(&rom, Tile::EMPTY, 0, 0, 0), Tile::EMPTY);
    }

    #[test]
    fn lava_only_fills_its_gaps() {
        let rom = Rom::from_regions(vec![0; 0x10_0000], &[]);
        assert!(flames(&rom, (4000, 4384), 0, None).is_empty());
        assert_eq!(flames(&rom, (5400, 5784), 0, None).len(), 49 * 4);
        // The door burns until some frames after it opens.
        assert!(!flames(&rom, (6300, 6684), 0, Some(0)).is_empty());
        assert!(flames(&rom, (6300, 6684), 0, Some(20)).is_empty());
    }
}
