//! The first stage: its places, measured from the original game, and its objects.

use crate::{
    actors::Kind,
    physics::Terrain,
    stage::{at, bait, objects, Ending, Placement, Stage},
};
use gng_rom::{Level, Rom};

pub const STAGE: Stage = Stage {
    placements: &[],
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

/// Besides the placed ones, reapers rise around Arthur while he is in this range.
pub const REAPERS: std::ops::Range<i32> = 0..2350;
/// Whirling ninjas fly in from the right while Arthur is in this range.
pub const NINJAS: std::ops::Range<i32> = 3000..3560;

/// The camera stays at the bottom until Arthur gets here.
pub const HILLS: i32 = 2880;

pub const BOSS_X: i32 = 5234;
pub const BOSS_TRIGGER: i32 = 5080;

/// Its list of objects in the ROM.
const OBJECTS: std::ops::Range<u32> = 0x1_92E8..0x1_95F0;
/// Height of the center of most things over the ground.
const STANDS: i32 = 17;

/// What there is in a place, from the list of the ROM.
pub fn placements(rom: &Rom, level: &Level) -> Vec<Placement> {
    let terrain = Terrain { level, blocks: &[] };
    let listed = objects(rom, OBJECTS).filter_map(|object| {
        let (x, mut y) = (object.x, object.y);
        let mut settle = |stands| y = terrain.surface(x, y, 8, 200).unwrap_or(y) + stands;
        let look = object.look >> 8;
        let kind = match object.kind {
            0x0B03 => {
                settle(STANDS - 1);
                Kind::Grave { look: look as u8 }
            }
            0x0401 => {
                settle(STANDS);
                let wait = match look {
                    0x46 => 100,
                    0x47 => 189,
                    _ => 250,
                };
                Kind::Lurker { stone: false, wait }
            }
            0x0400 => {
                settle(STANDS);
                let wait = match look {
                    0x43 => 137,
                    0x44 => 227,
                    _ => 318,
                };
                Kind::Tomb { wait }
            }
            // This one never came in the original.
            0x0009 if look == 0x0A => return None,
            0x0009 => Kind::Vulture,
            // The only one that is already there when Arthur comes.
            0x0006 if x < HILLS => {
                settle(STANDS + 1);
                Kind::Fire
            }
            0x0006 | 0x0011 => {
                settle(STANDS - 7);
                Kind::Sprout
            }
            0x000C => Kind::Blade {
                large: look == 0x44,
            },
            0x000D => Kind::Plank,
            0x020E => {
                settle(STANDS + 3);
                Kind::Pigman
            }
            0x0B02 => {
                let from = match x {
                    // Two of them rise on a floor under the one where Arthur walks.
                    3772 => y - 60,
                    4196 => y - 150,
                    _ => y + 16,
                };
                bait(&object, &terrain, from)
            }
            _ => return None,
        };
        Some(at(kind, x, y))
    });
    listed.collect()
}

/// Tentacles come out of the ground around Arthur in the hills.
pub const TENTACLES: std::ops::Range<i32> = 3640..4420;
/// The wind that carries the leaves also pushes Arthur to the left, but only while he moves. It
/// grows where the hills end, and stops before the rain. Then it does not come back unless Arthur
/// does the same way again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gale {
    Calm,
    /// For this many frames.
    Blows(u32),
    Ends(u32),
    Over,
}

impl Gale {
    const BEGINS: i32 = 2896;
    const ENDS: i32 = 3504;
    /// Frames of each force.
    const GROWS: usize = 40;
    const FADES: usize = 20;

    /// Another frame, with Arthur at this place.
    pub fn step(self, x: i32) -> Self {
        match self {
            Self::Calm if (Self::BEGINS..Self::ENDS).contains(&x) => Self::Blows(0),
            Self::Calm => self,
            Self::Blows(_) if x >= Self::ENDS => Self::Ends(0),
            Self::Blows(time) => Self::Blows(time + 1),
            Self::Ends(time) if time as usize >= 3 * Self::FADES => Self::Over,
            Self::Ends(time) => Self::Ends(time + 1),
            Self::Over if x < Self::BEGINS => Self::Calm,
            Self::Over => self,
        }
    }

    /// Speed that it adds, in 1/256 of a pixel.
    pub fn force(self) -> i32 {
        const FORCES: [i32; 4] = [96, 128, 144, 176];
        match self {
            Self::Calm | Self::Over => 0,
            Self::Blows(time) => FORCES[(time as usize / Self::GROWS).min(3)],
            Self::Ends(time) => [176, 144, 128, 0][(time as usize / Self::FADES).min(3)],
        }
    }
}

/// Where the wind carries leaves, and where it rains.
pub const LEAVES: std::ops::Range<i32> = 2760..3566;
pub const RAIN: std::ops::Range<i32> = 3290..3960;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wind_grows_and_stops_for_good() {
        let mut gale = Gale::Calm;
        let mut forces = Vec::new();
        for x in (2890..3700).chain((2900..3500).rev()) {
            gale = gale.step(x);
            if forces.last() != Some(&gale.force()) {
                forces.push(gale.force());
            }
        }
        assert_eq!(forces, [0, 96, 128, 144, 176, 144, 128, 0]);
        assert_eq!(gale.step(2895).step(2896), Gale::Blows(0));
    }
}
