//! What the implemented stages have in common.

use crate::{
    actors::Kind,
    physics::{Block, Terrain},
    stage1, stage2, stage3, stage4, stage5, stage6,
};
use gng_rom::Rom;

#[derive(Debug, Clone, Copy)]
pub struct Placement {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
}

pub const fn at(kind: Kind, x: i32, y: i32) -> Placement {
    Placement { kind, x, y }
}

pub struct Stage {
    /// Objects and enemies with a fixed place.
    pub placements: &'static [Placement],
    /// Where Arthur restarts, by furthest point reached. The first one is the beginning.
    pub checkpoints: &'static [(i32, i32)],
    /// Seconds on the clock when starting from each checkpoint. Reaching one also refills it.
    pub time_limits: &'static [u32],
    pub ending: Ending,
}

/// The key that the boss leaves.
pub struct Ending {
    /// Where it comes from, or the place of the boss.
    pub key_from: Option<(i32, i32)>,
    /// Where it would be after 64 frames. It rests on the first ground below that.
    pub key_to: (i32, i32),
    /// Height of the key on the ground.
    pub key_rest: i32,
    /// Frames that Arthur stands still when he takes it.
    pub stands: u32,
}

/// Points for the key.
pub const KEY_BONUS: u32 = 5000;
/// Frames that Arthur celebrates, and that he walks to the door.
pub const CHEERS: u32 = 120;
pub const LEAVES: u32 = 48;

/// Levels of the implemented stages, in the order of the game.
pub const ORDER: [usize; 6] = [0, 1, 3, 5, 7, 9];

/// The stage of a level, if it is implemented.
pub fn of_level(index: usize) -> Option<&'static Stage> {
    match index {
        0 => Some(&stage1::STAGE),
        1 => Some(&stage2::STAGE),
        stage3::LEVEL => Some(&stage3::STAGE),
        stage4::LEVEL => Some(&stage4::STAGE),
        stage5::LEVEL => Some(&stage5::STAGE),
        stage6::LEVEL => Some(&stage6::STAGE),
        _ => None,
    }
}

/// An entry of the lists of objects that the stages have in the ROM.
pub struct Object {
    pub kind: u16,
    pub look: u16,
    pub x: i32,
    pub y: i32,
}

/// Reads a list of objects: groups of a count and entries of five numbers.
pub fn objects(rom: &Rom, list: std::ops::Range<u32>) -> impl Iterator<Item = Object> {
    let mut found = Vec::new();
    let mut group = list.start;
    while group < list.end {
        let entries = group + 4;
        // Empty groups have the highest number.
        let count = u32::from(rom.u16(group + 2).wrapping_add(1));
        for entry in (0..count).map(|i| entries + 10 * i) {
            let word = |i: u32| rom.u16(entry + 2 * i);
            found.push(Object {
                kind: word(4),
                look: word(3),
                x: i32::from(word(1)),
                y: i32::from(word(2)),
            });
        }
        group = entries + 10 * count;
    }
    found.into_iter()
}

/// The first chest of each half of a stage has a point of its own type, that begins to count
/// them again when it comes into play.
pub fn restarts_chests(level: usize, point: &Placement) -> bool {
    let first = match level {
        0 => [32, 3280],
        1 => [684, 4421],
        crate::stage3::LEVEL => [304, 2090],
        crate::stage4::LEVEL => [208, 2776],
        crate::stage5::LEVEL => [112, 1056],
        _ => return false,
    };
    matches!(point.kind, Kind::Bait { .. }) && first.contains(&point.x)
}

/// Height of a reaper over the ground.
pub const REAPER_STANDS: i32 = 17;

/// A reaper that waits before it peeks out, from the first byte of its parameter.
pub fn lurker(look: u8) -> Kind {
    let wait = match look {
        0x46 => 100,
        0x47 => 189,
        _ => 250,
    };
    Kind::Lurker { stone: false, wait }
}

/// A tomb, whose reapers wait before they break it.
pub fn tomb(look: u8) -> Kind {
    let wait = match look {
        0x43 => 137,
        0x44 => 227,
        _ => 318,
    };
    Kind::Tomb { wait }
}

/// The point that makes a chest rise, from its parameter in the list. The chest rests on the
/// highest side of the first slope under `from`.
pub fn bait(object: &Object, terrain: &Terrain, from: i32) -> Kind {
    /// Height of the center of a chest over the ground.
    const STANDS: i32 = 16;
    let look = object.look >> 8;
    let across = match look & 0x0F {
        1 => -80,
        2 => 100,
        3 => -100,
        7 => -60,
        _ => 80,
    };
    let ground = [-14, 0, 14]
        .into_iter()
        .filter_map(|dx| terrain.surface(object.x + across + dx, from, 0, 200))
        .max();
    let up = ground.map_or(0, |ground| ground + STANDS - object.y);
    Kind::Bait {
        shift: (across, up),
        low: look & 0x80 != 0,
    }
}

/// The solid boxes in one of those lists, from their types and the addresses of their sizes.
pub fn boxes(rom: &Rom, list: std::ops::Range<u32>, types: &[(u16, u32)]) -> Vec<Block> {
    let boxed = objects(rom, list).filter_map(|object| {
        let (_, sizes) = types.iter().find(|t| t.0 == object.kind)?;
        let size = |i: u32| i32::from(rom.u16(sizes + 8 * u32::from(object.look >> 8) + 2 * i));
        Some(Block {
            left: object.x - size(0),
            right: object.x + size(0),
            bottom: object.y - size(2),
            top: object.y + size(2),
            ..Block::default()
        })
    });
    boxed.collect()
}
