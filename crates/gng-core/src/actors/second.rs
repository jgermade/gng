//! Enemies and objects of the second stage. Movements, timings and frames were measured from
//! the original.

use super::{at_time, table, Actor, Kind, World};
use crate::{
    game::Event,
    physics::{bounds, Block},
    px,
    rank::changed,
    stage::Ending,
    Image, Sprite,
};
use gng_rom::sprite::Bounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Smoke,
    Rope,
}

/// Terrain box of rocks and turtles.
const SHELL: Bounds = bounds(0, 0, 8, 14);
/// Height of a devil's center over the ground.
const DEVIL_STANDS: i32 = 26;
const TURTLE_SPEED: i32 = 102;
const TURTLE_WALK: [u16; 5] = [6, 7, 8, 12, 9];

/// Speeds of insects when they go straight and up or down, and how fast they do that: most of
/// them, one of each four, and those of the fifth stage.
const INSECTS: [(i32, i32, i32); 3] = [(336, 310, 128), (384, 354, 146), (435, 401, 166)];

mod turtle {
    pub const OPENS: u8 = 0;
    pub const WALKS: u8 = 1;
    /// Crosses the screen without stopping.
    pub const RUNS: u8 = 2;
    /// The same, but after a while it stops and turns to Arthur.
    pub const COMES: u8 = 3;
    pub const RESTS: u8 = 4;
}

mod devil {
    pub const PERCHED: u8 = 0;
    pub const LEAPS: u8 = 1;
    /// High in the air, before one of `DEVIL_PLANS`.
    pub const HOVERS: u8 = 2;
    pub const SWOOPS: u8 = 3;
    pub const BRAKES: u8 = 4;
    pub const DESCENDS: u8 = 5;
    /// At Arthur's height, before a swoop.
    pub const AIMS: u8 = 6;
    /// Takes some steps back, to attack.
    pub const RETREATS: u8 = 7;
    pub const TAUNTS: u8 = 8;
    pub const DASHES: u8 = 9;
    pub const COMES: u8 = 10;
    pub const STANDS: u8 = 11;
    pub const TAKES_OFF: u8 = 12;
    pub const HIT: u8 = 13;
}

const KEY_JUMP: i32 = 976;
const KEY_GRAVITY: i32 = 31;

/// Frames that a devil hovers, which tell what it does next: swoop, go down, or throw stars
/// and swoop.
const DEVIL_PLANS: [u32; 3] = [66, 97, 146];
/// The same when it is at Arthur's height: swoop, or shoot and swoop.
const DEVIL_AIMS: [u32; 2] = [34, 112];
/// When it throws the stars and when it shoots.
const STARS_AT: u32 = 65;
const SHOT_AT: u32 = 31;
/// It follows Arthur, never farther than this.
/// A crouched devil wakes up at this distance.
const DEVIL_WAKES: i32 = 80;
const DEVIL_REACH: i32 = 208;

/// How the columns of ground move, by look: height of the surface over their center, where
/// Arthur sets them off, how far they go and how fast.
const COLUMNS: [(i32, i32, i32, i32); 7] = [
    (20, 4129, -96, 192),
    (34, 4353, -159, 320),
    (34, 4383, -30, 192),
    (34, 4399, -120, 242),
    (58, 4555, 35, 115),
    (58, 4555, 67, 113),
    (58, 3970, 107, 193),
];

/// Places of a flame around the hub of the windmill, 11 frames each: offset, first of its
/// three frames, whether it is mirrored and box.
const ORBIT: [(i32, i32, u16, bool, u32); 17] = [
    (-154, 0, 9, true, 82),
    (-151, 24, 9, true, 82),
    (-142, 48, 15, false, 79),
    (-128, 71, 15, false, 79),
    (-109, 90, 15, false, 79),
    (-86, 106, 12, false, 79),
    (-59, 118, 12, false, 79),
    (-30, 125, 0, false, 79),
    (0, 128, 0, false, 79),
    (29, 125, 0, false, 79),
    (58, 118, 3, false, 80),
    (85, 106, 3, false, 80),
    (108, 90, 3, false, 80),
    (127, 71, 6, false, 80),
    (141, 48, 6, false, 80),
    (150, 24, 9, false, 82),
    (153, 0, 9, false, 82),
];
const ORBIT_TICKS: u32 = 11;

