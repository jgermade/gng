//! The shell of the fourth stage. Arthur walks on it, over its five hearts. Each one opens from
//! time to time, and only then it can be hurt. Worms and lice come out of the shell meanwhile.

use crate::{
    actors::{table, Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap},
    stage4::BOSS_TRIGGER,
    Image, Sprite,
};
use gng_rom::sprite::Bounds;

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
/// Fires keep burning on the shell for so long after that.
const BURNS: u32 = 200;

/// When the first heart disappears from the dead shell. The others go before.
const HEARTS_GO: u32 = 116;

/// Where worms come out and go in.
const HOLES: [(i32, i32); 14] = [
    (3552, 92),
    (3616, 112),
    (3648, 120),
    (3680, 128),
    (3712, 136),
    (3744, 144),
    (3776, 148),
    (3808, 146),
    (3840, 144),
    (3872, 136),
    (3904, 128),
    (3936, 120),
    (3968, 112),
    (3992, 96),
];
/// A hole opens in this time, and then the worm comes out.
const HOLE_OPENS: u32 = 32;
/// Height that pulls the way of a worm: it reaches three quarters of it.
const ARC: i32 = 130;
/// Pixels to the sides that bend its way.
const BEND: i32 = 90;
/// Pieces after the head, and frames between them.
const PIECES: u32 = 8;
const LAG: u32 = 8;
/// First worm, and shortest and longest pause until the next one.
const WORMS: (u32, u32, u32) = (440, 90, 210);
const MOST_WORMS: usize = 2;
/// First louse, and the same.
const LICE: (u32, u32, u32) = (330, 45, 260);

#[derive(Debug, Clone, Copy)]
struct Heart {
    health: u8,
    safe: u32,
    /// Frames since it died.
    dead: u32,
}

/// Goes from a hole to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Worm {
    from: (i32, i32),
    to: (i32, i32),
    time: u32,
}

impl Worm {
    /// Frames that the head is out, at about 2.2 pixels per frame.
    fn length(&self) -> u32 {
        ((self.to.0 - self.from.0).unsigned_abs() + 200) * 10 / 22
    }

    /// Where its head was at a time, if it was out.
    fn at(&self, time: u32) -> Option<(i32, i32)> {
        let length = self.length();
        if time > length {
            return None;
        }
        let (t, u) = (i64::from(time), i64::from(length - time));
        let side = if self.to.0 >= self.from.0 { 1 } else { -1 };
        // Short ways need a wide loop, and long ones none.
        let far = (self.to.0 - self.from.0).abs();
        let bend = side * (BEND - far / 4).max(20);
        let curve = |a: i32, b: i32, c: i32, d: i32| {
            let sum = u * u * u * i64::from(a)
                + 3 * u * u * t * i64::from(b)
                + 3 * u * t * t * i64::from(c)
                + t * t * t * i64::from(d);
            (sum / i64::from(length).pow(3)) as i32
        };
        Some((
            curve(self.from.0, self.from.0 - bend, self.to.0 + bend, self.to.0),
            curve(self.from.1, self.from.1 + ARC, self.to.1 + ARC, self.to.1),
        ))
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
        let ends = [
            (self.from, Some(self.time)),
            (self.to, self.time.checked_sub(self.length())),
        ];
        for ((x, y), time) in ends {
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
    worms: Vec<Worm>,
    next_worm: u32,
    next_louse: u32,
}

impl Shell {
    pub fn new() -> Self {
        Self {
            awake: false,
            time: 0,
            hearts: [Heart {
                health: HEALTH,
                safe: 0,
                dead: 0,
            }; HEARTS.len()],
            worms: Vec::new(),
            next_worm: WORMS.0,
            next_louse: LICE.0,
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
        for worm in &mut self.worms {
            worm.time += 1;
        }
        self.worms.retain(|worm| !worm.gone());
        if let Some(time) = self.dead() {
            if time < BURNS && time.is_multiple_of(3) {
                let x = 3560 + w.rng.below(440) as i32;
                w.spawned.push(fire(x, 60 + w.rng.below(80) as i32));
            }
            return;
        }
        self.next_worm = self.next_worm.saturating_sub(1);
        if self.next_worm == 0 && self.worms.len() < MOST_WORMS {
            self.next_worm = WORMS.1 + w.rng.below(WORMS.2);
            self.worms.push(self.choose_way(w));
            w.events.push(Event::WormComes);
        }
        self.next_louse = self.next_louse.saturating_sub(1);
        if self.next_louse == 0 {
            self.next_louse = LICE.1 + w.rng.below(LICE.2);
            // They leave from the hearts that are far from Arthur.
            let far = |h: &&(i32, i32, u32)| (h.0 - w.target.0).abs() > 90;
            let hearts: Vec<_> = HEARTS.iter().filter(far).collect();
            let (x, y, _) = *hearts[w.rng.below(hearts.len() as u32) as usize];
            w.spawned.push(Actor::new(Kind::Louse, x + 24, y));
            w.events.push(Event::LouseHatches);
        }
    }

    /// Makes the next worm come after some frames.
    pub fn call_worm(&mut self, frames: u32) {
        self.next_worm = frames;
    }

    /// A worm comes out at one side of Arthur and goes to any other hole that is not close.
    fn choose_way(&self, w: &mut World) -> Worm {
        let mut pick = |good: &dyn Fn(i32) -> bool| {
            let holes: Vec<_> = HOLES.iter().filter(|h| good(h.0)).collect();
            *holes[w.rng.below(holes.len() as u32) as usize]
        };
        let target = w.target.0;
        let from = pick(&|x| (x - target).abs() > 60);
        let to = pick(&|x| (30..330).contains(&(x - from.0).abs()));
        Worm { from, to, time: 0 }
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
        let mut pieces = self.worms.iter().flat_map(Worm::pieces);
        pieces
            .any(|(place, _, armor)| overlap(place, bounds(0, 0, armor, armor), at, shot))
            .then_some(false)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        let mut pieces = self.worms.iter().flat_map(Worm::pieces);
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
        for worm in &self.worms {
            worm.sprites(out);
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

    const WORM: Worm = Worm {
        from: (3904, 128),
        to: (3616, 112),
        time: 0,
    };

    #[test]
    fn worms_go_from_hole_to_hole_over_the_shell() {
        let way: Vec<_> = (0..=WORM.length()).map(|t| WORM.at(t).unwrap()).collect();
        assert_eq!((way[0], way[way.len() - 1]), (WORM.from, WORM.to));
        assert_eq!(WORM.at(WORM.length() + 1), None);
        // Measured: it goes up to 226.
        let top = way.iter().map(|p| p.1).max().unwrap();
        assert!((210..235).contains(&top), "{top}");
        for step in way.windows(2) {
            let (dx, dy) = (step[1].0 - step[0].0, step[1].1 - step[0].1);
            assert!(dx.abs() <= 6 && dy.abs() <= 6, "{dx} {dy}");
        }
    }

    #[test]
    fn hearts_open_in_turns() {
        let mut shell = Shell::new();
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
        let mut shell = Shell::new();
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
