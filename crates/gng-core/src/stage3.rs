//! Object placement and terrain rules of the third stage, measured from the original game: a
//! tower whose floor rises, a cave, and a bridge of tongues between statues.

use crate::{
    actors::{third::Lick, Kind},
    physics::Block,
    px,
    stage::{at, Ending, Placement, Stage},
};
use gng_rom::Rom;

/// Its number in the ROM: number 2 is part of another stage.
pub const LEVEL: usize = 3;

pub const STAGE: Stage = Stage {
    placements: &PLACEMENTS,
    checkpoints: &[(192, 87), (2112, 1628)],
    time_limits: &[180, 180],
    ending: Ending {
        key_from: None,
        key_to: (4437, 1662),
        key_rest: 1662,
        stands: 23,
    },
};

/// The floor of the tower and the cave. It never stops rising, and the camera with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floor {
    /// Center of its tiles, in 1/256 of a pixel.
    y: i32,
}

/// It ends at the cliff where the tongues begin.
pub const FLOOR_END: i32 = 1920;
const FLOOR_START: i32 = 48;
const FLOOR_STOP: i32 = 1584;
const FLOOR_SPEED: i32 = 89;
/// After this height it goes faster.
const FLOOR_FAST: (i32, i32) = (1463, 102);
const FLOOR_TILE: i32 = 48;
/// Its surface is this far over the center of the tiles, and the camera this far below.
const FLOOR_SURFACE: i32 = 15;
const FLOOR_CAMERA: i32 = 48;
/// Arthur's center is crushed when there is something solid this far over it.
pub const HEAD: i32 = 10;
pub const CRUSH: i32 = 12;

impl Floor {
    /// The floor when Arthur starts from a checkpoint.
    pub fn new(checkpoint: usize) -> Self {
        let y = if checkpoint == 0 {
            FLOOR_START
        } else {
            FLOOR_STOP
        };
        Self { y: px(y) }
    }

    /// The floor when Arthur is at a place, for tests.
    pub fn under(x: i32, y: i32) -> Self {
        if x > FLOOR_END {
            return Self::new(1);
        }
        let surface = y - 26;
        Self {
            y: px((surface - FLOOR_SURFACE).clamp(FLOOR_START, FLOOR_STOP)),
        }
    }

    pub fn step(&mut self) {
        let speed = if self.y < px(FLOOR_FAST.0) {
            FLOOR_SPEED
        } else {
            FLOOR_FAST.1
        };
        self.y = (self.y + speed).min(px(FLOOR_STOP));
    }

    pub fn surface(&self) -> i32 {
        (self.y >> 8) + FLOOR_SURFACE
    }

    pub fn camera(&self) -> i32 {
        (self.y >> 8) - FLOOR_CAMERA
    }

    pub fn block(&self) -> Block {
        Block {
            right: FLOOR_END,
            bottom: self.surface() - 32,
            top: self.surface(),
            ..Block::default()
        }
    }

    /// Centers and frames of the tiles on a screen that starts at `left`.
    pub fn tiles(&self, left: i32, width: i32) -> impl Iterator<Item = (i32, i32, u16)> + '_ {
        let first = left / FLOOR_TILE;
        (first..=first + width / FLOOR_TILE + 1)
            .map(|i| (i * FLOOR_TILE + FLOOR_TILE / 2, i))
            .filter(|(x, _)| x + FLOOR_TILE / 2 <= FLOOR_END)
            .map(|(x, i)| (x, self.y >> 8, (i % 2) as u16))
    }
}

/// Groups of objects in the ROM: a count and then entries of five numbers.
const OBJECTS: std::ops::Range<u32> = 0x1_994E..0x1_9EFA;
/// Types of the invisible boxes that make the terrain, and address of their sizes.
const WALLS: [(u16, u32); 2] = [(0x1505, 0x3_4DB2), (0x1512, 0x3_5C58)];

/// Solid boxes of the tower and the cave, which are not in the shapes of the map.
pub fn walls(rom: &Rom) -> Vec<Block> {
    let mut walls = Vec::new();
    let mut group = OBJECTS.start;
    while group < OBJECTS.end {
        let entries = group + 4;
        let count = u32::from(rom.u16(group + 2)) + 1;
        for entry in (0..count).map(|i| entries + 10 * i) {
            let word = |i: u32| rom.u16(entry + 2 * i);
            let Some((_, sizes)) = WALLS.iter().find(|w| w.0 == word(4)) else {
                continue;
            };
            let size = |i: u32| i32::from(rom.u16(sizes + 8 * u32::from(word(3) >> 8) + 2 * i));
            let (x, y) = (i32::from(word(1)), i32::from(word(2)));
            walls.push(Block {
                left: x - size(0),
                right: x + size(0),
                bottom: y - size(2),
                top: y + size(2),
                ..Block::default()
            });
        }
        group = entries + 10 * count;
    }
    walls
}

/// Below this height Arthur has fallen off the tongues.
pub const fn drown_height(x: i32) -> i32 {
    if x < FLOOR_END {
        22
    } else {
        1572
    }
}

