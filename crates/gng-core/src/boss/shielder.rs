//! Shielder, the giant that guards the exit of the first stage. It carries its own head and
//! breathes fire with it. Arm poses and part offsets were measured from the original.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap, Body},
    rank::changed,
    stage1, Image, Sprite,
};
use gng_rom::sprite::Bounds;

const TORSO: u32 = 0x2_281A;
const LEGS: u32 = 0x2_23CC;
const HEAD_ARM: u32 = 0x2_2FFA;
const FREE_ARM: u32 = 0x2_3A8E;
const TAIL: u32 = 0x2_3CCC;
const HEAD: u32 = 0x2_14E2;
const EXPLOSION: u32 = 0x3_B278;
const PUFF: u32 = 0x2_37F6;
/// Its song starts when Arthur gets here.
const SONG_X: i32 = 4920;
const FLOOR_Y: i32 = 112;
/// When the body falls apart, in frames after its last wound.
const BODY_FALLS: u32 = 124;
const HEALTH: u8 = 22;
/// Frames before it can be hurt again.
const SAFE: u32 = 3;
/// Frames from the moment it feels Arthur until its body is no longer of stone, and until it
/// begins to walk.
const ALIVE: u32 = 158;
const WALKS: u32 = 198;
/// When the frames of its arm and its head change while it wakes up.
const WAKING_ARM: [(u32, u16); 9] = [
    (0, 0),
    (60, 2),
    (77, 3),
    (94, 4),
    (111, 5),
    (128, 4),
    (145, 3),
    (156, 2),
    (WALKS, 2),
];
const WAKING_HEAD: [(u32, (u16, i32, i32)); 5] = [
    (0, (0, -16, 40)),
    (21, (13, -16, 40)),
    (128, (13, -28, 64)),
    (145, (13, -36, 40)),
    (156, (9, -36, 8)),
];
/// When stones begin to fall and where they come off, one every two frames: first those of the
/// head, and later those of the whole body, again and again.
const HEAD_CRUMBS: u32 = 23;
const FROM_HEAD: [(i32, i32); 8] = [
    (-28, 87),
    (-4, 72),
    (-20, 72),
    (-12, 88),
    (-36, -9),
    (-20, 8),
    (-52, 24),
    (-60, -8),
];
const BODY_CRUMBS: u32 = 69;
const FROM_BODY: [(i32, i32); 12] = [
    (4, 48),
    (-36, 64),
    (-52, 23),
    (12, 40),
    (-60, 55),
    (-4, 24),
    (-44, 40),
    (-28, 64),
    (20, 55),
    (-20, 15),
    (-12, 39),
    (-52, 23),
];

/// Smoke comes out of it in between, also one every two frames.
const SMOKES: u32 = 39;
const SMOKE: [(i32, i32); 16] = [
    (44, 48),
    (12, 16),
    (-20, 64),
    (-4, 8),
    (-36, 24),
    (28, 40),
    (12, 56),
    (-12, -8),
    (28, 40),
    (-20, 56),
    (4, 48),
    (28, 0),
    (-28, 24),
    (-12, 40),
    (-36, 72),
    (-20, 56),
];

/// The last value of a list whose time has come.
fn since<T: Copy>(list: &[(u32, T)], time: u32) -> T {
    let past = list.iter().rev().find(|(from, _)| *from <= time);
    past.unwrap_or(&list[0]).1
}

/// Poses of the arm that holds the head: arm frame, head position relative to the hips and
/// head frame. Ordered from the head held high to the head near the ground.
const POSES: [(u16, i32, i32, u16); 11] = [
    (6, -107, 70, 1),
    (7, -98, 61, 1),
    (9, -79, 52, 2),
    (11, -69, 42, 5),
    (13, -73, 24, 6),
    (15, -74, 9, 5),
    (16, -70, 1, 5),
    (17, -72, -17, 9),
    (18, -65, -21, 9),
    (19, -67, -21, 10),
    (21, -88, -28, 9),
];
/// Poses where it stops to breathe fire.
const HIGH: usize = 0;
const MIDDLE: usize = 5;
const LOW: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// A stone statue.
    Asleep,
    /// Its stone cover falls, but nothing hurts it yet.
    Waking,
    Fighting,
    Dying,
}

#[derive(Debug, Clone)]
pub struct Shielder {
    state: State,
    body: Body,
    time: u32,
    pose: usize,
    goal: usize,
    /// Frames left of the current fire breath.
    breath: u32,
    pub health: u8,
    flash: u32,
    safe: u32,
    song: bool,
}

