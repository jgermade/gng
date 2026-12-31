//! Deterministic game simulation. One call to [`Game::step`] advances exactly one frame
//! (nominally 60 per second). No I/O, clocks or floating point: the same inputs always
//! produce the same game.
//!
//! Units: positions and speeds are fixed point with 8 fractional bits ([`px`]). World Y
//! grows upwards, as in the original maps.

mod actors;
pub mod advice;
mod boss;
mod camera;
mod demo;
mod ending;
mod game;
mod input;
mod intro;
mod magic;
mod map;
mod over;
mod parade;
mod physics;
mod player;
mod pots;
mod rank;
mod save;
mod stage;
mod stage1;
mod stage2;
mod stage3;
mod stage4;
mod stage5;
pub mod stage6;
mod story;
mod tentacle;
mod view;
mod weapons;

pub use demo::blinks;
pub use ending::{View as EndingView, CAMERA as ENDING_CAMERA, COUPLE_CAMERA, FACE_CAMERA};
pub use game::{Event, Game, Hud, Phase, EXTRA_LIVES};
pub use input::Input;
pub use intro::{Background, View as IntroView, CAMERA as INTRO_CAMERA, DEMON_CAMERA, LIGHT};
pub use magic::Charge;
pub use map::View as MapView;
pub use over::{Ranking, Row, View as OverView};
pub use parade::{View as ParadeView, GARDEN as GARDEN_CAMERA};
pub use player::{Armor, Player, Weapon};
pub use story::{Place as StoryPlace, View as StoryView, CASTLE_CAMERA, WOODS_CAMERA};
pub use view::WIDEST;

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
    /// The same, upside down.
    Upside(u32, u16),
    /// Address of a figure of the opening scene.
    Figure(u32),
    /// The same, when the places of its tiles are relative to its center.
    Centered(u32),
    /// Address of a figure of the ending, whose tiles have different colors.
    Painted(u32),
}

/// One, in the results of [`sine`].
pub(crate) const UNIT: i32 = 0x1000;

/// Sine of an angle in half degrees, close enough for drawing curves.
pub(crate) fn sine(half_degrees: i32) -> i32 {
    let angle = half_degrees.rem_euclid(720);
    let bump = angle % 360 * (360 - angle % 360);
    let value = 4 * UNIT * bump / (162_000 - bump);
    if angle < 360 {
        value
    } else {
        -value
    }
}

/// Division to the nearest integer.
pub(crate) fn div_round(a: i32, b: i32) -> i32 {
    (a + b / 2).div_euclid(b)
}

/// Small xorshift generator; its state is part of the game state.
#[derive(Debug, Clone)]
pub(crate) struct Rng(u32);

impl Rng {
    pub fn state(&self) -> u32 {
        self.0
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_is_close_to_the_real_one() {
        for half in -800..800 {
            let real = (f64::from(half) / 2.0).to_radians().sin();
            let error = f64::from(sine(half)) / f64::from(UNIT) - real;
            assert!(error.abs() < 0.003, "{half}: {error}");
        }
        assert_eq!(
            (div_round(7, 2), div_round(-7, 2), div_round(-5, 4)),
            (4, -3, -1)
        );
    }
}
