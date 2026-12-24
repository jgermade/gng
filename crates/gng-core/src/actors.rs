//! Enemies, hazards, items and effects. Behavior is a reimplementation: speeds, timings, health,
//! frame sequences and the conditions to attack were measured from the original.

use crate::{
    game::Event,
    physics::{bounds, Body, Terrain},
    player::{Aim, Throw, Weapon},
    px, Image, Rng, Sprite,
};
use gng_rom::{sprite::Bounds, Rom};

/// Composite sprite tables in the ROM.
pub mod table {
    pub const GRAVE: u32 = 0x3_6FBA;
    pub const REAPER: u32 = 0x7_0408;
    pub const VULTURE: u32 = 0x2_9922;
    pub const FIRE: u32 = 0x3_0BF2;
    pub const SKULL: u32 = 0x2_7672;
    pub const BLADE: u32 = 0x1_D7D8;
    pub const PLANK: u32 = 0x2_DA1A;
    pub const NINJA: u32 = 0x7_07C0;
    pub const PIGMAN: u32 = 0x4_7C2E;
    pub const CHEST: u32 = 0x4_86E2;
    pub const ITEMS: u32 = 0x4_A8BA;
    pub const SPARK: u32 = 0x7_19A0;
    pub const LANCE: u32 = 0x7_0D78;
    pub const FIREBALL: u32 = 0x2_1D18;
    pub const ARMOR_PIECES: u32 = 0xC84E;
}

/// Terrain box of walking creatures.
const WALKER: Bounds = bounds(0, 0, 6, 18);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Weapon(Weapon),
    Armor,
}

/// How a ninja crosses the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    Straight,
    /// Comes down to this height and goes on straight.
    Dive(i32),
    /// Comes down to this height and goes up again.
    Bounce(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flight {
    pub path: Path,
    /// First of the four frames of its spin.
    pub spin: u16,
    /// Frame of the flight in which it stops spinning for a while, if it does.
    pub open_at: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Grave,
    Reaper {
        /// Breaks through the stone of high places instead of rising from the grass.
        stone: bool,
    },
    Vulture,
    Fire,
    Skull,
    Blade {
        large: bool,
    },
    Plank,
    Ninja(Flight),
    Pigman,
    Vomit,
    Chest,
    Item(Item),
    Fireball {
        diagonal: bool,
    },
    /// Plays frames of a table once and disappears.
    Effect {
        table: u32,
        first: u16,
        last: u16,
        ticks: u16,
    },
    ArmorPiece,
}

#[derive(Debug, Clone)]
pub struct Actor {
    pub kind: Kind,
    pub body: Body,
    /// Position where it was created.
    pub home: (i32, i32),
    /// Behavior stage and frames spent in it; meaning depends on the kind.
    pub stage: u8,
    pub time: u32,
    /// Frames spent walking or flying, across stages.
    pub age: u32,
    pub frame: u16,
    pub right: bool,
    pub health: u8,
    pub remove: bool,
}

/// What an actor sees of the game while thinking.
pub struct World<'a> {
    pub terrain: &'a Terrain<'a>,
    /// Arthur's position.
    pub target: (i32, i32),
    /// Left edge of the screen.
    pub camera: (i32, i32),
    pub rng: &'a mut Rng,
    pub events: &'a mut Vec<Event>,
    pub spawned: Vec<Actor>,
}

/// Frames of a reaper and how long each lasts.
const REAPER_RISE: [(u16, u32); 7] = [
    (11, 13),
    (14, 13),
    (36, 13),
    (20, 13),
    (23, 13),
    (24, 13),
    (6, 14),
];
const REAPER_BREAK_OUT: [(u16, u32); 7] = [
    (10, 13),
    (12, 17),
    (13, 17),
    (19, 13),
    (15, 13),
    (18, 13),
    (26, 14),
];
const REAPER_SWIPE: [(u16, u32); 5] = [(3, 3), (5, 3), (4, 3), (2, 5), (1, 5)];
const REAPER_SINK: [(u16, u32); 7] = [
    (6, 9),
    (24, 9),
    (23, 9),
    (20, 9),
    (36, 13),
    (14, 13),
    (11, 13),
];
/// Reapers can be hit once they are this far out of the ground, or until this far into it.
const REAPER_OUT: usize = 4;
const REAPER_IN: usize = 3;
/// Frames a reaper walks before going back into the ground.
const REAPER_WALK: u32 = 240;

