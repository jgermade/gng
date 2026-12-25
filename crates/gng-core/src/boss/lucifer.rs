//! The last boss, a giant on a throne. His body is part of the backdrop: only his head, his arms
//! and his legs are sprites. His hands throw rays at Arthur, and the strong ones break the floor.
//! When he is hit he may throw a stronger one from his mouth.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap},
    px,
    stage6::{Floor, TOP as FLOOR_TOP},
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

/// An arm goes to another place, points and shoots. Frames of each part: the way for one step
/// and for each one of three, and the whole stay there.
const STEP: u32 = 14;
const QUICK_STEP: u32 = 9;
const STAY: u32 = 87;
/// Moments of that stay for each hand: it opens, points, stops pointing, gathers its ray and
/// shoots.
struct Plan {
    opens: u32,
    points: u32,
    lowers: u32,
    gathers: u32,
    shoots: u32,
}
const PLANS: [Plan; 2] = [
    Plan {
        opens: 13,
        points: 23,
        lowers: 63,
        gathers: 24,
        shoots: 74,
    },
    Plan {
        opens: 13,
        points: 33,
        lowers: 73,
        gathers: 34,
        shoots: 84,
    },
];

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

/// First pictures of the thin and the strong rays, and of the tips of these.
const THIN: u16 = 48;
const STRONG: u16 = 52;
const TIP: u16 = 56;
/// A ray has three pieces, with these frames between them.
const PIECES: u32 = 3;
const PIECE_GAP: u32 = 5;
/// Rays disappear at this height, under the floor.
const BOTTOM: i32 = -16;
/// One of these many rays is strong.
const STRONG_RAYS: u32 = 10;

/// Pictures of a hand: closed, open, and how far the burning ones are from the others.
const CLOSED: u16 = 24;
const OPEN: u16 = 25;
const BURNS: u16 = 40;

/// Frames that he leans to throw a ray from his mouth, when it leaves, and how often a hit
/// makes him do it.
const LEANS: u32 = 80;
const MOUTH_SHOOTS: u32 = 61;
const MOUTH: (i32, i32) = (384, 192);
const LEAN_CHANCE: u32 = 4;

/// Raising a foot: pictures and frames of each part.
const FOOT_UP: [u32; 3] = [11, 61, 11];

/// When the floor behind Arthur sinks.
const SINKS: u32 = 221;
/// He looks down at Arthur between these places, moving his jaw, and aside out of them.
const UNDER: std::ops::Range<i32> = 320..448;
const JAW: u32 = 9;

/// Frames of his death: when his head goes, when souls begin to fly, and when all is dark.
const HEAD_GOES: u32 = 83;
const SOULS: u32 = 126;
pub const DIES: u32 = 276;

#[derive(Debug, Clone)]
struct Arm {
    /// Place in [`HANDS`]. It is odd when the arm stops there.
    at: usize,
    /// Steps left to its next place, and whether they are towards the first one.
    steps: u32,
    back: bool,
    quick: bool,
    time: u32,
    /// Direction of its next ray, as in [`COURSES`], and whether it is strong.
    aim: Option<(usize, bool)>,
    /// The arm on the right of the screen rests until Arthur comes near.
    rests: bool,
}

#[derive(Debug, Clone, Copy)]
struct Leg {
    /// Its foot is far from the other one.
    out: bool,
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
    breaks: bool,
}

#[derive(Debug, Clone)]
pub struct Lucifer {
    arms: [Arm; 2],
    legs: [Leg; 2],
    rays: Vec<Ray>,
    leans: Option<u32>,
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
    fn hand(&self) -> (i32, i32) {
        if self.rests {
            RESTS.1
        } else {
            HANDS[self.at]
        }
    }
}

/// Best direction from a place to Arthur, unless he is too much to one side.
fn aim(from: (i32, i32), target: (i32, i32)) -> Option<usize> {
    let (dx, down) = (target.0 - from.0, (from.1 - target.1).max(1));
    // Limits between the directions, in 1/16 of the height.
    let side = match dx.abs() * 16 / down {
        0..4 => 0,
        4..12 => 1,
        12..24 => 2,
        24..43 => 3,
        _ => return None,
    };
    Some(if dx < 0 { DOWN - side } else { DOWN + side })
}

