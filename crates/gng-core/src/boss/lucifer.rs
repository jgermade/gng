//! The last boss, a giant on a throne. His body is part of the backdrop: only his head, his arms
//! and his legs are sprites. His hands throw rays at Arthur, and the strong ones break the floor.
//! When he is hit he may throw a stronger one from his mouth.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap, Block},
    px,
    rank::{changed, Grade},
    stage6::{Floor, PIECES as FLOOR_PIECES, TOP as FLOOR_TOP},
    Image, Sprite,
};
use gng_rom::sprite::Bounds;

const TABLE: u32 = 0x5_360A;
const SOUL: u32 = 0x5_402A;
const SMOKE: u32 = 0x3_4CF6;

const HEALTH: u8 = 14;
/// Frames before he can be hurt again.
const SAFE: u32 = 8;
const HEAD: (i32, i32) = (384, 208);
/// Everything on his left side is a mirror image of the right one.
const MIDDLE: i32 = 384;

/// Shoulder of an arm, and place of its hand for each picture of the arm, from this one.
const SHOULDER: (i32, i32) = (336, 192);
const FIRST_ARM: u16 = 14;
const HANDS: [(i32, i32); 8] = [
    (288, 152),
    (272, 160),
    (276, 172),
    (280, 200),
    (296, 208),
    (312, 208),
    (320, 196),
    (320, 176),
];
/// An arm that rests: its picture, and place and picture of its hand.
const RESTS: (u16, (i32, i32), u16) = (13, (308, 148), 23);

/// Everything that an arm does takes this time: it goes to another place, opens its hand, points
/// and gathers a ray. Then it begins again, even if the ray has not left yet.
const TURN: u32 = 101;
const OPENS: u32 = 40;
/// Frames that the hand of each arm is open before pointing, and that it points.
const WAITS: [u32; 2] = [10, 20];
const POINTS: u32 = 40;
const STRONG_POINTS: u32 = 47;
/// Frames of a ball before the ray leaves.
const GATHERS: u32 = 51;
/// Frames of each step to another place, for a slow and a quick move.
const STEP: u32 = 14;
const QUICK_STEP: u32 = 9;
/// Both arms rest at the beginning, and rise at these moments.
const RISES: [u32; 2] = [2, 617];
/// The first two rays of the left arm are always the same strong ones, which do not break the
/// floor: their directions, and the frames that this arm waits more than usual.
const OPENING: [usize; 2] = [0, 1];
const OPENING_WAITS: [u32; 2] = [10, 0];
const FIRST_TURN: u32 = 103;

/// Another place for an arm: chance in 16, and steps in [`HANDS`].
struct Move {
    chance: u32,
    steps: u32,
    back: bool,
    quick: bool,
}
const fn slow(chance: u32, back: bool) -> Move {
    Move {
        chance,
        steps: 2,
        back,
        quick: false,
    }
}
const fn quick(chance: u32, steps: u32, back: bool) -> Move {
    Move {
        chance,
        steps,
        back,
        quick: true,
    }
}
/// An arm stops in four places. From each one it goes to any of the others.
const MOVES: [[Move; 3]; 4] = [
    [slow(8, false), quick(5, 4, false), slow(3, true)],
    [slow(7, true), slow(7, false), quick(2, 4, false)],
    [quick(4, 4, true), slow(6, true), slow(6, false)],
    [slow(7, false), quick(2, 4, true), quick(7, 2, true)],
];

/// Chances in 16 of a ray to go one direction aside: to each side, and from the ends.
const STRAYS: u32 = 4;
const STRAYS_IN: u32 = 6;

/// One of these many times that a hand opens its ray is strong, up to some of them in the fight.
const STRONG_EACH: u32 = 5;
const STRONG_RAYS: u32 = 3;
/// Piece of the floor that a strong ray breaks, for each arm, place and direction from the left.
/// Without any the ray is a thin one.
const TARGETS: [[[usize; 7]; 4]; 2] = [
    [
        [0, 0, 4, 6, 8, 10, 13],
        [0, 0, 4, 6, 9, 11, 0],
        [0, 0, 5, 7, 10, 12, 0],
        [0, 5, 6, 8, 9, 11, 14],
    ],
    [
        [6, 9, 11, 13, 15, 0, 0],
        [0, 8, 10, 13, 15, 0, 0],
        [0, 7, 9, 12, 14, 0, 0],
        [5, 8, 10, 11, 13, 14, 0],
    ],
];
/// The second piece of a ray breaks the floor at this height, this is seen a bit
/// later, and heard after that.
const BREAKS_AT: i32 = 80;
const CRACK_DELAY: u32 = 2;
const NOISE_DELAY: u32 = 8;

