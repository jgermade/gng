//! What happens when the last boss is dead: a bird brings the princess, her soul comes back, and
//! she runs to Arthur. Then the end of the story is written, and a last picture is shown.
//! Everything depends on the frame only.

use crate::{intro::LIGHT, Image, Sprite};
use gng_rom::{Letter, Rom};

/// Bottom left corner of the scene.
pub const CAMERA: (i32, i32) = (108, 0);
/// Places of the last picture in the level that holds it: Arthur and the princess in its
/// backdrop, and the demon in the layer of the text.
pub const COUPLE_CAMERA: (i32, i32) = (1536, 0);
pub const FACE_CAMERA: (i32, i32) = (384, 464);

/// Frames between two degrees of light.
const DEGREE: u32 = 12;
/// When the light of the scene begins to grow and to go, and when the screen is black.
const DAWN: u32 = 2;
const DUSK: u32 = 6615;
pub const NIGHT: u32 = 6799;
/// The last picture, its letters, and the end of all.
pub const PICTURE: u32 = 6815;
const LETTERS: u32 = PICTURE + 300;
const OVER: u32 = PICTURE + 541;

/// Texts in the ROM: the greeting, with its first and last frames, and the pages of the story.
const GREETING: (u32, u32, u32) = (0x93A6, 856, 945);
const PAGES: [u32; 3] = [0x9621, 0x9765, 0x98CC];
/// Frames for each letter, and from the last one of a page to the next page.
const LETTER: u32 = 6;
const TURN: u32 = 96;

/// Height of who stands on the floor.
const GROUND: i32 = 72;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Scene {
        /// Light on everything, up to [`LIGHT`].
        light: u32,
        /// From front to back.
        sprites: Vec<Sprite>,
        text: Vec<Letter>,
    },
    /// The last picture. Its letters get light after the rest.
    Picture { light: u32, letters: u32 },
}

/// A part of the way of something that flies.
struct Leg {
    start: u32,
    /// 1 if it moves in its first frame too.
    lead: u32,
    /// In 1/256 of a pixel.
    speed: (i32, i32),
    figures: [u32; 3],
}

const fn leg(start: u32, lead: u32, speed: (i32, i32), figures: [u32; 3]) -> Leg {
    Leg {
        start,
        lead,
        speed,
        figures,
    }
}

/// The bird, flying forward, going down, and flying back.
const CARRIES: [u32; 3] = [0x6_7034, 0x6_7070, 0x6_7098];
const LANDS: [u32; 3] = [0x6_6F9C, 0x6_6FD8, 0x6_7000];
const RETURNS: [u32; 3] = [0x6_70CC, 0x6_70F8, 0x6_7110];
/// Where it comes from, in 1/256 of a pixel like all the ways.
const BIRD_FROM: (i32, i32) = (76 << 8, 184 << 8);
const BIRD: [Leg; 16] = [
    leg(2, 0, (501, 99), CARRIES),
    leg(70, 1, (512, 0), CARRIES),
    leg(135, 1, (472, -195), CARRIES),
    leg(154, 1, (361, -361), LANDS),
    leg(168, 1, (195, -472), LANDS),
    leg(180, 1, (0, -512), LANDS),
    leg(197, 1, (-195, -472), LANDS),
    leg(207, 1, (-361, -361), LANDS),
    leg(221, 0, (0, 0), LANDS),
    leg(261, 0, (-472, -195), RETURNS),
    leg(280, 1, (-512, 0), RETURNS),
    leg(297, 1, (-472, 195), RETURNS),
    leg(316, 1, (-361, 361), RETURNS),
    leg(330, 1, (-195, 472), RETURNS),
    leg(340, 1, (0, 512), RETURNS),
    leg(373, 1, (99, 501), RETURNS),
];
const FLAP: u32 = 9;
const BIRD_GONE: u32 = 391;

/// The soul of the princess, that waits over the screen. Its figures do not depend on its way.
const SOUL_FROM: (i32, i32) = ((288 << 8) + 15, (264 << 8) + 143);
const SOUL: [Leg; 7] = [
    leg(BIRD_GONE, 0, (0, 0), [0; 3]),
    leg(482, 1, (542, -542), [0; 3]),
    leg(523, 1, (293, -708), [0; 3]),
    leg(535, 1, (0, -768), [0; 3]),
    leg(547, 1, (-293, -708), [0; 3]),
    leg(559, 1, (-542, -542), [0; 3]),
    leg(564, 1, (0, 0), [0; 3]),
];
const SOUL_GONE: u32 = 654;

/// When Arthur moves away and when he goes to the princess, for this many frames.
const ARTHUR_LEAVES: (u32, i32) = (30, 35);
const ARTHUR_RETURNS: (u32, i32) = (791, 28);
/// The princess lies on the ground, and at last runs to him.
const PRINCESS_FALLS: u32 = 262;
const PRINCESS_RUNS: (u32, i32) = (784, 39);
const PRINCESS_GONE: u32 = 824;