impl Lucifer {
    pub fn new() -> Self {
        let arm = |at, rests| Arm {
            at,
            steps: 0,
            back: true,
            quick: false,
            time: 0,
            aim: None,
            rests,
        };
        Self {
            arms: [arm(5, false), arm(5, true)],
            legs: [Leg {
                out: true,
                time: None,
            }; 2],
            rays: Vec::new(),
            leans: None,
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

    fn shoot(&mut self, at: (i32, i32), course: &Course, right: bool, image: (u16, u16)) {
        let side = if right { -1 } else { 1 };
        let (x, y, hw, hh) = course.harm;
        for i in 0..PIECES {
            let first = i == 0;
            self.rays.push(Ray {
                at: (px(at.0), px(at.1)),
                speed: (side * course.speed.0, course.speed.1),
                image: course.ray + if first { image.1 } else { image.0 },
                harm: (side * x, y, hw, hh),
                waits: i * PIECE_GAP,
                breaks: first && image.1 == TIP,
            });
        }
    }

    fn step_arm(&mut self, w: &mut World, right: bool) {
        let arm = &mut self.arms[usize::from(right)];
        if arm.rests {
            // Only when Arthur gets near him.
            if self.time < 180 || aim(HANDS[1], (mirror(w.target.0, right), w.target.1)).is_none() {
                return;
            }
            *arm = Arm {
                at: 7,
                steps: 2,
                back: false,
                rests: false,
                time: 0,
                ..arm.clone()
            };
        }
        arm.time += 1;
        if arm.steps > 0 {
            let needs = if arm.quick { QUICK_STEP } else { STEP };
            // The first step begins at once.
            if arm.time == 1 || arm.time > needs {
                let turn = if arm.back { HANDS.len() - 1 } else { 1 };
                arm.at = (arm.at + turn) % HANDS.len();
                arm.steps -= 1;
                arm.time = 1;
            }
            if arm.steps > 0 || arm.at.is_multiple_of(2) {
                return;
            }
            arm.time = 0;
            arm.aim = None;
        }
        let plan = &PLANS[usize::from(right)];
        if arm.time == plan.opens {
            let hand = arm.hand();
            let target = (mirror(w.target.0, right), w.target.1);
            // Sometimes it only points.
            arm.aim = aim(hand, target)
                .filter(|_| w.rng.below(8) > 0)
                .map(|course| (course, w.rng.below(STRONG_RAYS) == 0));
        }
        if arm.time == plan.gathers && arm.aim.is_some() {
            w.events.push(Event::RayGathers);
        }
        if arm.time >= STAY {
            arm.quick = w.rng.below(6) == 0;
            arm.steps = if arm.quick { 4 } else { 2 };
            arm.back = w.rng.below(2) == 0;
            arm.time = 0;
            return;
        }
        if arm.time == plan.shoots {
            if let Some((course, strong)) = arm.aim.take() {
                let hand = arm.hand();
                let course = &COURSES[course];
                let at = (
                    mirror(hand.0 + course.from.0, right),
                    hand.1 + course.from.1,
                );
                let image = if strong { (STRONG, TIP) } else { (THIN, THIN) };
                self.shoot(at, course, right, image);
            }
        }
    }

    fn step_rays(&mut self, w: &mut World) {
        let mut hits = Vec::new();
        for ray in &mut self.rays {
            if ray.waits > 0 {
                ray.waits -= 1;
                continue;
            }
            ray.at.0 += ray.speed.0;
            ray.at.1 += ray.speed.1;
            if ray.breaks && ray.at.1 <= px(FLOOR_TOP) {
                ray.breaks = false;
                hits.push(ray.at.0 >> 8);
            }
        }
        self.rays.retain(|r| r.at.1 > px(BOTTOM));
        if self.dead.is_some() {
            return;
        }
        for x in hits {
            self.break_floor(w, x);
        }
    }

    fn break_floor(&mut self, w: &mut World, x: i32) {
        let Some(center) = self.floor.strike(x) else {
            return;
        };
        w.events.push(Event::FloorBreaks);
        for (wait, dx, y) in [(1, 12, 42), (16, -6, 18), (32, -15, 35)] {
            self.smoke.push((wait, (center + dx, y)));
        }
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        self.target = w.target.0;
        self.floor.step();
        if self.time == SINKS {
            for x in Floor::sinking() {
                self.break_floor(w, x);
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
        self.step_rays(w);
        if let Some(dead) = &mut self.dead {
            *dead += 1;
            let dead = *dead;
            self.burn(w, dead);
            return;
        }
        self.step_arm(w, false);
        self.step_arm(w, true);
        for leg in &mut self.legs {
            match &mut leg.time {
                Some(time) => {
                    *time += 1;
                    if *time >= FOOT_UP.iter().sum() {
                        leg.time = None;
                    }
                }
                None if w.rng.below(400) == 0 => {
                    // It lands in any of its two places.
                    leg.time = Some(0);
                }
                None => {}
            }
            if leg.time == Some(FOOT_UP[0]) {
                leg.out = w.rng.below(2) == 0;
            }
        }
        if let Some(leans) = &mut self.leans {
            *leans += 1;
            match *leans {
                2 => w.events.push(Event::RayGathers),
                MOUTH_SHOOTS => self.shoot(MOUTH, &COURSES[DOWN], false, (STRONG, TIP)),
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
            } else if (self.time / 3).is_multiple_of(LEAN_CHANCE) {
                self.leans = Some(0);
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
        let rest = if leg.out {
            (8, (320, 64))
        } else {
            (12, (352, 64))
        };
        let Some(time) = leg.time else { return rest };
        let up = (10, (352, 112));
        match (time, leg.out) {
            (t, true) if t < FOOT_UP[0] => (65, (320, 88)),
            (t, false) if t < FOOT_UP[0] => (66, (352, 112)),
            (t, _) if t < FOOT_UP[0] + FOOT_UP[1] => up,
            (_, true) => (9, (320, 88)),
            _ => (11, (344, 96)),
        }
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
            if arm.rests {
                draw(at(SHOULDER), right, RESTS.0);
                draw(at(RESTS.1), right, RESTS.2);
                continue;
            }
            draw(at(SHOULDER), right, FIRST_ARM + arm.at as u16);
            let plan = &PLANS[usize::from(right)];
            let time = if arm.steps > 0 { 0 } else { arm.time };
            let hand = match arm.aim {
                Some((course, strong)) if (plan.points..plan.lowers).contains(&time) => {
                    let burns = strong && time / 4 % 2 == 1;
                    COURSES[course].hand + if burns { BURNS } else { 0 }
                }
                _ if (plan.opens..plan.points).contains(&time) => OPEN,
                _ => CLOSED,
            };
            draw(at(arm.hand()), right, hand);
        }
        // His head blinks when it is hit, and burns when he dies.
        let head = match (self.dead, self.leans) {
            (Some(dead), _) => (dead < HEAD_GOES && dead % 4 < 2).then_some(4),
            (None, Some(_)) => Some(2),
            _ if self.safe == SAFE - 1 => None,
            _ if UNDER.contains(&self.target) => Some(1 + (self.time / JAW % 2) as u16),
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
            let arm = &self.arms[usize::from(right)];
            let plan = &PLANS[usize::from(right)];
            let Some((course, strong)) = arm.aim.filter(|_| arm.steps == 0) else {
                continue;
            };
            let bright = if strong { 47 } else { 46 };
            let frame = match arm.time.checked_sub(plan.gathers) {
                None => continue,
                Some(0..5) => 40,
                Some(5..11) => 41,
                Some(11..17) => 42,
                Some(17..23) => 44,
                Some(23..29) => 45,
                Some(t @ 29..38) if (t - 29) % 4 >= 2 => 45,
                _ => bright,
            };
            let (hand, from) = (arm.hand(), COURSES[course].from);
            let at = (mirror(hand.0 + from.0, right), hand.1 + from.1);
            draw(at, right, frame);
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
        assert_eq!(aim((300, 200), (170, 70)), Some(1));
        assert_eq!(aim((300, 200), (365, 70)), Some(4));
        // Too far to one side.
        assert_eq!(aim((488, 200), (120, 70)), None);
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
