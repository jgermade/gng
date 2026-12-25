//! The shell of the fourth stage. Arthur walks on it, over its five hearts. Each one opens from
//! time to time, and only then it can be hurt. Worms and lice come out of the shell meanwhile.

use crate::{
    actors::{table, Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap},
    px, sine,
    stage4::BOSS_TRIGGER,
    Image, Sprite, UNIT,
};
use gng_rom::{sprite::Bounds, Rom};
use std::sync::Arc;

const HEART: u32 = 0x3_FB02;
const HOLE: u32 = 0x4_33DA;
const WORM_HEAD: u32 = 0x4_3CBE;
const WORM_BODY: u32 = 0x4_49FA;
const WORM_NECK: u32 = 0x4_4A08;
const WORM_TAIL: u32 = 0x4_4A16;
const FIRE: u32 = 0x3_FA30;
/// A piece of the shell that is not in the map.
const PATCH_TABLE: u32 = 0x4_367E;
const PATCH: (i32, i32) = (4008, 88);

/// Places of the hearts, and frames until each one opens for the first time.
const HEARTS: [(i32, i32, u32); 5] = [
    (3624, 72, 172),
    (3704, 80, 172),
    (3784, 88, 75),
    (3880, 80, 178),
    (3960, 72, 17),
];
/// Frames that they stay open, and closed.
const TURN: u32 = 182;
const HEALTH: u8 = 3;
/// Frames before the same heart can be hurt again.
const SAFE: u32 = 20;
const HEART_TARGET: Bounds = bounds(0, 0, 21, 21);
/// Frames that the last explosion takes before the key falls.
const DYING: u32 = 26;
/// Fires of the dead shell: their places in the ROM, how long they burn, frames of each picture,
/// and how many begin in each frame. Each one is seen in one of four frames.
const FIRES: u32 = 0x3_F63E;
const FIRE_COUNT: u32 = 63;
const BURNS: u32 = 210;
const FIRE_FRAMES: std::ops::Range<u16> = 3..9;
const FIRE_TICKS: u32 = 6;
const FIRES_BEGIN: u32 = 3;
const FIRE_SEEN: u32 = 4;

/// When the first heart disappears from the dead shell. The others go before.
const HEARTS_GO: u32 = 116;

