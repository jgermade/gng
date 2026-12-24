//! Object placement of the first stage, measured from the original game.

use crate::actors::Kind;

pub struct Placement {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
}

const fn at(kind: Kind, x: i32, y: i32) -> Placement {
    Placement { kind, x, y }
}

pub const START: (i32, i32) = (192, 75);
/// Where Arthur restarts, by furthest point reached.
pub const CHECKPOINTS: [(i32, i32); 3] = [START, (2920, 90), (4850, 90)];
/// Seconds on the clock when starting from each checkpoint. Reaching one also refills it.
pub const TIME_LIMITS: [u32; 3] = [150, 180, 180];

/// Reapers rise from the ground while Arthur is in this range.
pub const REAPERS: std::ops::Range<i32> = 0..2350;
/// Whirling ninjas fly in from the right while Arthur is in this range.
pub const NINJAS: std::ops::Range<i32> = 3000..3560;

pub const BOSS_X: i32 = 5234;
pub const BOSS_TRIGGER: i32 = 5080;

#[rustfmt::skip]
pub const PLACEMENTS: [Placement; 44] = [
    at(Kind::Grave, 360, 61), at(Kind::Grave, 584, 58),
    at(Kind::Grave, 1160, 69), at(Kind::Grave, 1640, 67),
    at(Kind::Vulture, 912, 160), at(Kind::Vulture, 1136, 176), at(Kind::Vulture, 1296, 160),
    at(Kind::Vulture, 2256, 176), at(Kind::Vulture, 2272, 220), at(Kind::Vulture, 2304, 160),
    at(Kind::Vulture, 2328, 220), at(Kind::Vulture, 2344, 172), at(Kind::Vulture, 2416, 156),
    at(Kind::Vulture, 2428, 202), at(Kind::Vulture, 2464, 144),
    at(Kind::Fire, 1675, 185), at(Kind::Fire, 3811, 223), at(Kind::Fire, 3870, 129),
    at(Kind::Fire, 3963, 210), at(Kind::Fire, 4208, 166), at(Kind::Fire, 4317, 254),
    at(Kind::Fire, 4440, 250),
    at(Kind::Blade { large: false }, 1867, 199), at(Kind::Blade { large: false }, 1899, 99),
    at(Kind::Blade { large: false }, 2075, 215), at(Kind::Blade { large: false }, 2091, 86),
    at(Kind::Blade { large: false }, 2252, 88), at(Kind::Blade { large: false }, 2508, 86),
    at(Kind::Blade { large: true }, 2668, 168),
    at(Kind::Plank, 2744, 44), at(Kind::Plank, 2760, 44), at(Kind::Plank, 2776, 44),
    at(Kind::Plank, 2792, 44), at(Kind::Plank, 2808, 44), at(Kind::Plank, 2824, 44),
    at(Kind::Plank, 2840, 44), at(Kind::Plank, 2856, 44), at(Kind::Plank, 2872, 44),
    at(Kind::Chest, 790, 95), at(Kind::Chest, 1488, 94), at(Kind::Chest, 3596, 66),
    at(Kind::Chest, 4452, 165),
    at(Kind::Pigman, 4368, 359), at(Kind::Pigman, 4600, 480),
];