/// Frames a ninja stays without spinning.
const NINJA_OPEN: u32 = 152;

/// Stages of the pigman.
mod pig {
    pub const STAND: u8 = 0;
    pub const WALK: u8 = 1;
    pub const CHARGE: u8 = 2;
    pub const SICK: u8 = 3;
    pub const HIT: u8 = 4;
}

const fn rise(stone: bool) -> &'static [(u16, u32)] {
    if stone {
        &REAPER_BREAK_OUT
    } else {
        &REAPER_RISE
    }
}

/// Position in a list of frames and durations, if it has not ended.
fn at_time(steps: &[(u16, u32)], mut time: u32) -> Option<usize> {
    for (i, (_, ticks)) in steps.iter().enumerate() {
        if time < *ticks {
            return Some(i);
        }
        time -= ticks;
    }
    None
}

impl Actor {
    pub fn new(kind: Kind, x: i32, y: i32) -> Self {
        let health = match kind {
            Kind::Ninja(_) | Kind::Reaper { .. } => 1,
            Kind::Vulture | Kind::Fire | Kind::Chest => 2,
            Kind::Pigman => 6,
            _ => 0,
        };
        Self {
            kind,
            body: Body::at(x, y),
            home: (x, y),
            stage: 0,
            time: 0,
            age: 0,
            frame: 0,
            right: false,
            health,
            remove: false,
        }
    }

    fn moving(mut self, vx: i32, vy: i32) -> Self {
        self.body.vx = vx;
        self.body.vy = vy;
        self
    }

    fn enter(&mut self, stage: u8) {
        self.stage = stage;
        self.time = 0;
    }

    fn face(&mut self, target_x: i32) {
        self.right = target_x > self.body.px().0;
    }

    fn side(&self) -> i32 {
        if self.right {
            1
        } else {
            -1
        }
    }

    /// Cycles through `count` frames from `first`, `ticks` game frames each.
    fn cycle(&mut self, first: u16, count: u16, ticks: u32) {
        self.frame = first + (self.time / ticks % u32::from(count)) as u16;
    }

    /// Index of its contact boxes in the ROM.
    fn boxes(&self) -> Option<u32> {
        Some(match self.kind {
            Kind::Reaper { stone: false } => 0,
            Kind::Reaper { stone: true } if self.stage == 0 => 3,
            Kind::Reaper { stone: true } => 0,
            Kind::Vulture => 5,
            Kind::Fire if self.stage == 0 => return None,
            Kind::Fire => 31,
            Kind::Skull => 120,
            Kind::Blade { large: false } => 4,
            Kind::Blade { large: true } => 142,
            Kind::Ninja(_) if self.open() => 11,
            Kind::Ninja(flight) => 8 + u32::from(flight.spin / 4).min(2),
            Kind::Pigman => 70,
            Kind::Vomit if self.stage == 0 => 83,
            Kind::Vomit => 88,
            Kind::Chest if self.stage > 0 && self.time > 30 => 103,
            _ => return None,
        })
    }

    fn turned(&self, b: Bounds) -> Bounds {
        Bounds {
            x: if self.right { -b.x } else { b.x },
            ..b
        }
    }

    /// Box that hurts Arthur on contact, if any.
    pub fn harm(&self, rom: &Rom) -> Option<Bounds> {
        let harmless = match self.kind {
            Kind::Reaper { .. } => self.stage != 1,
            Kind::Fire | Kind::Chest => true,
            Kind::Pigman => self.stage == pig::HIT,
            Kind::Fireball { .. } => return Some(bounds(0, 0, 6, 6)),
            _ => false,
        };
        (!harmless)
            .then_some(self.boxes())?
            .map(|i| self.turned(rom.contact_boxes(i).arthur))
    }

