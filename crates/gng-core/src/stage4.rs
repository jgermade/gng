//! Object placement and terrain rules of the fourth stage, measured from the original game: a
//! forest of crystal, slides of ice, and a shaft with flowers that goes down to the water.

use crate::{
    actors::Kind,
    physics::{Block, Terrain},
    stage::{
        at, bait, boxes, lurker, objects, tomb, Ending, Object, Placement, Stage, REAPER_STANDS,
    },
};
use gng_rom::{Level, Rom};

/// Its number in the ROM.
pub const LEVEL: usize = 5;

pub const STAGE: Stage = Stage {
    placements: &FLOWERS,
    checkpoints: &[(192, 1865), (2816, 1851)],
    time_limits: &[180, 180],
    ending: Ending {
        key_from: Some((4081, 230)),
        key_to: (4081, 71),
        key_rest: 71,
        stands: 23,
    },
};

/// Height of Arthur's center when he stands.
pub const ARTHUR_STANDS: i32 = 26;

/// Groups of objects in the ROM, and types and sizes of the invisible boxes.
const OBJECTS: std::ops::Range<u32> = 0x1_9F84..0x1_ABD6;
const WALLS: [(u16, u32); 2] = [(0x1514, 0x3_4DB2), (0x1520, 0x3_4DB2)];
const SPIKES: [(u16, u32); 1] = [(0x1513, 0x3_DB2E)];

/// Solid boxes that are not in the shapes of the map: some walls, and the crystals of ceilings.
pub fn walls(rom: &Rom) -> Vec<Block> {
    boxes(rom, OBJECTS, &WALLS)
}

/// Boxes that kill Arthur whatever he wears.
pub fn spikes(rom: &Rom) -> Vec<Block> {
    boxes(rom, OBJECTS, &SPIKES)
}

/// The forest ends here. Its camera never goes down.
pub const FOREST_END: i32 = 2700;
pub const FOREST_CAMERA: i32 = 1792;

/// Whether Arthur is over the water that surrounds the boss, where the view does not go up.
pub fn is_lake(x: i32, y: i32) -> bool {
    x >= 3400 && y < 400
}

/// The ROM places many more together, but the others do not come.
pub const MOST_CATERPILLARS: usize = 2;

/// Below this height Arthur has fallen into a hole of the forest, or into the water.
pub const fn drown_height(x: i32) -> i32 {
    if x < FOREST_END - 20 {
        1800
    } else {
        40
    }
}

/// Where reapers come after Arthur besides those of the list, as in the first stage.
pub const REAPERS: std::ops::Range<i32> = 0..1160;
/// Holes of the ice where bugs come out, and frames between them.
pub const HOLES: [(i32, i32); 12] = [
    (2816, 1752),
    (2976, 1792),
    (3120, 1632),
    (3200, 1592),
    (3200, 1528),
    (3024, 1488),
    (3232, 1120),
    (3168, 1104),
    (3088, 1084),
    (2992, 1060),
    (2960, 960),
    (3056, 912),
];
pub const BUG_PERIOD: u32 = 151;
pub const MOST_BUGS: usize = 3;

/// Where Arthur wakes the boss up, how far the view goes until he beats it, and where the shell
/// ends.
pub const BOSS_TRIGGER: i32 = 3500;
pub const BOSS_CAMERA: i32 = 3630;
pub const SHELL_END: i32 = 4014;

/// Center and half size of the areas of ice where Arthur slides down.
const SLIDES: [(i32, i32, i32, i32); 14] = [
    (2784, 1836, 108, 28),
    (2896, 1768, 120, 36),
    (2808, 1673, 88, 40),
    (3008, 1637, 80, 16),
    (3156, 1611, 88, 48),
    (3196, 1524, 74, 18),
    (3032, 1496, 96, 54),
    (2952, 1376, 72, 40),
    (3096, 1304, 30, 10),
    (3208, 1256, 30, 10),
    (3304, 1208, 30, 10),
    (3122, 1085, 248, 60),
    (2872, 968, 36, 10),
    (3016, 932, 104, 48),
];

/// Whether there is ice under a place where Arthur stands.
pub fn is_ice(x: i32, y: i32) -> bool {
    SLIDES
        .iter()
        .any(|s| (x - s.0).abs() <= s.2 && (y - s.1).abs() <= s.3 + ARTHUR_STANDS)
}

/// Who walks up the ice slips back for this many frames, and then gets a grip.
const GRIP: i32 = 46;