impl Shielder {
    pub fn new() -> Self {
        Self {
            state: State::Asleep,
            body: Body::at(stage1::BOSS_X, FLOOR_Y),
            time: 0,
            pose: HIGH,
            goal: HIGH,
            breath: 0,
            health: HEALTH,
            flash: 0,
            safe: 0,
            song: false,
        }
    }

    #[cfg(test)]
    fn fighting(&self) -> bool {
        self.state == State::Fighting
    }

    /// True when its death is over.
    pub fn defeated(&self) -> bool {
        self.state == State::Dying && self.time >= 200
    }

    pub fn position(&self) -> (i32, i32) {
        self.body.px()
    }

    fn head(&self) -> (i32, i32) {
        let (x, y) = self.body.px();
        let (_, dx, dy, _) = POSES[self.pose];
        (x + dx, y + dy)
    }

    pub fn step(&mut self, w: &mut World) {
        let target = w.target;
        self.time += 1;
        self.flash = self.flash.saturating_sub(1);
        self.safe = self.safe.saturating_sub(1);
        match self.state {
            State::Asleep => {
                self.time = 0;
                if target.0 >= SONG_X && !self.song {
                    self.song = true;
                    w.events.push(Event::BossWake);
                }
                if target.0 > stage1::BOSS_TRIGGER {
                    self.state = State::Waking;
                }
            }
            State::Waking => {
                self.crumble(w);
                if self.time >= WALKS {
                    // It roars.
                    w.events.push(Event::BossFire);
                    self.state = State::Fighting;
                    self.time = 0;
                }
            }
            State::Fighting => self.fight(w),
            State::Dying => {
                let (x, y) = self.body.px();
                if self.time == 1 {
                    // The head bursts in smoke.
                    let smoke = Kind::Effect {
                        table: EXPLOSION,
                        first: 6,
                        last: 11,
                        ticks: 5,
                    };
                    w.spawned.push(Actor::new(smoke, x - 36, y + 8));
                }
                if matches!(self.time, 46 | 62 | 110 | 198) {
                    w.events.push(Event::BossDie);
                }
                if (27..200).contains(&self.time) && self.time.is_multiple_of(4) {
                    // Around the head at first, and then all over, lower as it falls.
                    let ((left, wide), (low, high)) = match self.time {
                        ..67 => ((-69, 38), (16, 40)),
                        67..BODY_FALLS => ((-48, 96), (8, 50)),
                        _ => ((-48, 112), (-40, 64)),
                    };
                    let boom = Kind::Effect {
                        table: EXPLOSION,
                        first: 13,
                        last: 17,
                        ticks: 9,
                    };
                    let mut any = |size| w.rng.below(size) as i32;
                    let (dx, dy) = (left + any(wide), low + any(high));
                    w.spawned.push(Actor::new(boom, x + dx, y + dy));
                }
            }
        }
    }

    /// The stone that covered it falls, with dust a frame after each piece.
    fn crumble(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        if let Some(t) = self.time.checked_sub(SMOKES).filter(|t| t % 2 == 0) {
            if let Some((dx, dy)) = SMOKE.get(t as usize / 2) {
                let puff = Kind::Effect {
                    table: PUFF,
                    first: 1,
                    last: 3,
                    ticks: 14,
                };
                w.spawned.push(Actor::new(puff, x + dx, y + dy));
            }
        }
        let piece = |from: u32| {
            self.time
                .checked_sub(from)
                .map(|t| (t as usize / 2, t % 2 == 1))
        };
        let (at, dust) = match (piece(HEAD_CRUMBS), piece(BODY_CRUMBS)) {
            (_, Some((n, dust))) if self.time < ALIVE => (FROM_BODY[n % FROM_BODY.len()], dust),
            (Some((n, dust)), _) if n < FROM_HEAD.len() => (FROM_HEAD[n], dust),
            _ => return,
        };
        let aside = if dust { 16 } else { 0 };
        let crumb = Kind::Crumb { dust };
        w.spawned
            .push(Actor::new(crumb, x + at.0 + aside, y + at.1 - aside));
    }