/// Hearts rise from them, going from side to side.
const HEART: u32 = 0x6_620C;
/// The frame before each one appears, and its height then, in 1/256 of a pixel over
/// [`HEART_FROM`].
const HEARTS: [(u32, i32); 8] = [
    (828, 203),
    (845, 0),
    (861, 0),
    (877, 0),
    (893, 0),
    (909, 0),
    (924, 131),
    (941, 132),
];
const HEART_FROM: (i32, i32) = (300, 96);
const HEART_LIVES: u32 = 92;

/// Way and figure in a frame, for what flies along some legs.
fn fly(from: (i32, i32), legs: &[Leg], time: u32) -> Option<(i32, i32, u32)> {
    let (mut x, mut y) = from;
    let mut figure = None;
    for (i, leg) in legs.iter().enumerate() {
        if time < leg.start {
            break;
        }
        let last = legs
            .get(i + 1)
            .map_or(time, |next| time.min(next.start - 1));
        let age = last - leg.start + leg.lead;
        x += leg.speed.0 * age as i32;
        y += leg.speed.1 * age as i32;
        figure = Some(leg.figures[(age / FLAP % 3) as usize]);
    }
    figure.map(|figure| (x >> 8, y >> 8, figure))
}

/// Figure shown after some frames, from a list with their durations. The last one stays.
fn figure(figures: &[(u32, u32)], mut time: u32) -> u32 {
    for (at, duration) in figures {
        if time < *duration {
            return *at;
        }
        time -= duration;
    }
    figures[figures.len() - 1].0
}

/// Pixels moved, two in each frame, by who walks since a moment.
fn walked((since, frames): (u32, i32), time: u32) -> i32 {
    2 * (time as i32 - since as i32).clamp(0, frames)
}

fn arthur(time: u32) -> (i32, i32, u32) {
    const STANDS: u32 = 0x6_72B2;
    const AWAY: [u32; 6] = [0x6_72FC, 0x6_7306, 0x6_7310, 0x6_731A, 0x6_7324, 0x6_72F2];
    const BACK: [u32; 5] = [0x6_72BC, 0x6_72C6, 0x6_72D0, 0x6_72DA, 0x6_72E4];
    const EMBRACE: [(u32, u32); 3] = [(0x6_7332, 3), (0x6_7352, 20), (0x6_7372, 1)];
    let x = 300 - walked(ARTHUR_LEAVES, time) + walked(ARTHUR_RETURNS, time);
    let at = match time {
        30..34 => AWAY[5],
        34..66 => AWAY[((time - 34) / 4 % 5) as usize],
        795..819 => BACK[((time - 795) / 4 % 5) as usize],
        819.. => figure(&EMBRACE, time - 819),
        _ => STANDS,
    };
    (x, GROUND, at)
}

fn princess(time: u32) -> Option<(i32, i32, u32)> {
    /// She lies, gets her soul back, and stands up.
    const WAKES: [(u32, u32); 6] = [
        (0x6_748E, 19),
        (0x6_74A6, 20),
        (0x6_74B6, 371),
        (0x6_74C6, 20),
        (0x6_74D6, 20),
        (0x6_74EA, 72),
    ];
    const RUNS: [u32; 3] = [0x6_7502, 0x6_750C, 0x6_7516];
    if !(PRINCESS_FALLS..PRINCESS_GONE).contains(&time) {
        return None;
    }
    if time < PRINCESS_RUNS.0 {
        return Some((364, 64, figure(&WAKES, time - PRINCESS_FALLS)));
    }
    let step = (time - PRINCESS_RUNS.0) / 4 % 3;
    let x = 364 - walked(PRINCESS_RUNS, time);
    Some((x, GROUND, RUNS[step as usize]))
}

fn soul(time: u32) -> Option<(i32, i32, u32)> {
    const FIGURES: [(u32, u32); 5] = [
        (0x6_7134, 135),
        (0x6_7148, 40),
        (0x6_715C, 15),
        (0x6_7166, 15),
        (0x6_7176, 1),
    ];
    if !(BIRD_GONE..SOUL_GONE).contains(&time) {
        return None;
    }
    let (x, y, _) = fly(SOUL_FROM, &SOUL, time)?;
    Some((x, y, figure(&FIGURES, time - BIRD_GONE)))
}

fn heart(number: usize, time: u32) -> Option<(i32, i32, u32)> {
    let (start, height) = HEARTS[number];
    let age = time.checked_sub(start)?;
    if !(1..HEART_LIVES).contains(&age) {
        return None;
    }
    // Eight pixels to each side.
    let phase = (age + [0, 8, 16, 8][number % 4]) as i32 % 32;
    let x = match phase {
        0 => -1,
        1..=8 => phase,
        9..=25 => 17 - phase,
        _ => phase - 33,
    };
    let y = height + 460 * age as i32;
    Some((HEART_FROM.0 + x, HEART_FROM.1 + (y >> 8), HEART))
}

