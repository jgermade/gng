//! What the gold armor can do: hold the button until the bar is full, then release it. Each
//! weapon has its own spell. Timings, paths and boxes were measured from the original.

use crate::{
    physics::{bounds, Body, Terrain},
    player::Weapon,
    px, sine, Image, Sprite, UNIT,
};
use gng_rom::{sprite::Bounds, Rom};
use std::collections::VecDeque;

mod table {
    pub const THUNDER: u32 = 0x1_EBB0;
    pub const DRAGON: u32 = 0x1_E5C0;
    pub const SERPENT: u32 = 0x1_F90E;
    pub const BLAST: u32 = 0x1_FC60;
    pub const MIRROR: u32 = 0x1_F204;
}

/// Frames of holding the button in which each light of the bar turns on.
const LIGHTS: [u32; 16] = [
    8, 17, 26, 34, 42, 49, 56, 62, 68, 73, 77, 80, 83, 85, 87, 89,
];
/// Frames needed to fill the bar.
pub const FULL: u32 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Idle,
    /// Held for this many frames.
    Held(u32),
    /// Released this many frames ago, with some lights on.
    Released(u32, usize),
}

/// The bar next to the weapon box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charge {
    button: Button,
    /// Released when full: the spell starts as soon as Arthur stands on the ground.
    ready: bool,
}

impl Charge {
    pub const EMPTY: Self = Self {
        button: Button::Idle,
        ready: false,
    };

    pub(crate) fn step(&mut self, pressed: bool, held: bool) {
        self.button = match self.button {
            _ if pressed => Button::Held(0),
            Button::Held(time) if held => Button::Held(time + 1),
            Button::Held(time) => {
                self.ready |= time >= FULL;
                Button::Released(0, self.lights())
            }
            Button::Released(time, from) => Button::Released(time + 1, from),
            Button::Idle => Button::Idle,
        };
        if let (Button::Released(..), 0) = (self.button, self.lights()) {
            self.button = Button::Idle;
        }
    }

    /// Whether a spell is waiting. Asking for it uses it.
    pub(crate) fn take(&mut self) -> bool {
        std::mem::take(&mut self.ready)
    }

    /// Lights that are on, out of 16.
    pub fn lights(&self) -> usize {
        match self.button {
            Button::Idle => 0,
            Button::Held(time) => LIGHTS.iter().filter(|t| **t <= time).count(),
            Button::Released(time, from) => from.saturating_sub(1 + (time as usize).div_ceil(2)),
        }
    }

    /// Frames since the bar is full, while the button is held.
    pub fn full(&self) -> Option<u32> {
        match self.button {
            Button::Held(time) => time.checked_sub(FULL),
            _ => None,
        }
    }

    /// Picture of the energy around Arthur.
    pub(crate) fn aura(&self) -> Option<u16> {
        let Button::Held(time) = self.button else {
            return None;
        };
        match (time.checked_sub(27)?, self.full()) {
            (_, Some(t @ 0..5)) => Some(4 + (t / 4) as u16),
            (_, Some(t @ 5..9)) => Some(5 + (t / 9) as u16),
            (_, Some(t)) => Some(6 + ((t - 9) / 5 % 3) as u16),
            (t, None) => Some((t / 4 % 4) as u16),
        }
    }

    /// The first frame in which the energy shows.
    pub(crate) fn gathers(&self) -> bool {
        self.button == Button::Held(27)
    }
}

/// Animation records of Arthur casting: position in the group and frames.
pub(crate) fn pose(weapon: Weapon) -> &'static [(u32, u32)] {
    match weapon {
        // The thunder strikes him.
        Weapon::Lance => &[(0, 28), (1, 11), (2, 11), (0, 11), (1, 5)],
        Weapon::Dagger => &[(0, 31)],
        Weapon::Fire => &[(0, 42)],
        Weapon::Sword => &[(0, 43)],
        Weapon::Axe => &[(0, 67)],
        Weapon::Disc => &[(0, 35)],
        Weapon::Cannon => &[],
    }
}

