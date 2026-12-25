//! The map of the whole world, shown between stages and after losing a life. It slides to the
//! end while a tiny Arthur walks in the place where he is.

use gng_rom::Rom;

/// The map is a part of the last level, which starts at this height.
pub const LEVEL: usize = 10;
const BOTTOM: i32 = 1024;
/// Frames in black before the map, frames of map, and frames in black after it.
const BEFORE: u32 = 20;
const SHOWN: u32 = 235;
const AFTER: u32 = 20;
/// How far it slides, at three pixels every two frames.
const SLIDE: u32 = 304;
/// Center of the tiny Arthur on the map: two points for each level, the beginning and the
/// first checkpoint, as pairs of 16-bit numbers. Zero if he is not shown.
const PLACES: u32 = 0x6_5B36;
/// The tiles of his steps.
const STEPS: [u16; 4] = [765, 766, 767, 766];

/// Something to draw while the map is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    /// Bottom left corner of the screen, in pixels of the level that holds the map.
    pub camera: (i32, i32),
    /// Tile and center of the tiny Arthur, in pixels of that level.
    pub arthur: Option<(u16, i32, i32)>,
    /// Whether the text that blinks is visible.
    pub text: bool,
}

/// What the map shows after some frames, or nothing while the screen is black.
pub fn view(rom: &Rom, time: u32, level: usize, checkpoint: usize) -> Option<View> {
    let time = time.checked_sub(BEFORE).filter(|t| *t < SHOWN)?;
    let place = PLACES + (level * 2 + checkpoint) as u32 * 4;
    let at = (i32::from(rom.u16(place)), i32::from(rom.u16(place + 2)));
    let step = STEPS[(time.saturating_sub(1) / 8 % 4) as usize];
    Some(View {
        camera: ((time.saturating_sub(2) * 3 / 2).min(SLIDE) as i32, BOTTOM),
        arthur: (at != (0, 0) && time >= 2).then_some((step, at.0, at.1 + BOTTOM)),
        text: ((time + 1) / 16).is_multiple_of(2),
    })
}

/// True on the frame when its song begins.
pub fn begins(time: u32) -> bool {
    time == BEFORE
}

/// True on its last frame.
pub fn ends(time: u32) -> bool {
    time + 1 == BEFORE + SHOWN
}

pub fn is_over(time: u32) -> bool {
    time >= BEFORE + SHOWN + AFTER
}

/// Time to jump to when a button is pressed: the black screen after the map.
pub fn skip(time: u32) -> u32 {
    if time >= BEFORE {
        time.max(BEFORE + SHOWN)
    } else {
        time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_cuts_the_map_but_not_the_black_screens() {
        assert_eq!(skip(BEFORE - 1), BEFORE - 1);
        assert_eq!(skip(BEFORE), BEFORE + SHOWN);
        assert!(!is_over(skip(100)));
        let last = BEFORE + SHOWN + AFTER - 1;
        assert_eq!(skip(last), last);
        assert!(!is_over(last) && is_over(last + 1));
    }
}
