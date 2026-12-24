//! Enemies, hazards, items and effects. Behavior is a reimplementation: speeds, timings and
//! frame sequences were measured from the original; decision making is approximated.

use crate::{
    game::Event,
    physics::{bounds, Body, Terrain},
    player::{Aim, Throw, Weapon},
    px, Image, Rng, Sprite,
};
use gng_rom::sprite::Bounds;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Grave,
    Reaper,
    Vulture,
    Fire,
    Skull,
    Blade {
        large: bool,
    },
    Plank,
    Ninja {
        weaving: bool,
    },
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

const REAPER_RISE: [u16; 7] = [11, 14, 36, 20, 23, 24, 6];

impl Actor {
    pub fn new(kind: Kind, x: i32, y: i32) -> Self {
        let health = match kind {
            Kind::Vulture | Kind::Ninja { .. } | Kind::Reaper => 1,
            Kind::Fire => 3,
            Kind::Pigman => 5,
            Kind::Chest => 2,
            _ => 0,
        };
        Self {
            kind,
            body: Body::at(x, y),
            home: (x, y),
            stage: 0,
            time: 0,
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

    /// Box that hurts Arthur on contact, if any.
    pub fn harm(&self) -> Option<Bounds> {
        match self.kind {
            Kind::Reaper if self.stage > 0 => Some(if self.stage == 2 {
                bounds(self.side() * 14, 0, 18, 14)
            } else {
                bounds(0, 0, 8, 18)
            }),
            Kind::Vulture => Some(bounds(0, 0, 12, 8)),
            Kind::Fire => Some(bounds(0, -2, 12, 12)),
            Kind::Skull => Some(bounds(0, 0, 5, 5)),
            Kind::Blade { large } => Some(if large {
                bounds(-4, 0, 10, 10)
            } else {
                bounds(-4, 8, 10, 6)
            }),
            Kind::Ninja { .. } => Some(bounds(0, 0, 9, 14)),
            Kind::Pigman => Some(bounds(0, 0, 14, 20)),
            Kind::Vomit => Some(bounds(0, 0, 5, 6)),
            Kind::Fireball { .. } => Some(bounds(0, 0, 6, 6)),
            _ => None,
        }
    }

    /// Box that Arthur's weapons can hit, if any.
    pub fn target(&self) -> Option<Bounds> {
        match self.kind {
            Kind::Grave => Some(bounds(-2, -7, 22, 11)),
            Kind::Chest if self.stage > 0 => Some(bounds(0, 0, 16, 14)),
            Kind::Reaper | Kind::Vulture | Kind::Fire | Kind::Ninja { .. } | Kind::Pigman => {
                self.harm().map(|b| Bounds { hh: b.hh + 3, ..b })
            }
            _ => None,
        }
    }

    pub fn score(&self) -> u32 {
        match self.kind {
            Kind::Reaper | Kind::Vulture => 100,
            Kind::Ninja { .. } | Kind::Fire => 200,
            Kind::Pigman => 500,
            _ => 0,
        }
    }

    /// Reacts to a weapon. Returns true if this kills it.
    pub fn damage(&mut self, w: &mut World) -> bool {
        if self.health == 0 {
            return false;
        }
        self.health -= 1;
        if self.health > 0 {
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
            Kind::Reaper => w.spawned.push(effect(table::REAPER, 37, 42, 4)),
            Kind::Vulture => w.spawned.push(effect(table::VULTURE, 26, 31, 4)),
            Kind::Ninja { .. } => w.spawned.push(effect(table::NINJA, 17, 22, 4)),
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
            Kind::Reaper => self.reaper(w, dx, dy),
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
            Kind::Ninja { weaving } => {
                if self.time == 1 {
                    w.events.push(Event::NinjaFlight);
                }
                self.body.vx = if weaving { -307 } else { -359 };
                if weaving {
                    self.body.vy = if (self.time / 76).is_multiple_of(2) {
                        -153
                    } else {
                        153
                    };
                }
                self.body.advance();
                self.cycle(if weaving { 4 } else { 0 }, 4, if weaving { 6 } else { 2 });
            }
            Kind::Pigman => self.pigman(w, dx, dy),
            Kind::Vomit => {
                self.cycle(23, 3, 4);
                if w.terrain.fly(&mut self.body, bounds(0, 0, 3, 6), -0x20) {
                    self.remove = true;
                    let splash = Kind::Effect {
                        table: table::PIGMAN,
                        first: 33,
                        last: 41,
                        ticks: 4,
                    };
                    w.spawned
                        .push(Actor::new(splash, self.body.px().0, self.body.px().1));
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

    fn reaper(&mut self, w: &mut World, dx: i32, dy: i32) {
        match self.stage {
            0 => {
                if self.time == 1 {
                    w.events.push(Event::ReaperRise);
                }
                self.frame = REAPER_RISE[(self.time / 13).min(6) as usize];
                self.right = dx > 0;
                if self.time >= 91 {
                    self.enter(1);
                }
            }
            1 => {
                self.frame = [0, 1, 2, 1][(self.time / 5 % 4) as usize];
                self.body.vx = self.side() * 179;
                // Turn around some time after Arthur gets past.
                if dx * self.side() < -60 {
                    self.face(w.target.0);
                }
                if (0..44).contains(&(dx * self.side())) && dy.abs() < 24 && self.time > 40 {
                    self.enter(2);
                } else {
                    self.fall_or_walk(w, WALKER);
                }
            }
            _ => {
                self.frame = [3, 3, 4, 5][(self.time / 6).min(3) as usize];
                if self.time >= 24 {
                    self.enter(1);
                }
            }
        }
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
                if self.time > 60 && dx.abs() < 100 {
                    w.events.push(Event::VultureDive);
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
            _ => {
                self.cycle(12, 4, 8);
                self.body.vx = 416 * self.side();
                self.fall_or_walk(w, bounds(0, 0, 6, 14));
            }
        }
    }

    fn fire(&mut self, w: &mut World, dx: i32) {
        self.frame = match self.time {
            0..=34 => 4 + (self.time / 6) as u16,
            t => match t % 90 {
                0..=4 => 12,
                5..=15 => 13,
                16..=25 => 14,
                r => 10 + (r / 10 % 2) as u16,
            },
        };
        let flying = self.time > 34 && self.time % 90 == 16;
        if flying && dx.abs() < 220 {
            let (x, y) = self.home;
            w.events.push(Event::PlantSpit);
            for vx in [-651, 0, 651] {
                w.spawned
                    .push(Actor::new(Kind::Skull, x, y + 11).moving(vx, 615));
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
        match self.stage {
            0 => {
                self.frame = 1 + (self.time / 8 % 4) as u16;
                if self.time % 60 == 1 {
                    self.face(w.target.0);
                }
                self.body.vx = self.side() * 200;
                let before = self.body;
                let grounded = self.body.vy == 0;
                if grounded && !w.terrain.walk(&mut self.body, BODY) {
                    // Do not walk off the ledge.
                    self.body = before;
                    self.right = !self.right;
                } else if !grounded {
                    w.terrain.fly(&mut self.body, BODY, -0x38);
                }
                if self.time == 1 {
                    self.body.vy = -1;
                }
                if self.time > 120 && dx.abs() < 50 && dy < -40 {
                    self.enter(1);
                }
            }
            _ => {
                if self.time == 1 {
                    w.events.push(Event::PigmanGrunt);
                }
                self.frame = if self.time < 20 { 7 } else { 8 };
                let (x, y) = self.body.px();
                if self.time > 20 && self.time.is_multiple_of(6) && self.time < 70 {
                    // Aimed at whoever is on the floor below.
                    w.spawned
                        .push(Actor::new(Kind::Vomit, x, y - 34).moving(0, -0x200));
                }
                if self.time > 90 {
                    self.enter(0);
                }
            }
        }
    }

    pub fn sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Grave => table::GRAVE,
            Kind::Reaper => table::REAPER,
            Kind::Vulture => table::VULTURE,
            Kind::Fire => table::FIRE,
            Kind::Skull => table::SKULL,
            Kind::Blade { .. } => table::BLADE,
            Kind::Plank => table::PLANK,
            Kind::Ninja { .. } => table::NINJA,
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
            flip: self.right,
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
            (Aim::Up, _) => (0, speed),
            (Aim::Down, _) => (0, -speed),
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
            (_, Aim::Forward) => bounds(0, 0, 14, 3),
            _ => bounds(0, 0, 3, 14),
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