/// Directions of the rays, from the left to the right: speed, picture, place from the hand,
/// picture of the hand, and box (x, y, half width and half height).
struct Course {
    speed: (i32, i32),
    ray: u16,
    from: (i32, i32),
    hand: u16,
    harm: (i32, i32, i32, i32),
}
const fn course(
    speed: (i32, i32),
    ray: u16,
    from: (i32, i32),
    hand: u16,
    harm: (i32, i32, i32, i32),
) -> Course {
    Course {
        speed,
        ray,
        from,
        hand,
        harm,
    }
}
/// As seen by the hand on the left of the screen. The other one mirrors them.
const COURSES: [Course; 7] = [
    course((-1052, -524), 0, (-40, -16), 27, (-16, 0, 8, 4)),
    course((-832, -832), 1, (-16, -16), 28, (-16, -16, 8, 8)),
    course((-524, -1052), 2, (-8, -16), 29, (-8, -16, 2, 12)),
    course((0, -1177), 3, (0, -16), 30, (0, -16, 2, 16)),
    course((524, -1052), 2, (16, -18), 31, (8, -16, 2, 12)),
    course((832, -832), 1, (20, -16), 32, (16, -16, 8, 8)),
    course((1052, -524), 0, (32, -12), 33, (16, 0, 8, 4)),
];
const DOWN: usize = 3;
/// Table with the speed of a ray for each rank.
const RAY_SPEEDS: u32 = 0x5_272E;

/// First pictures of the thin and the strong rays, and of the tips of these.
const THIN: u16 = 48;
const STRONG: u16 = 52;
const TIP: u16 = 56;
/// A ray has three pieces, with these frames between them.
const PIECES: u32 = 3;
const PIECE_GAP: u32 = 5;
/// Rays disappear at this height, under the floor.
const BOTTOM: i32 = -16;

/// Pictures of a hand: closed, open, and how far the burning ones are from the others.
const CLOSED: u16 = 24;
const OPEN: u16 = 25;
const BURNS: u16 = 40;

/// Frames that he leans to throw a ray from his mouth, and when it leaves. He does it when a hit
/// leaves him with this health or less, once for each number.
const LEANS: u32 = 80;
const MOUTH_SHOOTS: u32 = 61;
const MOUTH: (i32, i32) = (384, 192);
const LEANS_AT: [u8; 3] = [8, 2, 2];

/// Pictures of his head after a hit, and frames of each one and of all.
const HURT_HEADS: [u16; 3] = [5, 6, 4];
const HURT_HEAD: u32 = 2;
const HURTS: u32 = 18;

/// A leg moves in this time. Between two of them there is one of two waits, the short one with
/// a chance in 16.
const WALK: u32 = 101;
const REST: [u32; 2] = [161, 101];
const SHORT_REST: u32 = 6;
const FIRST_REST: u32 = 2;
/// Frames when a foot leaves the floor, is up, goes down and lands.
const FOOT: [u32; 4] = [10, 21, 82, 93];
/// Chance in 16 to land in the other place, from the far one and from the near one.
const CROSSES: [u32; 2] = [6, 10];

/// When the floor behind Arthur sinks, and its noises before that.
const SINKS: u32 = 220;
const SINK_NOISES: [u32; 3] = [158, 160, 162];
/// He looks down at Arthur between these places, moving his jaw, and aside out of them.
const UNDER: std::ops::Range<i32> = 320..448;
const JAW: u32 = 9;

/// Frames of his death: when his head goes, when souls begin to fly, and when all is dark.
const HEAD_GOES: u32 = 83;
const SOULS: u32 = 126;
pub const DIES: u32 = 276;