    fn fight(&mut self, w: &mut World) {
        let target = w.target;
        let (x, _) = self.body.px();
        if self.breath > 0 {
            self.breath -= 1;
            if self.breath == 30 {
                let (hx, hy) = self.head();
                let diagonal = self.pose < 3;
                w.events.push(Event::BossFire);
                w.spawned
                    .push(Actor::new(Kind::Fireball { diagonal }, hx - 8, hy - 8));
            }
            return;
        }
        // Advance towards Arthur, but never past the edges of the arena.
        let distance = x - target.0;
        self.body.vx = match distance {
            130.. if x > 4950 => -154,
            ..=90 if x < 5230 => 90,
            _ => 0,
        };
        self.body.advance();
        if self.time.is_multiple_of(10) {
            self.pose = match self.goal {
                g if g > self.pose => self.pose + 1,
                g if g < self.pose => self.pose - 1,
                _ => {
                    self.breath = changed(50, w.grade.byte(0x2_11CA));
                    self.goal = match (self.pose, self.time / 10 % 3) {
                        (HIGH, 0) => MIDDLE,
                        (HIGH, _) => LOW,
                        (LOW, 0) => MIDDLE,
                        (MIDDLE, 0) => LOW,
                        _ => HIGH,
                    };
                    self.pose
                }
            };
        }
    }

    /// Checks a weapon against the boss: `None` if it misses, else whether it did damage.
    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        // It can be hurt as soon as it is no longer of stone, with its head in its hand.
        let head = match self.state {
            State::Fighting => self.head(),
            State::Waking if self.time >= ALIVE => {
                let ((x, y), (_, dx, dy)) = (self.body.px(), since(&WAKING_HEAD, self.time));
                (x + dx, y + dy)
            }
            _ => return None,
        };
        if overlap(at, shot, head, bounds(0, 0, 16, 18)) {
            if self.safe == 0 {
                (self.flash, self.safe) = (12, SAFE);
                self.health = self.health.saturating_sub(power);
                if self.health == 0 {
                    self.state = State::Dying;
                    self.time = 0;
                }
            }
            return Some(true);
        }
        let armored = [bounds(0, 40, 26, 22), bounds(0, -10, 28, 40)];
        armored
            .iter()
            .any(|b| overlap(at, shot, self.body.px(), *b))
            .then_some(false)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        self.state == State::Fighting
            && (overlap(at, hurt, self.head(), bounds(0, 0, 14, 16))
                || overlap(at, hurt, self.body.px(), bounds(0, -10, 24, 40)))
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        let (x, y) = self.body.px();
        let mut part = |table, frame, dx: i32, dy: i32| {
            out.push(Sprite {
                x: x + dx,
                y: y + dy,
                flip: false,
                image: Image::Table(table, frame),
            });
        };
        if matches!(self.state, State::Asleep | State::Waking) {
            let [tail, free_arm, legs, torso] = if self.time < ALIVE {
                [7, 2, 5, 2]
            } else {
                [((self.time - ALIVE) / 13) as u16, 0, 4, 0]
            };
            let (head, dx, dy) = since(&WAKING_HEAD, self.time);
            let arm = since(&WAKING_ARM, self.time);
            part(TAIL, tail, 0, 0);
            part(LEGS, legs, 0, 0);
            // At rest its arm is behind the body.
            if arm == 0 {
                part(HEAD_ARM, arm, -36, 40);
            }
            part(TORSO, torso, 0, 40);
            part(FREE_ARM, free_arm, 13, 42);
            if arm > 0 {
                part(HEAD_ARM, arm, -36, 40);
            }
            part(HEAD, head, dx, dy);
            return;
        }
        if self.state == State::Dying {
            // The head goes first. The rest blinks, and falls or disappears by turns.
            let time = self.time;
            let blinks = |from, to| (from..to).contains(&time) && matches!(time % 4, 1 | 2);
            let drop = |from: u32| {
                let n = time.saturating_sub(from) as i32;
                -(n * 2 + n * n / 5)
            };
            if time <= 188 && !blinks(61, 188) {
                part(TAIL, 0, 0, 0);
            }
            if time <= 106 && !blinks(61, 92) {
                part(FREE_ARM, 0, 13, 42 + drop(92));
            }
            if time <= 198 && !blinks(125, 198) {
                part(LEGS, 4, 0, 0);
            }
            if time <= 138 && !blinks(61, BODY_FALLS) {
                part(TORSO, 0, 0, 40 + drop(BODY_FALLS));
            }
            if time <= 118 {
                part(HEAD_ARM, 2, -36, 40 + drop(109));
            }
            return;
        }
        let walking = self.breath == 0 && self.body.vx != 0;
        let legs = if walking {
            (self.time / 12 % 4) as u16
        } else {
            4
        };
        let bob = if legs % 2 == 1 { -4 } else { 0 };
        let (arm, dx, dy, face) = POSES[self.pose];
        // Mouth open while breathing, orange when hit.
        let head = match (self.flash / 3 % 2, self.breath) {
            (1, _) => match self.pose {
                0..=2 => 14,
                3..=6 => 16,
                _ => 18,
            },
            (_, 1..) => match self.pose {
                0..=2 => 3,
                3..=6 => 7,
                _ => 11,
            },
            _ => face,
        };
        part(TAIL, (self.time / 14 % 7) as u16, 0, 0);
        part(FREE_ARM, u16::from(legs == 2 || legs == 3), 13, 42 + bob);
        part(LEGS, legs, 0, 0);
        part(TORSO, 0, 0, 40 + bob);
        part(HEAD_ARM, arm, -32, 40 + bob);
        part(HEAD, head, dx, dy + bob);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{physics::Terrain, Rng};

