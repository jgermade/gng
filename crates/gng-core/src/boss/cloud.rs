//! The cloud of smoke of the third stage. It flies around Arthur, stops, and rushes at him. Only
//! its eye can be hurt, and the smoke around it stops weapons.

use crate::{
    actors::World,
    game::Event,
    physics::{bounds, overlap, Body},
    px, sine,
    stage3::{ARENA, BOSS_TRIGGER},
    Image, Sprite, UNIT,
};
use gng_rom::sprite::Bounds;

const TABLE: u32 = 0x2_BED6;
const HEALTH: u8 = 13;
/// Frames before it can be hurt again.
const SAFE: u32 = 6;
/// Where the smoke gathers, ahead of the camera.
const GATHERS: (i32, i32) = (318, 1688);
const GATHER_TIME: u32 = 60;
const SPEED: i32 = 740;
const RUSH_SPEED: i32 = 512;
/// Turn in half degrees per frame when it flies around Arthur: a circle of 90 pixels.
const TURN: i32 = 4;
const CIRCLE: i32 = 90;
const PAUSE: u32 = 48;
/// Frames that it flies around, and frames of a rush.
const ORBITS: [u32; 3] = [150, 230, 310];
const RUSH_TIME: u32 = 108;

/// Smoke around the eye: place and size. Measured: the mean of what each puff does.
#[derive(Debug, Clone, Copy)]
enum Size {
    Small,
    Medium,
    Large,
}
use Size::{Large, Medium, Small};

const PUFFS: [(i32, i32, Size); 26] = [
    (7, 27, Large),
    (-24, 24, Large),
    (-6, 28, Medium),
    (17, 25, Medium),
    (36, 21, Large),
    (38, 16, Medium),
    (-33, 14, Medium),
    (-8, 19, Large),
    (-2, 15, Small),
    (9, 10, Large),
    (30, 0, Medium),
    (45, 11, Large),
    (-40, -3, Large),
    (-20, 7, Medium),
    (-9, 2, Small),
    (9, 4, Small),
    (47, 4, Medium),
    (-17, -4, Medium),
    (-16, -23, Large),
    (-6, -17, Medium),
    (27, -19, Large),
    (24, -17, Medium),
    (36, -5, Large),
    (3, -20, Large),
    (2, -16, Large),
    (-30, -14, Large),
];
/// The puffs at the end of the list stay behind when it moves.
const LAG: usize = 26;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Asleep,
    Gather,
    /// Around Arthur, for this many frames.
    Orbit(u32),
    Pause,
    Rush {
        up: bool,
        /// It makes a loop instead of waves.
        loops: bool,
    },
    Dying,
}

#[derive(Debug, Clone)]
pub struct Cloud {
    state: State,
    body: Body,
    time: u32,
    age: u32,
    /// Direction of its flight in half degrees, and side to which it turns.
    heading: i32,
    clockwise: bool,
    health: u8,
    safe: u32,
    /// Last positions, latest first.
    path: Vec<(i32, i32)>,
}

impl Cloud {
    pub fn new() -> Self {
        Self {
            state: State::Asleep,
            body: Body::at(ARENA.0.end() - 40, GATHERS.1),
            time: 0,
            age: 0,
            heading: 360,
            clockwise: false,
            health: HEALTH,
            safe: 0,
            path: Vec::new(),
        }
    }

    pub fn defeated(&self) -> bool {
        self.state == State::Dying && self.time > 16
    }

    pub fn position(&self) -> (i32, i32) {
        self.body.px()
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.time = 0;
    }

    fn fly(&mut self, speed: i32) {
        self.body.vx = sine(self.heading + 180) * speed / UNIT;
        self.body.vy = sine(self.heading) * speed / UNIT;
        self.body.advance();
        let ends = |r: &std::ops::RangeInclusive<i32>| (px(*r.start()), px(*r.end()));
        let ((left, right), (bottom, top)) = (ends(&ARENA.0), ends(&ARENA.1));
        self.body.x = self.body.x.clamp(left, right);
        self.body.y = self.body.y.clamp(bottom, top);
    }

