//! Arthur's weapons in flight. Speeds, starting points, boxes and limits were measured from the
//! original for each weapon.

use crate::{
    actors::Kind,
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
    pub const CANNON: u32 = 0x7_16D0;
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

/// What a shot found in its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Killed,
    Survived,
    Boss,
}

/// The ball of the cannon grows in the hands of Arthur in four pictures. Frames of each one, and
/// place of the ball ahead of him and over him: standing, ducking, shooting up and down.
const GROWS: [u32; 4] = [3, 2, 2, 4];
const GROWS_LOW: [u32; 4] = [3, 2, 4, 4];
const GROWTH: u32 = 11;
const GROWTH_LOW: u32 = 13;
const BALLS: [[(i32, i32); 4]; 4] = [
    [(-8, -8), (-24, 0), (-8, 8), (8, 8)],
    [(-11, -24), (-27, -16), (-11, -8), (3, -8)],
    [(11, -3), (-5, -12), (-13, -11), (0, 2)],
    [(-5, -4), (-21, 4), (-5, 12), (-10, 0)],
];
/// Then it flies in three stretches, each one slower and weaker: frames and power. Its speeds,
/// in 1/256 of a pixel, are forward and vertical, without and with the gold armor.
const STRETCHES: [(u32, u8); 3] = [(7, 3), (9, 2), (14, 1)];
const BALL_SPEEDS: [[[i32; 3]; 2]; 2] = [
    [[1280, 1024, 896], [1152, 896, 768]],
    [[1792, 1664, 1024], [1536, 1408, 1024]],
];
const BALL_LIVES: u32 = 30;
/// Frames of each picture while it flies.
const SHRINKS: [u32; 12] = [4, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// The ball of the cannon is not ready yet.
    Growing,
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
    /// Thrown with the gold armor, which only the cannon notices.
    gold: bool,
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

    pub fn new(weapon: Weapon, throw: Throw, gold: bool) -> Self {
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
            (_, Weapon::Sword | Weapon::Cannon, _) => (0, 0),
        };
        let mut body = Body::at(throw.x + side * dx, throw.y + dy);
        (body.vx, body.vy) = match (throw.aim, weapon) {
            (_, Weapon::Sword | Weapon::Cannon) | (Aim::Down, Weapon::Fire) => (0, 0),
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
            state: if weapon == Weapon::Cannon {
                State::Growing
            } else {
                State::Flying
            },
            time: 0,
            spent: 0,
            remove: false,
            echo: false,
            gold,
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
            gold: false,
        }
    }

    pub fn is_cannon(&self) -> bool {
        self.weapon == Weapon::Cannon
    }

    pub fn power(&self) -> u8 {
        match self.weapon {
            Weapon::Sword => 2,
            Weapon::Cannon => STRETCHES[self.stretch()].1,
            _ => 1,
        }
    }

    /// Part of the flight of the ball.
    fn stretch(&self) -> usize {
        if self.state == State::Growing {
            return 0;
        }
        let mut left = self.time;
        let ends = |(frames, _): &(u32, u8)| {
            let here = left < *frames;
            left = left.saturating_sub(*frames);
            here
        };
        STRETCHES.iter().position(ends).unwrap_or(2)
    }

    /// What is seen where it hits.
    pub fn spark(&self) -> Kind {
        let (table, first, ticks) = match (self.weapon, self.aim) {
            (Weapon::Cannon, Aim::Forward) => (table::CANNON, 29, 7),
            (Weapon::Cannon, _) => (table::CANNON, 35, 7),
            _ => (crate::actors::table::SPARK, 2, 3),
        };
        Kind::Effect {
            table,
            first,
            last: first + 2,
            ticks,
        }
    }

    /// Called when it hits something.
    pub fn hit(&mut self, hit: Hit) {
        match self.weapon {
            // Goes on after a kill. It goes through who stands it too, but does nothing else.
            Weapon::Cannon if hit == Hit::Killed => self.spent = PIERCE_TIME,
            Weapon::Cannon => self.spent = u32::MAX,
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
            (_, State::Broken | State::Growing) => return None,
            (_, State::Flame) => 40,
            (Weapon::Cannon, _) => match self.frame() {
                4 | 6..=9 => 90,
                5 => 91,
                10 => 92,
                11 | 12 => 93,
                19..=23 => 94,
                24..=26 => 95,
                _ => 76,
            },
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
        view: (i32, i32),
        bottom: i32,
        arthur: (i32, i32),
        spawned: &mut Vec<Shot>,
    ) {
        self.time += 1;
        if self.spent < u32::MAX {
            self.spent = self.spent.saturating_sub(1);
        }
        if self.weapon == Weapon::Cannon {
            self.roll(arthur);
            return;
        }
        if self.weapon == Weapon::Sword {
            self.swing(arthur);
            return;
        }
        let (x, y) = self.body.px();
        let side = if self.left { -1 } else { 1 };
        match self.state {
            State::Growing => {}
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
        self.remove |=
            !(view.0 - 32..=view.1 + 16).contains(&x) || !(-16..=272).contains(&(y - bottom));
    }

    /// Pictures of the ball in the hands of Arthur: frames and places.
    fn growth(&self) -> ([u32; 4], [(i32, i32); 4], u32) {
        match (self.aim, self.low) {
            (Aim::Forward, false) => (GROWS, BALLS[0], GROWTH),
            (Aim::Forward, true) => (GROWS_LOW, BALLS[1], GROWTH_LOW),
            (Aim::Up, _) => (GROWS, BALLS[2], GROWTH),
            (Aim::Down, _) => (GROWS, BALLS[3], GROWTH),
        }
    }

    /// The ball goes with Arthur while it grows, and then a short way.
    fn roll(&mut self, arthur: (i32, i32)) {
        let side = if self.left { -1 } else { 1 };
        if self.state == State::Growing {
            let (frames, places, whole) = self.growth();
            let (dx, dy) = places[picture(&frames, self.time - 1)];
            self.body = Body::at(arthur.0 + side * dx, arthur.1 + dy);
            if self.time <= whole {
                return;
            }
            self.state = State::Flying;
            self.time = 0;
        }
        let vertical = self.aim != Aim::Forward;
        let speeds = BALL_SPEEDS[usize::from(self.gold)][usize::from(vertical)];
        let speed = speeds[self.stretch()];
        (self.body.vx, self.body.vy) = match self.aim {
            Aim::Forward => (side * speed, 0),
            Aim::Up => (0, speed),
            Aim::Down => (0, -speed),
        };
        self.body.advance();
        self.remove |= self.time >= BALL_LIVES;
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
            (Weapon::Cannon, State::Growing) => {
                let picture = picture(&self.growth().0, self.time.saturating_sub(1)) as u16;
                if self.aim == Aim::Up && picture < 3 {
                    16 + picture
                } else {
                    picture
                }
            }
            (Weapon::Cannon, _) => match picture(&SHRINKS, self.time) as u16 {
                last @ 10.. => 4 + last,
                other if forward => 4 + other,
                other => 19 + other,
            },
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
            Weapon::Cannon => table::CANNON,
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

/// Picture shown after some frames, from how long each one lasts. The last one stays.
fn picture(frames: &[u32], mut time: u32) -> usize {
    for (i, lasts) in frames.iter().enumerate() {
        if time < *lasts {
            return i;
        }
        time -= lasts;
    }
    frames.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places of a ball thrown from the origin, frame by frame.
    fn ball(aim: Aim, low: bool, gold: bool) -> Vec<(u16, i32, i32, u8)> {
        let throw = Throw {
            x: 500,
            y: 500,
            left: true,
            aim,
            low,
        };
        let mut shot = Shot::new(Weapon::Cannon, throw, gold);
        let mut out = Vec::new();
        while !shot.remove {
            shot.time += 1;
            shot.roll((500, 500));
            let (x, y) = shot.body.px();
            if !shot.remove {
                out.push((shot.frame(), x - 500, y - 500, shot.power()));
            }
        }
        out
    }

    #[test]
    fn a_ball_goes_through_who_is_not_killed() {
        let throw = Throw {
            x: 500,
            y: 500,
            left: false,
            aim: Aim::Forward,
            low: false,
        };
        for (hit, spent) in [(Hit::Survived, u32::MAX), (Hit::Killed, PIERCE_TIME)] {
            let mut shot = Shot::new(Weapon::Cannon, throw, false);
            shot.hit(hit);
            assert!(!shot.remove && shot.spent == spent);
        }
    }

    #[test]
    fn the_cannon_throws_a_ball_a_short_way() {
        // As measured in the original, looking to the left.
        let b = ball(Aim::Forward, false, false);
        assert_eq!(b.len(), 41);
        assert_eq!(
            [b[0], b[3], b[10]],
            [(0, 8, -8, 3), (1, 24, 0, 3), (3, -8, 8, 3)]
        );
        assert_eq!(
            [b[11], b[17], b[18]],
            [(4, -13, 8, 3), (5, -43, 8, 3), (6, -47, 8, 2)]
        );
        assert_eq!([b[27], b[40]], [(9, -83, 8, 1), (15, -128, 8, 1)]);
        let gold = ball(Aim::Forward, false, true);
        assert_eq!(gold[40], (15, -172, 8, 1));
        let up = ball(Aim::Up, false, false);
        assert_eq!(
            [up[0], up[11], up[40]],
            [(16, -11, -3, 3), (19, 0, 6, 3), (15, 0, 107, 1)]
        );
        let low = ball(Aim::Forward, true, false);
        assert_eq!([low[12], low[13]], [(3, -3, -8, 3), (4, -8, -8, 3)]);
    }
}
