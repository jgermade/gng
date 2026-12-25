//! The room of the last boss, measured from the original game. There is nothing else in it, but
//! its floor is not a part of the map: it breaks in pieces.

use crate::{
    physics::Block,
    stage::{Ending, Stage},
};
use gng_rom::level::Tile;

/// Its number in the ROM.
pub const LEVEL: usize = 9;

pub const STAGE: Stage = Stage {
    placements: &[],
    checkpoints: &[(192, 72)],
    time_limits: &[180],
    // The last boss leaves no key: the game ends when he is dead.
    ending: Ending {
        key_from: None,
        key_to: (0, 0),
        key_rest: 0,
        stands: 0,
    },
};

/// Arthur runs in to this place by himself.
pub const ENTRANCE: i32 = 287;

/// Points for the last boss.
pub const BOSS_POINTS: u32 = 10_000;

/// The floor: left end, height, and width and number of its pieces.
const LEFT: i32 = 64;
pub const TOP: i32 = 48;
const PIECE: i32 = 32;
const PIECES: usize = 20;
/// The pieces under the lava when Arthur comes, and those that sink behind him.
const GONE: [usize; 5] = [0, 16, 17, 18, 19];
const SINKING: std::ops::Range<usize> = 1..4;
/// A gap has these many pixels of floor at each side.
const RIM: i32 = 8;
/// Frames of each picture of a piece that breaks.
const CRACKS: u32 = 8;
const BREAKS: u32 = 3 * CRACKS;

/// Codes of the tiles: broken floor, from the first picture; the same one when its left side is
/// already gone; and what remains: nothing, or a rim at the end of the floor on each side.
const CRACK: u16 = 0x30E0;
const LOOSE_CRACK: u16 = 0x30F0;
const EMPTY: u16 = 0x2000;
const LAVA: u16 = 0x30EE;
const RIMS: [u16; 2] = [0x30F0, 0x30F1];

/// The whole floor that is there after the boss, in gold.
pub fn golden_tile(x: i32, y: i32) -> Tile {
    /// First tile of the floor in the map.
    const FLOOR: u16 = 0x3020;
    let row = TOP / 16 - 1 - y.div_euclid(16);
    if !(0..2).contains(&row) {
        return Tile::EMPTY;
    }
    Tile {
        code: FLOOR + row as u16 * 8 + x.div_euclid(16).rem_euclid(2) as u16,
        attr: 0,
    }
}

#[derive(Debug, Clone)]
pub struct Floor {
    /// Frames since each piece broke.
    broken: [Option<u32>; PIECES],
}

impl Floor {
    pub(crate) fn new() -> Self {
        let mut broken = [None; PIECES];
        for i in GONE {
            broken[i] = Some(BREAKS);
        }
        Self { broken }
    }

    pub fn step(&mut self) {
        for age in self.broken.iter_mut().flatten() {
            *age = (*age + 1).min(BREAKS);
        }
    }

    /// Breaks the piece at an x. Returns its center if it was whole.
    pub fn strike(&mut self, x: i32) -> Option<i32> {
        let i = usize::try_from((x - LEFT).div_euclid(PIECE)).ok()?;
        let piece = self.broken.get_mut(i).filter(|p| p.is_none())?;
        *piece = Some(0);
        Some(LEFT + i as i32 * PIECE + PIECE / 2)
    }

    /// Centers of the pieces that sink when Arthur has come in.
    pub fn sinking() -> impl Iterator<Item = i32> {
        SINKING.map(|i| LEFT + i as i32 * PIECE + PIECE / 2)
    }

    fn is_gone(&self, i: usize) -> bool {
        self.broken.get(i).is_none_or(|p| *p == Some(BREAKS))
    }

    pub fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        (0..PIECES).filter(|i| !self.is_gone(*i)).map(|i| {
            let left = LEFT + i as i32 * PIECE;
            Block {
                left: left - RIM,
                right: left + PIECE + RIM,
                bottom: TOP - PIECE,
                top: TOP,
                ..Block::default()
            }
        })
    }

    /// The tile that takes the place of the one in the map at a point, if there is any.
    pub fn tile(&self, tile: Tile, x: i32, y: i32) -> Tile {
        let row = TOP / 16 - 1 - y.div_euclid(16);
        let Ok(i) = usize::try_from((x - LEFT).div_euclid(PIECE)) else {
            return tile;
        };
        let (Some(Some(age)), 0..2) = (self.broken.get(i), row) else {
            return tile;
        };
        let below = row as u16 * 8;
        let right = (x - LEFT).rem_euclid(PIECE) as u16 / 16;
        let left_gone = i == 0 || self.is_gone(i - 1);
        let step = (age / CRACKS) as u16;
        let code = match step {
            0 => CRACK + right + below,
            1 | 2 if left_gone => LOOSE_CRACK + step * 3 + right + below,
            1 | 2 => CRACK + step * 2 + right + below,
            _ => {
                let next = if right == 1 { i + 1 } else { i.wrapping_sub(1) };
                if !self.is_gone(next) {
                    RIMS[usize::from(right)] + below
                } else if row == 0 {
                    EMPTY
                } else {
                    LAVA + right
                }
            }
        };
        Tile { code, ..tile }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stands(floor: &Floor, x: i32) -> bool {
        floor.blocks().any(|b| (b.left..b.right).contains(&x))
    }

    fn code(floor: &Floor, x: i32) -> u16 {
        floor.tile(Tile { code: 1, attr: 5 }, x, TOP - 1).code
    }

    #[test]
    fn a_piece_leaves_a_gap_with_rims() {
        let mut floor = Floor::new();
        assert_eq!(floor.strike(390), Some(400));
        assert_eq!(floor.strike(410), None, "it is already broken");
        assert!(stands(&floor, 400), "it takes some time to fall");
        for _ in 0..BREAKS {
            floor.step();
        }
        assert!(stands(&floor, 391) && !stands(&floor, 392));
        assert!(!stands(&floor, 407) && stands(&floor, 408));
        assert_eq!([384, 400].map(|x| code(&floor, x)), RIMS);
        assert_eq!(code(&floor, 416), 1);
        // The next one leaves no rim between both.
        floor.strike(420);
        for _ in 0..BREAKS {
            floor.step();
        }
        assert_eq!([384, 400].map(|x| code(&floor, x)), [RIMS[0], EMPTY]);
        assert_eq!([416, 432].map(|x| code(&floor, x)), [EMPTY, RIMS[1]]);
        assert!(!stands(&floor, 416));
    }

    #[test]
    fn there_is_lava_at_both_ends() {
        let mut floor = Floor::new();
        assert!(!stands(&floor, 80) && stands(&floor, 96));
        assert!(stands(&floor, 583) && !stands(&floor, 584));
        assert_eq!(floor.strike(600), None);
        assert_eq!(floor.strike(10), None);
    }
}