/// Where worms come out and go in, and their ways. The ROM has a list of points for each hole, and
/// some of them end in others, by chance.
type Hole = ((i32, i32), &'static [&'static [u32]]);
const HOLES: [Hole; 14] = [
    ((3552, 80), &[&[0x4_3DBE, 0x4_3E24], &[0x4_3DBE, 0x4_3E6E]]),
    ((3616, 112), &[&[0x4_3E88, 0x4_3EE6], &[0x4_3E88, 0x4_3F2A]]),
    ((3648, 120), &[&[0x4_3F44]]),
    ((3680, 128), &[&[0x4_3F94, 0x4_3FEC], &[0x4_3F94, 0x4_402A]]),
    ((3712, 136), &[&[0x4_404A, 0x4_4090], &[0x4_404A, 0x4_40C2]]),
    (
        (3744, 144),
        &[
            &[0x4_40F4, 0x4_4128],
            &[0x4_40F4, 0x4_4166, 0x4_41A6],
            &[0x4_40F4, 0x4_4166, 0x4_41C6],
        ],
    ),
    ((3776, 148), &[&[0x4_4216]]),
    ((3808, 146), &[&[0x4_427E]]),
    ((3840, 144), &[&[0x4_42C8]]),
    ((3872, 136), &[&[0x4_4312]]),
    ((3904, 128), &[&[0x4_4368]]),
    (
        (3936, 120),
        &[
            &[0x4_43F4, 0x4_4440, 0x4_447A],
            &[0x4_43F4, 0x4_4440, 0x4_44B2],
            &[0x4_43F4, 0x4_44D2, 0x4_4512],
            &[0x4_43F4, 0x4_44D2, 0x4_452C],
        ],
    ),
    ((3968, 112), &[&[0x4_454C]]),
    ((3992, 96), &[&[0x4_459C]]),
];
/// What there is in those lists instead of a time: their end, and an address of the program. Only
/// this one goes on with the same list.
const ENDS: u16 = 0xFF00;
const CALLS: u16 = 0xFE00;
const GOES_ON: u32 = 0x4_3D78;
/// Speed of a worm, and how many directions it has.
const WORM_SPEED: i32 = 563;
const DIRECTIONS: i32 = 32;
/// Worms come out this near to Arthur, but not under him.
const REACH: std::ops::RangeInclusive<i32> = 13..=190;
/// A hole opens in this time, and then the worm comes out.
const HOLE_OPENS: u32 = 32;
/// Pieces after the head, and frames between them.
const PIECES: u32 = 8;
const LAG: u32 = 8;
/// When the first two worms come. Each one is followed by another after this time, if it is gone,
/// or a bit later.
const WORMS: [u32; 2] = [440, 507];
const WORM_PERIOD: u32 = 314;
const WORM_WAITS: [u32; 4] = [0, 0, 64, 156];
/// When the first three lice come, and how long after one goes the next one comes.
const LICE: [u32; 3] = [330, 365, 432];
const LOUSE_WAIT: u32 = 30;
/// Where they come out, two for each heart.
const NESTS: [(i32, i32); 10] = [
    (3568, 72),
    (3616, 88),
    (3696, 96),
    (3728, 80),
    (3776, 104),
    (3808, 72),
    (3864, 96),
    (3904, 80),
    (3952, 88),
    (4000, 64),
];
/// They come out this near to Arthur.
const LOUSE_REACH: i32 = 210;

#[derive(Debug, Clone, Copy)]
struct Heart {
    health: u8,
    safe: u32,
    /// Frames since it died.
    dead: u32,
}

/// Goes from a hole to another one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Worm {
    way: Way,
    time: u32,
}

/// The place of the head in each frame.
type Way = Arc<[(i32, i32)]>;

fn way(rom: &Rom, from: (i32, i32), lists: &[u32]) -> Way {
    let (mut x, mut y) = (px(from.0), px(from.1));
    let mut way = vec![from];
    for &list in lists {
        for at in (list..).step_by(6) {
            let word = |i: u32| rom.u16(at + 2 * i);
            let (time, long) = (word(0), u32::from(word(1)) << 16 | u32::from(word(2)));
            match time {
                CALLS if long == GOES_ON => continue,
                CALLS | ENDS => break,
                _ => {}
            }
            // It looks to the point only when it begins to go to it.
            let (dx, dy) = (px(i32::from(word(1))) - x, px(i32::from(word(2))) - y);
            let (vx, vy) = towards(dx, dy);
            for _ in 0..time >> 8 {
                (x, y) = (x + vx, y + vy);
                way.push((x >> 8, y >> 8));
            }
        }
    }
    way.into()
}

/// Speed in the nearest of the directions.
fn towards(dx: i32, dy: i32) -> (i32, i32) {
    let look = |i| {
        let angle = 720 * i / DIRECTIONS;
        (sine(angle), sine(angle + 180))
    };
    let along = |&(a, b): &(i32, i32)| i64::from(a) * i64::from(dx) + i64::from(b) * i64::from(dy);
    let (a, b) = (0..DIRECTIONS).map(look).max_by_key(along).unwrap();
    (a * WORM_SPEED / UNIT, b * WORM_SPEED / UNIT)
}

impl Worm {
    /// Frames that the head is out.
    fn length(&self) -> u32 {
        self.way.len() as u32 - 1
    }

    /// Where its head was at a time, if it was out.
    fn at(&self, time: u32) -> Option<(i32, i32)> {
        self.way.get(time as usize).copied()
    }

