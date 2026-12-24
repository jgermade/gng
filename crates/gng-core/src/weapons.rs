//! Arthur's weapons in flight. Speeds, starting points, boxes and limits were measured from the
//! original for each weapon.

use crate::{
    physics::{Body, Terrain},
    player::{Aim, Throw, Weapon},
    px, Image, Sprite,
};
use gng_rom::{sprite::Bounds, Rom};

mod table {
    pub const LANCE: u32 = 0x7_0D78;
    pub const DAGGER: u32 = 0x7_0DA8;
    pub const FIRE: u32 = 0x7_0DD4;
    pub const SWORD: u32 = 0x7_1152;
    pub const AXE: u32 = 0x7_11BA;
    pub const DISC: u32 = 0x7_12BC;
}

const BOTTLE_GRAVITY: i32 = -102;
const DISC_GRAVITY: i32 = -133;
/// Flames that a bottle leaves, one per frame, and pixels between them.
const FLAMES: u32 = 7;
const FLAME_GAP: i32 = 13;
/// Frames from the bottle breaking to the first flame, and the life of each.
const FLAME_DELAY: u32 = 8;
const FLAME_TIME: u32 = 40;
/// Frames before a weapon that goes through things can hit again.
const PIERCE_TIME: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Flying,
    /// The disc rolls on the ground.
    Rolling,
    /// The bottle broke; it stays until its flames go out.
    Broken,
    Flame,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub weapon: Weapon,
    pub body: Body,
    aim: Aim,
    left: bool,
    low: bool,
    state: State,
    time: u32,
    /// Frames left before it can hit again.
    spent: u32,
    pub remove: bool,
    /// Thrown by the double: it does not count for the limit.
    pub echo: bool,
}

impl Shot {
    /// Most shots of a kind that can be in the air at once.
    pub fn limit(weapon: Weapon) -> usize {
        match weapon {
            Weapon::Dagger => 3,
            Weapon::Sword => 1,
            _ => 2,
        }
    }

    /// Whether it counts for the limit.
    pub fn counts(&self) -> bool {
        self.state != State::Flame && !self.echo
    }

    pub fn new(weapon: Weapon, throw: Throw) -> Self {
        let side = if throw.left { -1 } else { 1 };
        let (dx, dy) = match (throw.aim, weapon, throw.low) {
            (Aim::Forward, Weapon::Lance, false) => (14, 6),
            (Aim::Forward, Weapon::Lance, true) => (14, -9),
            (Aim::Forward, Weapon::Dagger, false) => (6, 10),
            (Aim::Forward, Weapon::Dagger, true) => (6, -8),
            (Aim::Forward, Weapon::Fire, false) => (8, 6),
            (Aim::Forward, Weapon::Fire, true) => (8, -9),
            (Aim::Forward, Weapon::Axe, false) => (8, 18),
            (Aim::Forward, Weapon::Axe, true) => (8, 0),
            (Aim::Forward, Weapon::Disc, false) => (9, 4),
            (Aim::Forward, Weapon::Disc, true) => (10, -12),
            (Aim::Up, Weapon::Lance, _) => (0, 19),
            (Aim::Up, Weapon::Dagger, _) => (0, 5),
            (Aim::Up, Weapon::Fire, _) => (0, 16),
            (Aim::Up, Weapon::Axe, _) => (0, 13),
            (Aim::Up, Weapon::Disc, _) => (0, 12),
            (Aim::Down, Weapon::Lance | Weapon::Dagger, _) => (0, -5),
            (Aim::Down, Weapon::Fire, _) => (0, -16),
            (Aim::Down, Weapon::Axe | Weapon::Disc, _) => (0, 3),
            (_, Weapon::Sword, _) => (0, 0),
        };
        let mut body = Body::at(throw.x + side * dx, throw.y + dy);
        (body.vx, body.vy) = match (throw.aim, weapon) {
            (_, Weapon::Sword) | (Aim::Down, Weapon::Fire) => (0, 0),
            (Aim::Forward, Weapon::Lance | Weapon::Dagger) => (side * px(6), 0),
            (Aim::Forward, Weapon::Fire) => (side * 921, 256),
            (Aim::Forward, Weapon::Axe) => (side * 1254, 249),
            (Aim::Forward, Weapon::Disc) => (side * 1280, 0),
            (Aim::Up, Weapon::Fire) => (0, 768),
            (Aim::Up, Weapon::Disc) => (0, 1152),
            (Aim::Up, _) => (0, 1280),
            (Aim::Down, Weapon::Disc) => (0, -1152),
            (Aim::Down, _) => (0, -1280),
        };
        Self {
            weapon,
            body,
            aim: throw.aim,
            left: throw.left,
            low: throw.low,
            state: State::Flying,
            time: 0,
            spent: 0,
            remove: false,
            echo: false,
        }
    }

