//! Enemies of the fifth stage. Movements, timings and frames were measured from the original.

use super::{fourth::Piece, table, Actor, Kind, World};
use crate::{game::Event, px, rank::changed, sine, Image, Sprite, UNIT};

/// Pieces of a dragon, and frames from one to the next one.
const DRAGON_PIECES: usize = 8;
const DRAGON_LAG: usize = 8;
/// Speed of its head, and frames that it takes to turn around.
const DRAGON_SPEED: i32 = 400;
const DRAGON_TURN: i32 = 24;
/// Waves of its flight: degrees to each side, in halves, and frames.
const DRAGON_WAVE: (i32, i32) = (40, 40);
/// It turns around when it is this far from Arthur.
const DRAGON_REACH: i32 = 100;

/// Times of a ball with its chain: when it leaves the skull, when it is out, when it goes back.
const FLAIL: [i32; 4] = [22, 50, 80, 101];
const FLAIL_REACH: i32 = 84;

/// How far a demon walks when it sees Arthur, and its speed.
const DEMON_WALK: i32 = 51;
const DEMON_SPEED: i32 = 179;
/// It breathes fire twice in this time: from its belly and from its mouth.
const DEMON_PERIOD: u32 = 488;
/// Fire: when it gathers, when it comes out, when it ends, where it starts, how far it falls in
/// 256 pixels, and where its flames stop.
struct Breath {
    from: u32,
    out: u32,
    until: u32,
    at: (i32, i32),
    falls: i32,
    flames: &'static [i32],
}
const BREATHS: [Breath; 2] = [
    Breath {
        from: 0,
        out: 31,
        until: 148,
        at: (-15, 17),
        falls: 50,
        flames: &[106, 89, 74, 59, 45, 31, 20, 13, 7, 3],
    },
    Breath {
        from: 184,
        out: 215,
        until: 392,
        at: (-15, -6),
        falls: 0,
        flames: &[145, 130, 115, 100, 84, 72, 59, 48, 37, 26, 18, 11, 5],
    },
];
/// Speed of the flames.
const BREATH_SPEED: i32 = 555;

/// Place of the head of a titan for each picture of its arm, and the first picture of the head.
const TITAN: [(u16, i32, i32, u16); 14] = [
    (6, 76, 30, 1),
    (7, 66, 21, 1),
    (8, 57, 18, 1),
    (9, 47, 12, 1),
    (10, 42, 5, 1),
    (11, 37, 2, 5),
    (12, 37, -3, 5),
    (13, 41, -12, 5),
    (14, 42, -23, 5),
    (15, 43, -31, 5),
    (16, 38, -39, 5),
    (17, 40, -56, 9),
    (18, 35, -59, 9),
    (19, 34, -58, 9),
];
const TITAN_TICKS: u32 = 7;
/// Frames that it stops to spit fire: the fast ones and the slow ones.
const TITAN_STOPS: [u32; 2] = [28, 84];
const FLARE_SPEED: i32 = 672;

/// Smoke around the eye of a fog: place, and size from the largest to the smallest.
const FOG: [(i32, i32, u16); 16] = [
    (-10, 9, 0),
    (9, 0, 0),
    (23, 11, 1),
    (24, -9, 1),
    (-16, 14, 1),
    (12, -14, 1),
    (9, -13, 0),
    (-3, -20, 1),
    (-20, -8, 1),
    (-5, -26, 0),
    (24, -20, 2),
    (12, 17, 1),
    (-3, 13, 2),
    (-22, 3, 1),
    (2, 21, 2),
    (32, 2, 2),
];
const FOG_SPEED: i32 = 512;
/// It flies around Arthur, stops and throws rays: frames of each part.
const FOG_FLIES: u32 = 280;
const FOG_STOPS: u32 = 36;
const FOG_RAYS: u32 = 90;
/// Distance from the eye to its rays.
const RAY: i32 = 26;

pub fn health(kind: Kind) -> u8 {
    match kind {
        Kind::Dragon => 2,
        Kind::Fog => 5,
        Kind::Demon => 11,
        Kind::Titan { .. } => 16,
        Kind::Maggot => 1,
        _ => 0,
    }
}

pub fn score(kind: Kind) -> u32 {
    match kind {
        Kind::Dragon => 200,
        Kind::Fog => 500,
        Kind::Demon | Kind::Titan { .. } => 1000,
        _ => 0,
    }
}

