//! The lion of fire that comes out of the burning door of the second stage. It keeps jumping over
//! Arthur, or through him, and walks and breathes fire between jumps.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap, Body},
    px,
    rank::changed,
    stage2, Image, Sprite,
};
use gng_rom::sprite::Bounds;

const TABLE: u32 = 0x2_9A80;
/// Height of its center when it is on the ground.
const FLOOR_Y: i32 = 325;
/// It never goes out of here.
const ARENA: std::ops::RangeInclusive<i32> = 6020..=6470;
const HEALTH: u8 = 20;
/// Frames before it can be hurt again.
const SAFE: u32 = 8;

const JUMP_SPEED: i32 = 896;
/// The jump out of the door is faster.
const FIRST_JUMP_SPEED: i32 = 1280;
const RISE: i32 = 1690;
const GRAVITY: i32 = 55;
/// A jump starts this far ahead and above the place where it crouched.
const LEAP: (i32, i32) = (32, 40);
const LOW_GLIDE: u32 = 52;
const HIGH_GLIDES: [u32; 2] = [7, 18];
const PROWL_SPEED: i32 = 435;

/// Pictures while it waits in the door, and while it gathers fire to jump.
const WAKE: [(u16, u32); 9] = [
    (21, 30),
    (22, 30),
    (23, 30),
    (15, 10),
    (16, 10),
    (17, 10),
    (18, 10),
    (19, 10),
    (20, 6),
];
const CROUCH: [(u16, u32); 6] = [(15, 6), (16, 6), (17, 6), (18, 7), (19, 10), (20, 6)];
/// Frames of `CROUCH` to stand up and to crouch again, when it walks in between.
const STANDS_UP: u32 = 25;

/// The tail of fire: parts of it, and frames between one and the next.
const TAIL: usize = 4;
const TAIL_LAG: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Asleep,
    /// In a list of pictures, from this moment, before a jump.
    Crouch,
    Rise,
    /// Flies level for this many frames.
    Glide(u32),
    Fall,
    /// On the ground after a jump, before a walk.
    Stand,
    Prowl {
        /// When it stops to breathe fire, and when it ends.
        breath: u32,
        end: u32,
    },
    Dying,
}

#[derive(Debug, Clone)]
pub struct Lion {
    state: State,
    body: Body,
    right: bool,
    time: u32,
    health: u8,
    safe: u32,
    awake: bool,
    /// Last positions and vertical speeds during a jump, latest first.
    path: Vec<(i32, i32, i32)>,
}

/// Picture at some moment of a list.
fn picture(steps: &[(u16, u32)], mut time: u32) -> Option<u16> {
    steps.iter().find_map(|(frame, ticks)| {
        let found = time < *ticks;
        time = time.saturating_sub(*ticks);
        found.then_some(*frame)
    })
}

impl Lion {
    pub fn new() -> Self {
        Self {
            state: State::Asleep,
            body: Body::at(stage2::BOSS.0, stage2::BOSS.1),
            right: false,
            time: 0,
            health: HEALTH,
            safe: 0,
            awake: false,
            path: Vec::new(),
        }
    }

    pub fn defeated(&self) -> bool {
        self.state == State::Dying && self.time > 66
    }

    pub fn position(&self) -> (i32, i32) {
        self.body.px()
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.time = 0;
    }

    fn side(&self) -> i32 {
        if self.right {
            1
        } else {
            -1
        }
    }

    fn jump(&mut self, w: &mut World, first: bool) {
        let side = self.side();
        self.body.x += px(LEAP.0 * side);
        self.body.y += px(LEAP.1);
        let high = first || w.rng.below(2) == 0;
        let speed = if first { FIRST_JUMP_SPEED } else { JUMP_SPEED };
        self.body.vx = side * speed;
        self.body.vy = if high { RISE } else { 0 };
        self.path.clear();
        self.enter(if high {
            State::Rise
        } else {
            State::Glide(LOW_GLIDE)
        });
    }

    fn fly(&mut self) {
        let (x, y) = self.body.px();
        self.path.insert(0, (x, y, self.body.vy));
        self.path.truncate(TAIL * TAIL_LAG + 1);
        self.body.advance();
        self.stay_in_arena();
    }