    /// The holes where it comes out and goes in.
    fn ends(&self) -> [(i32, i32); 2] {
        let last = self.way[self.way.len() - 1];
        let near = HOLES.iter().map(|h| h.0);
        let to = near.min_by_key(|h| (h.0 - last.0).abs()).unwrap();
        [self.way[0], to]
    }

    /// Time of a piece on the way of the head.
    fn piece(&self, i: u32) -> Option<u32> {
        self.time.checked_sub(HOLE_OPENS + LAG * i)
    }

    fn gone(&self) -> bool {
        self.time > HOLE_OPENS + self.length() + LAG * PIECES + HOLE_OPENS
    }

    /// Places of its pieces that are out, with what they measure for Arthur and for weapons.
    fn pieces(&self) -> impl Iterator<Item = ((i32, i32), i32, i32)> + '_ {
        (0..=PIECES).filter_map(|i| {
            let (body, armor) = match i {
                0 => (4, 8),
                1..=5 => (10, 14),
                6 | 7 => (8, 12),
                _ => (3, 4),
            };
            Some((self.at(self.piece(i)?)?, body, armor))
        })
    }

    fn sprites(&self, out: &mut Vec<Sprite>) {
        // Each hole opens before the worm and closes after it.
        let passes = HOLE_OPENS + LAG * PIECES;
        let hole = |time: u32| match time {
            0..16 => Some(0),
            16..32 => Some(1),
            t if t < passes + 16 => Some(2),
            t if t < passes + 32 => Some(1),
            _ => None,
        };
        let times = [Some(self.time), self.time.checked_sub(self.length())];
        for ((x, y), time) in self.ends().into_iter().zip(times) {
            if let Some(frame) = time.and_then(hole) {
                out.push(Sprite {
                    x,
                    y,
                    flip: false,
                    image: Image::Table(HOLE, frame),
                });
            }
        }
        for i in (0..=PIECES).rev() {
            let Some(time) = self.piece(i) else { continue };
            let Some((x, y)) = self.at(time) else {
                continue;
            };
            let before = self.at(time.saturating_sub(4)).unwrap_or((x, y));
            let after = self.at((time + 4).min(self.length())).unwrap_or((x, y));
            let (dx, dy) = (after.0 - before.0, after.1 - before.1);
            // The pictures look up, to a corner and to the right.
            let look = if dx.abs() * 2 < dy.abs() {
                0
            } else if dy.abs() * 2 < dx.abs() {
                2
            } else {
                1
            };
            let (table, frame) = match i {
                0 if time < 9 => (WORM_HEAD, (time / 5) as u16),
                0 => (WORM_HEAD, 2 + 2 * look + (time / 7 % 2) as u16),
                1..=5 => (WORM_BODY, 1),
                6 | 7 => (WORM_NECK, 1),
                _ => (WORM_TAIL, 1 + look),
            };
            // The tail is drawn pointing back.
            let (dx, dy) = if i == PIECES { (-dx, dy) } else { (dx, dy) };
            out.push(Sprite {
                x,
                y,
                flip: dx < 0,
                image: if dy < 0 {
                    Image::Upside(table, frame)
                } else {
                    Image::Table(table, frame)
                },
            });
        }
    }
}

#[derive(Debug, Clone)]
pub struct Shell {
    awake: bool,
    time: u32,
    hearts: [Heart; HEARTS.len()],
    /// The ways from each hole.
    ways: [Vec<Way>; HOLES.len()],
    fires: Vec<(i32, i32)>,
    worms: [Option<Worm>; WORMS.len()],
    /// Frames until the next one of each, and the next lice.
    next_worms: [u32; WORMS.len()],
    next_lice: Vec<u32>,
    /// How many lice there are now.
    pub lice: usize,
}

