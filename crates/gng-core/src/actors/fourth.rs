//! Enemies and objects of the fourth stage. Movements, timings and frames were measured from the
//! original.

use super::{at_time, table, Actor, Kind, World};
use crate::{
    game::Event,
    physics::{bounds, overlap, Block},
    px,
    rank::changed,
    sine,
    stage4::ARTHUR_STANDS,
    Image, Sprite, UNIT,
};
use gng_rom::{
    sprite::{Bounds, ContactBoxes},
    Rom,
};

/// What throws a ball at Arthur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thrower {
    Face,
    Caterpillar,
    Moray,
    Hand,
}

impl Thrower {
    /// Table, first frame and frames of its picture, how long each lasts, and contact box.
    fn look(self) -> (u32, u16, u16, u32, u32) {
        match self {
            Self::Face => (table::PILLAR, 9, 3, 9, 136),
            Self::Caterpillar => (table::PEARL, 0, 3, 9, 139),
            Self::Moray => (table::MORAY, 4, 3, 10, 136),
            Self::Hand => (table::HAND, 10, 2, 9, 206),
        }
    }

    /// Speed, and half degrees between the directions that it can take.
    fn aim(self) -> (i32, i32) {
        match self {
            Self::Face => (550, 45),
            Self::Caterpillar => (512, 45),
            Self::Moray => (560, 45),
            Self::Hand => (434, 90),
        }
    }

    fn event(self) -> Event {
        match self {
            Self::Face => Event::FaceSpits,
            Self::Caterpillar => Event::CaterpillarSpits,
            Self::Moray => Event::MoraySpits,
            Self::Hand => Event::CoinFlies,
        }
    }
}

/// A piece of something that is made of several.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    pub x: i32,
    pub y: i32,
    pub flip: bool,
    pub image: Image,
    /// Index of its contact boxes in the ROM. Some pieces are only a picture.
    pub boxes: Option<u32>,
}

impl Piece {
    fn overlaps(
        &self,
        rom: &Rom,
        which: fn(ContactBoxes) -> Bounds,
        at: (i32, i32),
        b: Bounds,
    ) -> bool {
        self.boxes
            .is_some_and(|i| overlap((self.x, self.y), which(rom.contact_boxes(i)), at, b))
    }
}

mod flower {
    pub const WAITS: u8 = 0;
    pub const SINKS: u8 = 1;
    /// Only its mouth is left, open.
    pub const OPEN: u8 = 2;
    /// Chews Arthur.
    pub const CHEWS: u8 = 3;
    /// Lets him go.
    pub const SPITS: u8 = 4;
}
/// Surface of a flower over the center of its crown, and half of its width.
const CROWN: (i32, i32) = (13, 28);
/// Arthur is caught when he is this far over the mouth.
const MOUTH: i32 = 23;
/// Distance from the crown to the first piece of the stem, and between pieces.
const STEM: (i32, i32) = (24, 16);
/// A flower goes down faster and faster until this speed.
const SINK_SPEED: i32 = 256;
const SINK_PULL: i32 = 4;
/// It bites Arthur after chewing for so long.
const CHEWING: u32 = 213;
const CHEWS: [(u16, u32); 16] = [
    (6, 20),
    (7, 15),
    (8, 15),
    (7, 15),
    (6, 20),
    (7, 15),
    (8, 15),
    (7, 15),
    (8, 10),
    (9, 10),
    (8, 10),
    (9, 10),
    (8, 10),
    (9, 10),
    (8, 10),
    (7, 20),
];

/// Frames between the balls of a stone face, which change.
const FACE_WAITS: [u32; 7] = [115, 174, 204, 84, 144, 169, 77];