/// Frames of a furnace, from the first glow until it goes out.
const FURNACE: [(u16, u32); 11] = [
    (13, 31),
    (0, 5),
    (1, 5),
    (2, 5),
    (3, 5),
    (4, 5),
    (5, 5),
    (6, 42),
    (8, 5),
    (9, 30),
    (11, 30),
];
/// When the jet comes out, and time from one jet to the next of those in the lava.
const JET: std::ops::Range<u32> = 108..168;
const JET_SPEED: i32 = 394;
const FURNACE_PERIOD: u32 = 400;
/// The burning ceiling.
const CEILING: i32 = 450;

pub fn health(kind: Kind) -> u8 {
    match kind {
        Kind::Insect | Kind::Bat | Kind::Ember => 1,
        Kind::Turtle | Kind::Plant => 2,
        Kind::StarMan => 3,
        // Those of the last stage are weaker.
        Kind::Devil { perched } => 3 + u8::from(perched),
        _ => 0,
    }
}

pub fn score(kind: Kind) -> u32 {
    match kind {
        Kind::Insect | Kind::Bat => 100,
        Kind::Turtle => 200,
        Kind::Plant | Kind::Devil { .. } => 500,
        _ => 0,
    }
}

/// Table, first and last frame, and ticks of the effect that something leaves when it dies.
pub fn death(kind: Kind) -> Option<(u32, u16, u16, u16)> {
    Some(match kind {
        Kind::Insect => (table::INSECT, 5, 7, 4),
        Kind::Bat => (table::BAT, 3, 6, 4),
        Kind::Turtle => (table::TURTLE, 41, 46, 5),
        Kind::Plant => (table::PLANT, 5, 10, 5),
        Kind::Devil { .. } => (table::DEVIL, 9, 14, 7),
        Kind::StarMan => (table::STAR_MAN, 11, 14, 4),
        Kind::Ember => (table::SPARK, 2, 4, 4),
        _ => return None,
    })
}

/// Solid part of an object, for the terrain.
pub fn block(a: &Actor) -> Option<Block> {
    let (x, y) = a.body.px();
    let solid = |half: i32, bottom: i32, top: i32| Block {
        left: x - half,
        right: x + half,
        bottom: y - bottom,
        top: y + top,
        platform: false,
        only_arthur: false,
        crossed: false,
        rise: 0,
        carry: 0,
    };
    match a.kind {
        Kind::Pillar => Some(solid(14, 20, 30)),
        Kind::Column { look } => {
            let half = if look == 4 { 24 } else { 32 };
            Some(solid(half, 60, COLUMNS[usize::from(look)].0))
        }
        Kind::Trap { look } if a.stage == 0 => Some(Block {
            platform: true,
            only_arthur: true,
            rise: [5, 0, -5, 0, 0][usize::from(look)],
            ..solid(16, 8, 0)
        }),
        _ => None,
    }
}

/// Velocity to go from one place to another at a speed.
fn towards(from: (i32, i32), to: (i32, i32), speed: i32) -> (i32, i32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let distance = (dx * dx + dy * dy).isqrt().max(1);
    (dx * speed / distance, dy * speed / distance)
}

impl Actor {
    pub(super) fn second_boxes(&self) -> Option<u32> {
        Some(match self.kind {
            Kind::Rock { .. } => 34,
            Kind::Turtle => match self.stage {
                turtle::WALKS | turtle::RESTS => 86,
                _ => 34,
            },
            Kind::Antlion => 0,
            Kind::Insect => 123,
            Kind::Flame => ORBIT[self.orbit()].4,
            Kind::Devil { .. } if self.stage == devil::HIT => return None,
            Kind::Devil { .. } => 31,
            Kind::ThrownSkull | Kind::StarMan | Kind::Glint => 27,
            Kind::Bat => 76,
            Kind::Plant => 135,
            Kind::Eye => 136,
            Kind::Furnace { .. } if self.frame == 13 => return None,
            Kind::Furnace { .. } => 76,
            Kind::Jet { .. } => 84,
            Kind::Ember | Kind::Spit => 174,
            _ => return None,
        })
    }

