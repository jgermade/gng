//! Shielder, the giant that guards the exit of the first stage. It carries its own head and
//! breathes fire with it. Arm poses and part offsets were measured from the original.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap, Body},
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
const FLOOR_Y: i32 = 112;
/// When the body falls apart, in frames after its last wound.
const BODY_FALLS: u32 = 124;
const HEALTH: u8 = 22;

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
        match self.state {
            State::Asleep => {
                if target.0 > stage1::BOSS_TRIGGER {
                    self.time += 1;
                    if self.time > 60 {
                        self.state = State::Fighting;
                        self.time = 0;
                        w.events.push(Event::BossWake);
                    }
                } else {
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
                    // Scatter explosions without needing randomness, lower when only the legs
                    // are left.
                    let k = self.time as i32 / 4;
                    let low = if self.time < BODY_FALLS { -10 } else { -45 };
                    let boom = Kind::Effect {
                        table: EXPLOSION,
                        first: 13,
                        last: 17,
                        ticks: 9,
                    };
                    let (dx, dy) = (k * 37 % 112 - 52, k * 23 % 60 + low);
                    w.spawned.push(Actor::new(boom, x + dx, y + dy));
                }
            }
        }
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
                    self.breath = 50;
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
        if self.state != State::Fighting {
            return None;
        }
        if overlap(at, shot, self.head(), bounds(0, 0, 16, 18)) {
            if self.flash == 0 {
                self.flash = 12;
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
        if self.state == State::Asleep {
            part(TAIL, 7, 0, 0);
            part(FREE_ARM, 2, 13, 42);
            part(LEGS, 5, 0, 0);
            part(HEAD, 0, -16, 88);
            part(TORSO, 2, 0, 40);
            part(HEAD_ARM, 1, -36, 40);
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
            rng: &mut Rng::new(1),
            events: &mut Vec::new(),
            spawned: Vec::new(),
            armor: crate::Armor::Steel,
            drops: [crate::Weapon::Lance; 16],
            chests: &mut 0,
        };
        boss.step(&mut world);
        world.spawned
    }

    fn awake() -> Shielder {
        let mut b = Shielder::new();
        for _ in 0..70 {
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