/// A part of a spell in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    x: i32,
    y: i32,
    flip: bool,
    image: Image,
    /// Box against enemies.
    harm: u32,
}

/// Steps of a dragon: direction in sixteenths of a turn, from the right counterclockwise, and
/// number of frames.
#[rustfmt::skip]
const DRAGON_PATH: [(u32, u32); 24] = [
    (1, 5), (0, 2), (14, 2), (12, 2), (11, 5), (9, 1), (8, 1), (7, 1), (5, 2), (3, 2), (2, 8),
    (1, 5), (0, 3), (14, 3), (12, 2), (11, 5), (10, 6), (9, 1), (8, 1), (6, 1), (4, 2), (3, 7),
    (2, 8), (1, 8),
];
const DRAGON_SPEED: i32 = 9;
/// Frame in which each part of a dragon comes out. The first one is the head.
const DRAGON_PARTS: [u32; 3] = [23, 26, 27];
const DRAGON_GAP: u32 = 19;

/// Position of a dragon after some steps, relative to Arthur, and its direction.
fn dragon(steps: u32) -> Option<(i32, i32, u32)> {
    let (mut x, mut y) = (8 * UNIT, 24 * UNIT);
    let mut left = steps;
    for (direction, length) in DRAGON_PATH {
        let angle = direction as i32 * 45;
        let n = left.min(length) as i32 * DRAGON_SPEED;
        x += sine(angle + 180) * n;
        y += sine(angle) * n;
        if left <= length {
            return Some((x / UNIT, y / UNIT, direction));
        }
        left -= length;
    }
    None
}

/// Pixels per axis and frame of a serpent: diagonal and straight.
const SERPENT_SPEED: (i32, i32) = (0x440, 0x600);
const SERPENT_PARTS: u32 = 5;
const SERPENT_TIME: usize = 74;

#[derive(Debug, Clone, Copy)]
struct Step {
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
}

/// A spell that hurts enemies.
#[derive(Debug, Clone)]
pub struct Spell {
    weapon: Weapon,
    x: i32,
    y: i32,
    time: u32,
    /// Way of the head of each serpent.
    serpents: [Vec<Step>; 2],
    /// Frames before it can hit the boss again.
    pub(crate) spent: u32,
}

impl Spell {
    /// `None` for the weapons whose magic is not an attack.
    pub(crate) fn new(weapon: Weapon, (x, y): (i32, i32)) -> Option<Self> {
        matches!(
            weapon,
            Weapon::Lance | Weapon::Fire | Weapon::Sword | Weapon::Axe
        )
        .then_some(Self {
            weapon,
            x,
            y,
            time: 0,
            serpents: [Vec::new(), Vec::new()],
            spent: 0,
        })
    }

    pub(crate) fn power(&self) -> u8 {
        if self.weapon == Weapon::Fire {
            1
        } else {
            2
        }
    }

    /// Frames during which an enemy that was hit cannot be hit again. The thunder hits once.
    pub(crate) fn immunity(&self) -> u32 {
        match self.weapon {
            Weapon::Lance => 70,
            Weapon::Axe => 32,
            _ => 4,
        }
    }

    /// Whether a sound starts in this frame.
    pub(crate) fn sounds(&self) -> bool {
        match self.weapon {
            Weapon::Lance | Weapon::Sword => self.time == 1,
            Weapon::Axe => self.time == 34,
            _ => [23, 42]
                .iter()
                .any(|t| (*t..t + 12).step_by(2).any(|t| t == self.time)),
        }
    }

    pub(crate) fn weapon(&self) -> Weapon {
        self.weapon
    }