impl Shell {
    pub fn new(rom: &Rom) -> Self {
        Self {
            awake: false,
            time: 0,
            hearts: [Heart {
                health: HEALTH,
                safe: 0,
                dead: 0,
            }; HEARTS.len()],
            ways: HOLES.map(|(from, ways)| ways.iter().map(|w| way(rom, from, w)).collect()),
            fires: (0..FIRE_COUNT)
                .map(|i| FIRES + 4 * i)
                .map(|at| (rom.u16(at).into(), rom.u16(at + 2).into()))
                .collect(),
            worms: [const { None }; WORMS.len()],
            next_worms: WORMS,
            next_lice: LICE.to_vec(),
            lice: 0,
        }
    }

    /// Frames since its last heart died, if it did.
    pub fn dead(&self) -> Option<u32> {
        let alive = self.hearts.iter().any(|h| h.health > 0);
        let last = self.hearts.iter().map(|h| h.dead).min();
        last.filter(|_| !alive)
    }

    pub fn defeated(&self) -> bool {
        self.dead().is_some_and(|time| time > DYING)
    }

    pub fn position(&self) -> (i32, i32) {
        (HEARTS[2].0, HEARTS[2].1)
    }

    fn is_open(&self, i: usize) -> bool {
        let first = HEARTS[i].2;
        self.time >= first && ((self.time - first) / TURN).is_multiple_of(2)
    }

    pub fn step(&mut self, w: &mut World) {
        if !self.awake {
            self.awake = w.target.0 >= BOSS_TRIGGER;
            if self.awake {
                w.events.push(Event::BossWake);
            }
            return;
        }
        self.time += 1;
        for (i, heart) in self.hearts.iter_mut().enumerate() {
            heart.safe = heart.safe.saturating_sub(1);
            if heart.health > 0 {
                continue;
            }
            heart.dead += 1;
            if heart.dead == 1 {
                w.events.push(Event::BossDie);
                w.spawned.push(fire(HEARTS[i].0, HEARTS[i].1));
            }
        }
        for slot in &mut self.worms {
            if let Some(worm) = slot {
                worm.time += 1;
            }
            slot.take_if(|worm| worm.gone());
        }
        if self.dead().is_some() {
            return;
        }
        for i in 0..WORMS.len() {
            self.next_worms[i] = self.next_worms[i].saturating_sub(1);
            if self.next_worms[i] == 0 && self.worms[i].is_none() {
                self.next_worms[i] = WORM_PERIOD + WORM_WAITS[w.rng.below(4) as usize];
                self.worms[i] = self.choose_way(w);
                w.events.push(Event::WormComes);
            }
        }
        // Each one that goes away leaves its place to another.
        if self.lice + self.next_lice.len() < LICE.len() {
            self.next_lice.push(LOUSE_WAIT);
        }
        for next in &mut self.next_lice {
            *next -= 1;
        }
        if self.next_lice.contains(&0) {
            self.next_lice.retain(|&next| next > 0);
            let near = |n: &&(i32, i32)| (n.0 - w.target.0).abs() < LOUSE_REACH;
            let nests: Vec<_> = NESTS.iter().filter(near).collect();
            if !nests.is_empty() {
                let (x, y) = *nests[w.rng.below(nests.len() as u32) as usize];
                w.spawned.push(Actor::new(Kind::Louse, x, y));
                w.events.push(Event::LouseHatches);
            }
        }
    }

    /// Makes the next worm come after some frames, and no other.
    pub fn call_worm(&mut self, frames: u32) {
        self.next_worms = [frames, u32::MAX];
    }

