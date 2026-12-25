//! The parade of enemies after the story: thirteen short games that play themselves with the
//! buttons that somebody pressed for the original. Each one stops, gets darker, and the name of who
//! was seen is written under it.

use crate::{Image, Input, Sprite};
use gng_rom::{Letter, Rom};

/// Tables of the original, with an entry for each scene: place where Arthur starts, level and
/// checkpoint; frames of the game; offsets of the names; addresses of the buttons.
const STARTS: u32 = 0xA448;
const LENGTHS: u32 = 0x9D36;
const NAMES: u32 = 0xA082;
const BUTTONS: u32 = 0xA802;

pub const SCENES: u32 = 13;
/// Those where that is so.
const SHIFTED: std::ops::Range<u32> = 5..8;
/// The scene of the princess, who walks alone.
pub const PRINCESS: u32 = 11;

/// Those of the fire bat and of the worm, and when they come.
pub const BAT: u32 = 3;
pub const BAT_COMES: u32 = 235;
pub const WORM: u32 = 8;
pub const WORM_COMES: u32 = 307;
/// The one of the fly, who does not wait for Arthur.
pub const FLY: u32 = 9;

/// What the camera shows of the last level in that scene.
pub const GARDEN: (i32, i32) = (0, 512);

/// Black frames before each scene, and those that it stays still at its beginning.
const BLACK: u32 = 20;
const STILL: u32 = 2;
/// Frames since the game stops: until the screen gets smaller, until the first letter, and from
/// the last letter to the end.
const FRAMED: u32 = 24;
const NAMED: u32 = 55;
const NAME_STAYS: u32 = 127;
/// Frames for each letter and for each degree of light, and how many of these go.
const LETTER: u32 = 6;
const DEGREE: u32 = 3;
const DEGREES: u32 = 7;

/// Chance of each scene, chosen by a search so that who gives the name is where the original has it.
pub const SEEDS: [u32; SCENES as usize] = [42, 30, 1, 13, 115, 1, 273, 1, 33345, 64886, 3, 1, 1];

pub struct Start {
    pub at: (i32, i32),
    pub level: usize,
    pub checkpoint: usize,
}

pub fn start(rom: &Rom, scene: u32) -> Start {
    let word = |i: u32| rom.u16(STARTS + 6 * scene + 2 * i);
    let [level, checkpoint] = word(2).to_be_bytes();
    Start {
        at: (word(0).into(), word(1).into()),
        level: level.into(),
        checkpoint: checkpoint.into(),
    }
}

/// Frames of game of a scene.
fn length(rom: &Rom, scene: u32) -> u32 {
    rom.u16(LENGTHS + 2 * scene).into()
}

fn name(rom: &Rom, scene: u32) -> Vec<Letter> {
    let offset = rom.u16(NAMES + 2 * scene);
    rom.message(NAMES + u32::from(offset))
}

/// Buttons held in a frame of game, from a list of buttons and for how long.
fn buttons(rom: &Rom, scene: u32, time: u32) -> Input {
    let word = |at| u32::from(rom.u16(at));
    let list = word(BUTTONS + 4 * scene) << 16 | word(BUTTONS + 4 * scene + 2);
    held(rom, list, time, length(rom, scene))
}

/// Buttons held in a frame, from the list at an address, which is not longer than a game.
pub(crate) fn held(rom: &Rom, mut entry: u32, mut time: u32, longest: u32) -> Input {
    let word = |at| u32::from(rom.u16(at));
    for _ in 0..=longest {
        let frames = word(entry + 2);
        if time < frames {
            return Input(rom.u16(entry) as u8);
        }
        time -= frames;
        entry += 4;
    }
    Input::default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// Degrees of light that the level has lost.
    pub darkness: u32,
    /// Only the middle of the screen is seen.
    pub framed: bool,
    pub name: Vec<Letter>,
    /// How far the backdrop is from its usual place.
    pub shift: (i32, i32),
}

/// What happens in a frame of a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Black,
    Still,
    Plays(Input),
    /// Frames since it stopped.
    Stops(u32),
    Over,
}

pub fn moment(rom: &Rom, scene: u32, time: u32) -> Moment {
    let Some(time) = time.checked_sub(BLACK) else {
        return Moment::Black;
    };
    let Some(time) = time.checked_sub(STILL) else {
        return Moment::Still;
    };
    let Some(stopped) = time.checked_sub(length(rom, scene)) else {
        return Moment::Plays(buttons(rom, scene, time));
    };
    let letters = name(rom, scene).len() as u32;
    if stopped < NAMED + letters.saturating_sub(1) * LETTER + NAME_STAYS {
        Moment::Stops(stopped)
    } else {
        Moment::Over
    }
}

/// The backdrop of some scenes does not begin at half the camera.
fn shift(rom: &Rom, scene: u32) -> (i32, i32) {
    const CAMERAS: u32 = 0xA776;
    const BACKDROPS: u32 = 0xA7AA;
    if !SHIFTED.contains(&scene) {
        return (0, 0);
    }
    let place = |table| {
        let at = table + 4 * scene;
        (i32::from(rom.u16(at)), i32::from(rom.u16(at + 2)))
    };
    let (camera, back) = (place(CAMERAS), place(BACKDROPS));
    (back.0 - camera.0 / 2, back.1 - camera.1 / 2)
}

/// How a scene is shown, or nothing while the screen is black.
pub fn view(rom: &Rom, scene: u32, time: u32) -> Option<View> {
    let stopped = match moment(rom, scene, time) {
        Moment::Black | Moment::Over => return None,
        Moment::Still | Moment::Plays(_) => None,
        Moment::Stops(time) => Some(time),
    };
    let mut name = name(rom, scene);
    let letters = stopped.and_then(|t| t.checked_sub(NAMED));
    name.truncate(letters.map_or(0, |t| t / LETTER + 1) as usize);
    Some(View {
        darkness: stopped.map_or(0, |t| (t / DEGREE + 1).min(DEGREES)),
        shift: shift(rom, scene),
        framed: stopped.is_some_and(|t| t >= FRAMED),
        name,
    })
}

/// The princess goes by, from the right.
pub fn princess(rom: &Rom, time: u32) -> Sprite {
    const PICTURES: u32 = 0x3_68D0;
    const SPEED: i32 = 358;
    /// Frames of each step.
    const STEP: u32 = 8;
    const FROM: (i32, i32) = (400, 576);
    let time = frozen(rom, PRINCESS, time).saturating_sub(BLACK + STILL + 1);
    Sprite {
        x: ((FROM.0 << 8) - SPEED * time as i32) >> 8,
        y: FROM.1,
        flip: false,
        image: Image::Table(PICTURES, [0, 1, 2, 1][(time / STEP % 4) as usize]),
    }
}

/// The same time, but it does not go on once the scene stops.
pub fn frozen(rom: &Rom, scene: u32, time: u32) -> u32 {
    time.min(BLACK + STILL + length(rom, scene))
}
