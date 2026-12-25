//! The story before the title: Arthur and the princess in the castle, his farewell, and what
//! comes three years later. Everything depends on the frame only.

use crate::{intro::LIGHT, Image, Sprite};
use gng_rom::Rom;

/// Bottom left corner of the hall of the castle and of the woods, in the level that holds them.
pub const CASTLE_CAMERA: (i32, i32) = (0, 0);
pub const WOODS_CAMERA: (i32, i32) = (384, 0);

/// When each picture is seen.
const CASTLE: std::ops::Range<u32> = 60..636;
const FAREWELL: std::ops::Range<u32> = 655..1018;
const YEARS: std::ops::Range<u32> = 1018..1300;
const RAID: std::ops::Range<u32> = 1319..1900;
/// The title comes then.
const TITLE: u32 = 1940;

/// Arthur and the princess walk to each other, in 1/256 pixels, and stay together.
const WALK: u32 = 91;
const TOGETHER: u32 = 162;
const LEAVES: u32 = 523;
const STEP: i32 = 435;

/// The hearts: when they begin, how many and how often. They go up in zigzag.
const HEARTS: u32 = 176;
const HEART_COUNT: u32 = 22;
const HEART_EACH: u32 = 16;
const HEART_SPEED: i32 = 460;
/// They go away over this height, in 1/256 pixels.
const HEARTS_END: i32 = 257 * 256 + 192;

/// The horse waits and goes away.
const HORSE: u32 = 656;
const RIDES: u32 = 718;
const HORSE_GONE: u32 = 821;

/// When the first monster comes. There are six, one after another.
const MONSTERS: u32 = 1343;
const MONSTER_EACH: u32 = 32;
/// Frames that they fly to the castle. A bit later they go around it.
const FLIGHT: u32 = 59;
/// They get slower.
const BRAKE: i32 = 0xD16;
/// The three ways to come: place, speeds, how much they get slower to the side, and figure.
const WAYS: [(i32, [i32; 2], i32, u32); 3] = [
    (480, [5, 5], BRAKE, 0x6_6994),
    (608, [5, 5], 0x1D03, 0x6_69EA),
    (720, [0, 5], 0, 0x6_6A64),
];
const COMES: [usize; 6] = [0, 1, 2, 1, 0, 2];
/// Centers of their circles, from pairs of words, and the 64 places of a circle.
const CENTERS: u32 = 0x6_684C;
const CIRCLE: u32 = 0x6_6910;

/// Villagers that run away: when the first one comes, how often, and their figures and speeds.
const VILLAGERS: u32 = 1695;
const VILLAGER_EACH: u32 = 16;
const RUNNERS: [usize; 13] = [1, 6, 3, 0, 2, 4, 1, 6, 5, 5, 5, 7, 3];
const RUNNER_FIGURES: [u32; 8] = [
    0x6_6B74, 0x6_6B96, 0x6_6BB8, 0x6_6BFC, 0x6_6B74, 0x6_6BDA, 0x6_6BFC, 0x6_6BDA,
];
const RUNNER_SPEEDS: u32 = 0x6_6B38;
/// The first one that takes the place of another in the memory of the original.
const REUSED: usize = 11;
/// They are not there any more at this place.
const GONE: i32 = 378;
/// Arthur comes back.
const RETURN: u32 = 1767;
const RETURNS_FROM: i32 = 352;
const RETURN_ENDS: u32 = 1897;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Castle,
    /// The woods, in the colors of a memory.
    Memory,
    Woods,
    /// "THREE YEARS SINCE".
    Years,
}

/// What the story shows on a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub place: Place,
    /// Light on everything, up to [`LIGHT`].
    pub light: u32,
    /// From front to back.
    pub sprites: Vec<Sprite>,
}

/// Figure shown some frames after the first one of a list. Each one leads to the next.
fn animation(rom: &Rom, mut at: u32, mut time: u32, image: fn(u32) -> Image) -> Image {
    // The lists are circles of a few figures.
    let painted = matches!(image(at), Image::Painted(_));
    loop {
        let (duration, next) = rom.next_figure(at, painted);
        if time < duration || duration == 0 {
            break;
        }
        time -= duration;
        at = next;
    }
    image(at)
}