    /// One of the ways of a hole near Arthur.
    fn choose_way(&self, w: &mut World) -> Option<Worm> {
        let near = |i: &usize| REACH.contains(&(HOLES[*i].0 .0 - w.target.0).abs());
        let holes: Vec<_> = (0..HOLES.len()).filter(near).collect();
        let hole = *holes.get(w.rng.below(holes.len().max(1) as u32) as usize)?;
        let ways = &self.ways[hole];
        let way = ways[w.rng.below(ways.len() as u32) as usize].clone();
        Some(Worm { way, time: 0 })
    }

    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        for (i, (x, y, _)) in HEARTS.iter().enumerate() {
            let open = self.is_open(i);
            let heart = &mut self.hearts[i];
            if heart.health == 0 || !overlap((*x, *y), HEART_TARGET, at, shot) {
                continue;
            }
            if !open || heart.safe > 0 {
                return Some(false);
            }
            heart.health = heart.health.saturating_sub(power);
            heart.safe = SAFE;
            return Some(true);
        }
        let mut pieces = self.worms.iter().flatten().flat_map(Worm::pieces);
        pieces
            .any(|(place, _, armor)| overlap(place, bounds(0, 0, armor, armor), at, shot))
            .then_some(false)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        let mut pieces = self.worms.iter().flatten().flat_map(Worm::pieces);
        self.dead().is_none()
            && pieces.any(|(place, body, _)| overlap(place, bounds(0, 0, body, body), at, hurt))
    }

    /// Points for the hearts that died in the last frame.
    pub fn points(&self) -> u32 {
        100 * self.hearts.iter().filter(|h| h.dead == 1).count() as u32
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        // When it dies the hearts disappear, from right to left.
        let gone = |i: u32| self.dead().is_some_and(|time| time >= HEARTS_GO - 10 * i);
        if self.dead().is_none() {
            out.push(Sprite {
                x: PATCH.0,
                y: PATCH.1,
                flip: false,
                image: Image::Table(PATCH_TABLE, 0),
            });
        }
        for (i, (x, y, _)) in HEARTS.iter().enumerate() {
            if !gone(i as u32) {
                let beat = (self.time / 16 % 2) as u16;
                let frame = match self.hearts[i] {
                    Heart { health: 0, .. } => 4,
                    // It blinks when it is hurt.
                    Heart { safe, .. } if safe / 2 % 2 == 1 => 0,
                    _ if self.is_open(i) => 2 + beat,
                    _ => beat,
                };
                out.push(Sprite {
                    x: *x,
                    y: *y,
                    flip: false,
                    image: Image::Table(HEART, frame),
                });
            }
        }
        for worm in self.worms.iter().flatten() {
            worm.sprites(out);
        }
        let Some(time) = self.dead().filter(|&time| time < BURNS) else {
            return;
        };
        for (i, &(x, y)) in (0..).zip(&self.fires) {
            let burns = time.checked_sub(i / FIRES_BEGIN);
            if let Some(burns) = burns.filter(|_| (time + i).is_multiple_of(FIRE_SEEN)) {
                let frame = (burns / FIRE_TICKS) as u16 % FIRE_FRAMES.len() as u16;
                out.push(Sprite {
                    x,
                    y,
                    flip: false,
                    image: Image::Table(FIRE, FIRE_FRAMES.start + frame),
                });
            }
        }
    }
}

fn fire(x: i32, y: i32) -> Actor {
    let fire = Kind::Effect {
        table: FIRE,
        first: 3,
        last: 8,
        ticks: 6,
    };
    Actor::new(fire, x, y)
}