mod caterpillar {
    pub const HIDES: u8 = 0;
    pub const OUT: u8 = 1;
}
/// Frames that the bud takes to open, between pieces that come out, and that the mouth takes.
const BUD_TIME: u32 = 85;
const PIECE_TIME: u32 = 20;
const MOUTH_TIME: u32 = 60;
/// Distances between the pieces of a caterpillar, from its root to its head.
const LINKS: [i32; 5] = [12, 13, 14, 18, 22];
/// First ball, and frames between them.
const PEARLS: (u32, u32) = (240, 260);
/// Pieces that go back into the bud after that, and for how long.
const SHRINKS: (usize, u32) = (2, 170);
const PEARL_POSE: [(u16, u32); 6] = [(0, 10), (2, 10), (3, 20), (4, 11), (3, 10), (2, 10)];
/// Frames from the beginning of that pose to the ball.
const PEARL_AT: u32 = 20;
/// Its waves: period, and frames from a joint to the next one.
const WAVE: i32 = 48;
const LAG: usize = 8;

/// Frames that the head of a moray stays out, and that it needs to move. It is the same inside.
const MORAY_STAYS: i32 = 90;
const MORAY_REACH: i32 = 30;
const MORAY_PERIOD: u32 = 165;

mod hand {
    pub const FLAT: u8 = 0;
    pub const RISES: u8 = 1;
    pub const UP: u8 = 2;
}
/// Arthur wakes a flat hand from here.
const HAND_WAKES: (i32, i32) = (170, 100);
const COIN_PERIOD: u32 = 256;

/// Frames that a hole takes to open before a bug comes out.
const HOLE_TIME: u32 = 145;
/// Pieces of a bug, and frames from one to the next one.
const BUG_PIECES: usize = 8;
const BUG_LAG: usize = 14;
const BUG_SPEED: i32 = 85;
/// How far it waves over the ground, and how often.
const BUG_WAVE: (i32, i32) = (5, 61);
const BUG_STANDS: i32 = 7;

mod louse {
    pub const HATCHES: u8 = 0;
    pub const CLIMBS: u8 = 1;
    pub const WALKS: u8 = 2;
}
const LOUSE_HATCHES: [(u16, u32); 9] = [
    (0, 31),
    (1, 4),
    (2, 4),
    (1, 4),
    (2, 4),
    (3, 4),
    (4, 4),
    (3, 4),
    (4, 4),
];

pub fn health(kind: Kind) -> u8 {
    match kind {
        Kind::Bug | Kind::Louse => 1,
        Kind::Moray { .. } | Kind::Hand { .. } => 2,
        Kind::Face | Kind::Caterpillar => 3,
        _ => 0,
    }
}

pub fn score(kind: Kind) -> u32 {
    match kind {
        Kind::Louse => 100,
        Kind::Caterpillar | Kind::Bug => 200,
        Kind::Hand { .. } => 300,
        Kind::Face | Kind::Moray { .. } => 500,
        _ => 0,
    }
}

/// Table, first and last frame, and ticks of the fire that something leaves when it dies.
pub fn death(kind: Kind) -> Option<(u32, u16, u16, u16)> {
    Some(match kind {
        Kind::Face => (table::PILLAR, 3, 8, 4),
        Kind::Hand { .. } => (table::HAND, 12, 17, 4),
        Kind::Moray { .. } => (table::MORAY, 9, 14, 4),
        Kind::Louse => (table::SPARK, 2, 4, 4),
        _ => return None,
    })
}

/// Solid part of an object, for the terrain.
pub fn block(a: &Actor) -> Option<Block> {
    let (x, y) = a.body.px();
    match a.kind {
        Kind::Headstone => Some(Block {
            left: x - 21,
            right: x + 21,
            bottom: y - 20,
            top: y + 30,
            ..Block::default()
        }),
        Kind::Flower { .. } => Some(Block {
            left: x - CROWN.1,
            right: x + CROWN.1,
            bottom: y - 16,
            top: y + CROWN.0,
            platform: true,
            only_arthur: true,
            ..Block::default()
        }),
        _ => None,
    }
}

/// Direction of a vector among those of a wheel, in half degrees.
fn heading(dx: i32, dy: i32, step: i32) -> i32 {
    let ahead = |a: &i32| sine(a + 180) * dx + sine(*a) * dy;
    (0..720)
        .step_by(step as usize)
        .max_by_key(ahead)
        .unwrap_or(0)
}

