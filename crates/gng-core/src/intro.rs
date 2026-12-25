//! The scene before the first stage: a thunderbolt throws Arthur off his horse, another one
//! kills the princess, and a demon appears in the dark. Everything depends on the frame only.

use crate::{Image, Sprite};

/// Bottom left corner of the garden in the level that holds it, the same one of the map.
pub const CAMERA: (i32, i32) = (0, 512);
/// The same for the demon, which is a picture in the layer of the text.
pub const DEMON_CAMERA: (i32, i32) = (384, 512);
/// First frame that is not black, first frame in black after the scene, and its end.
const BEGINS: u32 = 16;
const ENDS: u32 = 618;
const STAGE: u32 = 638;
/// When the garden starts to go dark, when it goes away, and when the light returns.
const DARKENS: u32 = 352;
const GARDEN_ENDS: u32 = 427;
const DEMON: u32 = 429;
/// Frames between two degrees of light.
const DEGREE: u32 = 5;
/// The most light there is.
pub const LIGHT: u32 = 15;

/// When each thunderbolt starts, and when Arthur and the princess hear it.
const BOLTS: [u32; 2] = [153, 213];
/// The princess walks until this frame, and jumps with fright.
const FRIGHT: u32 = 160;
const PRINCESS_FALLS: u32 = 246;
/// Arthur gets into the scene on his horse. Then they fly away from each other.
const RIDE: u32 = 153;
const THROWN: u32 = 221;
const ARTHUR_LANDS: u32 = 261;
const HORSE_GONE: u32 = 266;
/// He raises his head.
const LOOKS: u32 = 562;
const GRAVITY: i32 = 0x30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    Garden,
    /// Nothing, for an instant.
    Night,
    Demon,
}

/// What the scene shows on a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub background: Background,
    /// Light on the background, up to [`LIGHT`].
    pub light: u32,
    /// From front to back.
    pub sprites: Vec<Sprite>,
}

/// Height in 1/256 pixels, `time` frames after a jump. He stops for an instant at the top.
fn height(mut speed: i32, gravity: i32, time: u32) -> i32 {
    let (mut y, mut falling) = (0, false);
    for _ in 0..time {
        y += if falling { -speed } else { speed };
        speed += if falling { gravity } else { -gravity };
        if speed < 0 {
            (speed, falling) = (0, true);
        }
    }
    y
}

/// Record shown after some frames, from a list with their durations. The last one stays.
fn record(records: &[(u32, u32)], mut time: u32) -> u32 {
    for (at, duration) in records {
        if time < *duration {
            return *at;
        }
        time -= duration;
    }
    records[records.len() - 1].0
}

fn bolts(time: u32, add: &mut impl FnMut(i32, i32, u32)) {
    match time {
        153..=161 => add(368, 128, 0x6_548A),
        162..=167 => add(272, 80, 0x6_548A),
        213..=221 => add(496, 288, 0x6_545E),
        222..=227 => add(368, 224, 0x6_545E),
        228..=233 => add(240, 160, 0x6_545E),
        234..=239 => add(112, 96, 0x6_545E),
        _ => {}
    }
}

/// The spark where a thunderbolt hits.
fn spark(time: u32, add: &mut impl FnMut(i32, i32, u32)) {
    for (start, x, y) in [(161, 257, 64), (221, 78, 80)] {
        if (1..13).contains(&time.wrapping_sub(start)) {
            let frames = [(0x6_57F2, 4), (0x6_57FC, 4), (0x6_5806, 5)];
            add(x, y, record(&frames, time - start));
        }
    }
}

/// The steps of the horse repeat after this many frames, and with them all that goes on it.
const TROT: u32 = 66;

/// The first frame of something that comes from the left at two pixels per frame, if `more` pixels
/// are seen there.
fn comes(first: u32, more: i32) -> u32 {
    first - (more as u32).div_ceil(2).min(TROT)
}

fn arthur(time: u32, more: i32, add: &mut impl FnMut(i32, i32, u32)) {
    /// Up and down with the steps of the horse, whose frames last this long.
    const SADDLE: [i32; 9] = [0, 1, 2, 0, -1, -2, 0, 1, 2];
    const STEPS: [u32; 8] = [161, 170, 179, 185, 194, 203, 212, 218];
    let ridden = 2 * (time as i32 - RIDE as i32);
    let trot = if time < RIDE { time + TROT } else { time };
    if (comes(157, more)..THROWN).contains(&time) {
        let step = STEPS.iter().filter(|s| trot >= **s).count();
        add(-40 + ridden, 80 + SADDLE[step], 0x6_59E0);
    } else if (THROWN..ARTHUR_LANDS).contains(&time) {
        let flight = time - THROWN;
        let turns = [
            (0x6_59FE, 10),
            (0x6_5A08, 10),
            (0x6_5A12, 10),
            (0x6_5A1C, 10),
        ];
        let y = 82 + (height(0x300, GRAVITY, flight) >> 8);
        add(94 + 2 * flight as i32, y, record(&turns, flight));
    } else if time >= ARTHUR_LANDS {
        let lying = [(0x6_5A08, 1), (0x6_5A2A, LOOKS - ARTHUR_LANDS - 1)];
        let at = if time < LOOKS {
            record(&lying, time - ARTHUR_LANDS)
        } else {
            0x6_5A34
        };
        add(174, 64, at);
    }
    // His hand, drawn apart.
    if (comes(154, more)..THROWN).contains(&time) {
        let at = if matches!(trot, 161..=178 | 212..) {
            0x6_5AD0
        } else {
            0x6_5ADE
        };
        add(-16 + ridden, 88, at);
    }
}