    pub(crate) fn step(&mut self, arthur: (i32, i32)) {
        self.time += 1;
        self.spent = self.spent.saturating_sub(1);
        if self.weapon != Weapon::Sword {
            return;
        }
        for (path, side) in self.serpents.iter_mut().zip([1, -1]) {
            let n = path.len();
            let last = path.last().copied().unwrap_or(Step {
                x: px(self.x),
                y: px(self.y),
                dx: side,
                dy: 1,
            });
            let (dx, dy) = match n {
                0..25 => (side, 1),
                25..29 => (side, 0),
                29..37 => (side, -1),
                // They come back to Arthur, looking for him every few frames.
                _ if n % 4 != 1 => (last.dx, last.dy),
                _ => {
                    let (tx, ty) = (arthur.0 - (last.x >> 8), arthur.1 - (last.y >> 8));
                    let flat = ty.abs() * 10 < tx.abs() * 3;
                    let steep = tx.abs() * 10 < ty.abs() * 3;
                    (
                        if steep { 0 } else { tx.signum() },
                        if flat { 0 } else { ty.signum() },
                    )
                }
            };
            let speed = if dx != 0 && dy != 0 {
                SERPENT_SPEED.0
            } else {
                SERPENT_SPEED.1
            };
            path.push(Step {
                x: last.x + dx * speed,
                y: last.y + dy * speed,
                dx,
                dy,
            });
        }
    }

    pub(crate) fn over(&self) -> bool {
        self.time > 130
    }

    fn pieces(&self) -> Vec<Piece> {
        let mut out = Vec::new();
        match self.weapon {
            Weapon::Lance => self.thunder(&mut out),
            Weapon::Fire => self.dragons(&mut out),
            Weapon::Sword => self.snakes(&mut out),
            _ => self.blasts(&mut out),
        }
        out
    }

    /// It falls on Arthur piece by piece, and then runs to both sides.
    fn thunder(&self, out: &mut Vec<Piece>) {
        const SIZE: i32 = 48;
        let mut add = |dx, dy, start: u32, life, first: u16, turn: u32, ticks, harm| {
            if let Some(t) = self.time.checked_sub(start).filter(|t| *t < life) {
                out.push(Piece {
                    x: self.x + dx,
                    y: self.y + dy,
                    flip: false,
                    image: Image::Table(table::THUNDER, first + ((t / ticks + turn) % 3) as u16),
                    harm,
                });
            }
        };
        for n in 0..6 {
            add(0, (6 - n as i32) * SIZE, 3 + 3 * n, 37, 0, n, 4, 113);
        }
        add(0, 0, 19, 23, 9, 0, 3, 61);
        for n in 0..8 {
            let (dx, start) = ((n as i32 + 1) * SIZE, 40 + 3 * n);
            add(dx, 0, start, 23, 3, n, 4, 114);
            add(-dx, 0, start, 23, 6, n, 4, 114);
        }
    }

    /// Two pairs of dragons whirl away.
    fn dragons(&self, out: &mut Vec<Piece>) {
        for (part, start) in DRAGON_PARTS.into_iter().enumerate() {
            for start in [start, start + DRAGON_GAP] {
                let Some(steps) = self.time.checked_sub(start) else {
                    continue;
                };
                let Some((x, y, direction)) = dragon(steps + 1) else {
                    continue;
                };
                for right in [true, false] {
                    let direction = if right {
                        direction
                    } else {
                        (24 - direction) % 16
                    };
                    // The tail has a picture for every two directions.
                    const TAIL: [u16; 8] = [15, 13, 11, 25, 23, 21, 19, 17];
                    let frame = if part == 0 {
                        ((steps + 1) / 5 % 3) as u16
                    } else {
                        TAIL[direction as usize / 2]
                    };
                    out.push(Piece {
                        x: self.x + if right { x } else { 15 - x },
                        y: self.y + y,
                        flip: false,
                        image: Image::Table(table::DRAGON, frame),
                        harm: match frame {
                            15 | 23 => 119,
                            11 | 19 => 99,
                            _ => 11,
                        },
                    });
                }
            }
        }
    }