    /// Box that Arthur's weapons can hit, if any.
    pub fn target(&self, rom: &Rom) -> Option<Bounds> {
        let untouchable = match self.kind {
            Kind::Grave => return Some(bounds(-2, -7, 22, 11)),
            Kind::Reaper { stone } => match self.stage {
                0 => at_time(rise(stone), self.time)
                    .is_some_and(|i| i < REAPER_OUT - usize::from(stone)),
                3 => at_time(&REAPER_SINK, self.time).is_some_and(|i| i >= REAPER_IN),
                _ => false,
            },
            Kind::Skull => true,
            Kind::Pigman => self.stage == pig::HIT,
            _ => false,
        };
        (!untouchable)
            .then_some(self.boxes())?
            .map(|i| self.turned(rom.contact_boxes(i).weapon))
    }

    /// Whether a ninja has stopped spinning. Only then can it be killed.
    fn open(&self) -> bool {
        self.stage == 1
    }

    /// Called when it has just hurt Arthur.
    pub fn connected(&mut self) {
        if matches!(self.kind, Kind::Reaper { .. }) {
            self.enter(2);
        }
    }

    pub fn score(&self) -> u32 {
        match self.kind {
            Kind::Reaper { .. } | Kind::Vulture => 100,
            Kind::Ninja(_) | Kind::Fire => 200,
            Kind::Pigman => 500,
            _ => 0,
        }
    }