    /// Turns towards the circle around Arthur.
    fn circle(&mut self, target: (i32, i32)) {
        let (x, y) = self.body.px();
        let (dx, dy) = (x - target.0, y - target.1);
        let distance = (dx * dx + dy * dy).isqrt().max(1);
        // Along the circle, and in or out to keep the distance.
        let side = if self.clockwise { 1 } else { -1 };
        let pull = ((CIRCLE - distance) * 2).clamp(-120, 120);
        let along = (dy * side * 100 + dx * pull, -dx * side * 100 + dy * pull);
        let ahead = (
            sine(self.heading + 180) / 16 * along.0,
            sine(self.heading) / 16 * along.1,
        );
        let cross = i64::from(sine(self.heading + 180)) * i64::from(along.1)
            - i64::from(sine(self.heading)) * i64::from(along.0);
        let behind = ahead.0.saturating_add(ahead.1) < 0;
        if cross != 0 || behind {
            let turn = if cross >= 0 { TURN } else { -TURN };
            self.heading = (self.heading + turn).rem_euclid(720);
        }
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        self.age += 1;
        self.safe = self.safe.saturating_sub(1);
        self.path.insert(0, self.body.px());
        self.path.truncate(LAG + 1);
        match self.state {
            State::Asleep => {
                self.time = 0;
                if w.target.0 >= BOSS_TRIGGER {
                    let x = (w.camera.0 + GATHERS.0).min(*ARENA.0.end());
                    self.body = Body::at(x, GATHERS.1);
                    self.path.clear();
                    w.events.push(Event::BossWake);
                    self.enter(State::Gather);
                }
            }
            State::Gather => {
                if self.time >= GATHER_TIME {
                    self.enter(State::Orbit(ORBITS[2]));
                }
            }
            State::Orbit(length) => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                self.circle(w.target);
                self.fly(SPEED);
                if self.time >= length {
                    self.enter(State::Pause);
                }
            }
            State::Pause => {
                if self.time >= PAUSE {
                    // Every other time, it goes around instead.
                    if w.rng.below(3) == 0 {
                        self.clockwise = !self.clockwise;
                        let length = ORBITS[w.rng.below(3) as usize];
                        self.enter(State::Orbit(length));
                    } else {
                        let up = self.body.px().1 < w.target.1;
                        let loops = w.rng.below(2) == 0;
                        self.enter(State::Rush { up, loops });
                    }
                }
            }
            State::Rush { up, loops } => {
                if self.time % 30 == 1 {
                    w.events.push(Event::CloudRushes);
                }
                let time = self.time as i32;
                let towards = if w.target.0 > self.body.px().0 { 1 } else { -1 };
                let vertical = if up { 180 } else { 540 };
                self.heading = if loops {
                    // One turn, which begins towards Arthur.
                    if time == 1 {
                        self.clockwise = (towards > 0) == up;
                        vertical
                    } else {
                        let side = if self.clockwise { -1 } else { 1 };
                        self.heading + side * 720 / RUSH_TIME as i32
                    }
                } else {
                    // Waves from one side to the other.
                    vertical + sine(time * 15) * 110 / UNIT
                }
                .rem_euclid(720);
                self.fly(RUSH_SPEED);
                if self.time >= RUSH_TIME {
                    self.enter(State::Pause);
                }
            }
            State::Dying => {
                if self.time == 1 {
                    w.events.push(Event::CloudDies);
                }
            }
        }
    }

    /// Puffs that can be touched: position, frame and whether they are large.
    fn puffs(&self) -> impl Iterator<Item = (i32, i32, u16, Size)> + '_ {
        let (x, y) = self.body.px();
        let rushes = matches!(self.state, State::Rush { .. });
        PUFFS.iter().enumerate().map(move |(i, &(dx, dy, size))| {
            let lag = if rushes { i } else { i / 4 };
            let (px, py) = self.path.get(lag).copied().unwrap_or((x, y));
            let wobble = |phase: u32| {
                let angle = (self.age + i as u32 * 7 + phase) % 60 * 12;
                sine(angle as i32) * 3 / UNIT
            };
            let turn = [0, 1, 2, 2, 1][((self.age / 4 + i as u32) % 5) as usize];
            let frame = turn
                + match size {
                    Small => 3,
                    Medium => 6,
                    Large => 9,
                };
            (px + dx + wobble(0), py + dy + wobble(15), frame, size)
        })
    }

    fn is_solid(&self) -> bool {
        !matches!(self.state, State::Asleep | State::Gather | State::Dying)
    }

    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        if !self.is_solid() {
            return None;
        }
        if overlap(at, shot, self.body.px(), bounds(0, 0, 13, 13)) {
            if self.safe == 0 {
                self.safe = SAFE;
                self.health = self.health.saturating_sub(power);
                if self.health == 0 {
                    self.enter(State::Dying);
                }
            }
            return Some(true);
        }
        self.puffs()
            .any(|(x, y, _, size)| {
                matches!(size, Large) && overlap(at, shot, (x, y), bounds(0, 0, 10, 10))
            })
            .then_some(false)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        self.is_solid()
            && (overlap(at, hurt, self.body.px(), bounds(0, 0, 10, 10))
                || self.puffs().any(|(x, y, _, size)| {
                    let reach = match size {
                        Small => bounds(0, 0, 16, 15),
                        Medium => bounds(0, 0, 11, 10),
                        Large => bounds(0, 0, 8, 7),
                    };
                    overlap(at, hurt, (x, y), reach)
                }))
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        let mut add = |x, y, frame| {
            out.push(Sprite {
                x,
                y,
                flip: false,
                image: Image::Table(TABLE, frame),
            });
        };
        let (x, y) = self.body.px();
        // Frames that the smoke takes to come together, or how far it has gone.
        let spread = match self.state {
            State::Asleep => return,
            State::Gather => (GATHER_TIME - self.time.min(GATHER_TIME)) as i32,
            State::Dying if self.time > 40 => return,
            State::Dying => self.time as i32,
            _ => 0,
        };
        // What it leaves behind has no effect.
        if spread == 0 {
            for (i, (px, py)) in self.path.iter().skip(12).step_by(6).enumerate() {
                add(*px, py - 8 * i as i32, 20 + i as u16 % 3);
            }
        }
        let all: Vec<_> = self.puffs().collect();
        for ((px, py, frame, _), (dx, dy, _)) in all.into_iter().zip(PUFFS).rev() {
            let frame = if self.state == State::Dying {
                (17 + self.time / 8).min(22) as u16
            } else {
                frame
            };
            add(px + dx * spread / 10, py + dy * spread / 10, frame);
        }
        // Nothing hides the eye.
        if self.is_solid() || self.state == State::Gather && spread < 20 {
            add(x, y, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{physics::Terrain, Rng};

    fn step(boss: &mut Cloud, rng: &mut Rng, target: (i32, i32)) -> Vec<Event> {
        let level = crate::physics::tests::level();
        let terrain = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut events = Vec::new();
        let mut world = World {
            terrain: &terrain,
            target,
            floor: None,
            camera: (4128, 1536),
            rng,
            events: &mut events,
            spawned: Vec::new(),
            armor: crate::Armor::Steel,
            drops: [crate::Weapon::Lance; 16],
            chests: &mut 0,
        };
        boss.step(&mut world);
        events
    }

    #[test]
    fn it_waits_for_arthur() {
        let (mut boss, mut rng) = (Cloud::new(), Rng::new(3));
        for _ in 0..200 {
            assert!(step(&mut boss, &mut rng, (4000, 1690)).is_empty());
        }
        assert_eq!(boss.struck(boss.position(), bounds(0, 0, 8, 4), 1), None);
        assert_eq!(step(&mut boss, &mut rng, (4300, 1690)), [Event::BossWake]);
    }

    #[test]
    fn it_flies_around_arthur_without_leaving_the_arena() {
        let (mut boss, mut rng) = (Cloud::new(), Rng::new(3));
        let mut sides = [false; 4];
        for _ in 0..3000 {
            step(&mut boss, &mut rng, (4320, 1695));
            let (x, y) = boss.position();
            assert!(ARENA.0.contains(&x) && ARENA.1.contains(&y));
            assert!((x - 4320).abs() < 260, "{x}");
            sides[usize::from(x > 4320) + 2 * usize::from(y > 1695)] = true;
        }
        assert_eq!(sides, [true; 4]);
    }

    #[test]
    fn it_dies_after_thirteen_hits_in_the_eye() {
        let (mut boss, mut rng) = (Cloud::new(), Rng::new(3));
        for _ in 0..80 {
            step(&mut boss, &mut rng, (4320, 1695));
        }
        let mut hits = 0;
        while boss.struck(boss.position(), bounds(0, 0, 8, 4), 1) == Some(true) {
            hits += 1;
            for _ in 0..SAFE {
                step(&mut boss, &mut rng, (4320, 1695));
            }
        }
        assert_eq!(hits, 13);
        for _ in 0..20 {
            step(&mut boss, &mut rng, (4320, 1695));
        }
        assert!(boss.defeated());
    }
}