#[derive(Debug, Clone)]
struct Arm {
    /// Place in [`HANDS`] where its move began, and the move. It ends in an odd one.
    from: usize,
    steps: u32,
    back: bool,
    quick: bool,
    time: u32,
    /// Its hand is open.
    opens: bool,
    /// The next ray is strong.
    strong: bool,
    ball: Option<Ball>,
    /// It has not moved, or it is rising.
    rests: bool,
    rises: bool,
    /// Rays that it has thrown of the ones in [`OPENING`].
    opening: usize,
}

/// A ray before it leaves the hand.
#[derive(Debug, Clone, Copy)]
struct Ball {
    time: u32,
    /// Direction as in [`COURSES`].
    course: usize,
    /// Piece of the floor that it will break, if it is strong.
    target: Option<usize>,
    strong: bool,
    /// Where the hand was.
    hand: (i32, i32),
}

#[derive(Debug, Clone, Copy)]
struct Leg {
    /// Its foot is far from the other one, and it will be there after this move.
    out: bool,
    lands_out: bool,
    time: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
struct Ray {
    /// In 1/256 of a pixel.
    at: (i32, i32),
    speed: (i32, i32),
    image: u16,
    harm: (i32, i32, i32, i32),
    waits: u32,
    breaks: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Lucifer {
    arms: [Arm; 2],
    legs: [Leg; 2],
    rays: Vec<Ray>,
    leans: Option<u32>,
    leant: usize,
    /// Frames since the last hit.
    hurt: Option<u32>,
    /// Times that a hand opened since the last strong ray, and how many of these there were.
    count: u32,
    strong: u32,
    /// Pieces of the floor that no other ray will break.
    taken: [bool; FLOOR_PIECES],
    /// Pieces that will break: frames left and number.
    cracks: Vec<(u32, usize)>,
    /// Frames until each noise of the floor.
    noises: Vec<u32>,
    /// Frames until a leg moves, and the next one if it is known.
    walks: u32,
    next_leg: Option<usize>,
    health: u8,
    safe: u32,
    time: u32,
    dead: Option<u32>,
    floor: Floor,
    /// Where Arthur is.
    target: i32,
    /// Smoke that will come out of the holes: frames left and place.
    smoke: Vec<(u32, (i32, i32))>,
}

fn mirror(x: i32, right: bool) -> i32 {
    if right {
        2 * MIDDLE - x
    } else {
        x
    }
}

impl Arm {
    /// Steps done of its move.
    fn step(&self) -> u32 {
        let frames = if self.quick { QUICK_STEP } else { STEP };
        ((self.time + 1) / frames).min(self.steps)
    }

    /// Place in [`HANDS`], or nothing if it is still where it rested.
    fn at(&self) -> Option<usize> {
        let step = self.step() as usize;
        if self.rests || self.rises && step == 0 {
            return None;
        }
        let places = HANDS.len();
        Some(match self.back {
            // The first step of the arm that rests goes to the first place.
            _ if self.rises => step - 1,
            true => (self.from + places - step) % places,
            false => (self.from + step) % places,
        })
    }

    fn hand(&self) -> (i32, i32) {
        self.at().map_or(RESTS.1, |at| HANDS[at])
    }

