//! The giant fly of the fifth stage. It is made of a swarm: the small flies gather in the air,
//! the large one appears, flies around dropping maggots, and dissolves into them again. Then they
//! cross the room in a line to gather in another place.

use crate::{
    actors::{Actor, Kind, World},
    game::Event,
    physics::{bounds, overlap, Body},
    rank::changed,
    stage5::{ARENA, BOSS_TRIGGER, SWARM_HEIGHT},
    Image, Sprite,
};
use gng_rom::sprite::Bounds;

const HEALTH: u8 = 14;
/// Frames before it can be hurt again.
const SAFE: u32 = 6;
/// Where it gathers for the first time.
const FIRST: (i32, i32) = (3424, 1728);

/// A part of its body: tables of its gray, pale and normal pictures, place when it looks to the
/// left, frames and ticks, and boxes for weapons and for Arthur, as in the ROM.
struct Part {
    tables: [u32; 3],
    at: (i32, i32),
    frames: (u16, u32),
    weapon: (i32, i32, i32, i32),
    arthur: (i32, i32, i32, i32),
}

const fn part(
    tables: [u32; 3],
    at: (i32, i32),
    frames: (u16, u32),
    weapon: (i32, i32, i32, i32),
    arthur: (i32, i32, i32, i32),
) -> Part {
    Part {
        tables,
        at,
        frames,
        weapon,
        arthur,
    }
}

/// From front to back. Boxes are x, y, half width and half height.
#[rustfmt::skip]
const PARTS: [Part; 7] = [
    // Legs of its left side, head, body, legs of the other side, belly and wings.
    part([0x4_DDE6, 0x4_DD76, 0x4_DD06], (-25, -32), (3, 16), (0, 0, 14, 38), (0, 0, 10, 36)),
    part([0x4_C544, 0x4_C50C, 0x4_C4D4], (-18, 0), (2, 13), (-8, 0, 16, 14), (-8, 0, 12, 12)),
    part([0x4_C052, 0x4_C052, 0x4_C052], (0, 0), (1, 13), (0, 0, 24, 16), (0, 0, 20, 14)),
    part([0x4_CAD8, 0x4_CA5C, 0x4_C9E0], (25, -24), (3, 16), (10, -8, 10, 36), (10, -9, 8, 34)),
    part([0x4_D206, 0x4_D15A, 0x4_D0AE], (24, -24), (2, 6), (0, 0, 30, 30), (0, 0, 26, 28)),
    part([0x4_E3A8, 0x4_E34A, 0x4_E2EC], (72, 24), (2, 2), (0, 0, 40, 18), (0, 0, 36, 16)),
    part([0x4_E8C8, 0x4_E8AA, 0x4_E88C], (-40, 40), (2, 2), (0, -8, 32, 12), (0, -8, 28, 10)),
];
/// Pictures of the body: gray, pale and normal.
const BODY: usize = 2;
const BODY_FRAMES: [u16; 3] = [2, 1, 0];

/// Where maggots come out, and frames between them.
const TAIL: (i32, i32) = (-16, -49);
const MAGGOT_PERIOD: u32 = 30;
const MAGGOT_SPEED: i32 = 540;

/// Flies of the swarm, and frames between those that follow the same way.
const SWARM: usize = 30;
const FOLLOWS: i32 = 5;
const SWARM_LARGE: u32 = 0x4_F13C;
const SWARM_SMALL: u32 = 0x4_F0FC;
/// Places of the flies when they rest: position and whether they are large.
const SPOTS: [(i32, i32, bool); 10] = [
    (-8, 0, true),
    (-40, -8, false),
    (40, -8, true),
    (-24, -40, false),
    (-24, -24, false),
    (0, -40, false),
    (0, -32, false),
    (8, -8, false),
    (24, -24, false),
    (40, -64, false),
];
/// Pixels that a fly crosses in ten frames.
const SWARM_SPEED: i32 = 32;