    pub(super) fn second_step(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        match self.kind {
            Kind::Decor { look, frame } => {
                self.frame = frame;
                if look == Look::Smoke {
                    self.cycle(0, 6, 15);
                }
            }
            Kind::Pillar => self.frame = 12,
            Kind::Trap { look } => {
                let on_it = dx.abs() <= 16 && (20..36).contains(&dy);
                if self.stage == 0 {
                    self.frame = look;
                    self.age = if on_it { self.age + 1 } else { 0 };
                    if self.age >= 5 {
                        self.enter(1);
                    }
                } else {
                    self.frame = look + 1;
                }
            }
            Kind::Rock { turtle } => self.rock(w, turtle),
            Kind::Turtle => self.turtle(w, dx),
            Kind::Antlion => self.antlion(w, dx),
            Kind::Insect => {
                // It zigzags down and up.
                self.frame = [0, 1, 3, 2][(self.time / 4 % 4) as usize];
                let (level, slanted, slope) = INSECTS[self.part];
                let (speed, slope) = match (self.time + 20) % 120 {
                    0..40 => (slanted, slope),
                    40..60 | 100..120 => (level, 0),
                    _ => (slanted, -slope),
                };
                // The same is added to both, so only those that go to the right are faster.
                let speed = speed * self.side() - 51 + w.grade.word(0x3_BC5C, 2);
                (self.body.vx, self.body.vy) = (speed, slope);
                self.body.advance();
            }
            Kind::Windmill => {
                if self.time % (8 * ORBIT_TICKS) == 1 {
                    w.spawned.push(Actor::new(Kind::Flame, x, y));
                }
            }
            Kind::Flame => {
                self.remove |= self.time >= ORBIT.len() as u32 * ORBIT_TICKS;
                let (dx, dy, first, mirrored, _) = ORBIT[self.orbit()];
                (self.body.x, self.body.y) = (px(self.home.0 + dx), px(self.home.1 + dy));
                self.right = mirrored;
                self.cycle(first, 3, 3);
            }
            Kind::Devil { .. } => self.devil(w, dx, dy),
            Kind::ThrownSkull => {
                self.body.vy -= 40;
                self.body.advance();
                self.cycle(0, 4, 5);
            }
            Kind::StarMan => {
                // Goes out, stops to grow and goes on.
                self.frame = match self.time {
                    0..14 => (self.time / 4) as u16,
                    14..39 => 5 + ((self.time - 14) / 5 % 3) as u16,
                    _ => 8 + (self.time / 5 % 3) as u16,
                };
                if !(14..39).contains(&self.time) {
                    self.body.advance();
                }
            }
            Kind::Glint => {
                self.cycle(0, 2, 5);
                self.body.advance();
            }
            Kind::Column { look } => {
                self.frame = look;
                let (_, trigger, travel, speed) = COLUMNS[usize::from(look)];
                if self.stage == 0 && w.target.0 >= trigger {
                    self.enter(1);
                }
                let done = (self.body.y - px(self.home.1)).abs();
                if self.stage == 1 {
                    self.body.y += travel.signum() * speed.min(px(travel.abs()) - done);
                }
            }
            Kind::Bat => {
                // The curve was decided when it appeared.
                self.cycle(0, 3, 5);
                if self.time > 4 {
                    self.body.vx += self.body.vx.signum() * self.home.0;
                    self.body.vy += self.home.0;
                }
                self.body.advance();
            }
            Kind::Plant => {
                const BITE: [(u16, u32); 4] = [(2, 6), (3, 4), (4, 11), (0, 9)];
                let period = changed(132, w.grade.byte(0x3_D4E8));
                self.face(w.target.0);
                let time = self.time % period;
                match time
                    .checked_sub(period - 30)
                    .and_then(|t| at_time(&BITE, t))
                {
                    Some(step) => self.frame = BITE[step].0,
                    None => self.frame = [0, 1, 2, 1][(time / 9 % 4) as usize],
                }
                if time == period - 9 && dx.abs() < 240 {
                    let at = (x, y + 15);
                    let (vx, vy) = towards(at, w.target, 611 + w.grade.eye());
                    w.events.push(Event::PlantSpit);
                    w.spawned
                        .push(Actor::new(Kind::Eye, at.0, at.1).moving(vx, vy));
                }
            }
            Kind::Eye => {
                self.cycle(11, 3, 9);
                self.body.advance();
            }
            Kind::Furnace { rises } => self.furnace(w, rises),
            Kind::Jet { rises, .. } => {
                self.cycle(0, 6, 3);
                let up = if rises { 1 } else { -1 };
                self.body.vy += up * 10;
                self.body.advance();
                let end = match w.terrain.surface(x, y, 8, 8) {
                    Some(ground) if !rises => ground,
                    None if rises && y > CEILING => y,
                    _ => return,
                };
                self.remove = true;
                let splash = Kind::Effect {
                    table: table::JET_SPLASH,
                    first: 0,
                    last: 1,
                    ticks: 3,
                };
                w.spawned.push(Actor::new(splash, x, end));
            }
            Kind::Key => {
                // Jumps out of the boss. `home.0` is its height on the ground.
                self.cycle(0, 2, 7);
                if self.stage == 0 {
                    self.body.advance();
                    self.body.vy -= KEY_GRAVITY;
                    if self.body.vy < 0 && self.body.px().1 <= self.home.0 {
                        self.body.y = px(self.home.0);
                        self.stage = 1;
                    }
                }
            }
            Kind::Ember => {
                self.cycle(0, 3, 5);
                self.body.advance();
                self.remove |= w.terrain.solid(x, y - 8);
            }
            Kind::Spit => {
                // Up to the ceiling and along it, dropping embers.
                self.cycle(0, 3, 2);
                let side = self.side();
                (self.body.vx, self.body.vy) = match self.time {
                    0..=12 => (side * 512, 1690),
                    13..=24 => (side * 1220, 1300),
                    _ if y < self.home.1 + 146 => (side * 1660, 430),
                    _ => (side * 1792, 0),
                };
                self.body.advance();
                if self.time >= 24 && self.time.is_multiple_of(5) {
                    w.spawned.push(Self::ember(x, y));
                }
                self.remove |= self.time >= 53;
            }
            _ => {}
        }
    }