    /// Chooses its next place.
    fn turn(&mut self, chance: u32) {
        let from = self.at().unwrap_or(1);
        let mut left = chance;
        let next = MOVES[from / 2]
            .iter()
            .find(|m| {
                let here = left < m.chance;
                left = left.saturating_sub(m.chance);
                here
            })
            .unwrap_or(&MOVES[from / 2][0]);
        self.from = from;
        (self.steps, self.back, self.quick) = (next.steps, next.back, next.quick);
        self.time = 0;
        self.rises = false;
    }
}

/// Direction from a place to Arthur, from the left to the right, unless he is too high.
fn aim(from: (i32, i32), target: (i32, i32)) -> Option<usize> {
    let (left, down) = (from.0 - target.0, from.1 - target.1);
    if down <= 0 {
        return None;
    }
    // A turn has 256 parts, and straight down is the middle.
    let side = left.abs();
    let part = if side < down {
        32 * side / down
    } else {
        64 - 32 * down / side
    };
    let part = 128 + if left > 0 { part } else { -part };
    let from_right = (part + 4) / 16 - 5;
    usize::try_from(6 - from_right).ok().filter(|a| *a < 7)
}

/// Rays do not always go where they should.
fn stray(aim: usize, chance: u32) -> usize {
    match (aim, chance) {
        (0, ..STRAYS_IN) => 1,
        (6, ..STRAYS_IN) => 5,
        (0 | 6, _) => aim,
        (_, ..STRAYS) => aim - 1,
        (_, STRAYS..8) => aim + 1,
        _ => aim,
    }
}

impl Lucifer {
    pub fn new() -> Self {
        let arm = |opening| Arm {
            from: 0,
            steps: 0,
            back: false,
            quick: false,
            time: 0,
            opens: false,
            strong: false,
            ball: None,
            rests: true,
            rises: false,
            opening,
        };
        let leg = Leg {
            out: true,
            lands_out: true,
            time: None,
        };
        Self {
            arms: [arm(0), arm(OPENING.len())],
            legs: [leg; 2],
            rays: Vec::new(),
            leans: None,
            leant: 0,
            hurt: None,
            count: 0,
            strong: 0,
            taken: [false; FLOOR_PIECES],
            cracks: Vec::new(),
            noises: Vec::new(),
            walks: 0,
            next_leg: None,
            health: HEALTH,
            safe: 0,
            time: 0,
            dead: None,
            floor: Floor::new(),
            target: 0,
            smoke: Vec::new(),
        }
    }

    pub fn defeated(&self) -> bool {
        self.dead.is_some_and(|dead| dead >= DIES)
    }

    /// Frames since his death.
    pub fn dead(&self) -> Option<u32> {
        self.dead
    }

    pub fn position(&self) -> (i32, i32) {
        HEAD
    }

    pub fn floor(&self) -> &Floor {
        &self.floor
    }

    fn shoot(
        &mut self,
        at: (i32, i32),
        course: &Course,
        right: bool,
        image: (u16, u16),
        breaks: Option<usize>,
        grade: Grade,
    ) {
        let side = if right { -1 } else { 1 };
        let (x, y, hw, hh) = course.harm;
        let speed = |v: i32| v * grade.scale(RAY_SPEEDS) / 256;
        for i in 0..PIECES {
            let first = i == 0;
            self.rays.push(Ray {
                at: (px(at.0), px(at.1)),
                speed: (side * speed(course.speed.0), speed(course.speed.1)),
                image: course.ray + if first { image.1 } else { image.0 },
                harm: (side * x, y, hw, hh),
                waits: i * PIECE_GAP,
                breaks: breaks.filter(|_| i == 1),
            });
        }
    }

    fn step_arm(&mut self, w: &mut World, right: bool) {
        let i = usize::from(right);
        let arm = &mut self.arms[i];
        if arm.rests {
            // The second one rests less when the game is harder.
            let rest = if right {
                changed(RISES[i], w.grade.word(0x5_205A, 2))
            } else {
                RISES[i]
            };
            if self.time < rest {
                return;
            }
            arm.rests = false;
            arm.rises = true;
            (arm.steps, arm.time) = (2, 0);
        } else {
            arm.time += 1;
            let (turn, chance) = match arm.opening {
                // The first move is known.
                1 => (FIRST_TURN, 0),
                _ => (TURN, w.rng.below(16)),
            };
            if arm.time >= turn {
                arm.turn(chance);
            }
        }
        let opening = OPENING.get(arm.opening).copied();
        arm.opens |= arm.time == OPENS;
        if arm.time == OPENS && opening.is_none() {
            self.count += 1;
            arm.strong = self.count == STRONG_EACH && self.strong < STRONG_RAYS;
            if arm.strong {
                self.strong += 1;
                self.count = 0;
            }
        }
        let extra = OPENING_WAITS.get(arm.opening).unwrap_or(&0);
        if arm.time == OPENS + WAITS[i] + extra {
            arm.opens = false;
            let hand = arm.hand();
            let hand = (mirror(hand.0, right), hand.1);
            let chance = w.rng.below(16);
            let aimed = opening.or_else(|| Some(stray(aim(hand, w.target)?, chance)));
            let place = arm.at().unwrap_or(1) / 2;
            let target = aimed
                .filter(|_| arm.strong)
                .map(|a| TARGETS[i][place][a])
                .filter(|t| *t > 0 && !self.taken[*t]);
            if let Some(target) = target {
                self.taken[target - 1..=target + 1].fill(true);
            } else if arm.strong {
                // The next one will be strong.
                self.strong -= 1;
                self.count = STRONG_EACH - 1;
            }
            arm.ball = aimed.map(|a| Ball {
                time: 0,
                course: if right { 6 - a } else { a },
                target,
                strong: target.is_some() || opening.is_some(),
                hand,
            });
            arm.opening += usize::from(opening.is_some());
        }
        let Some(ball) = &mut arm.ball else { return };
        ball.time += 1;
        if ball.time == 2 {
            w.events.push(Event::RayGathers);
        }
        if ball.time > GATHERS {
            let ball = *ball;
            arm.ball = None;
            let image = if ball.strong {
                (STRONG, TIP)
            } else {
                (THIN, THIN)
            };
            let course = &COURSES[ball.course];
            self.shoot(
                ball.place(right),
                course,
                right,
                image,
                ball.target,
                w.grade,
            );
        }
    }

