//! Object placement of the first stage, measured from the original game.

use crate::{
    actors::Kind,
    stage::{at, Ending, Placement, Stage},
};

pub const STAGE: Stage = Stage {
    placements: &PLACEMENTS,
    checkpoints: &CHECKPOINTS,
    time_limits: &TIME_LIMITS,
    ending: Ending {
        key_from: Some((5233, 131)),
        key_to: (5215, 67),
        key_rest: 66,
        stands: 42,
    },
};

pub const START: (i32, i32) = (192, 75);
/// Where Arthur restarts, by furthest point reached.
const CHECKPOINTS: [(i32, i32); 3] = [START, (2920, 90), (4850, 90)];
/// Seconds on the clock when starting from each checkpoint. Reaching one also refills it.
const TIME_LIMITS: [u32; 3] = [150, 180, 180];

const REAPER: Kind = Kind::Reaper { stone: false };
const STONE_REAPER: Kind = Kind::Reaper { stone: true };

/// Besides the placed ones, reapers rise around Arthur while he is in this range.
pub const REAPERS: std::ops::Range<i32> = 0..2350;
/// Whirling ninjas fly in from the right while Arthur is in this range.
pub const NINJAS: std::ops::Range<i32> = 3000..3560;

/// The camera stays at the bottom until Arthur gets here.
pub const HILLS: i32 = 2880;

pub const BOSS_X: i32 = 5234;
pub const BOSS_TRIGGER: i32 = 5080;

#[rustfmt::skip]
const PLACEMENTS: [Placement; 56] = [
    at(Kind::Grave, 360, 61), at(Kind::Grave, 584, 58),
    at(Kind::Grave, 1160, 69), at(Kind::Grave, 1640, 67),
    at(Kind::Vulture, 912, 160), at(Kind::Vulture, 1136, 176), at(Kind::Vulture, 1296, 160),
    at(Kind::Vulture, 2256, 176), at(Kind::Vulture, 2272, 220), at(Kind::Vulture, 2304, 160),
    at(Kind::Vulture, 2328, 220), at(Kind::Vulture, 2344, 172), at(Kind::Vulture, 2416, 156),
    at(Kind::Vulture, 2428, 202), at(Kind::Vulture, 2464, 144),
    at(REAPER, 85, 60), at(REAPER, 562, 58), at(REAPER, 760, 93), at(REAPER, 1024, 52),
    at(REAPER, 1120, 63), at(STONE_REAPER, 944, 158), at(STONE_REAPER, 1488, 154),
    at(STONE_REAPER, 1600, 167), at(Kind::Fire, 3972, 294),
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
    at(Kind::Chest, 790, 95), at(Kind::Chest, 1488, 94), at(Kind::Chest, 2230, 61),
    at(Kind::Chest, 3596, 66), at(Kind::Chest, 3872, 215), at(Kind::Chest, 4296, 343),
    at(Kind::Chest, 4452, 165),
    at(Kind::Pigman, 4368, 359), at(Kind::Pigman, 4600, 480),
];

/// Tentacles come out of the ground around Arthur in the hills.
pub const TENTACLES: std::ops::Range<i32> = 3640..4420;
/// Where the wind carries leaves, and where it rains.
pub const LEAVES: std::ops::Range<i32> = 2760..3566;
pub const RAIN: std::ops::Range<i32> = 3500..3960;