    pub fn ember(x: i32, y: i32) -> Self {
        Self::new(Kind::Ember, x, y).moving(0, -205)
    }

    /// Index in `ORBIT` of a flame of the windmill.
    fn orbit(&self) -> usize {
        (self.time / ORBIT_TICKS).min(ORBIT.len() as u32 - 1) as usize
    }

    fn rock(&mut self, w: &mut World, turtle: bool) {
        self.frame = [2, 1, 3][(self.time / 3 % 3) as usize];
        if self.stage == 1 {
            self.frame = 1;
            if self.time >= 3 {
                self.body.vy = if turtle { 1434 } else { 1106 };
                self.enter(0);
            }
            return;
        }
        self.body.vx = if turtle { -568 } else { -583 };
        if w.terrain.fly(&mut self.body, SHELL, -40) {
            w.events.push(Event::RockLands);
            // It appears on the ground: only the second time has it jumped.
            self.age += 1;
            if turtle && self.age > 1 {
                self.kind = Kind::Turtle;
                self.health = health(self.kind);
                self.enter(turtle::OPENS);
            } else {
                self.enter(1);
            }
        }
    }

    fn turtle(&mut self, w: &mut World, dx: i32) {
        const OPEN: [(u16, u32); 3] = [(40, 31), (4, 13), (5, 13)];
        if self.time == 1 && self.age == 0 && self.stage != turtle::OPENS {
            self.right = dx > 0;
        }
        self.age += 1;
        self.body.vx = match self.stage {
            turtle::OPENS => {
                match at_time(&OPEN, self.time) {
                    Some(step) => self.frame = OPEN[step].0,
                    None => {
                        self.face(w.target.0);
                        self.enter(turtle::WALKS);
                    }
                }
                0
            }
            turtle::WALKS => {
                self.frame = TURTLE_WALK[(self.time / 10 % 5) as usize];
                // It takes a while to notice that Arthur has gone past.
                if dx * self.side() < -16 {
                    self.enter(turtle::RESTS);
                }
                TURTLE_SPEED * self.side()
            }
            turtle::RESTS => {
                self.frame = 6;
                if self.time >= 61 {
                    self.face(w.target.0);
                    self.enter(turtle::WALKS);
                }
                0
            }
            stage => {
                self.frame = [2, 1, 3][(self.time / 4 % 3) as usize];
                if stage == turtle::COMES && self.time >= 106 {
                    self.enter(turtle::RESTS);
                }
                self.side() * if self.right { 512 } else { 332 }
            }
        };
        self.fall_or_walk(w, SHELL);
    }

