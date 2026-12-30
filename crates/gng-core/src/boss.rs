//! The guardians at the end of each stage.

mod cloud;
mod fly;
mod lion;
pub mod lucifer;
mod shell;
mod shielder;

use crate::{actors::World, Sprite};
use cloud::Cloud;
use fly::Fly;
use gng_rom::{sprite::Bounds, Rom};
use lion::Lion;
use lucifer::Lucifer;
use shell::Shell;
use shielder::Shielder;

pub use shell::bridge;

#[derive(Debug, Clone)]
pub enum Boss {
    Shielder(Shielder),
    Lion(Lion),
    Cloud(Cloud),
    Shell(Box<Shell>),
    Fly(Fly),
    Lucifer(Box<Lucifer>),
}

impl Boss {
    /// The one that guards a level, if it is implemented.
    pub fn of_level(rom: &Rom, index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Shielder(Shielder::new())),
            1 => Some(Self::Lion(Lion::new())),
            3 => Some(Self::Cloud(Cloud::new())),
            crate::stage4::LEVEL => Some(Self::Shell(Box::new(Shell::new(rom)))),
            crate::stage5::LEVEL => Some(Self::Fly(Fly::new())),
            crate::stage6::LEVEL => Some(Self::Lucifer(Box::new(Lucifer::new()))),
            _ => None,
        }
    }

    pub fn step(&mut self, w: &mut World) {
        match self {
            Self::Shielder(b) => b.step(w),
            Self::Lion(b) => b.step(w),
            Self::Cloud(b) => b.step(w),
            Self::Shell(b) => b.step(w),
            Self::Fly(b) => b.step(w),
            Self::Lucifer(b) => b.step(w),
        }
    }

    /// True when its death is over.
    pub fn defeated(&self) -> bool {
        match self {
            Self::Shielder(b) => b.defeated(),
            Self::Lion(b) => b.defeated(),
            Self::Cloud(b) => b.defeated(),
            Self::Shell(b) => b.defeated(),
            Self::Fly(b) => b.defeated(),
            Self::Lucifer(b) => b.defeated(),
        }
    }

    pub fn position(&self) -> (i32, i32) {
        match self {
            Self::Shielder(b) => b.position(),
            Self::Lion(b) => b.position(),
            Self::Cloud(b) => b.position(),
            Self::Shell(b) => b.position(),
            Self::Fly(b) => b.position(),
            Self::Lucifer(b) => b.position(),
        }
    }

    /// How much something of this power hurts it.
    pub fn hurt_by(&self, power: u8, cannon: bool) -> u8 {
        match self {
            // Each part that is hit takes one away, and only the cannon hits two at once.
            Self::Fly(_) if cannon => power.min(2),
            Self::Fly(_) => power.min(1),
            _ => power,
        }
    }

    /// Checks a weapon against the boss: `None` if it misses, else whether it did damage.
    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        match self {
            Self::Shielder(b) => b.struck(at, shot, power),
            Self::Lion(b) => b.struck(at, shot, power),
            Self::Cloud(b) => b.struck(at, shot, power),
            Self::Shell(b) => b.struck(at, shot, power),
            Self::Fly(b) => b.struck(at, shot, power),
            Self::Lucifer(b) => b.struck(at, shot, power),
        }
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        match self {
            Self::Shielder(b) => b.harms(at, hurt),
            Self::Lion(b) => b.harms(at, hurt),
            Self::Cloud(b) => b.harms(at, hurt),
            Self::Shell(b) => b.harms(at, hurt),
            Self::Fly(b) => b.harms(at, hurt),
            Self::Lucifer(b) => b.harms(at, hurt),
        }
    }

    /// The shell of the fourth stage, which is also its ground.
    pub fn shell(&self) -> Option<&Shell> {
        match self {
            Self::Shell(shell) => Some(shell),
            _ => None,
        }
    }

    /// The last boss, who breaks the floor.
    pub fn lucifer(&self) -> Option<&Lucifer> {
        match self {
            Self::Lucifer(lucifer) => Some(lucifer),
            _ => None,
        }
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        match self {
            Self::Shielder(b) => b.sprites(out),
            Self::Lion(b) => b.sprites(out),
            Self::Cloud(b) => b.sprites(out),
            Self::Shell(b) => b.sprites(out),
            Self::Fly(b) => b.sprites(out),
            Self::Lucifer(b) => b.sprites(out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fly_does_not_fear_the_sword_more() {
        let fly = Boss::Fly(Fly::new());
        assert_eq!([1, 2].map(|power| fly.hurt_by(power, false)), [1, 1]);
        assert_eq!([1, 2, 3].map(|power| fly.hurt_by(power, true)), [1, 2, 2]);
        assert_eq!(Boss::Lion(Lion::new()).hurt_by(2, false), 2);
    }
}