    fn stay_in_arena(&mut self) {
        let (start, end) = (px(*ARENA.start()), px(*ARENA.end()));
        self.body.x = self.body.x.clamp(start, end);
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        self.safe = self.safe.saturating_sub(1);
        match self.state {
            State::Asleep => {
                if w.target.0 < stage2::BOSS_TRIGGER {
                    self.time = 0;
                } else if self.time == 1 {
                    w.events.push(Event::BossWake);
                } else if picture(&WAKE, self.time).is_none() {
                    self.awake = true;
                    self.jump(w, true);
                }
            }
            State::Crouch => {
                if picture(&CROUCH, self.time).is_none() {
                    self.jump(w, false);
                }
            }
            State::Rise => {
                self.fly();
                self.body.vy -= GRAVITY;
                if self.body.vy <= 0 {
                    self.body.vy = 0;
                    let glide = HIGH_GLIDES[w.rng.below(2) as usize];
                    let glide = changed(glide, w.grade.half(0x2_A81A));
                    self.enter(State::Glide(glide));
                    let (x, y) = self.body.px();
                    for i in 0..4 {
                        let back = -self.side() * (7 + 24 * i);
                        w.spawned.push(Actor::ember(x + back, y));
                    }
                }
            }
            State::Glide(length) => {
                self.fly();
                if self.time >= length {
                    self.enter(State::Fall);
                }
            }
            State::Fall => {
                self.fly();
                self.body.vy -= GRAVITY;
                if self.body.px().1 <= FLOOR_Y {
                    self.body.y = px(FLOOR_Y);
                    (self.body.vx, self.body.vy) = (0, 0);
                    self.right = w.target.0 > self.body.px().0;
                    w.events.push(Event::LionLands);
                    let walks = w.rng.below(2) == 0;
                    self.enter(if walks { State::Stand } else { State::Crouch });
                }
            }
            State::Stand => {
                if self.time >= STANDS_UP {
                    let breath = [11, 31][w.rng.below(2) as usize];
                    let end = 70 + 30 * w.rng.below(3);
                    self.enter(State::Prowl { breath, end });
                }
            }
            State::Prowl { breath, end } => self.prowl(w, breath, end),
            State::Dying => {
                if self.time == 1 {
                    w.events.push(Event::LionDies);
                }
            }
        }
    }

    fn prowl(&mut self, w: &mut World, breath: u32, end: u32) {
        let breathes = (breath..breath + 14).contains(&self.time);
        if self.time == breath + 4 {
            let (x, y) = self.body.px();
            let mut spit = Actor::new(Kind::Spit, x, y);
            spit.right = self.right;
            w.spawned.push(spit);
        }
        if !breathes && self.safe == 0 {
            // Some steps back and some forward, always facing Arthur.
            let forward = self.time < breath || (self.time - breath) / 30 % 2 == 1;
            let way = if forward { self.side() } else { -self.side() };
            self.body.x += way * (PROWL_SPEED + w.grade.word_by_byte(0x2_A594, 0x2_A5A4));
            self.stay_in_arena();
        }
        if self.time >= end {
            self.right = w.target.0 > self.body.px().0;
            self.enter(State::Crouch);
            self.time = STANDS_UP;
        }
    }

    fn flies(&self) -> bool {
        matches!(self.state, State::Rise | State::Glide(_) | State::Fall)
    }

