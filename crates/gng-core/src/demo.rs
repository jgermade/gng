//! What the machine shows while nobody plays: the title with the ranking, and four games that play
//! themselves with the buttons that somebody pressed for the original, one after each story.

use crate::{parade, Input};
use gng_rom::Rom;

/// When the bonuses of the title give their place to the ranking, when the title goes away, and
/// when a game begins after it.
pub const RANKING: u32 = 794;
pub const TITLE_ENDS: u32 = 975;
pub(crate) const BEGINS: u32 = 994;
/// The title repeats this many frames for who chooses a stage, since the light of its letters has
/// started to change.
pub(crate) const CYCLE: std::ops::Range<u32> = 385..481;

/// Black frames before a game, and when it goes black and ends.
pub(crate) const BLACK: u32 = 21;
pub(crate) const STOPS: u32 = 1286;
pub(crate) const ENDS: u32 = 1306;
/// Frames that the text over the game is seen, and that it is not.
const BLINK: u32 = 8;
const BLINKS: u32 = 86;

/// Addresses of the lists of buttons.
const BUTTONS: u32 = 0x82C2;
const GAMES: [Demo; 4] = [
    Demo::new(0, 0, 192, 87, 490),
    Demo::new(0, 1, 2944, 91, 1103),
    Demo::new(1, 0, 192, 91, 102_338),
    Demo::new(3, 0, 192, 87, 384),
];
pub const COUNT: usize = GAMES.len();

#[derive(Debug, Clone, Copy)]
pub(crate) struct Demo {
    pub level: usize,
    pub checkpoint: usize,
    /// Where Arthur begins.
    pub x: i32,
    /// When the buttons begin. Nothing else moves before.
    pub acts: u32,
    /// A chance chosen by a search, so that Arthur goes where he does in the original.
    pub seed: u32,
}

impl Demo {
    const fn new(level: usize, checkpoint: usize, x: i32, acts: u32, seed: u32) -> Self {
        Self {
            level,
            checkpoint,
            x,
            acts,
            seed,
        }
    }
}

pub(crate) fn game(which: usize) -> Demo {
    GAMES[which % COUNT]
}

/// Buttons held in a frame of a game.
pub(crate) fn buttons(rom: &Rom, which: usize, time: u32) -> Input {
    let Some(time) = time.checked_sub(game(which).acts) else {
        return Input::default();
    };
    let list = BUTTONS + 4 * (which % COUNT) as u32;
    let list = u32::from(rom.u16(list)) << 16 | u32::from(rom.u16(list + 2));
    parade::held(rom, list, time, ENDS)
}

/// Whether the game is seen.
pub(crate) fn is_seen(time: u32) -> bool {
    (BLACK + 1..STOPS).contains(&time)
}

/// Whether the text over the game is seen.
pub fn blinks(time: u32) -> bool {
    time > BLINKS && time / BLINK % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_appears_when_the_buttons_begin() {
        let seen: Vec<_> = (0..130).filter(|t| blinks(*t)).collect();
        assert_eq!(seen[0], 88);
        assert_eq!(seen[7..10], [95, 104, 105]);
    }
}