fn horse(time: u32, more: i32, add: &mut impl FnMut(i32, i32, u32)) {
    const START: u32 = 152;
    const HIT: u32 = 220;
    const LANDS: u32 = 264;
    if (comes(164, more)..HIT).contains(&time) {
        let gallop = [(0x6_4FC8, 9), (0x6_5008, 9), (0x6_5048, 9), (0x6_5088, 6)];
        let ridden = time as i32 - START as i32;
        let step = ridden.rem_euclid(33) as u32;
        add(-56 + 2 * ridden, 80, record(&gallop, step));
    } else if (HIT..HORSE_GONE).contains(&time) {
        // It turns to dust in the air.
        let dust = [(0x6_50CC, 6), (0x6_50F8, 6), (0x6_5124, 6), (0x6_5150, 6)];
        let flight = time - HIT;
        let y = if time < LANDS {
            80 + (height(0x400, GRAVITY, flight) >> 8)
        } else {
            80
        };
        let x = 78 - 2 * flight.min(LANDS - HIT) as i32;
        add(x, y, record(&dust, flight));
    }
}

fn princess(time: u32, add: &mut impl FnMut(i32, i32, u32)) {
    if time < FRIGHT {
        let steps = [
            (0x6_52CE, 10),
            (0x6_52D8, 10),
            (0x6_52E2, 10),
            (0x6_52EC, 10),
        ];
        let walked = time - BEGINS;
        add(400 - walked as i32, 64, record(&steps, walked % 40));
        return;
    }
    let flight = (time - FRIGHT).min(PRINCESS_FALLS - FRIGHT);
    let x = (2 * 257 - flight.min(85) as i32) >> 1;
    let y = 64 + (height(0x80, 3, flight) >> 8);
    let at = if time < PRINCESS_FALLS {
        record(&[(0x6_5316, 6), (0x6_5320, 6)], flight % 12)
    } else {
        let falls = [
            (0x6_536E, 20),
            (0x6_5382, 20),
            (0x6_538C, 20),
            (0x6_539C, 1),
        ];
        record(&falls, time - PRINCESS_FALLS)
    };
    add(x, y, at);
}

/// Bones and armors on the ground.
const GROUND: [(i32, i32, u32); 8] = [
    (376, 36, 0x6_587E),
    (336, 40, 0x6_587E),
    (304, 32, 0x6_5860),
    (256, 48, 0x6_586A),
    (224, 40, 0x6_587E),
    (144, 35, 0x6_5856),
    (96, 40, 0x6_5874),
    (48, 48, 0x6_5860),
];

/// What the scene shows, or nothing while the screen is black. `more` pixels are seen at each side
/// of the original screen: who comes from there comes before.
pub fn view(time: u32, more: i32) -> Option<View> {
    if !(BEGINS..ENDS).contains(&time) {
        return None;
    }
    let mut sprites = Vec::new();
    // Things are drawn a frame after they move.
    let moved = time - 1;
    if (BEGINS + 1..ENDS - 2).contains(&moved) {
        let mut add = |x, y, at| {
            sprites.push(Sprite {
                x: x + CAMERA.0,
                y: y + CAMERA.1,
                flip: false,
                image: Image::Figure(at),
            })
        };
        bolts(moved, &mut add);
        arthur(moved, more, &mut add);
        horse(moved, more, &mut add);
        princess(moved, &mut add);
        for (x, y, at) in GROUND {
            add(x, y, at);
        }
        spark(moved, &mut add);
    }
    let degrees = |since: u32| (time.saturating_sub(since) / DEGREE + 1).min(LIGHT);
    Some(View {
        background: match time {
            ..GARDEN_ENDS => Background::Garden,
            GARDEN_ENDS..=DEMON => Background::Night,
            _ => Background::Demon,
        },
        light: match time {
            DEMON.. => degrees(DEMON),
            DARKENS.. => LIGHT - degrees(DARKENS),
            _ => LIGHT,
        },
        sprites,
    })
}

/// True on the frame when its song begins.
pub fn begins(time: u32) -> bool {
    time == BEGINS
}

pub fn thunders(time: u32) -> bool {
    BOLTS.contains(&time)
}

/// True on the last frame with sound.
pub fn ends(time: u32) -> bool {
    time == ENDS - 1
}

pub fn is_over(time: u32) -> bool {
    time >= STAGE
}

/// Time to jump to when a button is pressed: the black screen after the scene.
pub fn skip(time: u32) -> u32 {
    if time >= BEGINS {
        time.max(ENDS)
    } else {
        time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_stops_at_the_top_and_comes_back() {
        // As measured in the original: up to 0x1980 above the start.
        assert_eq!(height(0x300, 0x30, 9), 0x1440);
        assert_eq!(height(0x300, 0x30, 17), height(0x300, 0x30, 18));
        assert!(height(0x300, 0x30, 40) < 0);
    }

    #[test]
    fn the_light_goes_out_and_returns_with_the_demon() {
        let at = |t| view(t, 0).map(|v| (v.background, v.light));
        use Background::{Demon, Garden, Night};
        assert_eq!(at(BEGINS - 1), None);
        assert_eq!(at(BEGINS), Some((Garden, LIGHT)));
        assert_eq!(at(DARKENS), Some((Garden, LIGHT - 1)));
        assert_eq!(at(DEMON - 1), Some((Night, 0)));
        assert_eq!(at(DEMON + 1), Some((Demon, 1)));
        assert_eq!(at(ENDS - 1), Some((Demon, LIGHT)));
        assert_eq!(at(ENDS), None);
        assert!(!is_over(skip(BEGINS)) && is_over(STAGE));
    }
}