    /// Climbs one side of its funnel and goes back down, again and again. The side is the one
    /// where Arthur is.
    fn antlion(&mut self, w: &mut World, dx: i32) {
        const REACH: i32 = 192;
        const IDLE: [(u16, u32); 4] = [(0, 5), (1, 5), (0, 5), (2, 1)];
        const TURN: u32 = 11;
        if self.time.is_multiple_of(32) {
            w.events.push(Event::AntlionClicks);
        }
        self.age += 1;
        if self.stage == 0 {
            // The first time it takes longer.
            let wait = if self.part == 0 { 80 } else { 16 };
            self.frame = at_time(&IDLE, self.age % 16).map_or(0, |i| IDLE[i].0);
            if self.age >= wait {
                self.right = dx > 0;
                self.age = 0;
                self.part = 1;
                self.stage = 1;
            }
            return;
        }
        let (home_x, home_y) = (px(self.home.0), px(self.home.1));
        // The first slope is not as steep as the others.
        let gentle = !self.right && self.home.0 < 2000;
        let (speed, climb) = if gentle { (244, 86) } else { (231, 117) };
        let steps = (px(REACH) / speed) as u32;
        let away = match self.age {
            age if age <= TURN => 0,
            age if age <= TURN + steps => age - TURN,
            age => (TURN + 2 * steps).saturating_sub(age),
        } as i32;
        self.frame = match self.age.checked_sub(TURN) {
            Some(time) if away > 0 => 5 + (time / 11 % 3) as u16,
            _ => 4,
        };
        self.body.x = home_x + self.side() * away * speed;
        self.body.y = home_y + away * climb;
        if self.age >= 2 * (TURN + steps) {
            self.stage = 0;
            self.age = 0;
        }
    }

    fn devil(&mut self, w: &mut World, dx: i32, dy: i32) {
        const THROW: [(u16, u32); 3] = [(15, 96), (16, 7), (17, 9)];
        let (x, y) = self.body.px();
        let flap = [1, 2, 1, 0][(self.time / 5 % 4) as usize];
        if self.stage >= devil::HOVERS && dx.abs() > DEVIL_REACH {
            // Arthur has run away: it comes back behind him.
            self.body.x = px(w.target.0 - dx.signum() * DEVIL_REACH);
            self.face(w.target.0);
            self.health = health(self.kind);
            self.enter(devil::BRAKES);
            self.body.vx = self.side() * 1024;
            self.body.vy = 0;
            return;
        }
        match self.stage {
            // Those of the fifth stage only wait, crouched, until Arthur is near.
            devil::PERCHED if self.kind == (Kind::Devil { perched: false }) => {
                self.frame = 15;
                if dx.abs() < DEVIL_WAKES && dy.abs() < DEVIL_WAKES {
                    self.enter(devil::LEAPS);
                }
            }
            devil::PERCHED => {
                let step = self.time % 112;
                self.frame = at_time(&THROW, step).map_or(15, |i| THROW[i].0);
                if step == 103 && dx.abs() < 400 {
                    let vx = dx.signum() * (dx.abs() * 16 / 5 + 134);
                    let skull = Actor::new(Kind::ThrownSkull, x - 7, y + 7);
                    w.spawned.push(skull.moving(vx, 728));
                }
                if dx >= -10 {
                    self.enter(devil::LEAPS);
                }
            }
            devil::LEAPS => {
                self.frame = if self.time < 10 { 18 } else { flap };
                if self.time == 10 {
                    // Those of the fifth stage get away from Arthur.
                    self.right = self.kind != (Kind::Devil { perched: false }) || dx <= 0;
                    (self.body.vx, self.body.vy) = (self.side() * 768, 720);
                } else if self.time > 10 {
                    self.body.vy = (self.body.vy - 48).max(-1024);
                    self.body.advance();
                    self.settle(w);
                }
            }
            devil::HOVERS => {
                self.frame = flap;
                self.face(w.target.0);
                if self.time == 1 {
                    self.age = w.rng.below(3);
                }
                let plan = DEVIL_PLANS[self.age as usize % 3];
                if plan > STARS_AT + 32 && self.time == STARS_AT {
                    self.throw_stars(w, dy);
                }
                if self.time >= plan {
                    if plan == DEVIL_PLANS[1] {
                        (self.body.vx, self.body.vy) = (0, 0);
                        self.enter(devil::DESCENDS);
                    } else {
                        self.swoop(dx, dy);
                    }
                }
            }
            devil::DESCENDS => {
                self.frame = flap;
                self.body.vy = (self.body.vy - 32).max(-640);
                self.body.advance();
                self.settle(w);
                let low = y <= w.target.1 + 14;
                if self.stage == devil::DESCENDS && low {
                    self.body.vy = 0;
                    self.age = w.rng.below(2);
                    self.enter(devil::AIMS);
                }
            }
            devil::AIMS => {
                self.frame = flap;
                self.face(w.target.0);
                let plan = DEVIL_AIMS[self.age as usize % 2];
                if plan > SHOT_AT + 3 && self.time == SHOT_AT {
                    self.shoot(w, dy);
                }
                if self.time >= plan {
                    self.swoop(dx, dy);
                }
            }
            devil::SWOOPS => {
                self.frame = flap;
                let (speed, time) = self.home;
                let now = self.time as i32;
                if now <= time {
                    self.body.vx = self.side() * 896;
                    self.body.vy = speed * (time - now) / time;
                } else {
                    self.body.vx = self.side() * 1280;
                    self.body.vy += 24;
                }
                if now >= time + 22 {
                    self.enter(devil::BRAKES);
                }
                self.body.advance();
            }
            devil::BRAKES => {
                self.frame = flap;
                let slower = self.body.vx.abs() - 128;
                self.body.vx = self.body.vx.signum() * slower.max(0);
                self.body.vy = (self.body.vy + 40).min(1000);
                self.body.advance();
                if slower <= 0 {
                    self.enter(devil::HOVERS);
                }
            }
            devil::TAKES_OFF => {
                self.frame = 1 + u16::from(self.time > 5);
                self.body.vy = 1264 - 128 * self.time as i32;
                self.body.advance();
                if self.time >= 9 {
                    self.enter(devil::HOVERS);
                }
            }
            devil::HIT => {
                self.frame = 8;
                if self.time <= 9 {
                    self.body.x -= self.side() * 360;
                }
                if self.time >= 12 {
                    let ground = w.terrain.surface(x, y - DEVIL_STANDS, 12, 8);
                    self.enter(if ground.is_some() {
                        devil::STANDS
                    } else {
                        devil::HOVERS
                    });
                }
            }
            _ => self.devil_on_foot(w, dx, dy),
        }
    }