fn story(rom: &Rom, time: u32) -> Vec<Letter> {
    let (at, first, last) = GREETING;
    if (first..last).contains(&time) {
        return rom.message(at);
    }
    let mut start = last;
    for (i, page) in PAGES.iter().enumerate() {
        if time < start {
            break;
        }
        let mut letters = rom.message(*page);
        let ends = start + (letters.len() as u32).saturating_sub(1) * LETTER + TURN;
        if time < ends || i == PAGES.len() - 1 {
            letters.truncate(((time - start) / LETTER + 1) as usize);
            return letters;
        }
        start = ends;
    }
    Vec::new()
}

fn degrees(since: u32, time: u32) -> u32 {
    time.checked_sub(since)
        .map_or(0, |t| (t / DEGREE + 1).min(LIGHT))
}

/// What is shown, or nothing while the screen is black.
pub fn view(rom: &Rom, time: u32) -> Option<View> {
    if (PICTURE..OVER).contains(&time) {
        return Some(View::Picture {
            light: degrees(PICTURE, time),
            letters: degrees(LETTERS, time),
        });
    }
    if time >= NIGHT {
        return None;
    }
    // Things are drawn a frame after they move.
    let moved = time.saturating_sub(1);
    let bird = (moved < BIRD_GONE)
        .then(|| fly(BIRD_FROM, &BIRD, moved))
        .flatten();
    let sprite = |image: fn(u32) -> Image| {
        move |(x, y, at)| Sprite {
            x,
            y,
            flip: false,
            image: image(at),
        }
    };
    let people = [princess(moved), bird, Some(arthur(moved))];
    let spirits = (0..HEARTS.len())
        .map(|i| heart(i, moved))
        .chain([soul(moved)]);
    let people = people.into_iter().flatten().map(sprite(Image::Painted));
    let sprites = people
        .chain(spirits.flatten().map(sprite(Image::Figure)))
        .collect();
    Some(View::Scene {
        light: degrees(DAWN, time) - degrees(DUSK, time),
        sprites,
        text: story(rom, time),
    })
}

pub fn is_over(time: u32) -> bool {
    time >= OVER
}

/// Time to jump to when a button is pressed: the end of the story, where the enemies come, and
/// then the end of the last picture. While the light
/// grows nothing is skipped, for those who are still shooting.
pub fn skip(time: u32) -> u32 {
    if time < DAWN + DEGREE * LIGHT {
        time
    } else if time < PICTURE {
        NIGHT
    } else {
        OVER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bird_leaves_the_princess_where_she_wakes_up() {
        // As measured in the original.
        assert_eq!(fly(BIRD_FROM, &BIRD, 1), None);
        assert_eq!(fly(BIRD_FROM, &BIRD, 2), Some((76, 184, CARRIES[0])));
        let (x, y, _) = fly(BIRD_FROM, &BIRD, 240).unwrap();
        assert!((x - 373).abs() <= 1 && (y - 81).abs() <= 1, "{x},{y}");
        assert_eq!(princess(PRINCESS_FALLS - 1), None);
        assert_eq!(princess(PRINCESS_FALLS), Some((364, 64, 0x6_748E)));
        let (x, y, _) = soul(600).unwrap();
        assert!((x - 364).abs() <= 1 && (y - 64).abs() <= 1, "{x},{y}");
    }

    #[test]
    fn they_meet() {
        assert_eq!(arthur(100).0, 230);
        assert_eq!(arthur(PRINCESS_GONE).0, 286);
        assert_eq!(princess(PRINCESS_GONE - 1).unwrap().0, 286);
    }

    #[test]
    fn hearts_go_from_side_to_side() {
        let xs: Vec<_> = (1..HEART_LIVES)
            .map(|t| heart(0, HEARTS[0].0 + t).unwrap().0 - 300)
            .collect();
        assert_eq!(xs[..11], [1, 2, 3, 4, 5, 6, 7, 8, 8, 7, 6]);
        assert_eq!((xs[24], xs[31], xs[32]), (-8, -1, 1));
        assert_eq!(heart(0, HEARTS[0].0 + HEART_LIVES), None);
    }

    #[test]
    fn the_light_grows_and_goes() {
        let light = |t| degrees(DAWN, t) - degrees(DUSK, t);
        assert_eq!([0, 2, 14, 170, 5000].map(light), [0, 1, 2, 15, 15]);
        assert_eq!([DUSK - 1, DUSK, DUSK + 168].map(light), [15, 14, 0]);
        assert_eq!((skip(100), skip(1000)), (100, NIGHT));
        assert!(!is_over(skip(1000)) && is_over(skip(PICTURE)));
    }
}
