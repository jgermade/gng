//! Deterministic game simulation. One call to [`Game::step`] advances exactly one frame
//! (nominally 60 per second). No I/O, clocks or floating point: the same inputs always
//! produce the same game.
//!
//! Units: positions and speeds are fixed point with 8 fractional bits ([`px`]). World Y
//! grows upwards, as in the original maps.

mod actors;
mod boss;
mod camera;
mod game;
mod input;
mod physics;
mod player;
mod stage1;
mod tentacle;
mod weapons;

pub use game::{Event, Game, Hud, Phase};
pub use input::Input;
pub use player::{Armor, Player, Weapon};

/// Visible area in pixels.
pub const SCREEN_W: i32 = 384;
pub const SCREEN_H: i32 = 224;

/// Converts whole pixels to fixed point.
pub(crate) const fn px(v: i32) -> i32 {
    v << 8
}

/// Something to draw at a world position (in whole pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sprite {
    pub x: i32,
    pub y: i32,
    pub flip: bool,
    pub image: Image,
}

/// Where the pixels of a [`Sprite`] come from in the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Image {
    /// Address of a single animation record.
    Record(u32),
    /// Composite sprite table and frame number.
    Table(u32, u16),
}

/// Small xorshift generator; its state is part of the game state.
#[derive(Debug, Clone)]
pub(crate) struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }
    /// Uniform-enough value in `0..n`.
    pub fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}