    /// Reacts to a weapon. Returns true if this kills it.
    pub fn damage(&mut self, w: &mut World) -> bool {
        let spinning = matches!(self.kind, Kind::Ninja(_)) && !self.open();
        if self.health == 0 || spinning {
            return false;
        }
        self.health -= 1;
        if self.health > 0 {
            if self.kind == Kind::Pigman {
                self.enter(pig::HIT);
            }
            return false;
        }
        self.remove = true;
        let (x, y) = self.body.px();
        let effect = |table, first, last, ticks| {
            Actor::new(
                Kind::Effect {
                    table,
                    first,
                    last,
                    ticks,
                },
                x,
                y,
            )
        };
        match self.kind {
            Kind::Reaper { .. } => w.spawned.push(effect(table::REAPER, 37, 42, 4)),
            Kind::Vulture => w.spawned.push(effect(table::VULTURE, 26, 31, 4)),
            Kind::Ninja(_) => w.spawned.push(effect(table::NINJA, 17, 22, 4)),
            Kind::Fire => w.spawned.push(effect(table::FIRE, 15, 20, 5)),
            Kind::Pigman => w.spawned.push(effect(table::PIGMAN, 12, 22, 4)),
            Kind::Chest => {
                w.spawned.push(effect(table::CHEST, 7, 11, 4));
                let item = match w.rng.below(4) {
                    0 | 1 => Item::Armor,
                    2 => Item::Weapon(Weapon::Dagger),
                    _ => Item::Weapon(Weapon::Axe),
                };
                w.spawned.push(Actor::new(Kind::Item(item), x, y));
                return false;
            }
            _ => {}
        }
        true
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        match self.kind {
            Kind::Grave => {}
            Kind::Reaper { stone } => self.reaper(w, stone, dx),
            Kind::Vulture => self.vulture(w, dx),
            Kind::Fire => self.fire(w, dx),
            Kind::Skull => {
                // Gravity 25/256 px per frame squared, slowing down sideways.
                self.body.vy -= 25;
                self.body.vx -= self.body.vx.signum() * 4;
                self.body.advance();
                self.cycle(0, 4, 7);
            }
            Kind::Blade { large } => self.blade(large),
            Kind::Plank => self.plank(w),
            Kind::Ninja(flight) => self.ninja(w, flight),
            Kind::Pigman => self.pigman(w, dx, dy),
            Kind::Vomit => {
                if self.stage == 0 {
                    self.frame = if self.time < 4 { 30 } else { 24 };
                    self.body.vy = -0x400;
                    // It goes through the floor the pigman stands on.
                    if y > self.home.1 - 50 {
                        self.body.advance();
                    } else if w.terrain.fly(&mut self.body, bounds(0, 0, 3, 6), 0) {
                        self.enter(1);
                    }
                } else {
                    self.frame = [32, 41, 40, 39][(self.time / 2).min(3) as usize];
                    self.remove |= self.time >= 8;
                }
            }
            Kind::Chest => {
                if self.stage == 0 {
                    // Rises from the ground once Arthur has gone past it.
                    if (80..200).contains(&dx) {
                        w.events.push(Event::ChestRise);
                        self.enter(1);
                    }
                } else {
                    self.frame = (self.time / 6).min(5) as u16;
                }
            }
            Kind::Item(item) => {
                w.terrain.fly(&mut self.body, bounds(0, 0, 6, 8), -0x20);
                self.frame = match item {
                    Item::Weapon(Weapon::Lance) => 5,
                    Item::Weapon(Weapon::Dagger) => 7,
                    Item::Weapon(Weapon::Axe) => 13,
                    Item::Armor => 21,
                };
                self.remove |= self.time > 900;
            }
            Kind::Fireball { diagonal } => {
                self.body.vx = if diagonal { -363 } else { -544 };
                self.body.vy = if diagonal { -363 } else { 0 };
                self.body.advance();
                self.cycle(if diagonal { 27 } else { 33 }, 3, 3);
                let (x, y) = self.body.px();
                if w.terrain.solid(x, y - 4) {
                    self.remove = true;
                    let end = Kind::Effect {
                        table: table::FIREBALL,
                        first: 36,
                        last: 38,
                        ticks: 5,
                    };
                    w.spawned.push(Actor::new(end, x, y));
                }
            }
            Kind::Effect {
                first, last, ticks, ..
            } => {
                self.frame = first + ((self.time - 1) / u32::from(ticks)) as u16;
                self.remove |= self.frame > last;
            }
            Kind::ArmorPiece => {
                self.body.vy -= 0x38;
                self.body.advance();
            }
        }
        // Forget things that are far away; placed ones come back with the level.
        let (sx, sy) = (self.body.px().0 - w.camera.0, self.body.px().1 - w.camera.1);
        self.remove |= !(-96..480).contains(&sx) || !(-48..=460).contains(&sy);
    }

    fn reaper(&mut self, w: &mut World, stone: bool, dx: i32) {
        match self.stage {
            0 => {
                if self.time == 1 {
                    w.events.push(Event::ReaperRise);
                }
                self.right = dx > 0;
                match at_time(rise(stone), self.time) {
                    Some(i) => self.frame = rise(stone)[i].0,
                    None => self.enter(1),
                }
            }
            1 | 2 => {
                self.age += 1;
                self.frame = [0, 1, 2, 1][(self.time / 5 % 4) as usize];
                if self.stage == 2 {
                    match at_time(&REAPER_SWIPE, self.time) {
                        Some(i) => self.frame = REAPER_SWIPE[i].0,
                        None => self.enter(1),
                    }
                }
                self.body.vx = self.side() * 179;
                let before = self.body;
                self.fall_or_walk(w, WALKER);
                let blocked = self.body.x == before.x && self.body.y == before.y;
                if blocked || (self.age >= REAPER_WALK && self.body.vy == 0) {
                    self.enter(3);
                }
            }
            _ => match at_time(&REAPER_SINK, self.time) {
                Some(i) => self.frame = REAPER_SINK[i].0,
                None => self.remove = true,
            },
        }
    }