fn moved((x, y): (i32, i32), angle: i32, distance: i32) -> (i32, i32) {
    let along = |sine: i32| (sine * distance + UNIT / 2).div_euclid(UNIT);
    (x + along(sine(angle + 180)), y + along(sine(angle)))
}

/// How far out of its wall is a moray.
fn moray_reach(time: i32) -> i32 {
    match time.rem_euclid(2 * (MORAY_STAYS + MORAY_REACH)) {
        t if t < MORAY_REACH => t,
        t if t < MORAY_REACH + MORAY_STAYS => MORAY_REACH,
        t if t < 2 * MORAY_REACH + MORAY_STAYS => 2 * MORAY_REACH + MORAY_STAYS - t,
        _ => 0,
    }
}

impl Actor {
    pub(super) fn fourth_boxes(&self) -> Option<u32> {
        Some(match self.kind {
            Kind::Face => 175,
            Kind::Ball { thrower } => thrower.look().4,
            Kind::Hand { .. } => 166 + u32::from(self.frame.min(4)),
            Kind::Louse if self.stage == louse::HATCHES => return None,
            Kind::Louse => 186,
            _ => return None,
        })
    }

    /// Throws a ball at Arthur from a place.
    fn throws(thrower: Thrower, from: (i32, i32), w: &mut World) {
        let (mut speed, step) = thrower.aim();
        if thrower == Thrower::Hand {
            speed += w.grade.coin();
        }
        let angle = heading(w.target.0 - from.0, w.target.1 - from.1, step);
        let ball = Self::new(Kind::Ball { thrower }, from.0, from.1);
        w.spawned
            .push(ball.moving(sine(angle + 180) * speed / UNIT, sine(angle) * speed / UNIT));
        w.events.push(thrower.event());
    }