    /// Parts of the tail: position and vertical speed.
    fn tail(&self) -> impl Iterator<Item = (i32, i32, i32)> + '_ {
        let parts = (1..=TAIL).filter_map(|i| self.path.get(i * TAIL_LAG).copied());
        parts.filter(|_| self.flies())
    }

    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        if !self.awake || self.state == State::Dying {
            return None;
        }
        let target = if self.flies() {
            bounds(0, 0, 38, 28)
        } else {
            bounds(0, 16, 52, 32)
        };
        if !overlap(at, shot, self.body.px(), target) {
            return None;
        }
        if self.safe == 0 {
            self.safe = SAFE;
            self.health = self.health.saturating_sub(power);
            if self.health == 0 {
                self.enter(State::Dying);
            }
        }
        Some(true)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        if !self.awake || self.state == State::Dying {
            return false;
        }
        let body = if self.flies() {
            bounds(0, 0, 32, 32)
        } else {
            bounds(0, 16, 49, 29)
        };
        overlap(at, hurt, self.body.px(), body)
            || self
                .tail()
                .any(|(x, y, _)| overlap(at, hurt, (x, y), bounds(0, 0, 28, 24)))
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        let step = self.time / 5;
        let turn = (step % 3) as u16;
        let frame = match self.state {
            // Only its eyes can be seen, when Arthur is close.
            State::Asleep if self.time == 0 => None,
            State::Asleep => picture(&WAKE, self.time),
            State::Crouch | State::Stand => picture(&CROUCH, self.time),
            State::Rise => Some(3 + turn),
            State::Glide(_) => Some(6 + turn),
            State::Fall => Some(9 + turn),
            State::Prowl { breath, .. } => {
                if self.safe > SAFE / 2 {
                    Some(24)
                } else if (breath..breath + 14).contains(&self.time) {
                    Some(37)
                } else {
                    Some([0, 1, 2, 1][(self.time / 8 % 4) as usize])
                }
            }
            State::Dying => {
                let frame = 25 + self.time / 7;
                (frame <= 30).then_some(frame as u16)
            }
        };
        let flicker = (step % 2) as u16;
        for (x, y, vy) in self.tail().collect::<Vec<_>>().into_iter().rev() {
            let look = flicker
                + match vy.abs() {
                    1000.. => 31,
                    ..200 => 33,
                    _ => 35,
                };
            out.push(Sprite {
                x,
                y,
                flip: self.right,
                image: if vy < 0 {
                    Image::Upside(TABLE, look)
                } else {
                    Image::Table(TABLE, look)
                },
            });
        }
        let (x, y) = self.body.px();
        out.extend(frame.map(|frame| Sprite {
            x,
            y,
            flip: self.right,
            image: Image::Table(TABLE, frame),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{physics::Terrain, Rng};

    /// Steps the boss with Arthur at `x` and returns what it creates.
    fn step(boss: &mut Lion, rng: &mut Rng, x: i32) -> Vec<Actor> {
        let level = crate::physics::tests::level();
        let terrain = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut world = World {
            terrain: &terrain,
            target: (x, 330),
            floor: None,
            camera: (6138, 256),
            view: (6138, 6522),
            rng,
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

    #[test]
    fn waits_in_the_door() {
        let (mut b, mut rng) = (Lion::new(), Rng::new(1));
        for _ in 0..500 {
            step(&mut b, &mut rng, 6200);
        }
        assert_eq!(b.state, State::Asleep);
        assert_eq!(b.struck(b.position(), bounds(0, 0, 4, 4), 1), None);
        for _ in 0..200 {
            step(&mut b, &mut rng, 6330);
        }
        assert!(b.awake);
    }

    #[test]
    fn jumps_over_arthur_inside_its_arena() {
        let (mut b, mut rng) = (Lion::new(), Rng::new(7));
        let (mut sides, mut top, mut spits, mut embers) = ([false; 2], 0, 0, 0);
        for _ in 0..5000 {
            for a in step(&mut b, &mut rng, 6330) {
                spits += u32::from(a.kind == Kind::Spit);
                embers += u32::from(a.kind == Kind::Ember);
            }
            let (x, y) = b.position();
            assert!(ARENA.contains(&x));
            assert!(y >= stage2::BOSS.1);
            sides[usize::from(x > 6330)] = true;
            top = top.max(y);
        }
        assert_eq!(sides, [true; 2]);
        // Measured: it flies up to 461 or 469.
        assert!((455..480).contains(&top), "{top}");
        assert!(spits > 3 && embers > 10);
    }

    #[test]
    fn dies_after_twenty_hits() {
        let (mut b, mut rng) = (Lion::new(), Rng::new(3));
        for _ in 0..200 {
            step(&mut b, &mut rng, 6330);
        }
        let mut hits = 0;
        while b.state != State::Dying {
            assert_eq!(b.struck(b.position(), bounds(0, 0, 4, 4), 1), Some(true));
            hits += 1;
            // Too soon to hurt it again.
            b.struck(b.position(), bounds(0, 0, 4, 4), 1);
            for _ in 0..SAFE {
                step(&mut b, &mut rng, 6330);
            }
        }
        assert_eq!(hits, HEALTH);
        assert!(!b.harms(b.position(), bounds(0, 0, 9, 9)) && !b.defeated());
        for _ in 0..160 {
            step(&mut b, &mut rng, 6330);
        }
        assert!(b.defeated());
    }
}