    /// Flies to Arthur's height by the time it gets to him.
    fn swoop(&mut self, dx: i32, dy: i32) {
        let time = (dx.abs() * 256 / 896).max(20);
        let drop = px(dy.min(0) + 4);
        self.home = (2 * drop / time, time);
        self.enter(devil::SWOOPS);
    }

    /// On the ground it steps back, attacks, comes closer and rests.
    fn devil_on_foot(&mut self, w: &mut World, dx: i32, dy: i32) {
        const STEPS: [(u16, u32); 4] = [(3, 5), (4, 9), (3, 5), (5, 9)];
        const RUN: [(u16, u32); 4] = [(3, 3), (4, 5), (3, 3), (5, 5)];
        const WALK_SPEED: i32 = 208;
        const DASH_SPEED: i32 = 880;
        const DASH_TIME: u32 = 90;
        const TAUNT_TIME: u32 = 15;
        let cycle = |steps: &[(u16, u32)], time: u32| {
            let total = steps.iter().map(|s| s.1).sum::<u32>();
            at_time(steps, time % total).map_or(3, |i| steps[i].0)
        };
        self.body.vy = 0;
        if self.stage != devil::DASHES {
            self.face(w.target.0);
        }
        self.body.vx = self.side()
            * match self.stage {
                devil::RETREATS => -WALK_SPEED,
                devil::COMES => WALK_SPEED,
                devil::DASHES => DASH_SPEED,
                _ => 0,
            };
        self.frame = match self.stage {
            devil::RETREATS | devil::COMES => cycle(&STEPS, self.time),
            devil::DASHES => cycle(&RUN, self.time),
            devil::TAUNTS => 6,
            _ => 3,
        };
        let before = self.body;
        let body = bounds(0, 0, 10, DEVIL_STANDS);
        if !w.terrain.walk(&mut self.body, body) {
            // The ground ends here.
            self.body = before;
            self.enter(devil::TAKES_OFF);
            return;
        }
        match self.stage {
            devil::RETREATS if self.time >= self.age => {
                let taunts = w.rng.below(2) == 0;
                self.enter(if taunts { devil::TAUNTS } else { devil::DASHES });
                if taunts {
                    w.events.push(Event::DevilLaughs);
                    self.shoot(w, dy);
                }
            }
            devil::TAUNTS if self.time >= TAUNT_TIME => {
                self.age = 61;
                self.enter(devil::COMES);
            }
            devil::DASHES if self.time >= DASH_TIME => {
                self.age = 31;
                self.enter(devil::COMES);
            }
            devil::COMES if self.time >= self.age => {
                self.age = [48, 80][w.rng.below(2) as usize];
                self.enter(devil::STANDS);
            }
            devil::STANDS if self.time >= self.age => {
                self.age = 61;
                // When Arthur is far above or below, it flies to him.
                let flies = dy.abs() > 60 || dx.abs() > 200;
                self.enter(if flies {
                    devil::TAKES_OFF
                } else {
                    devil::RETREATS
                });
            }
            _ => {}
        }
    }

