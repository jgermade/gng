//! What the implemented stages have in common.

use crate::{actors::Kind, stage1, stage2, stage3};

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
pub const ORDER: [usize; 3] = [0, 1, 3];

/// The stage of a level, if it is implemented.
pub fn of_level(index: usize) -> Option<&'static Stage> {
    match index {
        0 => Some(&stage1::STAGE),
        1 => Some(&stage2::STAGE),
        3 => Some(&stage3::STAGE),
        _ => None,
    }
}