    /// The legs move in pairs: any of them, and then the other one.
    fn step_legs(&mut self, w: &mut World) {
        for leg in &mut self.legs {
            leg.time = leg.time.map(|t| t + 1);
            if leg.time == Some(FOOT[3]) {
                (leg.time, leg.out) = (None, leg.lands_out);
            }
        }
        let short = w.rng.below(16) < SHORT_REST;
        let rest = REST[usize::from(short)];
        if self.time == 1 {
            self.walks = FIRST_REST + rest;
        }
        self.walks -= 1;
        if self.walks > 0 {
            return;
        }
        let i = match self.next_leg.take() {
            Some(i) => i,
            None => {
                let i = w.rng.below(2) as usize;
                self.next_leg = Some(1 - i);
                i
            }
        };
        let leg = &mut self.legs[i];
        let crosses = w.rng.below(16) < CROSSES[usize::from(!leg.out)];
        leg.lands_out = leg.out != crosses;
        leg.time = Some(0);
        self.walks = WALK + rest;
    }

    fn step_rays(&mut self) {
        let mut hits = Vec::new();
        for ray in &mut self.rays {
            if ray.waits > 0 {
                ray.waits -= 1;
                continue;
            }
            ray.at.0 += ray.speed.0;
            ray.at.1 += ray.speed.1;
            if ray.at.1 <= px(BREAKS_AT) {
                hits.extend(ray.breaks.take());
            }
        }
        self.rays.retain(|r| r.at.1 > px(BOTTOM));
        if self.dead.is_some() {
            return;
        }
        self.cracks
            .extend(hits.into_iter().map(|i| (CRACK_DELAY, i)));
        for (wait, _) in &mut self.cracks {
            *wait -= 1;
        }
        while let Some(i) = self.cracks.iter().position(|c| c.0 == 0) {
            let (_, piece) = self.cracks.remove(i);
            self.noises.push(NOISE_DELAY);
            self.break_floor(Floor::center(piece));
        }
    }