    fn flame(x: i32, y: i32, left: bool) -> Self {
        Self {
            weapon: Weapon::Fire,
            body: Body::at(x, y),
            aim: Aim::Forward,
            left,
            low: false,
            state: State::Flame,
            time: 0,
            spent: 0,
            remove: false,
            echo: false,
        }
    }

    pub fn power(&self) -> u8 {
        if self.weapon == Weapon::Sword {
            2
        } else {
            1
        }
    }

    /// Called when it hits something.
    pub fn hit(&mut self) {
        match self.weapon {
            // Swings only once, but stays in sight.
            Weapon::Sword => self.spent = u32::MAX,
            Weapon::Axe => self.spent = PIERCE_TIME,
            _ => self.remove = true,
        }
    }

    /// Box that hits enemies, if it can hit now.
    pub fn bounds(&self, rom: &Rom) -> Option<Bounds> {
        if self.spent > 0 {
            return None;
        }
        let forward = self.aim == Aim::Forward;
        let index = match (self.weapon, self.state) {
            (_, State::Broken) => return None,
            (_, State::Flame) => 40,
            (Weapon::Lance, _) => 66 + u32::from(forward),
            (Weapon::Dagger, _) => 43 - u32::from(forward),
            (Weapon::Fire, _) => 41,
            (Weapon::Sword, _) => match self.frame() {
                0 => 46,
                1 | 2 => 47,
                3 => 49,
                _ => 50,
            },
            (Weapon::Axe, _) if !forward => 61,
            (Weapon::Axe, _) => 60 + 2 * u32::from(self.low),
            (Weapon::Disc, _) if forward || self.state == State::Rolling => 45,
            (Weapon::Disc, _) => 51,
        };
        let b = rom.contact_boxes(index).weapon;
        Some(Bounds {
            x: if self.left { b.x } else { -b.x },
            ..b
        })
    }

    /// True on the frame when a bottle breaks.
    pub fn shatters(&self) -> bool {
        self.state == State::Broken && self.time == 0
    }

    pub fn step(
        &mut self,
        terrain: &Terrain,
        camera: (i32, i32),
        arthur: (i32, i32),
        spawned: &mut Vec<Shot>,
    ) {
        self.time += 1;
        self.spent = self
            .spent
            .saturating_sub(u32::from(self.weapon != Weapon::Sword));
        if self.weapon == Weapon::Sword {
            self.swing(arthur);
            return;
        }
        let (x, y) = self.body.px();
        let side = if self.left { -1 } else { 1 };
        match self.state {
            State::Flying => {
                if self.weapon == Weapon::Fire {
                    self.body.vy += BOTTLE_GRAVITY;
                }
                let rolls = self.weapon == Weapon::Disc && self.low && self.time > 1;
                if rolls {
                    self.body.vy += DISC_GRAVITY;
                }
                self.body.advance();
                let (x, y) = self.body.px();
                let falls =
                    self.body.vy < 0 && (matches!(self.weapon, Weapon::Fire | Weapon::Disc));
                // Fast falls could go through thin ground: look a bit above too.
                if let Some(ground) = falls.then(|| terrain.surface(x, y, 8, 0)).flatten() {
                    self.time = 0;
                    self.body.y = px(ground);
                    self.body.vy = 0;
                    if self.weapon == Weapon::Fire {
                        self.state = State::Broken;
                    } else {
                        self.state = State::Rolling;
                        self.body.vx = side * if self.low { 1280 } else { 1643 };
                        self.body.y += px(6);
                    }
                }
            }
            State::Rolling => {
                self.body.advance();
                let (x, y) = self.body.px();
                match terrain.surface(x, y - 6, 12, 8) {
                    Some(ground) => self.body.y = px(ground + 6),
                    None => self.state = State::Flying,
                }
            }
            State::Broken => {
                if let Some(n) = self.time.checked_sub(FLAME_DELAY).filter(|n| *n < FLAMES) {
                    let x = x + side * FLAME_GAP * n as i32;
                    if let Some(ground) = terrain.surface(x, y, 32, 40) {
                        spawned.push(Self::flame(x, ground, self.left));
                    }
                }
                self.remove |= self.time > FLAME_DELAY + FLAMES + FLAME_TIME;
            }
            State::Flame => self.remove |= self.time > FLAME_TIME,
        }
        let (sx, sy) = (x - camera.0, y - camera.1);
        self.remove |= !(-24..408).contains(&sx) || !(0..290).contains(&sy);
    }

