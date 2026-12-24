//! What the implemented stages have in common.

use crate::{actors::Kind, stage1, stage2};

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
}

/// The stage of a level, if it is implemented.
pub fn of_level(index: usize) -> Option<&'static Stage> {
    match index {
        0 => Some(&stage1::STAGE),
        1 => Some(&stage2::STAGE),
        _ => None,
    }
}
