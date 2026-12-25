//! The cloud of smoke of the third stage. It flies around Arthur, stops, and rushes at him. Only
//! its eye can be hurt, and the smoke around it stops weapons.

use crate::{
    actors::World,
    game::Event,
    physics::{bounds, overlap, Body},
    px,
    rank::changed,
    sine,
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
/// It is faster sideways, so its circles around Arthur are wider than they are tall.
const SPEED: (i32, i32) = (768, 512);
/// Frames that it stops before and after a rush.
const SHORT_PAUSE: u32 = 18;
const LONG_PAUSE: u32 = 45;
/// Shortest flight around Arthur, and how much longer it can be.
const ORBIT: (u32, u32) = (170, 200);
/// It waves to the sides from this distance, and up or down when it is closer.
const FAR: i32 = 80;
/// Radius of the small loop, and frames that it takes. The large one is twice that.
const LOOP_TIME: u32 = 157;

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
    /// For this many frames. A rush follows the short ones.
    Pause(u32),
    Rush(Rush),
    Dying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rush {
    /// Up or down, with waves to the sides.
    Vertical { up: bool },
    /// To a side, with waves up and down.
    Sideways { right: bool },
    /// A loop around a point in the direction of Arthur.
    Loop { from: i32, large: bool },
}

impl Rush {
    fn length(self) -> u32 {
        match self {
            Self::Vertical { .. } => 99,
            Self::Sideways { right: true } => 126,
            Self::Sideways { right: false } => 147,
            Self::Loop { large, .. } => LOOP_TIME * (1 + u32::from(large)),
        }
    }
}

/// Heading, in half degrees, closest to a direction.
fn heading_of(dx: i32, dy: i32) -> i32 {
    let ahead =
        |a: &i32| i64::from(sine(a + 180)) * i64::from(dx) + i64::from(sine(*a)) * i64::from(dy);
    (0..720).step_by(4).max_by_key(ahead).unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct Cloud {
    state: State,
    body: Body,
    time: u32,
    age: u32,
    /// Direction of its flight in half degrees, and side to which a loop turns.
    heading: i32,
    clockwise: bool,
    /// Side to which it circles, or 0 while it goes straight.
    turn: i32,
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
            turn: 0,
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
        self.turn = 0;
    }

    fn fly(&mut self, vx: i32, vy: i32) {
        (self.body.vx, self.body.vy) = (vx, vy);
        self.body.advance();
        let ends = |r: &std::ops::RangeInclusive<i32>| (px(*r.start()), px(*r.end()));
        let ((left, right), (bottom, top)) = (ends(&ARENA.0), ends(&ARENA.1));
        self.body.x = self.body.x.clamp(left, right);
        self.body.y = self.body.y.clamp(bottom, top);
    }

    /// Goes straight until Arthur is at a side, and then circles towards that side.
    fn circle(&mut self, target: (i32, i32)) {
        let (x, y) = self.body.px();
        let (dx, dy) = (i64::from(target.0 - x), i64::from(target.1 - y));
        let (cos, sin) = (
            i64::from(sine(self.heading + 180)),
            i64::from(sine(self.heading)),
        );
        if self.turn == 0 && cos * dx + sin * dy <= 0 {
            self.turn = if cos * dy > sin * dx { 1 } else { -1 };
        }
        // 1.25 degrees per frame.
        let turn = self.turn * (2 + self.time as i32 % 2);
        self.heading = (self.heading + turn).rem_euclid(720);
        self.fly(
            sine(self.heading + 180) * SPEED.0 / UNIT,
            sine(self.heading) * SPEED.1 / UNIT,
        );
    }

    fn choose_rush(&self, w: &mut World) -> Rush {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        if w.rng.below(2) == 0 {
            // It turns clockwise when Arthur is at its right.
            let side = if dx > 0 { 180 } else { -180 };
            Rush::Loop {
                from: heading_of(dx, dy) + side,
                large: w.rng.below(5) == 0,
            }
        } else if dx.abs() >= FAR {
            Rush::Sideways { right: dx > 0 }
        } else {
            Rush::Vertical { up: dy > 0 }
        }
    }

    fn rush(&mut self, rush: Rush) {
        let time = self.time as i32;
        let wave = |period: i32, speed: i32| sine(time * 720 / period) * speed / UNIT;
        match rush {
            Rush::Vertical { up } => self.fly(wave(66, 768), if up { 440 } else { -440 }),
            Rush::Sideways { right } => {
                self.fly(if right { 512 } else { -512 }, -wave(66, 512));
            }
            Rush::Loop { from, .. } => {
                let turn = time * 720 / rush.length() as i32;
                // The point of the loop is at its right when it goes clockwise.
                let angle = if self.clockwise {
                    from - turn
                } else {
                    from + turn
                };
                self.fly(sine(angle + 180) * 512 / UNIT, sine(angle) * 512 / UNIT);
            }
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
                    self.enter(State::Orbit(240));
                }
            }
            State::Orbit(length) => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                self.circle(w.target);
                if self.time >= length {
                    self.enter(State::Pause(SHORT_PAUSE));
                }
            }
            State::Pause(length) => {
                if self.time >= length {
                    let (x, y) = self.body.px();
                    if length == SHORT_PAUSE {
                        self.clockwise = w.target.0 > x;
                        let rush = self.choose_rush(w);
                        self.enter(State::Rush(rush));
                    } else {
                        // Around Arthur, in any direction.
                        let (dx, dy) = (x - w.target.0, y - w.target.1);
                        let side = if w.rng.below(2) == 0 { 1 } else { -1 };
                        self.heading = heading_of(-dy * side, dx * side);
                        let shortest = changed(ORBIT.0, w.grade.unsigned(0x2_BD4C));
                        self.enter(State::Orbit(shortest + w.rng.below(ORBIT.1)));
                    }
                }
            }
            State::Rush(rush) => {
                if self.time % 30 == 1 {
                    w.events.push(Event::CloudRushes);
                }
                self.rush(rush);
                if self.time >= rush.length() {
                    self.enter(State::Pause(LONG_PAUSE));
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
        let rushes = matches!(self.state, State::Rush(_));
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
            grade: crate::rank::tests::grade(),
            rules: crate::actors::ChestRules {
                halfway: false,
                cannon: false,
            },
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

    /// Runs one rush from a place and gives how far it went.
    fn rush(rush: Rush, clockwise: bool, bottom: i32) -> (i32, i32) {
        let mut boss = Cloud::new();
        boss.body = Body::at(4320, bottom);
        boss.clockwise = clockwise;
        boss.enter(State::Rush(rush));
        for _ in 0..rush.length() {
            boss.time += 1;
            boss.rush(rush);
        }
        let (x, y) = boss.position();
        (x - 4320, y - bottom)
    }

    #[test]
    fn its_circles_are_as_large_as_in_the_original() {
        let target = (4320, 1690);
        let mut boss = Cloud::new();
        boss.body = Body::at(4351, 1569);
        boss.heading = 376;
        let mut places = Vec::new();
        for time in 0..345 {
            boss.time = time;
            boss.circle(target);
            places.push(boss.position());
        }
        let left = places.iter().map(|p| p.0 - target.0).min().unwrap();
        let right = places.iter().map(|p| p.0 - target.0).max().unwrap();
        let top = places.iter().map(|p| p.1 - target.1).max().unwrap();
        // Measured: from -140 to 133, and up to 59.
        assert!(
            (left + 140).abs() < 15 && (right - 133).abs() < 15,
            "{left} {right}"
        );
        assert!((top - 59).abs() < 15, "{top}");
    }

    #[test]
    fn rushes_go_as_far_as_in_the_original() {
        let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() <= 8 && (a.1 - b.1).abs() <= 12;
        let right = rush(Rush::Sideways { right: true }, false, 1660);
        assert!(near(right, (246, -2)), "{right:?}");
        let up = rush(Rush::Vertical { up: true }, false, 1578);
        assert!(near(up, (61, 169)), "{up:?}");
        for (clockwise, large) in [(true, false), (false, false)] {
            let end = rush(Rush::Loop { from: 180, large }, clockwise, 1660);
            assert!(near(end, (0, 0)), "{end:?}");
        }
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