/// Table, first and last frame, and ticks of the fire that something leaves when it dies.
pub fn death(kind: Kind) -> Option<(u32, u16, u16, u16)> {
    Some(match kind {
        Kind::Fog => (table::FOG, 12, 15, 5),
        Kind::Demon => (table::DEMON, 5, 7, 8),
        Kind::Maggot => (table::SPARK, 2, 4, 4),
        _ => return None,
    })
}

impl Actor {
    pub(super) fn fifth_boxes(&self) -> Option<u32> {
        Some(match self.kind {
            Kind::Flail { .. } => 98,
            Kind::Flare { .. } => 73,
            Kind::Maggot => 158,
            _ => return None,
        })
    }

    pub(super) fn fifth_step(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Dragon => self.dragon(w),
            Kind::Flail { right } => {
                self.right = !right;
                let [out, stops, back, end] = FLAIL;
                let time = self.time as i32;
                let reach = match time {
                    t if t < out => 0,
                    t if t < stops => (t - out) * 3,
                    t if t < back => FLAIL_REACH,
                    t => (FLAIL_REACH - (t - back) * 4).max(0),
                };
                if time == out {
                    w.events.push(Event::FlailFlies);
                }
                self.body.x = px(self.home.0 + self.side() * reach);
                self.frame = (reach / 16).min(5) as u16;
                self.remove |= time >= end;
            }
            Kind::Demon => {
                let walked = self.home.0 - x;
                if walked < DEMON_WALK {
                    self.body.x -= DEMON_SPEED;
                }
                self.frame = [0, 1, 0, 2][(self.time / 10 % 4) as usize];
                let time = self.time % DEMON_PERIOD;
                for breath in &BREATHS {
                    if (breath.out - 4..breath.out + 6).contains(&time) {
                        self.frame = 3;
                    }
                    let out = (breath.out..breath.until).contains(&time);
                    if out && (time - breath.out).is_multiple_of(8) {
                        w.events.push(Event::DemonBreathes);
                    }
                }
            }
            Kind::Titan { right, slow } => {
                self.right = right;
                // `home.1` counts the steps to the next stop, and `stage` is whether it stops.
                if self.age == 0 && self.time == 1 && self.stage == 0 {
                    self.home.1 = 4;
                }
                if self.stage == 1 {
                    let (_, dx, dy, look) = TITAN[usize::from(self.frame)];
                    if self.time == 3 {
                        let class = (look / 4) as u8;
                        let (ahead, up) = if class == 2 { (-5, -5) } else { (0, -8) };
                        let at = (x + self.side() * (dx + ahead), y + dy + up);
                        let mut flare = Self::new(Kind::Flare { class }, at.0, at.1);
                        flare.right = right;
                        w.spawned.push(flare);
                    }
                    if self.time >= TITAN_STOPS[usize::from(slow)] {
                        self.enter(0);
                        self.home.1 = 10 + w.rng.below(16) as i32;
                    }
                } else if self.time >= TITAN_TICKS {
                    self.time = 0;
                    let last = TITAN.len() as u32 - 1;
                    self.age = (self.age + 1) % (2 * last);
                    self.frame = self.age.min(2 * last - self.age) as u16;
                    self.home.1 -= 1;
                    if self.home.1 <= 0 {
                        self.enter(1);
                    }
                }
            }
            Kind::Flare { class } => {
                let k = u16::from(class);
                self.frame = match self.time {
                    ..5 => 2 * k + (self.time / 2 % 2) as u16,
                    5..10 => 6 + 3 * k,
                    10..20 => 15 + 3 * k + (self.time as u16 - 10) / 4,
                    20..26 => 24 + k,
                    _ => 27 + 3 * k + (self.time / 4 % 3) as u16,
                };
                // Down in steps of 22.5 degrees.
                let angle = [-90, -45, 0][usize::from(class)];
                let speed = FLARE_SPEED * (self.time as i32).min(26) / 26;
                self.body.vx = self.side() * sine(angle + 180) * speed / UNIT;
                self.body.vy = sine(angle) * speed / UNIT;
                self.body.advance();
            }
            Kind::Fog => self.fog(w),
            Kind::Soul => {
                self.cycle(0, 3, 6);
                self.body.advance();
            }
            Kind::Maggot => {
                self.cycle(0, 3, 4);
                self.body.advance();
            }
            _ => {}
        }
    }

    /// Flies from side to side near Arthur, turning up or down. `home` holds the direction of its
    /// head in half degrees and the frames until it turns.
    fn dragon(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        if self.time == 1 {
            w.events.push(Event::DragonComes);
            self.right = dx > 0;
            self.home = (0, 50);
        }
        let heading = if self.stage == 0 {
            self.home.1 -= 1;
            let away = dx.abs() > DRAGON_REACH && (dx > 0) != self.right;
            if self.home.1 <= 0 || away {
                self.enter(1);
                // Mostly to the height of Arthur.
                let up = (dy > 0) != (w.rng.below(4) == 0);
                self.home.0 = if up { 1 } else { -1 };
            }
            sine(self.age as i32 * 720 / DRAGON_WAVE.1) * DRAGON_WAVE.0 / UNIT
        } else {
            let turned = self.time as i32 * 360 / DRAGON_TURN;
            if turned >= 360 {
                self.right = !self.right;
                self.enter(0);
                self.home.1 = 36 + w.rng.below(70) as i32;
                0
            } else {
                self.home.0 * turned
            }
        };
        self.age += 1;
        // After half a turn the picture looks to the other side.
        self.body.vx = self.side() * sine(heading + 180) * DRAGON_SPEED / UNIT;
        self.body.vy = sine(heading) * DRAGON_SPEED / UNIT;
        self.body.advance();
        self.trail.insert(0, self.body.px());
        self.trail.truncate(DRAGON_LAG * DRAGON_PIECES + 4);
    }

    /// Where a piece of a dragon goes: whether to the right, and its slope.
    fn course(&self, at: usize) -> (bool, usize) {
        let last = self.trail.len() - 1;
        let (new, old) = (self.trail[at.min(last)], self.trail[(at + 4).min(last)]);
        let (dx, dy) = (new.0 - old.0, new.1 - old.1);
        let side = if dx == 0 { self.right } else { dx > 0 };
        let (ahead, up) = (dx.abs(), dy.abs());
        let steep = usize::from(2 * up > ahead) + usize::from(up > 2 * ahead);
        (side, if dy > 0 { 2 - steep } else { 2 + steep })
    }

    /// Circles around Arthur, stops to throw rays, and goes on. Its smoke follows the eye.
    fn fog(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        match self.stage {
            0 => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                // `home.0` is its direction. It turns to Arthur slowly, so it goes around him.
                if self.age == 0 {
                    self.home.0 = 360;
                }
                self.age += 1;
                let (cos, sin) = (sine(self.home.0 + 180), sine(self.home.0));
                let left = cos / 16 * dy > sin / 16 * dx;
                self.home.0 += if left { 3 } else { -3 };
                self.body.vx = cos * FOG_SPEED / UNIT;
                self.body.vy = sin * FOG_SPEED / UNIT;
                self.body.advance();
                if self.time >= changed(FOG_FLIES, w.grade.unsigned(0x3_38CA)) {
                    self.enter(1);
                }
            }
            _ => {
                if self.time == FOG_STOPS {
                    w.events.push(Event::CloudRushes);
                }
                if self.time >= FOG_STOPS + FOG_RAYS {
                    self.enter(0);
                }
            }
        }
        // It blinks from time to time.
        self.frame = [2, 1, 0, 0, 0, 0, 0, 1][(self.age / 12 % 8) as usize];
        if self.stage == 1 {
            self.frame = 0;
        }
        self.trail.insert(0, self.body.px());
        self.trail.truncate(FOG.len() + 1);
    }

    pub(super) fn fifth_pieces(&self) -> Vec<Piece> {
        let (x, y) = self.body.px();
        let piece = |x, y, flip, table, frame, boxes| Piece {
            x,
            y,
            flip,
            image: Image::Table(table, frame),
            boxes: Some(boxes),
        };
        match self.kind {
            Kind::Dragon if !self.trail.is_empty() => (0..DRAGON_PIECES)
                .map(|i| {
                    let at = i * DRAGON_LAG;
                    let (x, y) = self.trail[at.min(self.trail.len() - 1)];
                    let (right, slope) = self.course(at);
                    let chews = (self.age / 10 % 2) as u16;
                    let frame = match i {
                        0 => [8, 6, 0, 2, 4][slope] + chews,
                        2 | 5 => [14, 15, 16, 17, 14][slope],
                        7 => [22, 21, 18, 19, 20][slope],
                        _ => [10, 11, 12, 13, 10][slope],
                    };
                    let boxes = if i == 0 { 138 } else { 137 };
                    piece(x, y, right, table::DRAGON, frame, boxes)
                })
                .collect(),
            Kind::Demon => {
                let mut pieces = vec![piece(x, y, false, table::DEMON, self.frame, 176)];
                let time = self.time % DEMON_PERIOD;
                let flicker = |i: usize| ((self.time / 2 + i as u32) % 3) as u16;
                for breath in &BREATHS {
                    let from = (x + breath.at.0, y + breath.at.1);
                    if (breath.from..breath.out).contains(&time) {
                        let frame = 9 + flicker(0);
                        pieces.push(piece(from.0, from.1, false, table::BREATH, frame, 181));
                    }
                    if !(breath.out..breath.until).contains(&time) {
                        continue;
                    }
                    let gone = (time - breath.out) as i32 * BREATH_SPEED / 256;
                    for (i, &stop) in breath.flames.iter().enumerate() {
                        let far = gone.min(stop);
                        let (size, boxes) = match far {
                            ..20 => (9, 181),
                            20..45 => (6, 180),
                            _ if i == 0 && gone >= stop => (0, 177),
                            _ => (3, 178),
                        };
                        let at = (from.0 - far, from.1 - far * breath.falls / 256);
                        let frame = size + flicker(i);
                        pieces.push(piece(at.0, at.1, false, table::BREATH, frame, boxes));
                    }
                }
                pieces
            }
            Kind::Titan { right, .. } => {
                let (arm, dx, dy, look) = TITAN[usize::from(self.frame)];
                let mouth = if self.stage == 1 {
                    2
                } else {
                    (self.time / 4 % 2) as u16
                };
                let boxes = [188, 189, 190][usize::from(look / 4)];
                let head = (x + self.side() * dx, y + dy);
                let mut arm = piece(x, y, right, table::TITAN_ARM, arm, 0);
                arm.boxes = None;
                vec![
                    piece(head.0, head.1, right, table::TITAN, look + mouth, boxes),
                    arm,
                ]
            }
            Kind::Fog if !self.trail.is_empty() => {
                let mut pieces = vec![piece(x, y, false, table::FOG, self.frame, 130)];
                pieces.extend(self.rays().into_iter().map(|(dx, dy, frame)| {
                    piece(x + dx, y + dy, dx * dy < 0, table::RAY, frame, 139)
                }));
                for (i, &(dx, dy, size)) in FOG.iter().enumerate() {
                    let (x, y) = self.trail[i.min(self.trail.len() - 1)];
                    let turn = ((self.age / 5 + i as u32) % 3) as u16;
                    let frame = 3 + 3 * size + turn;
                    pieces.push(piece(x + dx, y + dy, false, table::FOG, frame, 132));
                }
                pieces
            }
            _ => Vec::new(),
        }
    }

    /// Rays around the eye of a fog: place and picture.
    fn rays(&self) -> Vec<(i32, i32, u16)> {
        let Some(time) = self.time.checked_sub(FOG_STOPS).filter(|_| self.stage == 1) else {
            return Vec::new();
        };
        let red = u16::from(time % 30 >= 15);
        (0..8)
            .map(|i| {
                let angle = i * 90;
                let (dx, dy) = (sine(angle + 180) * RAY / UNIT, sine(angle) * RAY / UNIT);
                let frame = match i % 4 {
                    0 => 4,
                    2 => 0,
                    _ => 2,
                };
                (dx, dy, frame + red)
            })
            .collect()
    }

    /// Ends of what is around a demon: while it lives Arthur cannot go past it.
    pub fn bars_way(&self) -> Option<i32> {
        (self.kind == Kind::Demon).then(|| self.body.px().0)
    }

    /// Whether a weapon goes through a piece.
    pub(super) fn is_airy(&self, piece: usize) -> bool {
        match self.kind {
            Kind::Demon => piece > 0,
            Kind::Fog => (1..=self.rays().len()).contains(&piece),
            _ => false,
        }
    }

    pub(super) fn fifth_hit(&mut self, w: &mut World) {
        if health(self.kind) > 1 {
            w.events.push(Event::BossHit);
        }
    }

    pub(super) fn fifth_sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Flail { .. } => table::FLAIL,
            Kind::Flare { .. } => table::FLARE,
            Kind::Maggot => table::MAGGOT,
            Kind::Soul => crate::boss::lucifer::SOUL_TABLE,
            _ => return None,
        };
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            flip: self.right,
            image: Image::Table(table, self.frame),
        })
    }

    /// Thrown by the boss at Arthur.
    pub fn maggot(from: (i32, i32), target: (i32, i32), speed: i32) -> Self {
        let (dx, dy) = (target.0 - from.0, target.1 - from.1);
        let distance = (dx * dx + dy * dy).isqrt().max(1);
        Self::new(Kind::Maggot, from.0, from.1).moving(dx * speed / distance, dy * speed / distance)
    }
}