    fn ninja(&mut self, w: &mut World, flight: Flight) {
        if self.time == 1 && self.age == 0 {
            w.events.push(Event::NinjaFlight);
        }
        if self.stage == 1 {
            self.frame = if self.time < 4 {
                16
            } else {
                8 + (self.time / 5 % 3) as u16
            };
            (self.body.vx, self.body.vy) = (-89, 0);
            if self.time >= NINJA_OPEN {
                self.enter(2);
            }
        } else {
            self.age += 1;
            self.cycle(flight.spin, 4, 2);
            let y = self.body.px().1;
            (self.body.vx, self.body.vy) = match flight.path {
                Path::Straight => (-359, 0),
                Path::Dive(to) if y > to => (-409, -204),
                Path::Dive(_) => (-384, 0),
                Path::Bounce(to) => {
                    if y <= to {
                        // Remembered as the direction it faces.
                        self.right = true;
                    }
                    (-307, if self.right { 153 } else { -153 })
                }
            };
            if flight.open_at == Some(self.age) {
                self.enter(1);
            }
        }
        self.body.advance();
    }

    fn fall_or_walk(&mut self, w: &World, b: Bounds) {
        if self.body.vy == 0 && w.terrain.walk(&mut self.body, b) {
            return;
        }
        self.body.vx = 0;
        w.terrain.fly(&mut self.body, b, -0x38);
    }

    fn vulture(&mut self, w: &mut World, dx: i32) {
        const DIVE: [(i32, i32); 5] = [(480, 0), (442, -183), (339, -339), (183, -442), (0, -480)];
        match self.stage {
            0 => {
                self.frame = [2, 2, 6, 6, 3, 4, 5, 4, 3, 2][(self.time / 12 % 10) as usize];
                self.face(w.target.0);
                // It only attacks from behind.
                if self.time > 60 && (72..240).contains(&dx) {
                    self.enter(1);
                }
            }
            1 => {
                self.cycle(9, 3, 8);
                let (vx, vy) = DIVE[(self.time / 14).min(4) as usize];
                self.body.vx = vx * self.side();
                self.body.vy = vy;
                self.body.advance();
                let (x, y) = self.body.px();
                if w.terrain.surface(x, y - 12, 6, 0).is_some() {
                    self.face(w.target.0);
                    self.body.vy = 0;
                    self.enter(2);
                }
            }
            2 => {
                self.cycle(12, 4, 8);
                self.body.vx = 416 * self.side();
                self.body.vy = 0;
                if !w.terrain.walk(&mut self.body, bounds(0, 0, 6, 14)) {
                    self.enter(3);
                }
            }
            _ => {
                // Out of ground: it flies away.
                self.cycle(9, 3, 12);
                (self.body.vx, self.body.vy) = (368 * self.side(), 368);
                self.body.advance();
            }
        }
    }

    fn fire(&mut self, w: &mut World, dx: i32) {
        const GROW: [(u16, u32); 7] = [(4, 5), (5, 6), (6, 6), (7, 6), (8, 6), (9, 6), (10, 5)];
        const SPIT: [(u16, u32); 7] = [
            (10, 5),
            (12, 5),
            (13, 11),
            (14, 9),
            (10, 10),
            (11, 10),
            (10, 10),
        ];
        /// Frames walking between attacks, and how far from home it goes.
        const WALK: u32 = 97;
        const RANGE: i32 = 47;
        match self.stage {
            0 => match at_time(&GROW, self.time) {
                Some(i) => self.frame = GROW[i].0,
                None => {
                    // The first walk is away from Arthur.
                    self.right = dx < 0;
                    self.enter(1);
                }
            },
            1 => {
                match at_time(&SPIT, self.time) {
                    Some(i) => self.frame = SPIT[i].0,
                    None => self.enter(2),
                }
                if self.time == 21 && dx.abs() < 220 {
                    let (x, y) = self.body.px();
                    w.events.push(Event::PlantSpit);
                    for vx in [-651, 0, 651] {
                        w.spawned
                            .push(Actor::new(Kind::Skull, x, y + 11).moving(vx, 615));
                    }
                }
            }
            _ => {
                self.cycle(0, 4, 10);
                let before = self.body;
                self.body.vx = self.side() * 205;
                let walked = w.terrain.walk(&mut self.body, bounds(0, 0, 8, 16));
                let away = (self.body.px().0 - self.home.0) * self.side();
                if !walked || away >= RANGE {
                    if !walked {
                        self.body = before;
                    }
                    self.right = !self.right;
                }
                if self.time >= WALK {
                    self.enter(1);
                }
            }
        }
    }

