//! The guardians at the end of each stage.

mod cloud;
mod lion;
mod shielder;

use crate::{actors::World, Sprite};
use cloud::Cloud;
use gng_rom::sprite::Bounds;
use lion::Lion;
use shielder::Shielder;

#[derive(Debug, Clone)]
pub enum Boss {
    Shielder(Shielder),
    Lion(Lion),
    Cloud(Cloud),
}

impl Boss {
    /// The one that guards a level, if it is implemented.
    pub fn of_level(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Shielder(Shielder::new())),
            1 => Some(Self::Lion(Lion::new())),
            3 => Some(Self::Cloud(Cloud::new())),
            _ => None,
        }
    }

    pub fn step(&mut self, w: &mut World) {
        match self {
            Self::Shielder(b) => b.step(w),
            Self::Lion(b) => b.step(w),
            Self::Cloud(b) => b.step(w),
        }
    }

    /// True when its death is over.
    pub fn defeated(&self) -> bool {
        match self {
            Self::Shielder(b) => b.defeated(),
            Self::Lion(b) => b.defeated(),
            Self::Cloud(b) => b.defeated(),
        }
    }

    pub fn position(&self) -> (i32, i32) {
        match self {
            Self::Shielder(b) => b.position(),
            Self::Lion(b) => b.position(),
            Self::Cloud(b) => b.position(),
        }
    }

    /// Checks a weapon against the boss: `None` if it misses, else whether it did damage.
    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        match self {
            Self::Shielder(b) => b.struck(at, shot, power),
            Self::Lion(b) => b.struck(at, shot, power),
            Self::Cloud(b) => b.struck(at, shot, power),
        }
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        match self {
            Self::Shielder(b) => b.harms(at, hurt),
            Self::Lion(b) => b.harms(at, hurt),
            Self::Cloud(b) => b.harms(at, hurt),
        }
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        match self {
            Self::Shielder(b) => b.sprites(out),
            Self::Lion(b) => b.sprites(out),
            Self::Cloud(b) => b.sprites(out),
        }
    }
}
