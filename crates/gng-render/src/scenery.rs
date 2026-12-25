//! What is at the sides of the scenes that are as wide as the original screen, for a wider one.
//! Their pictures are side by side in the level with the map of the world, so what is beyond the
//! edges is taken from the same picture.

use crate::WIDTH;
use gng_rom::{level::Tile, Level};

const SCREEN: i32 = WIDTH as i32;
const FLIP_X: u16 = 0x20;
/// Bottom of the pictures of the garden and of the demon.
const UPPER: i32 = 512;

/// The front layer, seen from the picture that begins at column `from`.
pub fn front_tile(world: &Level, from: i32, x: i32, y: i32) -> Tile {
    if (from..from + SCREEN).contains(&x) {
        return world.front_tile(x, y);
    }
    match (from, y >= UPPER) {
        (0, false) => world.front_tile(castle(x), y),
        // The garden goes on where it began.
        (0, true) => world.front_tile(x.rem_euclid(SCREEN), y),
        (SCREEN, false) => woods(world, x, y),
        _ => Tile::EMPTY,
    }
}

/// More wall, with its windows.
fn castle(x: i32) -> i32 {
    const WALL: i32 = 64;
    let wall = x.rem_euclid(WALL);
    if x < 0 {
        wall
    } else {
        SCREEN - WALL + wall
    }
}

fn woods(world: &Level, x: i32, y: i32) -> Tile {
    /// Distance between the small trees. One is cut in the middle by the right edge.
    const TREES: i32 = 112;
    const EDGE: i32 = 2 * SCREEN;
    /// Heights of their tops, where there are also rocks of the castle, and of what is over them.
    const TOPS: i32 = 128;
    const SKY: i32 = 144;
    /// The mountains, which are also cut, are the same at both sides of this place.
    const MOUNTAINS: i32 = 688;
    let reflected = |around: i32| {
        let mut tile = world.front_tile(2 * around - 1 - x, y);
        if tile != Tile::EMPTY {
            tile.attr ^= FLIP_X;
        }
        tile
    };
    if x < SCREEN {
        return reflected(SCREEN);
    }
    let beside = x - EDGE;
    if y >= SKY {
        return match beside {
            0..16 => reflected(MOUNTAINS),
            _ => Tile::EMPTY,
        };
    }
    let (tree, place) = (beside / TREES, beside % TREES);
    if place < 16 && y >= TOPS {
        reflected(EDGE + tree * TREES / 2)
    } else if place < TREES - 16 && y >= TOPS {
        Tile::EMPTY
    } else {
        world.front_tile(EDGE - TREES + place, y)
    }
}

/// A place in the picture of the demon, whose wings go up in steps to both sides.
pub fn wings(from: i32, x: i32, y: i32) -> (i32, i32) {
    /// Each step is so wide and so high.
    const STEP: (i32, i32) = (32, 16);
    let out = if x < from {
        from - x + STEP.0 - 1
    } else {
        (x - from - SCREEN + STEP.0).max(0)
    } / STEP.0;
    let side = if x < from { out } else { -out };
    (x + side * STEP.0, y - out * STEP.1)
}