    /// Two serpents of lightning that rise and return.
    fn snakes(&self, out: &mut Vec<Piece>) {
        for path in &self.serpents {
            // The head is drawn last, in front.
            for part in (0..SERPENT_PARTS).rev() {
                let Some(at) = path.len().checked_sub(1 + part as usize * 3) else {
                    continue;
                };
                if at >= SERPENT_TIME {
                    continue;
                }
                let step = path[at];
                let first = match (part, step.dy) {
                    (0, 0) => 0,
                    (0, _) => 3,
                    (_, 0) => 9,
                    _ => 12,
                };
                let frame = first + (at / 7 % 3) as u16;
                out.push(Piece {
                    x: step.x >> 8,
                    y: step.y >> 8,
                    flip: step.dx < 0,
                    image: if step.dy < 0 {
                        Image::Upside(table::SERPENT, frame)
                    } else {
                        Image::Table(table::SERPENT, frame)
                    },
                    harm: 125,
                });
            }
        }
    }

    fn blasts(&self, out: &mut Vec<Piece>) {
        /// Last frame of each picture.
        const ENDS: [u32; 5] = [7, 14, 21, 27, 35];
        for start in [1, 33] {
            let Some(t) = self.time.checked_sub(start) else {
                continue;
            };
            if let Some(frame) = ENDS.iter().position(|end| t <= *end) {
                out.push(Piece {
                    x: self.x,
                    y: self.y - 8,
                    flip: false,
                    image: Image::Table(table::BLAST, frame as u16),
                    harm: 108 + frame.min(3) as u32,
                });
            }
        }
    }

    /// Places that hurt enemies, with their boxes.
    pub(crate) fn hits(&self, rom: &Rom) -> Vec<((i32, i32), Bounds)> {
        self.pieces()
            .iter()
            .map(|p| ((p.x, p.y), rom.contact_boxes(p.harm).weapon))
            .collect()
    }

    pub(crate) fn sprites(&self, out: &mut Vec<Sprite>) {
        out.extend(self.pieces().iter().map(|p| Sprite {
            x: p.x,
            y: p.y,
            flip: p.flip,
            image: p.image,
        }));
    }
}

/// The magic of the disc: a mirror that stops enemies for a while.
#[derive(Debug, Clone)]
pub struct Mirror {
    pub(crate) body: Body,
    left: bool,
    time: u32,
    landed: bool,
    health: u8,
    /// Frames since it broke.
    broken: Option<u32>,
    /// Frames before something can touch it again.
    spent: u32,
}

impl Mirror {
    const FLIGHT: u32 = 16;
    const LIFE: u32 = 214;
    const GRAVITY: i32 = -0x38;
    /// From its center to its base.
    const FOOT: i32 = 20;

    pub(crate) fn new((x, y): (i32, i32), left: bool) -> Self {
        Self {
            body: Body::at(x, y),
            left,
            time: 0,
            landed: false,
            health: 3,
            broken: None,
            spent: 0,
        }
    }

    /// Returns true when it reaches the ground.
    pub(crate) fn step(&mut self, terrain: &Terrain) -> bool {
        self.time += 1;
        self.spent = self.spent.saturating_sub(1);
        self.broken = self.broken.map(|t| t + 1);
        if self.landed {
            return false;
        }
        if self.time <= Self::FLIGHT {
            self.body.vx = if self.left { -px(5) } else { px(5) };
            self.body.vy = 0x180;
            self.body.advance();
            return false;
        }
        if self.time == Self::FLIGHT + 1 {
            (self.body.vx, self.body.vy) = (0, 0);
        }
        self.landed = terrain.fly(&mut self.body, bounds(0, 0, 4, Self::FOOT), Self::GRAVITY);
        self.landed
    }

    pub(crate) fn over(&self) -> bool {
        self.time > Self::LIFE + 36 || self.broken.is_some_and(|t| t > 34) || self.body.y < 0
    }