    fn blade(&mut self, large: bool) {
        self.frame = u16::from(large);
        let drop = if large { px(79) } else { px(45) };
        let top = px(self.home.1);
        match self.stage {
            0 => {
                if self.time >= 121 {
                    self.enter(1);
                }
            }
            1 => {
                self.body.vy -= 0x80;
                self.body.y = (self.body.y + self.body.vy).max(top - drop);
                if self.body.y == top - drop {
                    self.body.vy = 0;
                    self.enter(2);
                }
            }
            2 => {
                if self.time >= if large { 31 } else { 11 } {
                    self.enter(3);
                }
            }
            _ => {
                self.body.y += px(1);
                if self.body.y >= top {
                    self.enter(0);
                }
            }
        }
    }

    fn plank(&mut self, w: &World) {
        let (x, y) = self.body.px();
        match self.stage {
            0 => {
                let stepped = (w.target.0 - x).abs() <= 13 && (0..36).contains(&(w.target.1 - y));
                if stepped {
                    self.enter(1);
                }
            }
            1 => {
                if self.time > 60 {
                    self.enter(2);
                }
            }
            2 => {
                self.frame = 1 + (self.time / 10) as u16;
                self.remove |= self.time >= 40;
            }
            _ => {}
        }
    }

    fn pigman(&mut self, w: &mut World, dx: i32, dy: i32) {
        const BODY: Bounds = bounds(0, 0, 10, 24);
        // On its own floor it charges back and forth across Arthur; from above, it is sick on him.
        let level = dy.abs() < 30;
        match self.stage {
            pig::STAND => {
                self.frame = 9;
                if self.time >= 48 {
                    self.face(w.target.0);
                    self.enter(if level { pig::CHARGE } else { pig::WALK });
                }
            }
            pig::WALK | pig::CHARGE => {
                let (speed, ticks, length) = match self.stage {
                    pig::WALK => (153, 9, 64),
                    _ => (332, 7, 28),
                };
                self.frame = [1, 2, 3, 2][(self.time / ticks % 4) as usize];
                self.body.vx = self.side() * speed;
                let before = self.body;
                if !w.terrain.walk(&mut self.body, BODY) {
                    // Do not walk off the ledge.
                    self.body = before;
                    self.right = !self.right;
                }
                if self.time >= length {
                    if self.stage == pig::WALK {
                        let below = dx.abs() < 100 && dy < -40;
                        self.enter(if below { pig::SICK } else { pig::STAND });
                    } else {
                        self.age += 1;
                        self.face(w.target.0);
                        let rest = self.age.is_multiple_of(4) || !level;
                        self.enter(if rest { pig::STAND } else { pig::CHARGE });
                    }
                }
            }
            pig::SICK => {
                if self.time == 1 {
                    w.events.push(Event::PigmanGrunt);
                }
                self.frame = if (13..38).contains(&self.time) { 8 } else { 7 };
                if (106..=154).contains(&self.time) && (self.time - 106).is_multiple_of(3) {
                    let (x, y) = self.body.px();
                    w.spawned.push(Actor::new(Kind::Vomit, x, y));
                }
                if self.time >= 186 {
                    self.enter(pig::STAND);
                }
            }
            _ => {
                self.frame = 10;
                if self.time >= 3 {
                    self.face(w.target.0);
                    self.enter(if level { pig::CHARGE } else { pig::WALK });
                }
            }
        }
    }