    /// Ends the fall of a devil when it gets to the ground.
    fn settle(&mut self, w: &World) {
        let (x, y) = self.body.px();
        if self.body.vy > 0 {
            return;
        }
        if let Some(ground) = w.terrain.surface(x, y - DEVIL_STANDS, 14, 0) {
            self.body.y = px(ground + DEVIL_STANDS);
            self.body.vy = 0;
            self.face(w.target.0);
            self.age = 30;
            self.enter(devil::RETREATS);
        } else if y < w.camera.1 + 40 {
            // There is no ground here.
            self.enter(devil::TAKES_OFF);
        }
    }

    /// Three star men from high in the air, or shots when Arthur is at the same height.
    fn throw_stars(&self, w: &mut World, dy: i32) {
        if dy > -60 {
            self.shoot(w, dy);
            return;
        }
        let (x, y) = self.body.px();
        for (vx, vy) in [(768, 0), (542, -542), (0, -768)] {
            let star = Actor::new(Kind::StarMan, x + self.side() * 4, y);
            w.spawned.push(star.moving(self.side() * vx, vy));
        }
    }

    /// One shot, or three that spread.
    fn shoot(&self, w: &mut World, dy: i32) {
        const SPREAD: [(i32, i32); 3] = [(768, 0), (542, 542), (542, -542)];
        let count = [1, 3][w.rng.below(2) as usize];
        let (x, y) = self.body.px();
        for (vx, vy) in SPREAD.into_iter().take(count) {
            let below = count == 1 && dy < -40;
            let (vx, vy) = if below { SPREAD[2] } else { (vx, vy) };
            let shot = Actor::new(Kind::Glint, x + self.side() * 3, y);
            w.spawned.push(shot.moving(self.side() * vx, vy));
        }
    }

    fn furnace(&mut self, w: &mut World, rises: bool) {
        // Those of the lava rest between jets.
        let time = if rises {
            (self.time % FURNACE_PERIOD).saturating_sub(FURNACE_PERIOD - 190)
        } else {
            self.time
        };
        self.frame = match at_time(&FURNACE, time) {
            // The brightest pictures come in pairs.
            Some(i @ (7 | 9 | 10)) => FURNACE[i].0 + (time / 3 % 2) as u16,
            Some(i) => FURNACE[i].0,
            None => {
                self.remove |= !rises;
                13
            }
        };
        if time == 60 {
            w.events.push(Event::FireBursts);
        }
        if JET.contains(&time) && (time - JET.start).is_multiple_of(5) {
            let (x, y) = self.body.px();
            let up = if rises { 1 } else { -1 };
            let speed = JET_SPEED + 10 * (time - JET.start) as i32;
            let head = time == JET.start;
            let jet = Actor::new(Kind::Jet { rises, head }, x, y + up * 12);
            w.spawned.push(jet.moving(0, up * speed));
        }
    }

    pub(super) fn second_hit(&mut self, w: &mut World) {
        match self.kind {
            Kind::Devil { .. } if self.stage != devil::PERCHED => {
                self.face(w.target.0);
                self.enter(devil::HIT);
                w.events.push(Event::BossHit);
            }
            Kind::Devil { .. } | Kind::Turtle | Kind::Plant | Kind::StarMan => {
                w.events.push(Event::BossHit);
            }
            _ => {}
        }
    }