/// The same for who comes from the side, before that first one too: the circle goes on back.
fn wandering(rom: &Rom, first: u32, time: i32, image: fn(u32) -> Image) -> Image {
    if time >= 0 {
        return animation(rom, first, time as u32, image);
    }
    let painted = matches!(image(first), Image::Painted(_));
    let (mut at, mut length) = (first, 0);
    // More than there are in any circle.
    for _ in 0..32 {
        let (duration, next) = rom.next_figure(at, painted);
        length += duration as i32;
        at = next;
        if at == first && length > 0 {
            return animation(rom, first, time.rem_euclid(length) as u32, image);
        }
    }
    image(first)
}

/// Side of a heart, which goes from 184 to 200 and back.
fn zigzag(time: u32) -> i32 {
    match time % 32 {
        down @ 0..=16 => 200 - down as i32,
        up @ 17..=23 => 185 + up as i32 - 17,
        up => 193 + up as i32 - 24,
    }
}

fn castle(rom: &Rom, time: u32, add: &mut impl FnMut(i32, i32, Image)) {
    const ARTHUR: (u32, u32) = (0x6_60B0, 0x6_6108);
    const PRINCESS: (u32, u32) = (0x6_60E6, 0x6_6116);
    if (WALK + 1..=LEAVES).contains(&time) {
        let walked = time.min(TOGETHER) - WALK;
        let way = walked as i32 * STEP;
        for ((walks, stays), x) in [(ARTHUR, 64 * 256 + way), (PRINCESS, 320 * 256 - way)] {
            let image = if time <= TOGETHER {
                animation(rom, walks, walked, Image::Figure)
            } else {
                Image::Figure(stays)
            };
            add(x >> 8, 72, image);
        }
    }
    // What is left of the height of each heart goes to the one that takes its place.
    let mut heights = [96 * 256; 6];
    for i in 0..HEART_COUNT {
        let begins = HEARTS + HEART_EACH * i;
        let from = heights[i as usize % 6];
        let life = (HEARTS_END - from + HEART_SPEED - 1) / HEART_SPEED;
        heights[i as usize % 6] = 96 * 256 + (from + life * HEART_SPEED) % 256;
        let Some(age) = time.checked_sub(begins).filter(|a| *a <= life as u32) else {
            continue;
        };
        let turn = [0, 24, 0, 8][i as usize % 4];
        let x = if age == 0 {
            192
        } else {
            zigzag(age - 1 + turn)
        };
        let y = (from + age as i32 * HEART_SPEED) >> 8;
        add(x, y, Image::Figure(0x6_620C));
    }
}

fn farewell(rom: &Rom, time: u32, more: i32, add: &mut impl FnMut(i32, i32, Image)) {
    add(720, 72, Image::Figure(0x6_6116));
    if (HORSE..=HORSE_GONE + more as u32 / 3).contains(&time) {
        let ridden = time.saturating_sub(RIDES);
        let image = animation(rom, 0x6_64C8, ridden, Image::Painted);
        add(592 - 3 * ridden as i32, 64, image);
    }
}

/// Place of a monster, `time` frames after it comes.
fn monster(rom: &Rom, which: u32, time: u32) -> (i32, i32) {
    if let Some(turn) = time.checked_sub(FLIGHT + 2) {
        let center = CENTERS + 4 * (which % 3);
        // The third one goes the other way around, and begins at the other side.
        let (turn, half) = match which % 3 {
            2 => (0u32.wrapping_sub(turn), 32),
            _ => (turn, 0),
        };
        let step = CIRCLE + 2 * (turn.wrapping_add(half) % 64);
        return (
            i32::from(rom.u16(center)) + i32::from(rom.i8(step)),
            i32::from(rom.u16(center + 2)) + i32::from(rom.i8(step + 1)),
        );
    }
    let (from, speed, brake, _) = WAYS[COMES[which as usize]];
    let moved = time.min(FLIGHT) as i32;
    let way = |speed: i32, brake: i32| speed * 65536 * moved - brake * (moved * (moved - 1) / 2);
    (
        from + (way(speed[0], brake) >> 16),
        way(speed[1], BRAKE) >> 16,
    )
}