    fn break_floor(&mut self, x: i32) {
        let Some(center) = self.floor.strike(x) else {
            return;
        };
        for (wait, dx, y) in [(2, 12, 42), (18, -6, 18), (34, -15, 35)] {
            self.smoke.push((wait, (center + dx, y)));
        }
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        self.target = w.target.0;
        self.floor.step();
        for wait in &mut self.noises {
            *wait -= 1;
        }
        if self.noises.contains(&0) || SINK_NOISES.contains(&self.time) {
            w.events.push(Event::FloorBreaks);
        }
        self.noises.retain(|n| *n > 0);
        if self.time == SINKS {
            for x in Floor::sinking() {
                self.break_floor(x);
            }
        }
        self.safe = self.safe.saturating_sub(1);
        for (wait, at) in &mut self.smoke {
            *wait -= 1;
            if *wait == 0 {
                w.spawned.push(burst(SMOKE, (0, 3), 10, *at));
            }
        }
        self.smoke.retain(|s| s.0 > 0);
        self.step_rays();
        if let Some(dead) = &mut self.dead {
            *dead += 1;
            let dead = *dead;
            self.burn(w, dead);
            return;
        }
        self.step_arm(w, false);
        self.step_arm(w, true);
        self.step_legs(w);
        self.hurt = self.hurt.map(|t| t + 1).filter(|t| *t <= HURTS);
        if let Some(leans) = &mut self.leans {
            *leans += 1;
            match *leans {
                2 => w.events.push(Event::RayGathers),
                MOUTH_SHOOTS => {
                    // It does not break the floor.
                    self.shoot(MOUTH, &COURSES[DOWN], false, (STRONG, TIP), None, w.grade);
                }
                LEANS => self.leans = None,
                _ => {}
            }
        }
        // The sound goes on while a ray comes out.
        let leaves = |r: &Ray| r.at.1 > px(FLOOR_TOP + 40);
        if self.time.is_multiple_of(8) && self.rays.iter().any(leaves) {
            w.events.push(Event::RayFlies);
        }
    }

    /// Fire all over him, and the souls that he had.
    fn burn(&mut self, w: &mut World, dead: u32) {
        if dead > DIES - 40 {
            return;
        }
        let mut place = || (285 + w.rng.below(200) as i32, 56 + w.rng.below(165) as i32);
        let mut fires = Vec::new();
        if dead > 20 && dead.is_multiple_of(2) {
            fires.push(burst(TABLE, (60, 64), 6, place()));
        }
        if dead > 35 && dead.is_multiple_of(5) {
            fires.push(burst(TABLE, (74, 78), 3, place()));
        }
        if dead > SOULS && dead.is_multiple_of(12) {
            let at = place();
            let side = (at.0 - MIDDLE).signum() * w.rng.below(512) as i32;
            let soul = Actor::new(Kind::Soul, at.0, at.1).moving(side, 640);
            fires.push(soul);
        }
        w.spawned.extend(fires);
        if dead == 1 {
            w.events.push(Event::LuciferDies);
        } else if dead > 10 && dead.is_multiple_of(8) {
            w.events.push(Event::BossDie);
        }
    }

    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        if self.dead.is_some() || !overlap(HEAD, bounds(0, 8, 24, 24), at, shot) {
            return None;
        }
        // Nothing hurts him while he leans.
        if self.leans.is_some() {
            return Some(false);
        }
        if self.safe == 0 {
            self.safe = SAFE;
            self.health = self.health.saturating_sub(power);
            if self.health == 0 {
                self.dead = Some(0);
            } else if LEANS_AT.get(self.leant).is_some_and(|h| self.health <= *h) {
                self.leant += 1;
                self.leans = Some(0);
                self.hurt = None;
            } else {
                self.hurt = Some(0);
            }
        }
        Some(true)
    }

    pub fn harms(&self, at: (i32, i32), hurt: Bounds) -> bool {
        if self.dead.is_some() {
            return false;
        }
        let touches = |place, (x, y, hw, hh)| overlap(place, bounds(x, y, hw, hh), at, hurt);
        let hand = |right: bool| {
            let (x, y) = self.arms[usize::from(right)].hand();
            touches((mirror(x, right), y), (0, 0, 12, 12))
        };
        touches(HEAD, (0, 8, 24, 24))
            || hand(false)
            || hand(true)
            || self
                .rays
                .iter()
                .any(|r| r.waits == 0 && touches((r.at.0 >> 8, r.at.1 >> 8), r.harm))
    }

    /// Picture of a leg, and place of its foot.
    fn leg(&self, right: bool) -> (u16, (i32, i32)) {
        let leg = self.legs[usize::from(right)];
        let picture = match leg.time.unwrap_or(0) {
            t if t < FOOT[0] => 8 + 4 * u16::from(!leg.out),
            t if t < FOOT[1] => 65 + u16::from(!leg.out),
            t if t < FOOT[2] => 10,
            _ if leg.out || leg.lands_out => 9,
            _ => 11,
        };
        let foot = match picture {
            8 => (320, 64),
            9 | 65 => (320, 88),
            10 | 66 => (352, 112),
            11 => (344, 96),
            _ => (352, 64),
        };
        (picture, foot)
    }