    pub(super) fn second_extra_sprites(&self, out: &mut Vec<Sprite>) {
        if self.kind != Kind::Windmill {
            return;
        }
        let (x, y) = self.body.px();
        let frame = (self.time / ORBIT_TICKS % 8) as u16;
        out.extend(
            [
                Image::Table(table::ARM, frame),
                Image::Upside(table::LOW_ARM, frame),
            ]
            .map(|image| Sprite {
                x,
                y,
                flip: false,
                image,
            }),
        );
    }

    pub(super) fn second_sprite(&self) -> Option<Sprite> {
        let mut flip = self.right;
        let mut upside = false;
        let table = match self.kind {
            Kind::Pillar => table::PILLAR,
            Kind::Decor { look, .. } => match look {
                Look::Smoke => table::SMOKE,
                Look::Rope => table::ROPE,
            },
            Kind::Trap { .. } => table::TRAP,
            Kind::Rock { .. } | Kind::Turtle => table::TURTLE,
            Kind::Antlion => table::ANTLION,
            Kind::Insect => table::INSECT,
            Kind::Flame => table::FLAME,
            Kind::Devil { .. } => table::DEVIL,
            Kind::ThrownSkull => table::THROWN_SKULL,
            Kind::StarMan => table::STAR_MAN,
            Kind::Glint => table::GLINT,
            Kind::Column { .. } => table::COLUMN,
            Kind::Bat => {
                flip = false;
                table::BAT
            }
            Kind::Plant | Kind::Eye => table::PLANT,
            Kind::Furnace { .. } if self.frame == 13 => return None,
            Kind::Furnace { rises } => {
                upside = rises;
                table::FURNACE
            }
            Kind::Jet { rises, head } => {
                upside = rises;
                if head {
                    table::JET_HEAD
                } else {
                    table::JET
                }
            }
            Kind::Key => table::KEY,
            Kind::Ember => table::EMBER,
            Kind::Spit => table::SPIT,
            _ => return None,
        };
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            flip,
            image: if upside {
                Image::Upside(table, self.frame)
            } else {
                Image::Table(table, self.frame)
            },
        })
    }

    /// An insect that crosses the screen, with one of the paces of [`INSECTS`].
    pub fn insect(pace: usize, x: i32, y: i32, right: bool) -> Self {
        let mut insect = Self::new(Kind::Insect, x, y);
        insect.right = right;
        insect.part = pace;
        insect
    }

    /// A bat of fire that comes from a side. How high it appears decides its curve.
    pub fn bat(x: i32, camera_y: i32, height: usize, from_left: bool) -> Self {
        // Height over the camera, speed and turn.
        const CURVES: [(i32, i32, i32, i32); 5] = [
            (64, -423, 73, 4),
            (96, -425, -64, 4),
            (128, -399, -133, 3),
            (160, -352, -284, 5),
            (192, -399, -133, 3),
        ];
        let (height, vx, vy, turn) = CURVES[height % CURVES.len()];
        let side = if from_left { -1 } else { 1 };
        let mut bat = Self::new(Kind::Bat, x, camera_y + height).moving(side * vx, vy);
        bat.home.0 = turn;
        bat
    }

    /// The key that a boss leaves.
    pub fn key(from: (i32, i32), ending: &Ending) -> Self {
        let to = ending.key_to;
        // Enough to be there after 64 frames.
        let (vx, vy) = ((to.0 - from.0) * 4, (to.1 - from.1) * 4 + KEY_JUMP);
        let mut key = Self::new(Kind::Key, from.0, from.1).moving(vx, vy);
        key.home.0 = ending.key_rest;
        key
    }

    /// Whether it is the key and Arthur can take it: not while it falls.
    pub fn offers_key(&self) -> bool {
        self.kind == Kind::Key && self.stage == 1
    }

    /// A turtle that crosses the screen on its shell.
    pub fn runner(x: i32, y: i32, from_left: bool) -> Self {
        let mut runner = Self::new(Kind::Turtle, x, y);
        runner.enter(if from_left {
            turtle::COMES
        } else {
            turtle::RUNS
        });
        runner
    }
}