/// Where a tongue throws Arthur into a mouth: center, and how far it reaches.
const MOUTHS: [(i32, i32, i32, i32); 4] = [
    (2344, 1600, 24, 32),
    (2656, 1712, 20, 24),
    (3136, 1744, 20, 24),
    (3744, 1744, 20, 24),
];

/// Whether a mouth swallows Arthur, whose center is given.
pub fn swallows(x: i32, y: i32) -> bool {
    MOUTHS
        .iter()
        .any(|m| (x - m.0).abs() <= m.2 && (y - m.1).abs() <= m.3)
}

/// Where most gremlins come from.
pub const NESTS: [i32; 6] = [32, 168, 224, 256, 256, 266];
/// Gremlins fly while Arthur is in this part of the tower.
pub const GREMLINS: std::ops::Range<i32> = 0..620;
/// Insects cross the bridge of tongues.
pub const INSECTS: std::ops::Range<i32> = 2112..3800;
/// Where Arthur wakes the boss up, and where the boss can move.
pub const BOSS_TRIGGER: i32 = 4210;
pub const ARENA: (std::ops::RangeInclusive<i32>, std::ops::RangeInclusive<i32>) =
    (3900..=4576, 1571..=1756);

const fn knight(post: u8) -> Kind {
    Kind::Knight { post }
}
const fn clam(far: bool) -> Kind {
    Kind::Clam { far }
}
const fn jaws(look: u8) -> Kind {
    Kind::Jaws { look }
}
const fn tongue(lick: Lick) -> Kind {
    Kind::Tongue { lick }
}

#[rustfmt::skip]
const PLACEMENTS: [Placement; 58] = [
    at(knight(0), 80, 240), at(knight(1), 312, 416), at(knight(2), 128, 549),
    at(knight(3), 320, 576), at(knight(4), 192, 672), at(knight(5), 408, 816),
    at(knight(6), 248, 852), at(knight(7), 432, 952), at(knight(8), 200, 968),
    at(knight(9), 400, 1136),
    at(Kind::Chest, 304, 368), at(Kind::Chest, 176, 624), at(Kind::Chest, 400, 624),
    at(Kind::Chest, 224, 912), at(Kind::Chest, 600, 1200), at(Kind::Chest, 2090, 1650),
    at(Kind::Chest, 2592, 1640), at(Kind::Chest, 2788, 1624), at(Kind::Chest, 3432, 1608),
    at(Kind::Slab, 320, 992), at(Kind::Slab, 400, 1008), at(Kind::Slab, 1552, 1504),
    at(Kind::Stump, 1200, 1328), at(Kind::Stump, 1200, 1360), at(Kind::Stump, 1200, 1392),
    at(clam(false), 704, 1168), at(clam(false), 752, 1232), at(clam(false), 784, 1200),
    at(clam(false), 944, 1264), at(clam(false), 1024, 1248), at(clam(false), 1056, 1280),
    at(clam(false), 1104, 1264), at(clam(false), 960, 1312), at(clam(false), 1080, 1312),
    at(clam(false), 1008, 1360), at(clam(false), 1072, 1376), at(clam(false), 1120, 1392),
    at(clam(true), 1552, 1440), at(clam(true), 1472, 1456), at(clam(true), 1664, 1472),
    at(clam(true), 1552, 1528), at(clam(true), 1592, 1520), at(clam(true), 1728, 1528),
    at(clam(true), 1808, 1536),
    at(jaws(0), 2152, 1656), at(jaws(1), 2664, 1720), at(jaws(2), 3128, 1736),
    at(jaws(3), 3736, 1736),
    at(tongue(Lick::Slide), 2112, 1600), at(tongue(Lick::Worm), 2152, 1640),
    at(tongue(Lick::Short), 2680, 1704), at(tongue(Lick::Still), 2973, 1689),
    at(tongue(Lick::Long), 3700, 1712), at(tongue(Lick::Last), 3666, 1613),
    at(Kind::BlueFlame, 2336, 1672), at(Kind::BlueFlame, 2952, 1688),
    at(Kind::Bones { left: false }, 2368, 1596), at(Kind::Bones { left: true }, 3576, 1596),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_rises_until_the_cliff() {
        let mut floor = Floor::new(0);
        assert_eq!(floor.camera(), 0);
        let mut last = floor.surface();
        for _ in 0..5000 {
            floor.step();
            // Never more than what Arthur can climb in one frame.
            assert!((0..=1).contains(&(floor.surface() - last)));
            last = floor.surface();
        }
        assert_eq!(floor, Floor::new(1));
        assert_eq!(floor.camera(), 1536);
    }

    #[test]
    fn its_tiles_cover_the_screen_and_end_at_the_cliff() {
        let floor = Floor::new(0);
        let covers = |left: i32, x: i32| floor.tiles(left, 384).any(|t| (t.0 - x).abs() <= 24);
        for left in 0..1500 {
            assert!(covers(left, left) && covers(left, left + 384));
        }
        assert!(covers(1700, 1880) && !covers(1700, 1950));
    }

    #[test]
    fn mouths_only_swallow_what_is_close() {
        assert!(swallows(2340, 1627));
        assert!(!swallows(2340, 1682) && !swallows(2112, 1627));
    }
}