    /// The feet and the knees are solid, but only feet on the floor stop Arthur from other sides
    /// than the top. They are always in the same order.
    pub fn legs(&self) -> impl Iterator<Item = Block> + '_ {
        const FLOOR: i32 = 64;
        /// Ends of a left foot and of its knee, from the place of the foot, and height of the
        /// knee over the foot.
        const FOOT: (i32, i32) = (-27, 12);
        const KNEE: (i32, i32) = (-19, 20);
        /// In this picture the left knee is shorter. The right one is not.
        const SHORT: (u16, i32) = (9, -11);
        const TALL: i32 = 64;
        const THICK: i32 = 16;
        let there = [false, true].into_iter().filter(|_| !self.defeated());
        there.flat_map(|right| {
            let (picture, (x, y)) = self.leg(right);
            let mut knee = KNEE;
            if (picture, right) == (SHORT.0, false) {
                knee.0 = SHORT.1;
            }
            [(FOOT, 0), (knee, TALL)].map(|((from, to), over)| {
                let ends = [mirror(x + from, right), mirror(x + to, right)];
                let top = y + over;
                Block {
                    left: ends[0].min(ends[1]),
                    right: ends[0].max(ends[1]),
                    bottom: top - THICK,
                    top,
                    platform: over > 0 || y > FLOOR,
                    only_arthur: true,
                    ..Block::default()
                }
            })
        })
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        let mut draw = |(x, y): (i32, i32), flip, frame| {
            out.push(Sprite {
                x,
                y,
                flip,
                image: Image::Table(TABLE, frame),
            });
        };
        if self.defeated() {
            return;
        }
        for right in [false, true] {
            let at = |(x, y)| (mirror(x, right), y);
            let (leg, foot) = self.leg(right);
            draw(at((368, 104)), right, leg);
            draw(at(foot), right, 7);
        }
        // What the hands do.
        for right in [false, true] {
            let at = |(x, y)| (mirror(x, right), y);
            let arm = &self.arms[usize::from(right)];
            let shoulder = arm.at().map_or(RESTS.0, |at| FIRST_ARM + at as u16);
            draw(at(SHOULDER), right, shoulder);
            let hand = match arm.ball {
                _ if arm.rests => RESTS.2,
                Some(Ball {
                    time,
                    strong,
                    course,
                    ..
                }) if time <= if strong { STRONG_POINTS } else { POINTS } => {
                    let burns = strong && time / 4 % 2 == 1;
                    COURSES[course].hand + if burns { BURNS } else { 0 }
                }
                None if arm.opens => OPEN,
                _ => CLOSED,
            };
            draw(at(arm.hand()), right, hand);
        }
        // His head burns when he dies.
        let under = UNDER.contains(&self.target);
        let head = match (self.dead, self.leans) {
            (Some(dead), _) => (dead < HEAD_GOES && dead % 4 < 2).then_some(4),
            (None, Some(_)) => Some(2),
            _ if self.hurt.is_some_and(|t| t == 1 || t > 0 && under) => {
                let time = self.hurt.map_or(0, |t| (t - 1) / HURT_HEAD);
                Some(HURT_HEADS[time as usize % HURT_HEADS.len()])
            }
            _ if under => Some(1 + (self.time / JAW % 2) as u16),
            _ => Some(3),
        };
        if let Some(head) = head {
            draw(HEAD, head == 3 && self.target >= UNDER.end, head);
        }
        if self.dead.is_some() {
            return self.draw_rays(out);
        }
        if let Some(leans) = self.leans.filter(|t| (2..MOUTH_SHOOTS).contains(t)) {
            let frame = match leans {
                ..47 => 34 + (leans / 5 % 3) as u16,
                47..52 => 37,
                52..57 => 38,
                _ => 39,
            };
            draw(MOUTH, false, frame);
        }
        for right in [false, true] {
            let Some(ball) = self.arms[usize::from(right)].ball else {
                continue;
            };
            let bright = if ball.strong { 47 } else { 46 };
            let frame = match ball.time.checked_sub(2) {
                None => continue,
                Some(0..5) => 40,
                Some(5..11) => 41,
                Some(11..17) => 42,
                Some(17..23) => 44,
                Some(23..29) => 45,
                Some(t @ 29..38) if (t - 29) % 4 >= 2 => 45,
                _ => bright,
            };
            draw(ball.place(right), right, frame);
        }
        self.draw_rays(out);
    }

