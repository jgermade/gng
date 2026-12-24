//! Object placement and terrain rules of the second stage, measured from the original game.

use crate::{
    actors::{second::Look, Kind},
    stage::{at, Ending, Placement, Stage},
};

pub const STAGE: Stage = Stage {
    placements: &PLACEMENTS,
    checkpoints: &[(192, 75), (3984, 331)],
    time_limits: &[180, 150],
    ending: Ending {
        key_from: None,
        key_to: (6363, 323),
        key_rest: 318,
        stands: 23,
    },
};

/// From here on the camera does not go down to the caves.
pub const VILLAGE: i32 = 2720;
/// From here on it does not move up or down.
pub const TOWN: i32 = 4150;
/// How far below Arthur the camera looks.
pub const CAMERA_OFFSET: i32 = 82;

/// Arthur has fallen into a pit or the lava when he is below this height.
pub const fn drown_height(x: i32) -> i32 {
    if x < VILLAGE {
        22
    } else {
        280
    }
}

/// A funnel of quicksand. Its bottom is too wide to jump over it: there are bridges above.
struct Funnel {
    left: i32,
    right: i32,
    /// Where Arthur sinks, and his height there.
    bottom: std::ops::RangeInclusive<i32>,
    height: i32,
    /// How fast each side slides.
    speeds: (i32, i32),
}

const FUNNELS: [Funnel; 2] = [
    Funnel {
        left: 1525,
        right: 2190,
        bottom: 1817..=1895,
        height: 191,
        speeds: (0x80, 0x100),
    },
    Funnel {
        left: 2205,
        right: 2690,
        bottom: 2384..=2456,
        height: 249,
        speeds: (0x100, 0x100),
    },
];

/// The surface of the sand is drawn with this palette, that no bridge uses.
const SAND_PALETTE: usize = 0x17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sand {
    /// It carries Arthur with this speed.
    Slope(i32),
    Bottom,
}

/// The quicksand at a position of Arthur's center. `palette` is the one of the floor.
pub fn sand(x: i32, y: i32, palette: usize) -> Option<Sand> {
    let funnel = FUNNELS.iter().find(|f| (f.left..f.right).contains(&x))?;
    if funnel.bottom.contains(&x) {
        return (y <= funnel.height).then_some(Sand::Bottom);
    }
    let speed = if x < *funnel.bottom.start() {
        funnel.speeds.0
    } else {
        -funnel.speeds.1
    };
    (palette == SAND_PALETTE).then_some(Sand::Slope(speed))
}

/// Rocks and turtles come while Arthur is in this range.
pub const TURTLES: std::ops::Range<i32> = 0..1400;
/// Insects cross the caves.
pub const INSECTS: std::ops::Range<i32> = 1960..2650;
/// Bats of fire come from the town.
pub const BATS: std::ops::Range<i32> = 4260..5600;
/// The fire above the town spills here.
pub const SPILLS: std::ops::Range<i32> = 4800..5650;
/// Where the boss waits, and where Arthur has to be to wake it up.
pub const BOSS: (i32, i32) = (6466, 320);
pub const BOSS_TRIGGER: i32 = 6278;

const fn decor(look: Look, frame: u16) -> Kind {
    Kind::Decor { look, frame }
}
const fn rope(frame: u16) -> Kind {
    decor(Look::Rope, frame)
}
const SMOKE: Kind = decor(Look::Smoke, 0);
const DOWN: Kind = Kind::Trap { look: 2 };
const UP: Kind = Kind::Trap { look: 0 };
const LEVEL: Kind = Kind::Trap { look: 4 };
const fn column(look: u16) -> Kind {
    Kind::Column { look }
}
/// A point that makes a chest rise this far from it.
const fn chest(across: i32, up: i32) -> Kind {
    Kind::Bait {
        shift: (across, up),
        low: true,
    }
}
const FURNACE: Kind = Kind::Furnace { rises: true };

#[rustfmt::skip]
const PLACEMENTS: [Placement; 60] = [
    at(Kind::Pillar, 792, 152),
    at(SMOKE, 424, 232), at(SMOKE, 456, 171), at(SMOKE, 488, 168), at(SMOKE, 2944, 432),
    at(SMOKE, 2984, 392), at(SMOKE, 3000, 432), at(SMOKE, 3064, 384), at(SMOKE, 3096, 440),
    at(SMOKE, 3328, 400), at(SMOKE, 3576, 464), at(SMOKE, 3664, 400), at(SMOKE, 3712, 432),
    at(chest(-100, -73), 684, 208), at(chest(-100, -11), 1092, 164),
    at(chest(-100, -47), 2676, 353), at(chest(-100, 45), 4421, 308),
    at(chest(80, -105), 4748, 432), at(chest(80, 13), 5149, 356),
    at(chest(-100, -49), 5796, 406),
    at(rope(0), 1616, 294), at(rope(1), 1840, 256), at(rope(2), 1872, 304),
    at(rope(6), 1840, 302), at(rope(3), 2032, 328), at(rope(6), 1968, 328),
    at(rope(4), 2352, 320), at(rope(6), 2384, 300), at(rope(6), 2416, 296),
    at(rope(5), 2544, 336), at(rope(7), 2576, 327),
    at(UP, 1648, 294), at(DOWN, 1744, 252), at(DOWN, 1776, 249), at(DOWN, 1872, 298),
    at(UP, 1904, 256), at(DOWN, 2000, 324), at(DOWN, 2064, 316), at(DOWN, 2288, 314),
    at(DOWN, 2320, 310), at(LEVEL, 2448, 296), at(LEVEL, 2544, 324), at(UP, 2608, 332),
    at(Kind::Antlion, 1856, 160), at(Kind::Antlion, 2416, 216),
    at(Kind::Windmill, 2960, 256), at(Kind::Devil { perched: true }, 3568, 456),
    at(column(6), 3776, 240), at(column(0), 4192, 300), at(column(1), 4416, 308),
    at(column(2), 4472, 308), at(column(3), 4520, 308), at(column(4), 4656, 252),
    at(column(5), 4736, 256),
    at(Kind::Plant, 5112, 312), at(Kind::Plant, 5672, 352), at(Kind::Plant, 5784, 400),
    at(FURNACE, 5406, 280), at(FURNACE, 5556, 280), at(FURNACE, 5752, 280),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_carries_to_the_bottom_of_the_funnels() {
        assert_eq!(sand(1700, 222, SAND_PALETTE), Some(Sand::Slope(0x80)));
        assert_eq!(sand(1850, 200, SAND_PALETTE), None);
        assert_eq!(sand(1850, 160, SAND_PALETTE), Some(Sand::Bottom));
        assert_eq!(sand(2000, 243, SAND_PALETTE), Some(Sand::Slope(-0x100)));
        assert_eq!(sand(2150, 281, 0x1B), None);
        assert_eq!(sand(1400, 240, SAND_PALETTE), None);
    }
}
