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
    checkpoints: &[(48, 88)],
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
pub const ENTRANCE: i32 = 190;

/// Boards between the door and the floor: place, and frames until each one falls into the lava.
pub const BOARDS: [(i32, i32, u32); 4] =
    [(40, 44, 153), (56, 44, 158), (72, 44, 164), (88, 44, 169)];

/// Points for the last boss.
pub const BOSS_POINTS: u32 = 10_000;

/// The floor: left end, height, and width and number of its pieces.
const LEFT: i32 = 64;
pub const TOP: i32 = 48;
const PIECE: i32 = 32;
pub const PIECES: usize = 20;
/// The pieces under the lava when Arthur comes, and those that sink behind him.
const GONE: [usize; 5] = [0, 16, 17, 18, 19];
const SINKING: std::ops::Range<usize> = 1..4;
/// A piece holds Arthur when he is up to 23 pixels from its center, and his feet are 6 pixels
/// from his own one.
const REACH: i32 = 23 - 6;
/// Frames of each picture of a piece that breaks.
const CRACKS: u32 = 8;
const BREAKS: u32 = 3 * CRACKS;
/// It only holds Arthur in these first frames.
const HOLDS: u32 = 10;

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
        Some(Self::center(i))
    }

    pub fn center(i: usize) -> i32 {
        LEFT + i as i32 * PIECE + PIECE / 2
    }

    /// Centers of the pieces that sink when Arthur has come in.
    pub fn sinking() -> impl Iterator<Item = i32> {
        SINKING.map(Self::center)
    }

    fn is_gone(&self, i: usize) -> bool {
        self.broken.get(i).is_none_or(|p| *p == Some(BREAKS))
    }

    pub fn blocks(&self) -> impl Iterator<Item = Block> + '_ {
        let holds = |i: &usize| self.broken[*i].is_none_or(|age| age < HOLDS);
        (0..PIECES).filter(holds).map(|i| {
            let center = Self::center(i);
            Block {
                left: center - REACH,
                right: center + REACH,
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
        let holds = |x| floor.blocks().any(|b| (b.left..b.right).contains(&x));
        holds(x - 6) || holds(x + 6)
    }

    fn code(floor: &Floor, x: i32) -> u16 {
        floor.tile(Tile { code: 1, attr: 5 }, x, TOP - 1).code
    }

    #[test]
    fn a_piece_leaves_a_gap_with_rims() {
        let mut floor = Floor::new();
        assert_eq!(floor.strike(390), Some(400));
        assert_eq!(floor.strike(410), None, "it is already broken");
        assert!(stands(&floor, 400));
        for _ in 0..HOLDS {
            floor.step();
        }
        assert!(!stands(&floor, 400), "it falls before it is gone");
        for _ in 0..BREAKS {
            floor.step();
        }
        assert!(stands(&floor, 390) && !stands(&floor, 391));
        assert!(!stands(&floor, 408) && stands(&floor, 409));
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
        assert!(stands(&floor, 582) && !stands(&floor, 583));
        assert_eq!(floor.strike(600), None);
        assert_eq!(floor.strike(10), None);
    }
}