    /// Box that stops enemies.
    pub(crate) fn bounds(&self) -> Option<Bounds> {
        let up = self.time > Self::FLIGHT && self.time < Self::LIFE;
        (up && self.broken.is_none() && self.spent == 0).then_some(bounds(0, 0, 8, Self::FOOT))
    }

    /// Something ran into it. It resists twice.
    pub(crate) fn touched(&mut self) {
        self.spent = 4;
        self.health -= 1;
        if self.health == 0 {
            self.broken = Some(0);
        }
    }

    pub(crate) fn sprite(&self) -> Sprite {
        let frame = match (self.broken, self.time) {
            (Some(t), _) => 14 + (t / 9).min(3),
            (_, 0..13) => 0,
            (_, 13..17) => 1,
            (_, Self::LIFE..) => 8 + ((self.time - Self::LIFE) / 9).min(3),
            // A shine crosses it from time to time.
            (_, 85..) if (self.time - 85) % 78 < 27 => 5 + (self.time - 85) % 78 / 9,
            _ => 4,
        };
        let (x, y) = self.body.px();
        Sprite {
            x,
            y,
            flip: !self.left,
            image: Image::Table(table::MIRROR, frame as u16),
        }
    }
}

/// How Arthur looked in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Echo {
    pub at: (i32, i32),
    pub left: bool,
    /// Picture in the table of the double.
    pub frame: u16,
}

/// The magic of the dagger: a double that follows Arthur's steps and throws with him.
#[derive(Debug, Clone)]
pub struct Double {
    shown: Echo,
    trail: VecDeque<Echo>,
    time: u32,
    left: bool,
}

impl Double {
    pub const TABLE: u32 = 0x2_0228;
    const LIFE: u32 = 397;
    const DELAY: usize = 40;
    const STAND: u16 = 0;
    const CAST: u16 = 23;
    const SMOKE: u16 = 24;

    pub(crate) fn new(arthur: Echo) -> Self {
        Self {
            shown: arthur,
            trail: VecDeque::new(),
            time: 0,
            left: arthur.left,
        }
    }

    pub(crate) fn step(&mut self, arthur: Echo, throwing: bool) {
        self.time += 1;
        let back = if self.left { 1 } else { -1 };
        if self.time <= 28 {
            // It comes out of Arthur twice.
            let t = (self.time as i32 - 1) % 14;
            let away = 8 * (t + 1).min(14 - t);
            self.shown = Echo {
                at: (arthur.at.0 + back * away, arthur.at.1),
                left: self.left,
                frame: Self::CAST,
            };
            return;
        }
        if self.time > Self::LIFE {
            return;
        }
        let moved = self
            .trail
            .back()
            .map_or(arthur.at != self.shown.at, |e| e.at != arthur.at);
        let near = (arthur.at.0 - self.shown.at.0).abs() <= 16
            && (arthur.at.1 - self.shown.at.1).abs() <= 8;
        if moved && !(near && self.trail.is_empty()) {
            self.trail.push_back(arthur);
        }
        self.shown.frame = Self::STAND;
        if self.trail.len() > Self::DELAY || (!moved && !near) {
            if let Some(next) = self.trail.pop_front() {
                self.shown = next;
            }
        } else if !moved {
            // Close enough: forget the rest of the way.
            self.trail.clear();
        }
        if throwing || !moved && near {
            (self.shown.left, self.shown.frame) = (arthur.left, arthur.frame);
        }
    }

    /// Position from which it throws, when it can.
    pub(crate) fn hand(&self) -> Option<(i32, i32)> {
        (29..=Self::LIFE)
            .contains(&self.time)
            .then_some(self.shown.at)
    }

    pub(crate) fn over(&self) -> bool {
        self.time > Self::LIFE + 20
    }