    pub fn sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Grave => table::GRAVE,
            Kind::Reaper { .. } => table::REAPER,
            Kind::Vulture => table::VULTURE,
            Kind::Fire => table::FIRE,
            Kind::Skull => table::SKULL,
            Kind::Blade { .. } => table::BLADE,
            Kind::Plank => table::PLANK,
            Kind::Ninja(_) => table::NINJA,
            Kind::Pigman | Kind::Vomit => table::PIGMAN,
            Kind::Chest if self.stage == 0 => return None,
            Kind::Chest => table::CHEST,
            Kind::Item(_) => table::ITEMS,
            Kind::Fireball { .. } => table::FIREBALL,
            Kind::Effect { table, .. } => table,
            Kind::ArmorPiece => table::ARMOR_PIECES,
        };
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            // Ninjas always face left.
            flip: self.right && !matches!(self.kind, Kind::Ninja(_)),
            image: Image::Table(table, self.frame),
        })
    }
}

/// A weapon in flight.
#[derive(Debug, Clone)]
pub struct Shot {
    pub weapon: Weapon,
    pub body: Body,
    pub aim: Aim,
    pub left: bool,
    pub time: u32,
    pub remove: bool,
}

impl Shot {
    /// Most shots of a kind that can be in the air at once.
    pub fn limit(weapon: Weapon) -> usize {
        match weapon {
            Weapon::Lance => 3,
            Weapon::Dagger => 4,
            Weapon::Axe => 2,
        }
    }

    pub fn new(weapon: Weapon, throw: Throw) -> Self {
        let mut body = Body::at(throw.x, throw.y);
        let side = if throw.left { -1 } else { 1 };
        let speed = match weapon {
            Weapon::Lance => px(6),
            Weapon::Dagger => px(8),
            Weapon::Axe => px(4),
        };
        (body.vx, body.vy) = match (throw.aim, weapon) {
            (Aim::Forward, Weapon::Axe) => (side * speed, 0x300),
            (Aim::Forward, _) => (side * speed, 0),
            (Aim::Up, _) => (0, speed - px(1)),
            (Aim::Down, _) => (0, px(1) - speed),
        };
        Self {
            weapon,
            body,
            aim: throw.aim,
            left: throw.left,
            time: 0,
            remove: false,
        }
    }

    pub fn bounds(&self) -> Bounds {
        match (self.weapon, self.aim) {
            (Weapon::Axe, _) => bounds(0, 0, 12, 12),
            (_, Aim::Forward) => bounds(0, 0, 16, 2),
            _ => bounds(0, 0, 3, 16),
        }
    }

    pub fn step(&mut self, terrain: &Terrain, camera: (i32, i32)) {
        self.time += 1;
        if self.weapon == Weapon::Axe {
            self.body.vy -= 0x20;
        }
        self.body.advance();
        let (x, y) = self.body.px();
        let (sx, sy) = (x - camera.0, y - camera.1);
        let landed = self.weapon == Weapon::Axe && self.body.vy < 0 && terrain.solid(x, y);
        self.remove |= landed || !(-24..408).contains(&sx) || !(0..290).contains(&sy);
    }

    pub fn sprite(&self) -> Sprite {
        let (x, y) = self.body.px();
        let image = match (self.weapon, self.aim) {
            (Weapon::Lance, Aim::Forward) => Image::Table(table::LANCE, 0),
            (Weapon::Lance, _) => Image::Table(table::LANCE, 1),
            (Weapon::Dagger, _) => Image::Table(table::ITEMS, 7),
            (Weapon::Axe, _) => Image::Table(table::ITEMS, 13),
        };
        // The lance table points right; the item sprites point left.
        let points_right = self.weapon != Weapon::Dagger;
        let spin = self.weapon == Weapon::Axe && self.time / 6 % 2 == 1;
        Sprite {
            x,
            y,
            flip: (self.left == points_right) != spin,
            image,
        }
    }
}