/// Pieces of the bridge that takes Arthur to the door.
pub fn bridge(from: i32, out: &mut Vec<Sprite>) {
    let (y, width) = crate::stage4::BRIDGE;
    out.extend((0..11).map(|i| Sprite {
        x: from + width / 2 + i * width,
        y,
        flip: false,
        image: Image::Table(table::BRIDGE, 0),
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Option<Rom> {
        let zip = std::fs::read(std::env::var_os("GNG_ROM")?).unwrap();
        Some(Rom::from_zip(&zip).unwrap())
    }

    #[test]
    fn worms_go_from_hole_to_hole_over_the_shell() {
        let Some(rom) = rom() else { return };
        let shell = Shell::new(&rom);
        let ways: Vec<_> = shell.ways.iter().flatten().cloned().collect();
        assert_eq!(ways.len(), 23);
        for way in ways {
            let worm = Worm { way, time: 0 };
            assert_eq!(worm.at(worm.length() + 1), None);
            let (top, last) = (
                worm.way.iter().map(|p| p.1).max().unwrap(),
                worm.at(worm.length()).unwrap(),
            );
            assert!((205..245).contains(&top), "{top}");
            // It goes in at a hole, though the lists do not end just there.
            let to = worm.ends()[1];
            assert!(
                (last.0 - to.0).abs() <= 24 && (last.1 - to.1).abs() <= 24,
                "{last:?} {to:?}"
            );
            for step in worm.way.windows(2) {
                let (dx, dy) = (step[1].0 - step[0].0, step[1].1 - step[0].1);
                assert!(dx * dx + dy * dy <= 13, "{dx} {dy}");
            }
        }
    }

    #[test]
    fn a_worm_follows_a_measured_way() {
        let Some(rom) = rom() else { return };
        // From the hole at (3808, 146), as in the original.
        const MEASURED: [(usize, i32, i32); 6] = [
            (15, 34, 6),
            (39, 75, 29),
            (63, 55, 60),
            (87, 13, 82),
            (111, -37, 90),
            (135, -73, 55),
        ];
        let way = &Shell::new(&rom).ways[7][0];
        for (time, x, y) in MEASURED {
            let at = (way[time].0 - 3808, way[time].1 - 146);
            let near = (at.0 - x).abs() <= 8 && (at.1 - y).abs() <= 8;
            assert!(near, "{time}: {at:?}");
        }
    }

    #[test]
    fn the_dead_shell_burns_everywhere() {
        let Some(rom) = rom() else { return };
        let mut shell = Shell::new(&rom);
        let mut burning = |dead| {
            for heart in &mut shell.hearts {
                (heart.health, heart.dead) = (0, dead);
            }
            let mut out = Vec::new();
            shell.sprites(&mut out);
            let fire = |s: &Sprite| matches!(s.image, Image::Table(FIRE, _));
            out.retain(fire);
            out.iter().map(|s| s.x).collect::<Vec<_>>()
        };
        let all: Vec<_> = (100..104).flat_map(&mut burning).collect();
        assert_eq!(all.len(), FIRE_COUNT as usize);
        assert!(all.iter().all(|x| (3540..4020).contains(x)));
        assert!(burning(1).len() < 3 && burning(BURNS).is_empty());
    }

    #[test]
    fn hearts_open_in_turns() {
        let Some(rom) = rom() else { return };
        let mut shell = Shell::new(&rom);
        let mut open = |time: u32| {
            shell.time = time;
            [0, 1, 2, 3, 4].map(|i| shell.is_open(i))
        };
        assert_eq!(open(100), [false, false, true, false, true]);
        assert_eq!(open(180), [true; 5]);
        assert_eq!(open(300), [true, true, false, true, false]);
    }

    #[test]
    fn only_open_hearts_can_be_hurt() {
        let Some(rom) = rom() else { return };
        let mut shell = Shell::new(&rom);
        let shot = bounds(0, 0, 4, 4);
        assert_eq!(shell.struck((3624, 72), shot, 1), Some(false));
        assert_eq!(shell.struck((3660, 160), shot, 1), None);
        shell.time = 180;
        assert_eq!(shell.struck((3624, 72), shot, 1), Some(true));
        assert_eq!(shell.struck((3624, 72), shot, 1), Some(false));
        assert_eq!((shell.dead(), shell.hearts[0].health), (None, 2));
        for heart in &mut shell.hearts {
            (heart.health, heart.dead) = (0, 40);
        }
        shell.hearts[3].dead = 5;
        assert_eq!((shell.dead(), shell.defeated()), (Some(5), false));
    }
}