/// What the ice adds to Arthur's speed, when his feet are at `foot` and he has walked for
/// this number of frames, negative to the left.
pub fn slide(terrain: &Terrain, x: i32, foot: i32, walked: i32) -> i32 {
    const REACH: i32 = 8;
    let side = |dx| terrain.surface(x + dx, foot, 10, 10);
    let (Some(left), Some(right)) = (side(-REACH), side(REACH)) else {
        return 0;
    };
    let down = (left - right).signum();
    // Measured: speed when he stands still, and what he gets when he walks down or up.
    let (still, with, against) = match (left - right).abs() {
        0..=1 => return 0,
        2..=5 => (0x100, 0x66, 0x1E6),
        _ => (0x166, 0xCC, 0x219),
    };
    down * match walked.signum() * down {
        0 => still,
        1 => with,
        _ if walked.abs() < GRIP => against,
        _ => still,
    }
}

/// The top of the shell of the boss.
const SHELL: [(i32, i32); 15] = [
    (3536, 82),
    (3593, 116),
    (3629, 130),
    (3665, 140),
    (3701, 148),
    (3737, 155),
    (3773, 159),
    (3809, 160),
    (3845, 156),
    (3881, 150),
    (3917, 142),
    (3953, 132),
    (3989, 120),
    (4006, 109),
    (SHELL_END + 8, 96),
];

pub fn shell() -> impl Iterator<Item = Block> {
    SHELL.windows(2).map(|ends| {
        let ((left, a), (right, b)) = (ends[0], ends[1]);
        Block {
            left,
            right,
            bottom: a.min(b) - 20,
            top: (a + b) / 2,
            platform: true,
            rise: b - a,
            ..Block::default()
        }
    })
}

/// The bridge that appears when the boss dies: its surface, its center and how wide its pieces
/// are. It starts this far from the left of the screen.
const BRIDGE_TOP: i32 = 62;
pub const BRIDGE: (i32, i32) = (50, 64);
pub const BRIDGE_AT: i32 = 176;

pub fn bridge(from: i32) -> Block {
    Block {
        left: from,
        right: 4300,
        bottom: BRIDGE_TOP - 24,
        top: BRIDGE_TOP,
        ..Block::default()
    }
}

const fn flower(depth: i16, x: i32, y: i32) -> Placement {
    at(Kind::Flower { depth }, x, y)
}

/// Flowers, with how far down their mouths are.
const FLOWERS: [Placement; 8] = [
    flower(208, 3136, 832),
    flower(240, 3072, 672),
    flower(272, 2976, 496),
    flower(96, 3040, 304),
    flower(112, 3152, 240),
    flower(80, 3240, 144),
    flower(48, 3336, 96),
    flower(32, 3440, 64),
];

/// Everything else is in the list of objects of the ROM.
pub fn placements(rom: &Rom, level: &Level) -> Vec<Placement> {
    let walls = walls(rom);
    let terrain = Terrain {
        level,
        blocks: &walls,
    };
    let settled = |o: &Object| terrain.surface(o.x, o.y, 8, 200).unwrap_or(o.y) + REAPER_STANDS;
    let listed = objects(rom, OBJECTS).filter_map(|object| {
        let look = (object.look >> 8) as u8;
        let kind = match object.kind {
            0x0403 => return Some(at(tomb(look), object.x, settled(&object))),
            0x041F => return Some(at(lurker(look), object.x, settled(&object))),
            // This one rises over the head of a face.
            0x0B1D if object.x == 1536 => Kind::Bait {
                shift: (-80, -23),
                low: true,
            },
            0x0B1C | 0x0B1D => {
                let above = if object.x == 1920 { 0 } else { 40 };
                bait(&object, &terrain, object.y + above)
            }
            0x0F15 => Kind::Caterpillar,
            0x0F16 => Kind::Moray {
                slides: look & 1 == 1,
                right: look & 1 == 1,
            },
            0x0F17 if look == 1 => Kind::Headstone,
            0x0F17 => Kind::Face,
            0x0F1B => Kind::Hand {
                throws: look & 1 == 1,
                right: look & 0x80 != 0,
            },
            0x151E => Kind::Orb { look: look.into() },
            _ => return None,
        };
        Some(at(kind, object.x, object.y))
    });
    listed.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_has_no_steps() {
        let pieces: Vec<_> = shell().collect();
        for pair in pieces.windows(2) {
            assert_eq!(pair[0].right, pair[1].left);
            let end = pair[0].top + pair[0].rise / 2;
            let start = pair[1].top - pair[1].rise / 2;
            assert!((end - start).abs() <= 1, "{end} {start}");
        }
    }

    #[test]
    fn ice_is_only_where_it_was_measured() {
        assert!(is_ice(2784, 1860) && is_ice(3122, 1110));
        assert!(!is_ice(1500, 1950) && !is_ice(3072, 700));
    }
}