    fn draw_rays(&self, out: &mut Vec<Sprite>) {
        out.extend(self.rays.iter().filter(|r| r.waits == 0).map(|r| Sprite {
            x: r.at.0 >> 8,
            y: r.at.1 >> 8,
            flip: r.speed.0 > 0,
            image: Image::Table(TABLE, r.image),
        }));
    }
}

impl Ball {
    /// Where the ray leaves.
    fn place(&self, right: bool) -> (i32, i32) {
        let (x, y) = COURSES[self.course].from;
        (self.hand.0 + if right { -x } else { x }, self.hand.1 + y)
    }
}

fn burst(table: u32, (first, last): (u16, u16), ticks: u16, at: (i32, i32)) -> Actor {
    let kind = Kind::Effect {
        table,
        first,
        last,
        ticks,
    };
    Actor::new(kind, at.0, at.1)
}

pub const SOUL_TABLE: u32 = SOUL;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_aim_at_arthur() {
        assert_eq!(aim((300, 200), (300, 70)), Some(DOWN));
        // As seen in the original.
        assert_eq!(aim((312, 208), (287, 71)), Some(DOWN));
        assert_eq!(aim((496, 160), (287, 71)), Some(0));
        assert_eq!(aim((300, 200), (170, 70)), Some(1));
        assert_eq!(aim((300, 200), (365, 70)), Some(4));
        // Too far to one side, or too high.
        assert_eq!(aim((488, 100), (120, 70)), None);
        assert_eq!(aim((300, 160), (300, 170)), None);
        let strays = |a| (0..16).filter(|c| stray(a, *c) != a).count();
        assert_eq!([0, 3, 6].map(strays), [6, 8, 6]);
    }

    #[test]
    fn an_arm_goes_to_the_other_three_places() {
        for (from, moves) in MOVES.iter().enumerate() {
            assert_eq!(moves.iter().map(|m| m.chance).sum::<u32>(), 16);
            let mut ends = Vec::new();
            for chance in 0..16 {
                let mut arm = Lucifer::new().arms[0].clone();
                arm.rests = false;
                arm.from = 2 * from + 1;
                arm.turn(chance);
                assert_eq!(arm.at(), Some(2 * from + 1));
                arm.time = OPENS;
                let end = arm.at().unwrap() / 2;
                assert!(arm.at().unwrap() % 2 == 1 && end != from);
                ends.push(end);
            }
            ends.sort_unstable();
            ends.dedup();
            assert_eq!(ends.len(), 3);
        }
    }

    #[test]
    fn he_leans_three_times_at_most() {
        let mut lucifer = Lucifer::new();
        let mut leans = Vec::new();
        while lucifer.dead().is_none() {
            lucifer.safe = 0;
            lucifer.struck(HEAD, bounds(0, 0, 4, 4), 1);
            if lucifer.leans.take().is_some() {
                leans.push(lucifer.health);
            }
        }
        assert_eq!(leans, [8, 2, 1]);
    }

    #[test]
    fn he_can_only_be_hurt_when_he_does_not_lean() {
        let mut lucifer = Lucifer::new();
        let shot = bounds(0, 0, 4, 4);
        assert_eq!(lucifer.struck((300, 208), shot, 1), None);
        lucifer.leans = Some(1);
        assert_eq!(lucifer.struck(HEAD, shot, 1), Some(false));
        assert_eq!(lucifer.health, HEALTH);
        for left in (0..HEALTH).rev() {
            (lucifer.leans, lucifer.safe) = (None, 0);
            assert_eq!(lucifer.struck(HEAD, shot, 1), Some(true));
            assert_eq!(lucifer.health, left);
        }
        assert_eq!(lucifer.dead(), Some(0));
        assert_eq!(lucifer.struck(HEAD, shot, 1), None);
    }
}
