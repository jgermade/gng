//! The cloud of smoke of the third stage. It flies around Arthur, stops, and rushes at him. Only
//! its eye can be hurt, and the smoke around it stops weapons.

use crate::{
    actors::{Actor, Kind, World},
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
/// How long it flies around Arthur.
const ORBITS: [u32; 4] = [140, 200, 320, 500];
/// It has 32 directions, clockwise from upwards. It turns to the next one after these frames, and
/// looks again to where it goes after some less.
const DIRECTIONS: i32 = 32;
const TURNS: u32 = 9;
const LOOKS: u32 = 8;
/// The center of its circles is under or over Arthur, at this height. It begins them at this
/// distance to a side, or over or under the center.
const CENTER: i32 = 1664;
const BESIDE: i32 = 150;
const OVER: i32 = 80;
/// It is there when it is this near, and has this height to choose between over and under.
const NEAR: i32 = 8;
const HIGH: i32 = 1680;
/// It waves to the sides from this distance, and up or down when it is closer.
const FAR: i32 = 80;
/// Radius of the small loop, and frames that it takes. The large one is twice that.
const LOOP_TIME: u32 = 154;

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
/// In a rush some puffs go with the eye, and the others stay behind and nearer to its way.
const LAG: usize = 14;
/// Positions that it remembers, for its tail.
const PATH: usize = 27;
const FOLLOW: [usize; 11] = [0, 4, 6, 7, 10, 12, 13, 15, 17, 19, 21];

/// Now and then its smoke turns around the eye in three rings, clockwise. For each one, how many
/// puffs it has, their size, its radius, and what they turn in each frame in 1/64 of a turn.
const RINGS: [(usize, Size, i32, u32); 3] =
    [(4, Small, 24, 3), (12, Medium, 40, 2), (9, Large, 48, 1)];
/// The rings cannot come before this time, nor before this other after the last ones. Then they
/// come in one of so many looks, each 20 frames of a circle, and last up to 5 times this.
const FIRST_RINGS: u32 = 540;
const NEXT_RINGS: u32 = 300;
const RING_LOOKS: u32 = 20;
const RING_CHANCE: u32 = 16;
const RINGS_LAST: u32 = 60;
/// It leaves smoke behind: one puff each so many frames, in a rush and in a circle.
const TRAIL: (u32, u32) = (2, 10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Asleep,
    Gather,
    /// To where the next circle begins.
    Approach(Start),
    /// Around Arthur, for this many frames.
    Orbit(u32),
    /// For this many frames. A rush follows the short ones.
    Pause(u32),
    Rush(Rush),
    Dying,
}

/// Where a circle begins, seen from its center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    Over,
    Under,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rush {
    /// Up or down, with waves to the sides.
    Vertical { up: bool, length: u32 },
    /// To a side, with waves up and down.
    Sideways { right: bool, length: u32 },
    /// A loop around a point in the direction of Arthur.
    Loop { from: i32, large: bool },
}

impl Rush {
    fn length(self) -> u32 {
        match self {
            Self::Vertical { length, .. } | Self::Sideways { length, .. } => length,
            Self::Loop { large, .. } => LOOP_TIME * (1 + u32::from(large)),
        }
    }
}

/// The nearest of its directions.
fn way_to(dx: i32, dy: i32) -> i32 {
    let ahead = |way: &i32| {
        let (x, y) = pace(*way, (UNIT, UNIT));
        i64::from(x) * i64::from(dx) + i64::from(y) * i64::from(dy)
    };
    (0..DIRECTIONS).max_by_key(ahead).unwrap_or(0)
}

/// Speed in one of its directions.
fn pace(way: i32, speed: (i32, i32)) -> (i32, i32) {
    let angle = way * 720 / DIRECTIONS;
    (
        sine(angle) * speed.0 / UNIT,
        sine(angle + 180) * speed.1 / UNIT,
    )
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
    /// One of its directions, and the change of each turn.
    way: i32,
    turn: i32,
    /// Side to which a loop turns.
    clockwise: bool,
    health: u8,
    safe: u32,
    /// Frames that the rings still last, and until they can come again.
    rings: u32,
    calm: u32,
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
            way: 24,
            turn: 1,
            clockwise: false,
            health: HEALTH,
            safe: 0,
            rings: 0,
            calm: FIRST_RINGS,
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

    fn fly(&mut self, vx: i32, vy: i32) {
        (self.body.vx, self.body.vy) = (vx, vy);
        self.body.advance();
        let ends = |r: &std::ops::RangeInclusive<i32>| (px(*r.start()), px(*r.end()));
        let ((left, right), (bottom, top)) = (ends(&ARENA.0), ends(&ARENA.1));
        self.body.x = self.body.x.clamp(left, right);
        self.body.y = self.body.y.clamp(bottom, top);
    }

    /// Goes to where a circle begins, and tells whether it is there.
    fn approach(&mut self, start: Start, target: i32) -> bool {
        let (x, y) = self.body.px();
        let (to_x, to_y) = match start {
            Start::Over => (target, CENTER + OVER),
            Start::Under => (target, CENTER - OVER),
            Start::Left => (target - BESIDE, CENTER),
            Start::Right => (target + BESIDE, CENTER),
        };
        let (dx, dy) = (to_x - x, to_y - y);
        let vertical = matches!(start, Start::Over | Start::Under);
        if if vertical { dx } else { dy }.abs() < NEAR {
            // It goes on to the same side.
            (self.way, self.turn) = match (start, vertical && dx > 0 || !vertical && dy > 0) {
                (Start::Over, true) => (8, 1),
                (Start::Over, false) => (24, -1),
                (Start::Under, true) => (8, -1),
                (Start::Under, false) => (24, 1),
                (Start::Left, true) => (0, 1),
                (Start::Left, false) => (16, -1),
                (Start::Right, true) => (0, -1),
                (Start::Right, false) => (16, 1),
            };
            return true;
        }
        if self.time % LOOKS == 1 {
            self.way = way_to(dx, dy);
        }
        let (vx, vy) = pace(self.way, SPEED);
        self.fly(vx, vy);
        false
    }

    /// A circle that does not mind where Arthur goes.
    fn circle(&mut self) {
        if self.time.is_multiple_of(TURNS) {
            self.way = (self.way + self.turn).rem_euclid(DIRECTIONS);
        }
        let (vx, vy) = pace(self.way, SPEED);
        self.fly(vx, vy);
    }

    /// Where to begin the next circle: over or under Arthur, or at a side, whatever is nearer.
    fn choose_start(&self, w: &mut World) -> Start {
        let (x, y) = self.body.px();
        match w.rng.below(3) {
            0 if x < w.target.0 => Start::Left,
            0 => Start::Right,
            _ if y >= HIGH => Start::Over,
            _ => Start::Under,
        }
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
            // Measured, but for the exact distances where they change.
            let length = match dx.abs() {
                0..=100 => 124,
                101..=170 => 147,
                _ => 138,
            };
            Rush::Sideways {
                right: dx > 0,
                length,
            }
        } else {
            let length = if dy.abs() < 38 { 92 } else { 98 };
            Rush::Vertical { up: dy > 0, length }
        }
    }

    fn rush(&mut self, rush: Rush) {
        let time = self.time as i32;
        let wave = |period: i32, speed: i32| sine(time * 720 / period) * speed / UNIT;
        match rush {
            Rush::Vertical { up, .. } => self.fly(wave(66, 768), if up { 440 } else { -440 }),
            Rush::Sideways { right, .. } => {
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
        if self.rings > 0 {
            self.rings -= 1;
        } else if self.is_solid() {
            self.calm = self.calm.saturating_sub(1);
        }
        self.leave_smoke(w);
        self.path.insert(0, self.body.px());
        self.path.truncate(PATH);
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
                    let start = if w.target.1 < CENTER {
                        Start::Over
                    } else {
                        Start::Under
                    };
                    self.enter(State::Approach(start));
                }
            }
            State::Approach(start) => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                if self.approach(start, w.target.0) {
                    let length = ORBITS[w.rng.below(ORBITS.len() as u32) as usize];
                    self.enter(State::Orbit(changed(length, w.grade.unsigned(0x2_BD4C))));
                }
            }
            State::Orbit(length) => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                self.circle();
                if self.calm == 0
                    && self.time.is_multiple_of(RING_LOOKS)
                    && w.rng.below(RING_CHANCE) == 0
                {
                    self.rings = RINGS_LAST * (1 + w.rng.below(5));
                    self.calm = NEXT_RINGS;
                }
                if self.time >= length {
                    self.enter(State::Pause(SHORT_PAUSE));
                }
            }
            State::Pause(length) => {
                if self.time >= length {
                    if length == SHORT_PAUSE {
                        self.clockwise = w.target.0 > self.body.px().0;
                        let rush = self.choose_rush(w);
                        self.enter(State::Rush(rush));
                    } else {
                        let start = self.choose_start(w);
                        self.enter(State::Approach(start));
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

    /// Puffs that stay where they are, and vanish.
    fn leave_smoke(&self, w: &mut World) {
        let every = match self.state {
            State::Rush(Rush::Vertical { .. } | Rush::Sideways { .. }) => TRAIL.0,
            State::Rush(_) | State::Orbit(_) => TRAIL.1,
            _ => return,
        };
        if self.time.is_multiple_of(every) {
            let mut near = || w.rng.below(49) as i32 - 24;
            let (dx, dy) = (near(), near());
            let (x, y) = self.body.px();
            let smoke = Kind::Effect {
                table: TABLE,
                first: 6,
                last: 11,
                ticks: 3,
            };
            w.spawned.push(Actor::new(smoke, x + dx, y + dy));
        }
    }

    /// Where a puff is while the smoke turns in rings, seen from the eye.
    fn ring(&self, puff: usize) -> Option<(i32, i32, Size)> {
        let mut first = 0;
        for (count, size, radius, speed) in RINGS {
            if puff < first + count {
                let place = 720 * (puff - first) as i32 / count as i32;
                let turned = (self.age * speed % 64) as i32 * 720 / 64;
                let angle = -place - turned;
                let across = sine(angle + 180) * radius / UNIT;
                return Some((across, sine(angle) * radius / UNIT, size));
            }
            first += count;
        }
        None
    }

    /// Puffs that can be touched: position, frame and whether they are large.
    fn puffs(&self) -> impl Iterator<Item = (i32, i32, u16, Size)> + '_ {
        let (x, y) = self.body.px();
        let rushes = matches!(self.state, State::Rush(_));
        PUFFS
            .iter()
            .enumerate()
            .filter_map(move |(i, &(dx, dy, size))| {
                let first = |size| match size {
                    Small => 3,
                    Medium => 6,
                    Large => 9,
                };
                if self.rings > 0 {
                    let (dx, dy, size) = self.ring(i)?;
                    return Some((x + dx, y + dy, first(size), size));
                }
                let trails = rushes && !FOLLOW.contains(&i);
                let (px, py, dx, dy) = if trails {
                    let last = self.path.get(LAG).copied().unwrap_or((x, y));
                    (last.0, last.1, dx / 2, dy / 2)
                } else {
                    (x, y, dx, dy)
                };
                let wobble = |phase: u32| {
                    let angle = (self.age + i as u32 * 7 + phase) % 60 * 12;
                    sine(angle as i32) * 3 / UNIT
                };
                let turn = [0, 1, 2, 2, 1][((self.age / 4 + i as u32) % 5) as usize];
                Some((
                    px + dx + wobble(0),
                    py + dy + wobble(15),
                    turn + first(size),
                    size,
                ))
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
                    self.rings = 0;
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
            view: (4128, 4512),
            rng,
            events: &mut events,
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
        let mut boss = Cloud::new();
        boss.body = Body::at(4320, 1570);
        for _ in 0..=280 {
            boss.time += 1;
            boss.circle();
            // Measured from the beginning of two circles.
            let measured = match boss.time {
                8 => (-24, 0),
                44 => (-116, 34),
                71 => (-144, 84),
                107 => (-112, 150),
                143 => (-18, 183),
                197 => (115, 133),
                _ => continue,
            };
            let (x, y) = boss.position();
            let near = (x - 4320 - measured.0).abs() <= 8 && (y - 1570 - measured.1).abs() <= 8;
            assert!(near, "{}: {} {}", boss.time, x - 4320, y - 1570);
        }
    }

    #[test]
    fn it_begins_a_circle_at_any_side() {
        // From where it chooses each one.
        for (start, end, from) in [
            (Start::Over, (0, 80), [(4200, 1690), (4330, 1740)]),
            (Start::Under, (0, -80), [(4140, 1660), (4400, 1600)]),
            (Start::Left, (-150, 0), [(4200, 1740), (4280, 1580)]),
            (Start::Right, (150, 0), [(4420, 1580), (4330, 1740)]),
        ] {
            for from in from {
                let mut boss = Cloud::new();
                boss.body = Body::at(from.0, from.1);
                loop {
                    boss.time += 1;
                    assert!(boss.time < 200, "{start:?} {from:?}");
                    if boss.approach(start, 4300) {
                        break;
                    }
                }
                let (x, y) = boss.position();
                let off = (x - 4300 - end.0, y - CENTER - end.1);
                assert!(
                    off.0.abs() < 32 && off.1.abs() < 32,
                    "{start:?} {from:?} {off:?}"
                );
            }
        }
    }

    #[test]
    fn rushes_go_as_far_as_in_the_original() {
        let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() <= 8 && (a.1 - b.1).abs() <= 12;
        let right = rush(
            Rush::Sideways {
                right: true,
                length: 124,
            },
            false,
            1660,
        );
        assert!(near(right, (246, -2)), "{right:?}");
        let up = rush(
            Rush::Vertical {
                up: true,
                length: 98,
            },
            false,
            1578,
        );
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

    #[test]
    fn its_smoke_turns_in_rings() {
        let mut boss = Cloud::new();
        boss.body = Body::at(4300, 1660);
        boss.enter(State::Orbit(500));
        boss.rings = 60;
        let place = |boss: &Cloud, i: usize| {
            let (x, y, _, _) = boss.puffs().nth(i).unwrap();
            (x - 4300, y - 1660)
        };
        assert_eq!(boss.puffs().count(), 25);
        for (i, radius) in [(0, 24), (3, 24), (4, 40), (15, 40), (16, 48), (24, 48)] {
            let (x, y) = place(&boss, i);
            assert!(
                (x * x + y * y - radius * radius).abs() < 150,
                "{i}: {x} {y}"
            );
        }
        // Measured: the outer ring takes 64 frames, and the others 32 and 21.
        assert!(place(&boss, 16).0 > 45);
        boss.age = 16;
        assert!(place(&boss, 16).1 < -45);
        assert!(place(&boss, 4).0 < -37);
    }
}