    pub(super) fn fourth_step(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Flower { depth } => self.flower(w, i32::from(depth)),
            Kind::Face => {
                // The wait and the frame in which its mouth closes.
                let wait = FACE_WAITS[self.age as usize % FACE_WAITS.len()];
                let wait = changed(wait, w.grade.byte(0x3_EE2E));
                self.face(w.target.0);
                self.frame = u16::from(self.stage == 0 || self.time >= 8);
                if self.time >= wait {
                    self.enter(1);
                    self.age += 1;
                    Self::throws(Thrower::Face, (x + 2 * self.side(), y + 14), w);
                }
            }
            Kind::Ball { thrower } => {
                let (_, first, frames, ticks, _) = thrower.look();
                self.cycle(first, frames, ticks);
                self.body.advance();
            }
            Kind::Caterpillar => self.caterpillar(w),
            Kind::Moray { .. } => {
                let time = self.time + self.home.1 as u32 % MORAY_PERIOD;
                let shot = time % MORAY_PERIOD;
                self.frame = if shot < 20 { 2 } else { (time / 9 % 2) as u16 };
                if shot == 0 {
                    let head = self.pieces()[0];
                    Self::throws(Thrower::Moray, (head.x, head.y - 1), w);
                }
            }
            Kind::Hand { throws, right } => {
                self.right = right;
                match self.stage {
                    hand::FLAT => {
                        self.frame = [0, 1, 2, 1][(self.time / 9 % 4) as usize];
                        let near = (w.target.0 - x).abs() < HAND_WAKES.0
                            && (w.target.1 - y).abs() < HAND_WAKES.1;
                        if throws {
                            self.enter(hand::UP);
                        } else if near {
                            self.enter(hand::RISES);
                        }
                    }
                    hand::RISES => {
                        self.frame = 3 + (self.time / 9).min(1) as u16;
                        if self.time >= 18 {
                            self.enter(hand::UP);
                        }
                    }
                    _ => {
                        let time = self.time % changed(COIN_PERIOD, w.grade.byte(0x3_FDE4));
                        let bent = throws && (60..80).contains(&time);
                        self.frame = if bent {
                            8
                        } else {
                            [5, 6, 7, 6][(self.time / 10 % 4) as usize]
                        };
                        if throws && time == 68 {
                            Self::throws(Thrower::Hand, (x + 7 * self.side(), y + 20), w);
                        }
                    }
                }
            }
            Kind::Hole => {
                self.frame = match self.time {
                    ..130 => [0, 1, 2, 1][(self.time / 4 % 4) as usize],
                    _ => 3,
                };
                if self.time == HOLE_TIME - 14 {
                    let mut bug = Self::new(Kind::Bug, x, y);
                    bug.right = self.right;
                    w.spawned.push(bug);
                }
                self.remove |= self.time >= HOLE_TIME;
            }
            Kind::Bug => {
                let ahead = self.side();
                self.body.x += ahead * BUG_SPEED;
                let x = self.body.px().0;
                match w.terrain.surface(x, self.home.1 - BUG_STANDS, 24, 24) {
                    Some(ground) => {
                        // `home` follows the line around which it waves.
                        self.home.1 = ground + BUG_STANDS;
                        let wave = sine(self.time as i32 * 720 / BUG_WAVE.1) * BUG_WAVE.0;
                        self.body.y = px(self.home.1 + wave / UNIT);
                    }
                    None => {
                        self.right = !self.right;
                        self.body.x -= 2 * ahead * BUG_SPEED;
                    }
                }
                self.trail.insert(0, self.body.px());
                self.trail.truncate(BUG_LAG * BUG_PIECES);
                self.frame = u16::from(self.time % 24 >= 16);
            }
            Kind::Louse => self.louse(w),
            _ => {}
        }
    }

    fn flower(&mut self, w: &mut World, depth: i32) {
        let (x, y) = self.body.px();
        let bottom = self.home.1 - depth + MOUTH - ARTHUR_STANDS - CROWN.0;
        let on_it = (w.target.0 - x).abs() <= CROWN.1
            && (w.target.1 - y - CROWN.0 - ARTHUR_STANDS).abs() <= 2;
        match self.stage {
            flower::WAITS => {
                if on_it {
                    self.enter(flower::SINKS);
                }
            }
            flower::SINKS => {
                self.body.vy = -(SINK_PULL * self.time as i32).min(SINK_SPEED);
                self.body.advance();
                if self.time % 34 == 10 {
                    w.events.push(Event::FlowerSinks);
                }
                if self.body.y <= px(bottom) {
                    self.body.y = px(bottom);
                    self.enter(flower::OPEN);
                }
            }
            flower::OPEN => {
                if on_it {
                    w.events.push(Event::FlowerCloses);
                    self.enter(flower::CHEWS);
                }
            }
            flower::CHEWS => {
                // He may have died, or something else may have thrown him away.
                if !on_it || self.time > CHEWING {
                    self.enter(flower::SPITS);
                }
            }
            _ => {
                if self.time >= 90 {
                    self.enter(flower::OPEN);
                }
            }
        }
    }

    /// Center of the flower that holds Arthur, if it does.
    pub fn holds(&self) -> Option<i32> {
        (self.stage == flower::CHEWS && matches!(self.kind, Kind::Flower { .. }))
            .then_some(self.home.0)
    }

    /// Whether the flower bites now what it holds.
    pub fn bites(&self) -> bool {
        self.holds().is_some() && self.time == CHEWING
    }

    fn caterpillar(&mut self, w: &mut World) {
        if self.stage == caterpillar::HIDES {
            self.frame = 10 + (self.time / 8 % 2) as u16;
            if self.time >= BUD_TIME {
                self.enter(caterpillar::OUT);
                self.trail = vec![(180, 0)];
                w.events.push(Event::CaterpillarWakes);
            }
            return;
        }
        self.face(w.target.0);
        let head = self.pieces()[0];
        let goal = heading(w.target.0 - self.home.0, w.target.1 - self.home.1, 45);
        let now = self.trail[0].0;
        let turn = (goal - now + 360).rem_euclid(720) - 360;
        self.trail.insert(0, (now + turn.clamp(-4, 4), 0));
        self.trail.truncate(LAG * LINKS.len() + 1);
        let time = self.time + BUD_TIME;
        let pose = (time + PEARL_AT)
            .checked_sub(PEARLS.0)
            .map(|t| t % PEARLS.1);
        self.frame = if self.time < MOUTH_TIME {
            12 + (self.time / 15) as u16
        } else if let Some(step) = pose.and_then(|t| at_time(&PEARL_POSE, t)) {
            PEARL_POSE[step].0
        } else {
            u16::from(time % 54 >= 36)
        };
        if pose == Some(PEARL_AT) {
            Self::throws(Thrower::Caterpillar, (head.x, head.y), w);
        }
    }

    /// Pieces of a caterpillar that are out of the bud, besides the first one.
    fn links(&self) -> usize {
        let grown = |time: u32| (time / PIECE_TIME) as usize;
        let time = self.time + BUD_TIME;
        match time.checked_sub(PEARLS.0).map(|t| t % PEARLS.1) {
            Some(t) if t < SHRINKS.1 => LINKS.len() - grown(t).min(SHRINKS.0),
            Some(t) => LINKS.len() - SHRINKS.0 + grown(t - SHRINKS.1),
            None => grown(self.time),
        }
        .min(LINKS.len())
    }

    fn louse(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let ground = w.terrain.surface(x, 236, 0, 170);
        match self.stage {
            louse::HATCHES => match at_time(&LOUSE_HATCHES, self.time) {
                Some(step) => self.frame = LOUSE_HATCHES[step].0,
                None => {
                    self.right = w.target.0 > x;
                    self.enter(louse::CLIMBS);
                }
            },
            louse::CLIMBS => {
                self.cycle(6, 3, 4);
                self.body.y += 50 + w.grade.word_by_word(0x4_0D28, 2);
                match ground {
                    Some(ground) if y >= ground => {
                        self.body.y = px(ground);
                        self.enter(louse::WALKS);
                    }
                    // The shell is gone.
                    None => self.enter(louse::WALKS),
                    _ => {}
                }
            }
            _ => {
                self.cycle(if self.right { 9 } else { 12 }, 3, 4);
                self.body.x += self.side() * 307;
                match ground.filter(|g| (g - y).abs() < 8) {
                    Some(ground) => {
                        self.body.y = px(ground);
                        self.body.vy = 0;
                    }
                    None => {
                        self.body.vy -= 0x20;
                        self.body.y += self.body.vy;
                        self.remove |= y < 40;
                    }
                }
            }
        }
    }

    /// The pieces of what has several, first the one that can be hurt.
    pub(super) fn pieces(&self) -> Vec<Piece> {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Caterpillar if self.stage == caterpillar::OUT => {
                let links = self.links();
                // From the root: each piece looks where the previous one looked a moment ago.
                let mut at = self.home;
                let mut pieces = Vec::with_capacity(links + 1);
                for i in 0..=links {
                    let kind = LINKS.len() - links + i;
                    if i > 0 {
                        let joint = kind - 1;
                        let aim = self.trail[(LAG * joint).min(self.trail.len() - 1)].0;
                        let time = self.time as i32 - (LAG * joint) as i32;
                        let angle = aim + sine(time * 720 / WAVE) * 45 / UNIT;
                        let angle = (angle + 22).div_euclid(45) * 45;
                        at = moved(at, angle, LINKS[joint]);
                    }
                    let is_head = kind == LINKS.len();
                    let frame = if is_head { self.frame } else { 9 - kind as u16 };
                    pieces.push(Piece {
                        x: at.0,
                        y: at.1,
                        flip: self.right && is_head,
                        image: Image::Table(table::CATERPILLAR, frame),
                        boxes: Some(match kind {
                            5 => 143,
                            3 | 4 => 144,
                            _ => 148,
                        }),
                    });
                }
                pieces.reverse();
                pieces
            }
            Kind::Moray { slides, right } => {
                let out = if slides {
                    moray_reach(self.time as i32 + self.home.1)
                } else {
                    MORAY_REACH
                };
                let piece = |x, frame, boxes| Piece {
                    x,
                    y,
                    flip: right,
                    image: Image::Table(table::MORAY, frame),
                    boxes,
                };
                let mouth = if self.frame == 2 { 146 } else { 145 };
                let head = if right { x + out } else { x - out };
                vec![piece(head, self.frame, Some(mouth)), piece(x, 3, None)]
            }
            Kind::Bug => (0..BUG_PIECES)
                .map_while(|i| {
                    let (x, y) = *self.trail.get(i * BUG_LAG)?;
                    let frame = match i {
                        0 => self.frame,
                        // The tail points away from the piece that it follows.
                        i if i + 1 == BUG_PIECES => 11 + (self.time / 8 % 3) as u16,
                        _ => 8,
                    };
                    Some(Piece {
                        x,
                        y,
                        flip: self.right,
                        image: Image::Table(table::BUG, frame),
                        boxes: Some(if i == 0 { 118 } else { 187 }),
                    })
                })
                .collect(),
            _ => self.fifth_pieces(),
        }
    }

    /// Whether it is made of pieces, and only its head can be hurt.
    pub(super) fn has_pieces(&self) -> bool {
        matches!(
            self.kind,
            Kind::Caterpillar
                | Kind::Moray { .. }
                | Kind::Bug
                | Kind::Dragon
                | Kind::Demon
                | Kind::Titan { .. }
                | Kind::Fog
        )
    }

    pub(super) fn pieces_touch(&self, rom: &Rom, at: (i32, i32), hurt: Bounds) -> bool {
        let mut pieces = self.pieces().into_iter().enumerate();
        // The box of the head of a bug is only for weapons.
        pieces.any(|(i, p)| {
            if self.kind == Kind::Bug && i == 0 {
                return overlap((p.x, p.y), bounds(0, 0, 6, 6), at, hurt);
            }
            p.overlaps(rom, |b| b.arthur, at, hurt)
        })
    }

    /// Whether a weapon reaches a piece. Remembers which one, for [`head_is_hit`].
    ///
    /// [`head_is_hit`]: Self::head_is_hit
    pub(super) fn pieces_struck(&mut self, rom: &Rom, at: (i32, i32), weapon: Bounds) -> bool {
        let pieces = self.pieces();
        let struck = |p: &Piece| {
            if self.kind == Kind::Bug {
                return overlap((p.x, p.y), bounds(0, 0, 8, 8), at, weapon);
            }
            p.overlaps(rom, |b| b.weapon, at, weapon)
        };
        let part = (0..pieces.len()).find(|&i| !self.is_airy(i) && struck(&pieces[i]));
        let Some(part) = part else {
            return false;
        };
        // Bugs are protected from behind.
        let behind = self.kind == Kind::Bug && (at.0 - pieces[0].x) * self.side() < -4;
        self.part = if behind { part.max(1) } else { part };
        true
    }

    pub(super) fn head_is_hit(&self) -> bool {
        self.part == 0
    }

    pub(super) fn fourth_hit(&mut self, w: &mut World) {
        if health(self.kind) > 1 {
            w.events.push(Event::BossHit);
        }
    }

    /// Everything that is made of pieces burns whole.
    pub(super) fn burn_pieces(&self, w: &mut World) {
        let (table, first) = match self.kind {
            Kind::Caterpillar => (table::CATERPILLAR, 16),
            Kind::Bug => (table::BUG, 14),
            Kind::Moray { .. } => (table::MORAY, 9),
            Kind::Dragon => (table::SPARK, 2),
            _ => return,
        };
        let last = if table == table::SPARK { 4 } else { first + 5 };
        for piece in self.pieces().iter().step_by(2) {
            let fire = Kind::Effect {
                table,
                first,
                last,
                ticks: 5,
            };
            w.spawned.push(Actor::new(fire, piece.x, piece.y));
        }
    }

    pub(super) fn fourth_extra_sprites(&self, out: &mut Vec<Sprite>) {
        let (x, y) = self.body.px();
        // The head is in front of the rest.
        out.extend(self.layers().iter().rev().map(|p| Sprite {
            x: p.x,
            y: p.y,
            flip: p.flip,
            image: p.image,
        }));
        if let Kind::Flower { depth } = self.kind {
            let mouth = self.home.1 - i32::from(depth);
            let mut add = |y, frame| {
                out.push(Sprite {
                    x,
                    y,
                    flip: false,
                    image: Image::Table(table::FLOWER, frame),
                });
            };
            if self.stage < flower::OPEN {
                let phase = (self.time / 10 % 2) as usize;
                for (i, y) in (mouth - 8..=y - STEM.0)
                    .rev()
                    .step_by(STEM.1 as usize)
                    .enumerate()
                {
                    add(y, [2, 4, 3, 5][(i + 2 * phase) % 4]);
                }
                add(y, phase as u16);
            }
            let frame = match self.stage {
                flower::CHEWS => at_time(&CHEWS, self.time).map_or(6, |i| CHEWS[i].0),
                _ => 6,
            };
            add(mouth, frame);
        }
    }

    pub(super) fn fourth_sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Face | Kind::Headstone => table::PILLAR,
            Kind::Ball { thrower } => thrower.look().0,
            Kind::Caterpillar if self.stage == caterpillar::HIDES => table::CATERPILLAR,
            Kind::Hand { .. } => table::HAND,
            Kind::Hole => table::HOLE,
            Kind::Orb { .. } => table::ORB,
            Kind::Louse => table::LOUSE,
            _ => return None,
        };
        let frame = match self.kind {
            Kind::Orb { look } => look,
            Kind::Headstone => 2,
            _ => self.frame,
        };
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            flip: self.right && self.kind != Kind::Louse,
            image: Image::Table(table, frame),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balls_go_in_the_closest_direction() {
        assert_eq!(heading(100, 5, 45), 0);
        assert_eq!(heading(-70, 60, 45), 270);
        assert_eq!(heading(-70, 60, 90), 270);
        assert_eq!(heading(100, 40, 45), 45);
        assert_eq!(heading(0, -9, 90), 540);
    }

    #[test]
    fn morays_go_out_and_in() {
        assert_eq!([0, 10, 60, 125, 200].map(moray_reach), [0, 10, 30, 25, 0]);
    }

    #[test]
    fn caterpillars_grow_and_shrink() {
        let mut c = Actor::new(Kind::Caterpillar, 0, 0);
        c.stage = caterpillar::OUT;
        c.trail = vec![(180, 0)];
        let mut links = |time: u32| {
            c.time = time - BUD_TIME;
            c.links()
        };
        assert_eq!([90, 110, 200, 239].map(&mut links), [0, 1, 5, 5]);
        // After the ball it hides two pieces, and later they come back.
        assert_eq!([245, 290, 400, 431, 460].map(&mut links), [5, 3, 3, 4, 5]);
    }

    #[test]
    fn the_head_of_a_caterpillar_is_at_the_end_of_its_body() {
        let mut c = Actor::new(Kind::Caterpillar, 100, 100);
        c.stage = caterpillar::OUT;
        c.trail = vec![(180, 0)];
        c.time = 150;
        let pieces = c.pieces();
        assert_eq!(pieces.len(), 6);
        assert_eq!((pieces[5].x, pieces[5].y), (100, 100));
        let height = pieces[0].y - 100;
        let length: i32 = LINKS.iter().sum();
        assert!((length - 12..=length).contains(&height), "{height}");
    }

    #[test]
    fn chewing_lasts_until_the_bite() {
        let total: u32 = CHEWS.iter().map(|c| c.1).sum();
        assert!(total >= CHEWING, "{total}");
    }
}
