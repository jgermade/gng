//! Enemies of the fifth stage. Movements, timings and frames were measured from the original.

use super::{fourth::Piece, table, Actor, Kind, World};
use crate::{game::Event, px, rank::changed, sine, Image, Sprite, UNIT};

/// Pieces of a dragon, and frames from one to the next one.
const DRAGON_PIECES: usize = 8;
const DRAGON_LAG: usize = 8;
/// Its speed, straight and in a turn.
const DRAGON_SPEED: i32 = 384;
const DRAGON_TURNS: i32 = 363;
/// It turns around in this many steps of 22.5 degrees.
const DRAGON_STEPS: i32 = 8;
/// Frames of each step: in its first two turns, in the others, which are towards the height of
/// Arthur, and in the ones that go anywhere.
const DRAGON_FIRST: [i32; 2] = [6, 3];
const DRAGON_WIDE: [i32; 2] = [7, 10];
const DRAGON_TIGHT: i32 = 4;
/// Frames that it flies straight, towards Arthur and away from him.
const DRAGON_NEARS: [i32; 2] = [40, 60];
const DRAGON_LEAVES: [i32; 2] = [1, 24];
/// Its waves: parts of the way where it goes up. It moves a pixel each two frames.
const DRAGON_WAVE: u32 = 44;
const DRAGON_RISES: [std::ops::Range<u32>; 3] = [0..5, 13..24, 38..44];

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
/// The clouds in front of its eye.
const FOG_FRONT: [usize; 4] = [7, 10, 11, 12];
/// What it does, one thing after another: around Arthur, still, across him or around a small
/// circle, still again, and to a new end of its way around.
const FOG_CIRCLES: u8 = 0;
const FOG_WAITS: u8 = 1;
const FOG_CROSSES: u8 = 2;
const FOG_SPINS: u8 = 3;
const FOG_RESTS: u8 = 4;
const FOG_COMES: u8 = 5;
const FOG_TIMES: [u32; 5] = [319, 30, 80, 123, 90];
/// It crosses from side to side in more frames than from top to bottom.
const FOG_CROSSES_WIDE: u32 = 118;
/// Speeds to each side and up. They make its way around Arthur an ellipse of these sizes.
const FOG_SPEED: (i32, i32) = (768, 512);
const FOG_REACH: (i32, i32) = (118, 76);
/// Its directions are 32. It keeps each one for these frames, around Arthur and in the circle.
const FOG_TURNS: [u32; 2] = [8, 4];
/// While it crosses it swings to one side: how far, and frames of each swing.
const FOG_SWING: (i32, i32) = (30, 64);
/// Rays come from the second time around Arthur: after how many frames, each how many, how long
/// they live and how far they go.
const RAYS_BEGIN: (u32, u32) = (150, 60);
const RAYS_PERIOD: u32 = 33;
const RAYS_LAST: u32 = 90;
const RAYS_REACH: i32 = 33;
/// It leaves smoke behind: frames from one to the next one, and pictures of each.
const SMOKE_PERIOD: usize = 20;
const SMOKE: [u16; 12] = [6, 7, 8, 9, 10, 11, 20, 20, 21, 21, 22, 22];
const SMOKE_TICKS: usize = 5;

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

    /// Flies from side to side near Arthur, turning up or down. `stage` counts its flights, which
    /// are even, and its turns. `home` holds the frames of each step of a turn, negative when it
    /// goes down, and the ones of a flight.
    fn dragon(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        let flight = |right: bool, rng: &mut crate::Rng| {
            let nears = (dx >= 0) == right;
            let times = if nears { DRAGON_NEARS } else { DRAGON_LEAVES };
            times[rng.below(2) as usize]
        };
        if self.time == 1 && self.stage == 0 {
            w.events.push(Event::DragonComes);
            self.right = w.rng.below(2) == 0;
            self.home.1 = flight(self.right, w.rng);
        }
        self.age += 1;
        let step = self.home.0.abs().max(1);
        if self.stage.is_multiple_of(2) {
            if self.time as i32 > self.home.1 {
                let turn = usize::from(self.stage / 2);
                let (frames, up) = match DRAGON_FIRST.get(turn) {
                    Some(&frames) => (frames, dy > 0),
                    None if w.rng.below(2) == 0 => (DRAGON_TIGHT, w.rng.below(3) > 0),
                    None => (DRAGON_WIDE[w.rng.below(2) as usize], dy > 0),
                };
                self.home.0 = if up { frames } else { -frames };
                self.enter(self.stage + 1);
            }
        } else if self.time as i32 > step * DRAGON_STEPS {
            self.right = !self.right;
            self.home.1 = flight(self.right, w.rng);
            // After the first turns all the others are alike.
            self.enter(if self.stage < 4 { self.stage + 1 } else { 4 });
        }
        if self.stage.is_multiple_of(2) {
            let wave = self.age / 2 % DRAGON_WAVE;
            let rises = DRAGON_RISES.iter().any(|part| part.contains(&wave));
            self.body.vx = self.side() * DRAGON_SPEED;
            self.body.vy = if rises { 128 } else { -128 };
        } else {
            let step = self.home.0.abs().max(1);
            let turned = (self.time.max(1) as i32 - 1) / step * 720 / (2 * DRAGON_STEPS);
            self.body.vx = self.side() * sine(turned + 180) * DRAGON_TURNS / UNIT;
            self.body.vy = self.home.0.signum() * sine(turned) * DRAGON_TURNS / UNIT;
        }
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

    /// Goes around Arthur, across him, and around him again. Its smoke follows the eye. `home`
    /// holds its direction, of 32 clockwise from the top, and to which side it turns. `rays` is
    /// when its rays begin, and `age` the time since it goes around him.
    fn fog(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        if self.trail.is_empty() {
            self.enter(FOG_COMES);
            self.aim_fog(w);
        }
        self.age += 1;
        // The eye looks at Arthur.
        self.frame = u16::from(dx > 0);
        let across = dx.abs() > dy.abs();
        let speed = |direction: i32| {
            let angle = direction * 720 / 32;
            let (side, up) = (sine(angle), sine(angle + 180));
            (side * FOG_SPEED.0 / UNIT, up * FOG_SPEED.1 / UNIT)
        };
        self.body.vx = 0;
        self.body.vy = 0;
        let lasts = match self.stage {
            FOG_CIRCLES => changed(FOG_TIMES[0], w.grade.unsigned(0x3_38CA)),
            FOG_CROSSES if self.right => FOG_CROSSES_WIDE,
            stage => FOG_TIMES.get(usize::from(stage)).copied().unwrap_or(200),
        };
        match self.stage {
            FOG_CIRCLES => {
                if self.time % 90 == 1 {
                    w.events.push(Event::CloudRumbles);
                }
                (self.body.vx, self.body.vy) = speed(self.home.0);
                if self.time.is_multiple_of(FOG_TURNS[0]) {
                    self.home.0 = (self.home.0 + self.home.1).rem_euclid(32);
                }
                let shoots = self.rays > 0 && self.age == self.rays;
                if shoots {
                    w.events.push(Event::CloudRushes);
                }
            }
            FOG_CROSSES => {
                // The way is chosen when it begins, and kept in the direction.
                let side = if self.home.0 < 16 { 1 } else { -1 };
                let angle = |time: i32| sine(time * 720 / FOG_SWING.1 + 180);
                let time = self.time as i32;
                let swing = px(FOG_SWING.0) * (angle(time - 1) - angle(time)) / UNIT;
                if self.right {
                    self.body.vx = side * FOG_SPEED.1;
                    self.body.vy = -swing;
                } else {
                    self.body.vx = swing;
                    self.body.vy = side * FOG_SPEED.1;
                }
            }
            FOG_SPINS => {
                let angle = self.home.0 * 720 / 32;
                self.body.vx = sine(angle) * FOG_SPEED.1 / UNIT;
                self.body.vy = sine(angle + 180) * FOG_SPEED.1 / UNIT;
                if self.time.is_multiple_of(FOG_TURNS[1]) {
                    self.home.0 = (self.home.0 + self.home.1).rem_euclid(32);
                }
            }
            FOG_COMES => {
                let end = self.fog_end(w.target);
                let (dx, dy) = (end.0 - x, end.1 - y);
                let distance = (dx * dx + dy * dy).isqrt().max(1);
                self.body.vx = dx * FOG_SPEED.0 / distance;
                self.body.vy = dy * FOG_SPEED.1 / distance;
                if distance < 4 {
                    self.age = 0;
                    self.enter(FOG_CIRCLES);
                }
            }
            _ => {}
        }
        self.body.advance();
        if self.stage != FOG_COMES && self.time >= lasts {
            match self.stage {
                FOG_WAITS if w.rng.below(2) == 0 => self.enter(FOG_SPINS),
                FOG_WAITS => {
                    self.right = across;
                    let ahead = if across { dx > 0 } else { dy > 0 };
                    self.home.0 = if ahead { 0 } else { 16 };
                    self.enter(FOG_CROSSES);
                }
                FOG_CROSSES => self.enter(FOG_RESTS),
                FOG_RESTS => {
                    self.rays = RAYS_BEGIN.0 + w.rng.below(RAYS_BEGIN.1);
                    self.enter(FOG_COMES);
                    self.aim_fog(w);
                }
                stage => self.enter(stage + 1),
            }
        }
        self.trail.insert(0, self.body.px());
        self.trail.truncate(SMOKE.len() * SMOKE_TICKS);
    }

    /// Chooses the end of the way around Arthur where it goes on, which is never the nearest one,
    /// and to which side it goes from there.
    fn aim_fog(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (x - w.target.0, y - w.target.1);
        self.home.1 = if w.rng.below(2) == 0 { 1 } else { -1 };
        let other = w.rng.below(2) as i32;
        let quarter = if dx.abs() * FOG_REACH.1 > dy.abs() * FOG_REACH.0 {
            2 * other
        } else {
            1 + 2 * other
        };
        // At the top it goes to a side, at a side up or down.
        self.home.0 = (8 * quarter + 8 * self.home.1).rem_euclid(32);
    }

    /// The place where it begins to go around Arthur in its direction.
    fn fog_end(&self, target: (i32, i32)) -> (i32, i32) {
        let angle = (self.home.0 - 8 * self.home.1) * 720 / 32;
        (
            target.0 + sine(angle) * FOG_REACH.0 / UNIT,
            target.1 + sine(angle + 180) * FOG_REACH.1 / UNIT,
        )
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
                let mut pieces = vec![piece(x, y, self.frame == 1, table::FOG, 0, 130)];
                pieces.extend(self.rays().into_iter().map(|(dx, dy, frame)| {
                    piece(x + dx, y + dy, dx * dy < 0, table::RAY, frame, 139)
                }));
                for (i, &(dx, dy, size)) in FOG.iter().enumerate() {
                    let lag = self.fog_lag((dx, dy)).min(self.trail.len() - 1);
                    let (x, y) = self.trail[lag];
                    let turn = ((self.age / 11 + i as u32) % 3) as u16;
                    let frame = 3 + 3 * size + turn;
                    pieces.push(piece(x + dx, y + dy, false, table::FOG, frame, 132));
                }
                pieces.extend(self.smoke());
                pieces
            }
            _ => Vec::new(),
        }
    }

    /// The pieces from front to back. Some clouds hide the lids of the eye of a fog.
    pub(super) fn layers(&self) -> Vec<Piece> {
        let mut pieces = self.pieces();
        if self.kind == Kind::Fog && !pieces.is_empty() {
            let clouds = 1 + self.rays().len();
            for (i, cloud) in FOG_FRONT.into_iter().enumerate() {
                let front = pieces.remove(clouds + cloud);
                pieces.insert(i, front);
            }
        }
        pieces
    }

    /// How many frames late a cloud follows the eye. Only while it crosses, the ones behind stay
    /// more and more behind.
    fn fog_lag(&self, (dx, dy): (i32, i32)) -> usize {
        let ahead = if self.home.0 < 16 { 1 } else { -1 };
        let behind = if self.right { -dx } else { -dy } * ahead > 0;
        match self.stage {
            FOG_CROSSES if behind => (self.time as usize).min(8 + self.time as usize / 9),
            FOG_CROSSES => 0,
            FOG_RESTS if behind => 20usize.saturating_sub(self.time as usize / 2),
            _ => 2,
        }
    }

    /// Rays that leave the eye of a fog, in groups that make a cross or an X: place and picture.
    /// They blink between two pictures and nothing.
    fn rays(&self) -> Vec<(i32, i32, u16)> {
        let mut rays = Vec::new();
        let ends = FOG_TIMES[0] + FOG_TIMES[1];
        if self.rays == 0 {
            return rays;
        }
        for (group, born) in (self.rays..ends).step_by(RAYS_PERIOD as usize).enumerate() {
            let Some(time) = self.age.checked_sub(born).filter(|t| *t < RAYS_LAST) else {
                continue;
            };
            let other = match time / 4 % 4 {
                0 => 0,
                2 => 1,
                _ => continue,
            };
            let far = time as i32 * RAYS_REACH / RAYS_LAST as i32;
            for i in 0..4 {
                let angle = i * 180 + (group as i32 % 2) * 90;
                let (dx, dy) = (sine(angle + 180).signum(), sine(angle).signum());
                let frame = match (dx, dy) {
                    (_, 0) => 4,
                    (0, _) => 0,
                    _ => 2,
                };
                let far = if dx * dy == 0 { far } else { far * 7 / 10 };
                rays.push((dx * far, dy * far, frame + other));
            }
        }
        rays
    }

    /// Smoke that a fog leaves behind, which stays there. It is drawn in half of the frames.
    fn smoke(&self) -> Vec<Piece> {
        let mut smoke = Vec::new();
        for (i, age) in (self.age as usize % SMOKE_PERIOD..self.trail.len())
            .step_by(SMOKE_PERIOD)
            .enumerate()
        {
            let (x, y) = self.trail[age];
            let (dx, dy) = (x - self.trail[0].0, y - self.trail[0].1);
            if dx * dx + dy * dy < 24 * 24 || (self.age as usize + i) % 2 == 1 {
                continue;
            }
            let frame = SMOKE[age / SMOKE_TICKS];
            smoke.push(Piece {
                x: x - 4,
                y: y - 8,
                flip: false,
                image: Image::Table(table::FOG, frame),
                boxes: None,
            });
        }
        smoke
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