fn raid(rom: &Rom, time: u32, more: i32, add: &mut impl FnMut(i32, i32, Image)) {
    // Things are not drawn when they come, but a frame later.
    let age = |first: u32, each: u32, i: u32| {
        let age = time.checked_sub(first + each * i)?;
        (age > 0).then_some(age)
    };
    for i in 0..COMES.len() as u32 {
        if let Some(age) = age(MONSTERS, MONSTER_EACH, i) {
            let (x, y) = monster(rom, i, age);
            let figure = WAYS[COMES[i as usize]].3;
            // They forget to move their wings when they begin to turn.
            let age = age - u32::from(age > FLIGHT);
            add(x, y, animation(rom, figure, age, Image::Centered));
        }
    }
    let villager = |i: usize, add: &mut dyn FnMut(i32, i32, Image)| {
        let age = time as i32 - (VILLAGERS + VILLAGER_EACH * i as u32) as i32;
        let runner = RUNNERS[i];
        let speed = RUNNER_SPEEDS + 4 * runner as u32;
        let speed = i32::from(rom.i16(speed)) * 256;
        // Who takes the place of another one also takes the fraction of the pixel where it was.
        let from = 768 * 256 + if i < REUSED { 0 } else { 224 };
        let x = (from + ((age * speed) >> 8)) >> 8;
        let comes = age > 0 || x <= 768 + more && more > 0;
        if comes && x > GONE - more {
            let image = wandering(rom, RUNNER_FIGURES[runner], age, Image::Figure);
            add(x, 64, image);
        }
    };
    // The last two take the places of the third and the fourth, in front of the others.
    for i in [0, 1, 3, 6, 12, 10] {
        villager(i, add);
    }
    if (RETURN - more as u32 / 4..=RETURN_ENDS).contains(&time) {
        let ridden = time as i32 - RETURN as i32;
        let image = wandering(rom, 0x6_62EC, ridden, Image::Painted);
        add(RETURNS_FROM + 4 * ridden, 64, image);
    }
    for i in [2, 4, 5, 7, 11, 8, 9] {
        villager(i, add);
    }
}

/// What the story shows, or nothing while the screen is black. `more` pixels are seen at each side
/// of the original screen: who comes from there comes before, and who leaves is seen for longer.
pub fn view(rom: &Rom, time: u32, more: i32) -> Option<View> {
    let degrees = |since: u32, each: u32| (time - since) / each;
    let (place, light) = match time {
        t if CASTLE.contains(&t) => (
            Place::Castle,
            match time.checked_sub(408) {
                None => LIGHT,
                Some(t) => LIGHT - 1 - (t / 16).min(LIGHT - 2),
            },
        ),
        t if FAREWELL.contains(&t) => {
            let light = match time {
                ..658 => 0,
                658..896 => (degrees(658, 4) + 1).min(LIGHT - 1),
                _ => LIGHT - 1 - degrees(896, 8).min(LIGHT - 1),
            };
            (Place::Memory, light)
        }
        t if YEARS.contains(&t) => {
            let light = match time {
                ..1178 => degrees(1018, 8).min(LIGHT - 1),
                _ => LIGHT - 1 - degrees(1178, 8).min(LIGHT - 1),
            };
            (Place::Years, light)
        }
        t if RAID.contains(&t) => (Place::Woods, LIGHT),
        _ => return None,
    };
    let mut sprites = Vec::new();
    let camera = match place {
        Place::Castle => CASTLE_CAMERA,
        _ => WOODS_CAMERA,
    };
    let mut add = |x, y, image| {
        sprites.push(Sprite {
            // The people of the castle have their own places.
            x: if place == Place::Castle {
                x + camera.0
            } else {
                x
            },
            y,
            flip: false,
            image,
        })
    };
    // Things are drawn a frame after they move.
    match place {
        Place::Castle => castle(rom, time - 1, &mut add),
        Place::Memory if (656..1017).contains(&time) => farewell(rom, time - 1, more, &mut add),
        Place::Woods => raid(rom, time - 1, more, &mut add),
        _ => {}
    }
    Some(View {
        place,
        light,
        sprites,
    })
}

pub fn is_over(time: u32) -> bool {
    time >= TITLE
}