/// Frames of the gray and pale pictures, when it appears and when it goes away.
const GRAY: u32 = 76;
const PALE: u32 = 5;
/// The fly waits a moment before it moves.
const WAKES: u32 = 10;
/// Speed along an axis and in diagonal.
const SPEED: (i32, i32) = (460, 312);
/// It goes on in a direction for one, two or three times these frames, and the first time for two.
const LEG: u32 = 30;
/// Frames of a flight, besides from none to three of those parts.
const FLIGHT: u32 = 100;
/// Where it goes to appear again: how far from Arthur, and how much higher.
const FAR: (i32, i32) = (75, 142);
const HIGHER: [i32; 4] = [30, 47, 90, 90];
/// Frames of its death.
const DIES: u32 = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Asleep,
    /// The swarm goes from the last place to the new one.
    Swarms,
    Appears,
    /// For this many frames.
    Flies(u32),
    Dissolves,
    Dying,
}

#[derive(Debug, Clone)]
pub struct Fly {
    state: State,
    body: Body,
    /// Where the swarm comes from.
    from: (i32, i32),
    right: bool,
    time: u32,
    age: u32,
    /// Frames until it changes its direction.
    leg: u32,
    health: u8,
    safe: u32,
}

/// Position of a small fly after some frames: down to the line, along it, and up to its place.
fn way(from: (i32, i32), to: (i32, i32), time: i32) -> (i32, i32) {
    let side = (to.0 - from.0).signum();
    // It bends before the ends of the line, but not more than it has to cross.
    let bend = ((to.0 - from.0).abs() / 3).min(40) * side;
    let points = [
        from,
        (from.0 + bend, SWARM_HEIGHT),
        (to.0 - bend, SWARM_HEIGHT),
        to,
    ];
    let along = |mut far: i32| {
        for pair in points.windows(2) {
            let (dx, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            let length = (dx * dx + dy * dy).isqrt().max(1);
            if far < length {
                let far = far.max(0);
                return (pair[0].0 + dx * far / length, pair[0].1 + dy * far / length);
            }
            far -= length;
        }
        to
    };
    // The mean of near points makes a curve.
    let near = [-24, -12, 0, 12, 24].map(|d| along(time * SWARM_SPEED / 10 + d));
    let sum = near.iter().fold((0, 0), |s, p| (s.0 + p.0, s.1 + p.1));
    (sum.0 / 5, sum.1 / 5)
}

/// Frames that the whole swarm needs.
fn crossing(from: (i32, i32), to: (i32, i32)) -> u32 {
    let length =
        (to.0 - from.0).abs() + (from.1 - SWARM_HEIGHT).abs() + (to.1 - SWARM_HEIGHT).abs() + 64;
    (length * 10 / SWARM_SPEED + SWARM as i32 * FOLLOWS) as u32
}

impl Fly {
    pub fn new() -> Self {
        Self {
            state: State::Asleep,
            body: Body::at(FIRST.0, FIRST.1),
            from: FIRST,
            right: false,
            time: 0,
            age: 0,
            leg: 0,
            health: HEALTH,
            safe: 0,
        }
    }

    pub fn defeated(&self) -> bool {
        self.state == State::Dying && self.time >= DIES
    }

    pub fn position(&self) -> (i32, i32) {
        self.body.px()
    }

    /// Begins without waiting for Arthur, when its swarm is already on the way.
    pub fn wake(&mut self) {
        self.enter(State::Swarms);
        self.time = 150;
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.time = 0;
    }

    fn side(&self) -> i32 {
        if self.right {
            -1
        } else {
            1
        }
    }

    /// Whether it touches an edge of the screen and would go out in this direction.
    fn blocked(&self, w: &World, (dx, dy): (i32, i32)) -> bool {
        let (x, y) = self.body.px();
        let past = |v: i32, d: i32, range: &std::ops::RangeInclusive<i32>| {
            d < 0 && v <= *range.start() || d > 0 && v >= *range.end()
        };
        past(x - w.camera.0, dx, &ARENA.0) || past(y - w.camera.1, dy, &ARENA.1)
    }

    /// Chooses one of the eight directions for the next part of its flight, wherever Arthur is, but
    /// not towards an edge that it touches.
    fn turn(&mut self, w: &mut World) {
        let ways: Vec<_> = (0..9)
            .map(|i| (i % 3 - 1, i / 3 - 1))
            .filter(|&way| way != (0, 0) && !self.blocked(w, way))
            .collect();
        let (dx, dy) = ways[w.rng.below(ways.len() as u32) as usize];
        let speed = if dx != 0 && dy != 0 {
            SPEED.1 + w.grade.word(0x4_BD04 + 4, 32)
        } else {
            SPEED.0 + w.grade.word(0x4_BD04 + 2, 32)
        };
        (self.body.vx, self.body.vy) = (dx * speed, dy * speed);
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        self.age += 1;
        self.safe = self.safe.saturating_sub(1);
        match self.state {
            State::Asleep => {
                self.time = 0;
                if w.target.0 >= BOSS_TRIGGER {
                    self.from = (w.camera.0 - 60, 1700);
                    w.events.push(Event::BossWake);
                    self.enter(State::Swarms);
                }
            }
            State::Swarms => {
                if self.time >= crossing(self.from, self.body.px()) {
                    self.right = w.target.0 > self.body.px().0;
                    self.enter(State::Appears);
                }
            }
            State::Appears => {
                if self.time >= GRAY + PALE {
                    self.leg = 0;
                    let shortest = changed(FLIGHT, w.grade.word(0x4_B566, 8));
                    self.enter(State::Flies(shortest + LEG * w.rng.below(4)));
                }
            }
            State::Flies(length) => {
                if self.time > WAKES {
                    let begins = self.time == WAKES + 1;
                    if self.leg == 0 || self.blocked(w, (self.body.vx, self.body.vy)) {
                        self.turn(w);
                        self.leg = LEG * if begins { 2 } else { 1 + w.rng.below(3) };
                    }
                    self.leg -= 1;
                    self.body.advance();
                }
                if self.time % MAGGOT_PERIOD == MAGGOT_PERIOD - 5 {
                    let (x, y) = self.body.px();
                    let from = (x + self.side() * TAIL.0, y + TAIL.1);
                    let speed = MAGGOT_SPEED + w.grade.maggot();
                    w.spawned.push(Actor::maggot(from, w.target, speed));
                    w.events.push(Event::MaggotFalls);
                }
                if self.time >= length {
                    self.enter(State::Dissolves);
                }
            }
            State::Dissolves => {
                if self.time >= GRAY {
                    self.from = self.body.px();
                    // The other side of Arthur, if there is room.
                    let was_left = self.from.0 < w.target.0;
                    let far = FAR.0 + w.rng.below(FAR.1 as u32) as i32;
                    let x = w.target.0 + if was_left { far } else { -far };
                    let y = w.target.1 + HIGHER[w.rng.below(4) as usize];
                    let within = |v: i32, corner: i32, range: &std::ops::RangeInclusive<i32>| {
                        v.clamp(corner + range.start(), corner + range.end())
                    };
                    self.body = Body::at(
                        within(x, w.camera.0, &ARENA.0),
                        within(y, w.camera.1, &ARENA.1),
                    );
                    self.enter(State::Swarms);
                }
            }
            State::Dying => {
                if self.time % 4 == 1 && self.time < DIES {
                    w.events.push(Event::BossDie);
                    let (x, y) = self.body.px();
                    let burst = Kind::Effect {
                        table: crate::actors::table::BOSS_BURST,
                        first: 12,
                        last: 15,
                        ticks: 5,
                    };
                    let at = (
                        x - 60 + w.rng.below(130) as i32,
                        y - 70 + w.rng.below(110) as i32,
                    );
                    w.spawned.push(Actor::new(burst, at.0, at.1));
                }
            }
        }
    }

    /// Whether the large fly has its colors. Before and after that nothing can touch it.
    fn is_solid(&self) -> bool {
        matches!(self.state, State::Flies(_))
    }

    fn touched(&self, at: (i32, i32), b: Bounds, which: fn(&Part) -> (i32, i32, i32, i32)) -> bool {
        let (x, y) = self.body.px();
        PARTS.iter().any(|p| {
            let (bx, by, hw, hh) = which(p);
            let side = self.side();
            let place = (x + side * p.at.0, y + p.at.1);
            overlap(place, bounds(side * bx, by, hw, hh), at, b)
        })
    }

    pub fn struck(&mut self, at: (i32, i32), shot: Bounds, power: u8) -> Option<bool> {
        if !self.is_solid() || !self.touched(at, shot, |p| p.weapon) {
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
        (self.is_solid() && self.touched(at, hurt, |p| p.arthur))
            || self.swarm().iter().any(|&(x, y, large, _)| {
                let size = if large { (14, 12) } else { (4, 4) };
                overlap((x, y), bounds(0, 0, size.0, size.1), at, hurt)
            })
    }

    /// The small flies: place, whether they are large, and picture.
    fn swarm(&self) -> Vec<(i32, i32, bool, u16)> {
        let (x, y) = self.body.px();
        let crossing = self.state == State::Swarms;
        // They stay over the gray fly.
        let gathered = match self.state {
            State::Appears => self.time < GRAY,
            State::Dissolves => self.time > GRAY / 2,
            _ => false,
        };
        if !crossing && !gathered {
            return Vec::new();
        }
        let flies = if crossing { SWARM } else { SPOTS.len() };
        (0..flies)
            .filter_map(|i| {
                let (dx, dy, large) = SPOTS[i % SPOTS.len()];
                let (dx, still) = (self.side() * dx, 2 + (self.age / 4 + i as u32) as u16 % 2);
                if !crossing {
                    return Some((x + dx, y + dy, large, still));
                }
                let time = self.time as i32 - i as i32 * FOLLOWS;
                let from = (self.from.0 + dx, self.from.1 + dy);
                // Only the first ones can be seen before they leave.
                if time < 0 && i >= SPOTS.len() {
                    return None;
                }
                let at = way(from, (x + dx, y + dy), time);
                let lands = at == (x + dx, y + dy);
                // Those that come later join the ones that are there.
                if lands && i >= SPOTS.len() {
                    return None;
                }
                let moving = 4 + ((self.age / 4 + i as u32) % 2) as u16;
                let rests = time < 0 || lands;
                Some((at.0, at.1, large, if rests { still } else { moving }))
            })
            .collect()
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        let (x, y) = self.body.px();
        // Which pictures it has now, if it can be seen. The gray ones flicker.
        let look = match self.state {
            State::Appears if self.time < GRAY => (self.time % 8 >= 4).then_some(0),
            State::Appears => Some(1),
            State::Flies(_) => Some(2),
            State::Dissolves if self.time < PALE => Some(1),
            State::Dissolves => (self.time % 8 >= 4).then_some(0),
            State::Dying => (self.time < DIES && self.time % 4 < 2).then_some(2),
            _ => None,
        };
        if let Some(look) = look {
            for (i, p) in PARTS.iter().enumerate().rev() {
                let frame = if i == BODY {
                    BODY_FRAMES[look]
                } else {
                    (self.age / p.frames.1 % u32::from(p.frames.0)) as u16
                };
                out.push(Sprite {
                    x: x + self.side() * p.at.0,
                    y: y + p.at.1,
                    flip: self.right,
                    image: Image::Table(p.tables[look], frame),
                });
            }
        }
        out.extend(self.swarm().into_iter().map(|(x, y, large, frame)| Sprite {
            x,
            y,
            flip: false,
            image: Image::Table(if large { SWARM_LARGE } else { SWARM_SMALL }, frame),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_swarm_goes_along_the_ground() {
        let (from, to) = ((3300, 1720), (3600, 1740));
        assert!((way(from, to, 0).0 - from.0).abs() < 8);
        let time = crossing(from, to) as i32 - SWARM as i32 * FOLLOWS;
        assert_eq!(way(from, to, time), to);
        let middle = way(from, to, time / 2);
        assert_eq!(middle.1, SWARM_HEIGHT);
        // No jumps, also when it hardly moves.
        for to in [to, (3310, 1720), (3200, 1750)] {
            for t in 0..time {
                let (a, b) = (way(from, to, t), way(from, to, t + 1));
                assert!(
                    (a.0 - b.0).abs() <= 5 && (a.1 - b.1).abs() <= 5,
                    "{a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn all_its_flight_can_be_hurt() {
        let mut fly = Fly::new();
        let shot = bounds(0, 0, 4, 4);
        assert_eq!(fly.struck(FIRST, shot, 1), None);
        fly.enter(State::Flies(100));
        for _ in 0..HEALTH {
            assert_eq!(fly.struck(FIRST, shot, 1), Some(true));
            fly.safe = 0;
        }
        assert_eq!(fly.state, State::Dying);
        assert!(!fly.defeated());
    }
}