    /// The sword does not fly: it moves around Arthur.
    fn swing(&mut self, arthur: (i32, i32)) {
        let ((dx, dy), length) = match (self.aim, self.low, self.time) {
            (Aim::Forward, false, ..=2) => ((-24, 2), 8),
            (Aim::Forward, false, _) => ((20, -30), 8),
            (Aim::Forward, true, ..=2) => ((-18, -3), 8),
            (Aim::Forward, true, ..=5) => ((35, -24), 8),
            (Aim::Forward, true, _) => ((19, -24), 8),
            (Aim::Up, _, ..=8) => ((-21, -8), 16),
            (Aim::Up, ..) => ((1, 22), 16),
            (Aim::Down, _, ..=5) => ((-14, 10), 16),
            (Aim::Down, ..) => ((-3, -25), 16),
        };
        let side = if self.left { -1 } else { 1 };
        self.body = Body::at(arthur.0 + side * dx, arthur.1 + dy);
        self.remove |= self.time > length;
    }

    fn frame(&self) -> u16 {
        let forward = self.aim == Aim::Forward;
        let turn = |ticks: u32, frames: u32| ((self.time / ticks) % frames) as u16;
        match (self.weapon, self.state) {
            (Weapon::Lance | Weapon::Dagger, _) => u16::from(!forward),
            (Weapon::Fire, State::Broken) => 8 + (self.time / 4).min(2) as u16,
            (Weapon::Fire, State::Flame) => {
                const BURN: [u16; 11] = [59, 38, 40, 39, 41, 45, 53, 54, 55, 41, 38];
                BURN[(self.time as usize * BURN.len() / FLAME_TIME as usize).min(BURN.len() - 1)]
            }
            (Weapon::Fire, _) => turn(3, 8),
            (Weapon::Sword, _) => match (self.aim, self.low, self.time) {
                (Aim::Forward, false, ..=2) => 0,
                (Aim::Forward, false, ..=5) => 1,
                (Aim::Forward, false, _) => 2,
                (Aim::Forward, true, 3..=5) => 4,
                (Aim::Forward, true, 6..) => 5,
                _ => 3,
            },
            (Weapon::Axe, _) => turn(2, 8),
            (Weapon::Disc, _) if forward || self.state == State::Rolling => turn(2, 8),
            (Weapon::Disc, _) => 63 + turn(2, 9),
        }
    }

    pub fn sprite(&self) -> Option<Sprite> {
        let table = match self.weapon {
            Weapon::Lance => table::LANCE,
            Weapon::Dagger => table::DAGGER,
            Weapon::Fire => table::FIRE,
            Weapon::Sword => table::SWORD,
            Weapon::Axe => table::AXE,
            Weapon::Disc => table::DISC,
        };
        let frame = self.frame();
        let burnt = self.state == State::Broken && frame == 10;
        let (x, y) = self.body.px();
        (!burnt).then_some(Sprite {
            x,
            y,
            flip: !self.left,
            image: Image::Table(table, frame),
        })
    }
}