    /// Steps the boss with Arthur at `x` and returns what it creates.
    fn step(boss: &mut Shielder, x: i32) -> Vec<Actor> {
        let level = crate::physics::tests::level();
        let terrain = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut world = World {
            terrain: &terrain,
            target: (x, 78),
            floor: None,
            camera: (0, 0),
            view: (0, 384),
            rng: &mut Rng::new(1),
            events: &mut Vec::new(),
            spawned: Vec::new(),
            armor: crate::Armor::Steel,
            drops: [crate::Weapon::Lance; 16],
            chests: &mut 0,
            pots: &mut crate::pots::Pots::new(),
            level: 0,
            grade: crate::rank::tests::grade(),
            rules: crate::actors::ChestRules {
                halfway: false,
                cannon: false,
            },
        };
        boss.step(&mut world);
        world.spawned
    }

    fn awake() -> Shielder {
        let mut b = Shielder::new();
        for _ in 0..=WALKS {
            step(&mut b, 5100);
        }
        assert!(b.fighting());
        b
    }

    #[test]
    fn sleeps_until_arthur_comes_close() {
        let mut b = Shielder::new();
        for _ in 0..500 {
            step(&mut b, 4900);
        }
        assert!(!b.fighting());
        assert_eq!(b.struck(b.head(), bounds(0, 0, 4, 4), 1), None);
    }

    #[test]
    fn its_stone_falls_while_it_wakes_up() {
        let mut b = Shielder::new();
        // It does not go back to sleep if Arthur leaves.
        let mut fallen: Vec<_> = (0..WALKS)
            .map(|t| step(&mut b, if t == 0 { 5100 } else { 5000 }).len())
            .collect();
        assert!(!b.fighting());
        assert!(fallen.iter().all(|n| *n < 3));
        assert_eq!(fallen.iter().sum::<usize>(), 16 + 89 + 16);
        assert_eq!(fallen.drain(ALIVE as usize..).sum::<usize>(), 0);
        step(&mut b, 5000);
        assert!(b.fighting());
    }

    #[test]
    fn it_can_be_hurt_before_it_roars() {
        let mut b = Shielder::new();
        let shot = bounds(0, 0, 4, 4);
        for _ in 0..ALIVE {
            assert_eq!(b.struck((5198, 120), shot, 1), None);
            step(&mut b, 5100);
        }
        step(&mut b, 5100);
        // With its head in its hand. Measured.
        assert!(!b.fighting());
        assert_eq!(b.struck((5198, 120), shot, 1), Some(true));
        assert_eq!(b.health, HEALTH - 1);
    }

    #[test]
    fn only_the_head_can_be_damaged() {
        let mut b = awake();
        assert_eq!(b.struck(b.position(), bounds(0, 0, 4, 4), 1), Some(false));
        assert_eq!(b.health, HEALTH);
        while b.health > 0 {
            assert_eq!(b.struck(b.head(), bounds(0, 0, 4, 4), 1), Some(true));
            step(&mut b, 5000);
        }
        assert!(!b.fighting() && !b.defeated());
        for _ in 0..200 {
            step(&mut b, 5000);
        }
        assert!(b.defeated());
    }

    #[test]
    fn breathes_fire_while_fighting() {
        let mut b = awake();
        let mut spawned = Vec::new();
        for _ in 0..900 {
            spawned.extend(step(&mut b, 4950));
        }
        let fire = |d| {
            spawned
                .iter()
                .filter(|a| a.kind == Kind::Fireball { diagonal: d })
                .count()
        };
        assert!(fire(true) > 1 && fire(false) > 1);
    }
}
