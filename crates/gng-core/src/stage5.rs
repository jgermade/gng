//! Object placement and rules of the fifth stage, measured from the original game: a castle that
//! Arthur climbs from its cellar to the room of a giant fly.

use crate::{
    actors::Kind,
    physics::{Block, Terrain},
    stage::{at, bait, boxes, objects, Ending, Placement, Stage},
};
use gng_rom::{Level, Rom};

/// Its number in the ROM.
pub const LEVEL: usize = 7;

pub const STAGE: Stage = Stage {
    placements: &[],
    checkpoints: &[(96, 88), (960, 682)],
    time_limits: &[180, 225],
    ending: Ending {
        key_from: None,
        key_to: (3460, 1625),
        key_rest: 1598,
        stands: 23,
    },
};

/// Groups of objects in the ROM, and types and sizes of the invisible boxes.
const OBJECTS: std::ops::Range<u32> = 0x1_AC06..0x1_ADA8;
const WALLS: [(u16, u32); 2] = [(0x1505, 0x3_4DB2), (0x150A, 0x3_4DB2)];

pub fn walls(rom: &Rom) -> Vec<Block> {
    boxes(rom, OBJECTS, &WALLS)
}

/// Two titans keep closed the way out of their room, on the balcony.
const GUARDED_ROOM: std::ops::Range<i32> = 1300..1700;
const GUARDED_WAY: i32 = 1672;

pub fn is_guard(placement: &Placement) -> bool {
    matches!(placement.kind, Kind::Titan { .. }) && GUARDED_ROOM.contains(&placement.x)
}

pub fn is_guarded(wall: &Block) -> bool {
    (wall.left..wall.right).contains(&GUARDED_WAY)
}

/// The view stops before the end of the map, and goes this far over its top.
pub const CAMERA_END: i32 = 3294;
pub const CAMERA_OVER: i32 = 16;
/// How far below Arthur the camera looks.
pub const CAMERA_OFFSET: i32 = 82;

/// Where Arthur wakes the boss up, and how far it goes from the corner of the screen.
pub const BOSS_TRIGGER: i32 = 3268;
pub const ARENA: (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) =
    (-23..=407, 50..=258);
/// Height of the center of the swarm over the ground of that room.
pub const SWARM_HEIGHT: i32 = 1598;

/// Black holes in the walls, from which dragons come out.
pub const HOLES: [(i32, i32); 27] = [
    (64, 32),
    (208, 32),
    (368, 80),
    (464, 80),
    (368, 144),
    (48, 176),
    (112, 176),
    (176, 176),
    (192, 208),
    (192, 240),
    (272, 272),
    (320, 272),
    (368, 272),
    (416, 272),
    (416, 368),
    (1056, 288),
    (1056, 336),
    (1056, 368),
    (352, 496),
    (352, 528),
    (352, 560),
    (352, 592),
    (352, 656),
    (352, 688),
    (352, 720),
    (352, 752),
    (976, 752),
];
pub const MOST_DRAGONS: usize = 3;
/// Frames from one dragon to the next one.
pub const DRAGON_PERIOD: u32 = 91;

/// The ladder between skulls that throw balls with chains: where Arthur makes them work.
pub fn is_gauntlet(x: i32, y: i32) -> bool {
    (900..1300).contains(&x) && (640..1010).contains(&y)
}

/// Frames between the volleys of the skulls, and which ones take part in each: height and side.
pub const VOLLEY_PERIOD: u32 = 91;
pub const VOLLEYS: [&[(i32, bool)]; 8] = [
    &[(776, false), (904, false)],
    &[(808, true), (904, true), (936, true)],
    &[(840, false), (936, false)],
    &[
        (776, false),
        (808, false),
        (904, false),
        (936, true),
        (808, true),
    ],
    &[(904, true), (808, false)],
    &[(776, true), (872, true), (776, false)],
    &[(776, true), (840, false), (872, false)],
    &[(840, true), (808, false), (936, false)],
];

/// Place of the skull at a height. The skulls of two rows are nearer to the ladder.
pub fn skull(y: i32, right: bool) -> i32 {
    let nearer = if y == 872 || y == 936 { 16 } else { 0 };
    if right {
        1196 - nearer
    } else {
        1012 + nearer
    }
}

/// Insects cross the half way of the first part.
pub fn has_insects(x: i32, y: i32) -> bool {
    (380..880).contains(&x) && (510..700).contains(&y)
}

/// Imps fly in the last rooms, before the boss.
pub fn has_imps(x: i32, y: i32) -> bool {
    (2600..3000).contains(&x) && y > 1480
}
/// From the left of the screen.
pub const IMPS_COME: [i32; 4] = [32, 224, 256, 288];
pub const MOST_IMPS: usize = 3;

/// Everything is in the list of objects of the ROM.
pub fn placements(rom: &Rom, level: &Level) -> Vec<Placement> {
    let walls = walls(rom);
    let terrain = Terrain {
        level,
        blocks: &walls,
    };
    let listed = objects(rom, OBJECTS).filter_map(|object| {
        let look = (object.look >> 8) as u8;
        let kind = match object.kind {
            0x0002 => Kind::Devil { perched: false },
            0x0201 => Kind::Pigman,
            0x0204 => Kind::Titan {
                right: look & 1 == 1,
                slow: look & 0x10 != 0,
            },
            0x0B08 | 0x0B09 => bait(&object, &terrain, object.y + 40),
            0x1103 => Kind::Dragon,
            0x1506 => Kind::Demon,
            0x1507 => Kind::Fog,
            _ => return None,
        };
        Some(at(kind, object.x, object.y))
    });
    listed.collect()
}