    pub(crate) fn sprite(&self) -> Option<Sprite> {
        let frame = match self.time.checked_sub(Self::LIFE + 1) {
            Some(t) => Self::SMOKE + (t / 4) as u16,
            None => self.shown.frame,
        };
        // It flickers.
        ((self.time / 3).is_multiple_of(2) || self.time > Self::LIFE).then_some(Sprite {
            x: self.shown.at.0,
            y: self.shown.at.1,
            flip: !self.shown.left,
            image: Image::Table(Self::TABLE, frame),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(charge: &mut Charge, frames: u32) {
        charge.step(true, true);
        for _ in 0..frames {
            charge.step(false, true);
        }
    }

    #[test]
    fn the_bar_fills_and_empties() {
        let mut c = Charge::EMPTY;
        hold(&mut c, 60);
        assert_eq!((c.lights(), c.full()), (7, None));
        c.step(false, false);
        assert_eq!(c.lights(), 6);
        for _ in 0..11 {
            c.step(false, false);
        }
        assert_eq!(c.lights(), 0);
        assert!(!c.take(), "it was not full");
        hold(&mut c, 95);
        assert_eq!((c.lights(), c.full()), (16, Some(5)));
        c.step(false, false);
        assert_eq!((c.lights(), c.full()), (15, None));
        assert!(c.take() && !c.take());
    }

    #[test]
    fn dragons_leave_the_screen_whirling() {
        assert_eq!(dragon(0), Some((8, 24, 1)));
        let (x, y, _) = dragon(79).unwrap();
        assert!((200..212).contains(&x) && (90..104).contains(&y), "{x},{y}");
        assert!(dragon(200).is_none());
    }

    #[test]
    fn serpents_come_back_to_arthur() {
        let mut s = Spell::new(Weapon::Sword, (500, 100)).unwrap();
        let mut highest = 0;
        for _ in 0..SERPENT_TIME {
            s.step((500, 100));
            highest = highest.max(s.pieces().iter().map(|p| p.y).max().unwrap());
        }
        assert!((195..215).contains(&highest), "{highest}");
        for path in &s.serpents {
            let end = path.last().unwrap();
            assert!(((end.x >> 8) - 500).abs() < 40, "{}", end.x >> 8);
        }
        while !s.over() {
            s.step((500, 100));
        }
        assert!(s.pieces().is_empty());
    }

    #[test]
    fn the_thunder_falls_and_then_spreads() {
        let mut s = Spell::new(Weapon::Lance, (0, 0)).unwrap();
        let mut reach = Vec::new();
        for _ in 0..64 {
            s.step((0, 0));
            let far = s.pieces().iter().map(|p| p.x.abs()).max().unwrap_or(0);
            reach.push(far);
        }
        assert_eq!((reach[38], reach[39], reach[61]), (0, 48, 384));
    }

    #[test]
    fn the_mirror_breaks_at_the_third_touch() {
        let mut m = Mirror::new((0, 0), false);
        assert_eq!(m.bounds(), None, "still flying");
        (m.time, m.landed) = (50, true);
        for _ in 0..3 {
            assert!(m.bounds().is_some() && !m.over());
            m.touched();
            assert_eq!(m.bounds(), None);
            m.spent = 0;
        }
        assert_eq!((m.bounds(), m.broken), (None, Some(0)));
    }

    #[test]
    fn the_double_follows_and_stops_close() {
        let echo = |x| Echo {
            at: (x, 50),
            left: false,
            frame: 1,
        };
        let mut d = Double::new(echo(100));
        for _ in 0..60 {
            d.step(echo(100), false);
        }
        let mut x = 100;
        for _ in 0..80 {
            x += 2;
            d.step(echo(x), false);
        }
        let gap = x - d.shown.at.0;
        assert!((70..=90).contains(&gap), "{gap}");
        for _ in 0..80 {
            d.step(echo(x), false);
        }
        assert!((0..=16).contains(&(x - d.shown.at.0)));
        while !d.over() {
            d.step(echo(x), false);
        }
    }
}
