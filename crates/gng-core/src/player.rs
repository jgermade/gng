//! Arthur. Speeds, timings and animation tables come from the original game.

use crate::{
    input::Input,
    magic::{self, Charge, Echo},
    physics::{Body, Terrain},
    px, Image, Sprite,
};
use gng_rom::{level::LadderHalf, AnimFrame, Rom};

const WALK_SPEED: i32 = 0x1B3;
const CLIMB_SPEED: i32 = 0x166;
const JUMP_SPEED: i32 = 0x420;
const JUMP_DRIFT: i32 = 0x1E6;
const JUMP_GRAVITY: i32 = -0x38;
const FALL_GRAVITY: i32 = -0x85;
const HURT_SPEED: (i32, i32) = (0x200, 0x440);
/// Frames of invulnerability after being hit.
pub const SAFE_TIME: u32 = 120;
/// From this timer value on, a throw can be interrupted.
const THROW_RECOVERY: u8 = 10;

/// Animation records are grouped by armor, 0x180 bytes per group.
const RECORDS: u32 = 0x1_42FA;
const GROUP: u32 = 0x180;
/// Turned into a duck.
const DUCK_STAND: u32 = 0x1_477A;
const DUCK_WALK: u32 = 0x1_478A;
const DUCK_JUMP: u32 = 0x1_47CA;
const DUCK_SPEED: i32 = 460;
const DUCK_TIME: u32 = 306;
/// Casting a spell. Only the gold armor can.
const CAST_RECORDS: u32 = 0x1_48FA;
/// Celebrating, one record per armor. He always has one: the key gives it.
const CHEER_RECORDS: u32 = 0x1_48CA;
const HURT_RECORDS: u32 = 0x1_47FA;
const DEATH_RECORDS: u32 = 0x1_481A;
const DEATH_LENGTH: u32 = 8;
const SINK_TIME: u32 = 100;

/// Record offsets inside an armor group.
mod pose {
    pub const STAND: u32 = 0x00;
    pub const WALK: u32 = 0x10;
    pub const CROUCH: u32 = 0x70;
    pub const JUMP_FORWARD: u32 = 0x80;
    pub const JUMP_UP: u32 = 0x90;
    pub const CLIMB: u32 = 0xA0;
    pub const LADDER_TOP: u32 = 0xE0;
    pub const THROW_UP: u32 = 0x100;
    pub const THROW: u32 = 0x120;
    pub const THROW_DOWN: u32 = 0x140;
    pub const THROW_LOW: u32 = 0x160;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Armor {
    None,
    Steel,
    Gold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Lance,
    Dagger,
    /// A bottle that sets the ground on fire.
    Fire,
    Sword,
    Axe,
    Disc,
    /// The only one that the last boss fears. It has no magic.
    Cannon,
}

impl Weapon {
    /// In the order of the original.
    pub const ALL: [Self; 7] = [
        Self::Lance,
        Self::Dagger,
        Self::Fire,
        Self::Sword,
        Self::Axe,
        Self::Disc,
        Self::Cannon,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Forward,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ground,
    Air {
        gravity: i32,
    },
    Ladder,
    /// Climbing over the top of a ladder; `up` is the direction of travel.
    LadderTop,
    /// Casting a spell, for this many frames. Nothing can hurt him.
    Cast(u32),
    Hurt,
    /// In the mouth of a flower, whose center is here.
    Caught(i32),
    /// Celebrates that he has the key.
    Cheer,
    Dying,
    /// Swallowed by quicksand, for this many frames.
    Sinking(u32),
    Dead,
}

/// A weapon leaving Arthur's hand. The position is Arthur's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throw {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub aim: Aim,
    pub low: bool,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub body: Body,
    pub armor: Armor,
    pub weapon: Weapon,
    pub(crate) facing_left: bool,
    /// Remaining frames of invulnerability.
    pub(crate) safe: u32,
    /// Speed to the left that the wind gives him while he moves.
    pub(crate) wind: i32,
    /// Remaining frames as a duck.
    duck: u32,
    state: State,
    /// Address of the first record of the current animation, and position in it.
    anim: u32,
    index: u32,
    timer: u8,
    throwing: bool,
    /// Where he was going when he threw.
    stride: u8,
    pub(crate) charge: Charge,
    /// The cape: what it is doing and for how long.
    cape: (Cape, u32),
}

/// Moves of the cape of the gold armor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cape {
    Hidden,
    Hangs,
    Waves,
    /// Falls after walking.
    Settles,
    Crouches,
    Throws,
    Rises,
    Falls,
    Leaps,
    Floats,
    Dives,
    Lands,
}

/// Directions of the ground: up does not count.
fn way(input: Input) -> u8 {
    if input.held(Input::UP) {
        0
    } else {
        input.0 & (Input::RIGHT | Input::LEFT | Input::DOWN)
    }
}

impl Player {
    pub(crate) fn new(x: i32, y: i32, armor: Armor, weapon: Weapon) -> Self {
        let mut p = Self {
            body: Body::at(x, y),
            armor,
            weapon,
            facing_left: false,
            safe: SAFE_TIME,
            wind: 0,
            duck: 0,
            state: State::Air {
                gravity: FALL_GRAVITY,
            },
            anim: 0,
            index: 0,
            timer: 0,
            throwing: false,
            stride: 0,
            charge: Charge::EMPTY,
            cape: (Cape::Hangs, 0),
        };
        p.anim = p.record(pose::STAND);
        p
    }

    fn record(&self, pose: u32) -> u32 {
        if self.duck > 0 {
            return match pose {
                pose::WALK => DUCK_WALK,
                pose::JUMP_FORWARD | pose::JUMP_UP => DUCK_JUMP,
                _ => DUCK_STAND,
            };
        }
        RECORDS + self.armor as u32 * GROUP + pose
    }

    fn current(&self) -> u32 {
        self.anim + self.index * 0x10
    }

    pub(crate) fn frame(&self, rom: &Rom) -> AnimFrame {
        rom.anim_frame(self.current())
    }

    fn play(&mut self, rom: &Rom, anim: u32, index: u32) {
        self.anim = anim;
        self.index = index;
        self.timer = rom.anim_frame(self.current()).duration;
    }

    /// Advances a looping animation of `length` records, starting it if needed.
    fn animate(&mut self, rom: &Rom, anim: u32, length: u32) {
        if self.anim != anim {
            self.play(rom, anim, 0);
        } else if self.timer > 0 {
            self.timer -= 1;
        } else {
            self.play(rom, anim, (self.index + 1) % length);
        }
    }

    pub fn alive(&self) -> bool {
        !matches!(self.state, State::Dying | State::Sinking(_) | State::Dead)
    }

    /// True once the death animation is over.
    pub(crate) fn gone(&self) -> bool {
        self.state == State::Dead
    }

    pub(crate) fn vulnerable(&self) -> bool {
        self.safe == 0 && self.alive() && !matches!(self.state, State::Hurt | State::Cast(_))
    }

    pub fn is_duck(&self) -> bool {
        self.duck > 0
    }

    /// The magician's spell.
    pub(crate) fn enchant(&mut self, rom: &Rom) {
        if self.alive() && !matches!(self.state, State::Hurt | State::Cast(_)) {
            self.transform(rom, DUCK_TIME);
        }
    }

    fn transform(&mut self, rom: &Rom, duck: u32) {
        let foot = self.foot(rom);
        self.duck = duck;
        self.charge = Charge::EMPTY;
        self.throwing = false;
        if matches!(self.state, State::Ladder | State::LadderTop) {
            self.state = State::Air {
                gravity: FALL_GRAVITY,
            };
        }
        let pose = if self.grounded() {
            pose::STAND
        } else {
            pose::JUMP_UP
        };
        self.play(rom, self.record(pose), 0);
        self.body.y += px(foot - self.foot(rom));
    }

    pub(crate) fn grounded(&self) -> bool {
        self.state == State::Ground
    }

    /// Takes a hit: lose the armor, or die without it.
    pub(crate) fn hit(&mut self, rom: &Rom) {
        if self.armor == Armor::None {
            self.die(rom);
            return;
        }
        self.armor = Armor::None;
        self.charge = Charge::EMPTY;
        self.duck = 0;
        self.throwing = false;
        self.state = State::Hurt;
        self.body.vx = if self.facing_left {
            HURT_SPEED.0
        } else {
            -HURT_SPEED.0
        };
        self.body.vy = HURT_SPEED.1;
        self.play(rom, HURT_RECORDS, 0);
    }

    pub(crate) fn die(&mut self, rom: &Rom) {
        if self.alive() {
            self.state = State::Dying;
            self.charge = Charge::EMPTY;
            self.duck = 0;
            self.throwing = false;
            self.body.vx = 0;
            self.body.vy = 0;
            self.play(rom, DEATH_RECORDS, 0);
        }
    }

    /// Loses strength in a jump that started on quicksand, which slides to `side`.
    pub(crate) fn drag(&mut self, side: i32) {
        const SAND_JUMP_SPEED: i32 = 0x2CB;
        self.body.vy = SAND_JUMP_SPEED - JUMP_GRAVITY;
        self.body.vx = if self.body.vx == 0 {
            side * 0x100
        } else {
            self.body.vx.signum() * 0x200
        };
    }

    /// A flower closes around him. He can only wait.
    pub(crate) fn catch(&mut self, center: i32) {
        if matches!(self.state, State::Ground | State::Air { .. }) {
            self.throwing = false;
            self.body.vx = 0;
            self.state = State::Caught(center);
        }
    }

    pub(crate) fn cheer(&mut self, rom: &Rom) {
        self.duck = 0;
        self.throwing = false;
        self.facing_left = false;
        self.state = State::Cheer;
        self.play(rom, CHEER_RECORDS + self.armor as u32 * 0x10, 0);
    }

    /// Stops celebrating.
    pub(crate) fn rest(&mut self, rom: &Rom) {
        self.stand(rom);
    }

    /// Falls into quicksand, which no armor stops.
    pub(crate) fn sink(&mut self) {
        self.state = State::Sinking(0);
        self.charge = Charge::EMPTY;
        self.throwing = false;
    }

    pub(crate) fn wear(&mut self, rom: &Rom, armor: Armor) {
        // Keep the pose: records have the same layout in every armor group.
        let grouped = (RECORDS..RECORDS + 3 * GROUP).contains(&self.anim);
        let pose = (self.anim - RECORDS) % GROUP;
        self.armor = armor;
        if grouped {
            self.play(rom, self.record(pose), self.index);
        }
    }

    /// Tests for the tiles that mark both ends of a ladder at height `y`. Returns the distance
    /// to the ladder's center line and the pixel row inside the tile, counted from its top.
    fn ladder_end(&self, terrain: &Terrain, y: i32) -> Option<(i32, i32)> {
        let x = self.body.x >> 8;
        // World heights are one above the pixel row they rest on (see `Terrain::solid`).
        let delta = match terrain.level.front_tile(x, y - 1).ladder()? {
            LadderHalf::Left => 15 - x.rem_euclid(16),
            LadderHalf::Right => -x.rem_euclid(16),
        };
        Some((delta, 15 - (y - 1).rem_euclid(16)))
    }

    fn ladder(&self, terrain: &Terrain, y: i32) -> Option<i32> {
        let (delta, _) = self.ladder_end(terrain, y)?;
        (delta.abs() <= 8).then_some(delta)
    }

    /// Stands at once on the ground near his feet, if there is any.
    pub(crate) fn settle(&mut self, rom: &Rom, terrain: &Terrain) {
        const NEAR: (i32, i32) = (24, 64);
        self.stand(rom);
        let (x, foot) = (self.body.px().0, self.foot(rom));
        if let Some(ground) = terrain.surface(x, foot, NEAR.0, NEAR.1) {
            self.body.y += px(ground - foot);
        }
    }

    fn foot(&self, rom: &Rom) -> i32 {
        let b = self.frame(rom).body;
        (self.body.y >> 8) + b.y - b.hh
    }

    pub(crate) fn step(
        &mut self,
        rom: &Rom,
        terrain: &Terrain,
        input: Input,
        pressed: Input,
    ) -> Option<Throw> {
        self.safe = self.safe.saturating_sub(1);
        if self.duck == 1 {
            self.transform(rom, 0);
        }
        self.duck = self.duck.saturating_sub(1);
        match self.state {
            State::Ground => self.on_ground(rom, terrain, input, pressed),
            State::Air { gravity } => self.in_air(rom, terrain, input, pressed, gravity),
            State::Ladder => {
                self.on_ladder(rom, terrain, input);
                None
            }
            State::LadderTop => {
                self.over_ladder_top(rom, input);
                None
            }
            State::Cast(time) => {
                let mut left = time;
                let current = magic::pose(self.weapon).iter().find(|(_, frames)| {
                    let found = left < *frames;
                    left = left.saturating_sub(*frames);
                    found
                });
                match current {
                    Some((index, _)) => {
                        self.index = *index;
                        self.state = State::Cast(time + 1);
                    }
                    None => self.stand(rom),
                }
                None
            }
            State::Hurt => {
                let bounds = self.frame(rom).body;
                self.animate(rom, HURT_RECORDS, 1);
                if terrain.fly(&mut self.body, bounds, JUMP_GRAVITY) {
                    self.safe = SAFE_TIME;
                    self.stand(rom);
                }
                None
            }
            State::Caught(center) => {
                self.body.x += (px(center) - self.body.x).clamp(-px(1), px(1));
                self.animate(rom, self.record(pose::STAND), 1);
                None
            }
            State::Cheer => None,
            State::Dying => {
                if self.timer > 0 {
                    self.timer -= 1;
                } else if self.index + 1 < DEATH_LENGTH {
                    self.play(rom, DEATH_RECORDS, self.index + 1);
                } else {
                    self.state = State::Dead;
                }
                None
            }
            State::Sinking(time) => {
                self.body.y -= 0x80;
                self.state = if time < SINK_TIME {
                    State::Sinking(time + 1)
                } else {
                    State::Dead
                };
                None
            }
            State::Dead => None,
        }
    }

    /// Fills the bar while the button is held. Returns true when a spell starts.
    pub(crate) fn conjure(&mut self, rom: &Rom, pressed: bool, held: bool) -> bool {
        if self.armor != Armor::Gold
            || self.weapon == Weapon::Cannon
            || self.duck > 0
            || !self.alive()
        {
            self.charge = Charge::EMPTY;
            return false;
        }
        let casting = matches!(self.state, State::Cast(_));
        self.charge.step(pressed && !casting, held && !casting);
        let starts = self.state == State::Ground && self.charge.take();
        if starts {
            let foot = self.foot(rom);
            self.throwing = false;
            self.body.vx = 0;
            self.state = State::Cast(0);
            self.play(rom, CAST_RECORDS, 0);
            self.body.y += px(foot - self.foot(rom));
        }
        starts
    }

    fn pose(&self) -> Option<u32> {
        self.anim.checked_sub(self.record(pose::STAND))
    }

    /// Chooses what the cape does from what Arthur does.
    pub(crate) fn move_cape(&mut self) {
        let landing = matches!(
            self.cape.0,
            Cape::Rises | Cape::Falls | Cape::Leaps | Cape::Floats | Cape::Dives
        );
        let walking = self.cape.0 == Cape::Waves;
        let next = match (self.state, self.pose()) {
            (State::Cast(_), _) => Cape::Hangs,
            (State::Ground | State::Air { .. }, Some(pose)) => match pose {
                pose::STAND if walking => Cape::Settles,
                pose::STAND if landing => Cape::Lands,
                pose::STAND if matches!(self.cape, (Cape::Settles | Cape::Lands, time) if time < 8) => {
                    self.cape.0
                }
                pose::STAND => Cape::Hangs,
                pose::WALK => Cape::Waves,
                pose::CROUCH => Cape::Crouches,
                pose::JUMP_UP if self.body.vy > 0 => Cape::Rises,
                pose::JUMP_UP => Cape::Falls,
                pose::JUMP_FORWARD if self.body.vy > 0 => Cape::Leaps,
                pose::JUMP_FORWARD if self.body.vy > -0xA8 => Cape::Floats,
                pose::JUMP_FORWARD => Cape::Dives,
                _ => Cape::Throws,
            },
            _ => Cape::Hidden,
        };
        let same = next == self.cape.0;
        self.cape = (next, if same { self.cape.1 + 1 } else { 0 });
    }

    /// Cape and energy, which are not part of Arthur's pictures.
    pub(crate) fn extra_sprites(&self, out: &mut Vec<Sprite>) {
        const CAPE: u32 = 0x1_BEB4;
        const AURA: u32 = 0xCF94;
        if self.armor != Armor::Gold || self.duck > 0 || self.sprite().is_none() {
            return;
        }
        let time = self.cape.1;
        let turn = (time / 3 % 3) as u16;
        // Distance ahead of Arthur and above him.
        let look = match self.cape.0 {
            Cape::Hidden => None,
            Cape::Hangs => Some((12, -8, -8)),
            Cape::Waves => Some((turn, 0, -8)),
            Cape::Settles => Some((3 + turn, -16, -7)),
            Cape::Crouches => Some((14, 8, -24)),
            Cape::Throws if time < 5 => Some((20, -8, -8)),
            Cape::Throws => Some((((time - 5) / 2).min(2) as u16, 14, -13)),
            Cape::Rises => Some((12, -8, -10)),
            Cape::Falls => Some((13, -8, -10)),
            Cape::Leaps => Some((3 + turn, -14, -9)),
            Cape::Floats => Some((turn, 1, -9)),
            Cape::Dives => Some((6 + turn, -10, 16)),
            Cape::Lands => Some((9 + turn, -8, 16)),
        };
        let (x, y) = self.body.px();
        let ahead = if self.facing_left { -1 } else { 1 };
        let mut add = |table, frame, dx, dy| {
            out.push(Sprite {
                x: x + ahead * dx,
                y: y + dy,
                flip: !self.facing_left,
                image: Image::Table(table, frame),
            });
        };
        if let Some((frame, dx, dy)) = look {
            add(CAPE, frame, dx, dy);
        }
        if let Some(frame) = self.charge.aura() {
            add(AURA, frame, 0, -8);
        }
    }

    pub(crate) fn throws(&self) -> bool {
        self.throwing
    }

    /// How the double copies him.
    pub(crate) fn echo(&self) -> Echo {
        let pose = self
            .pose()
            .map_or(0, |p| (p / 0x10) as u16 + self.index as u16);
        Echo {
            at: self.body.px(),
            left: self.facing_left,
            // The double has three climbing pictures, and Arthur four records.
            frame: match pose {
                0..13 => pose,
                13 => 11,
                14..24 => pose - 1,
                _ => 0,
            },
        }
    }

    fn stand(&mut self, rom: &Rom) {
        // Records differ in how far the feet are from the center; keep the feet in place.
        let foot = self.foot(rom);
        self.state = State::Ground;
        self.throwing = false;
        self.body.vx = 0;
        self.body.vy = 0;
        self.play(rom, self.record(pose::STAND), 0);
        self.body.y += px(foot - self.foot(rom));
    }

    fn throw(&mut self, rom: &Rom, pose: u32, aim: Aim) -> Throw {
        self.throwing = true;
        self.play(rom, self.record(pose), 0);
        let (x, y) = self.body.px();
        Throw {
            x,
            y,
            left: self.facing_left,
            aim,
            low: pose == pose::THROW_LOW,
        }
    }

    /// Runs the throwing animation. Returns true while it must not be interrupted.
    fn keep_throwing(&mut self) -> bool {
        if self.timer > 0 {
            self.timer -= 1;
        } else {
            self.index += 1;
        }
        self.throwing = self.index < 2;
        self.throwing
    }

    fn on_ground(
        &mut self,
        rom: &Rom,
        terrain: &Terrain,
        input: Input,
        pressed: Input,
    ) -> Option<Throw> {
        let mut thrown = None;
        if self.throwing {
            let index = self.index;
            if self.keep_throwing() {
                if self.index != index {
                    self.play(rom, self.anim, self.index);
                }
                let recovering = self.index > 0 && self.timer <= THROW_RECOVERY;
                // Who goes on walking to the same side does not interrupt himself.
                let changes = way(input) != self.stride;
                let acts = pressed.held(Input::FIRE | Input::JUMP);
                self.throwing = !(recovering && (changes || acts));
            }
        }
        let dir = input.dir();
        self.body.vx = 0;
        if !self.throwing {
            if pressed.held(Input::JUMP) {
                self.jump(rom, dir);
                // He leaves the ground in the same frame.
                return self.in_air(rom, terrain, input, Input::default(), JUMP_GRAVITY);
            }
            if self.grab_ladder(rom, terrain, input) {
                return None;
            }
            if dir != 0 {
                self.facing_left = dir < 0;
            }
            let crouched = input.held(Input::DOWN);
            let armed = self.duck == 0;
            if armed && pressed.held(Input::FIRE) {
                thrown = Some(match (crouched, input.held(Input::UP)) {
                    (true, _) => self.throw(rom, pose::THROW_LOW, Aim::Forward),
                    (_, true) => self.throw(rom, pose::THROW_UP, Aim::Up),
                    _ => self.throw(rom, pose::THROW, Aim::Forward),
                });
                self.stride = way(input);
            } else if crouched {
                self.animate(rom, self.record(pose::CROUCH), 1);
            } else if dir != 0 {
                let (speed, length) = if armed {
                    (WALK_SPEED, 6)
                } else {
                    (DUCK_SPEED, 4)
                };
                self.body.vx = dir * speed;
                self.animate(rom, self.record(pose::WALK), length);
            } else {
                self.animate(rom, self.record(pose::STAND), 1);
            }
        }
        let bounds = self.frame(rom).body;
        if !self.blown(|body| terrain.walk(body, bounds)) {
            self.state = State::Air {
                gravity: FALL_GRAVITY,
            };
            self.throwing = false;
            self.body.vx = 0;
            self.play(rom, self.record(pose::STAND), 0);
        }
        thrown
    }

    /// Moves him with the help of the wind, or against it.
    fn blown(&mut self, moves: impl FnOnce(&mut Body) -> bool) -> bool {
        let vx = self.body.vx;
        if vx != 0 {
            self.body.vx -= self.wind;
        }
        let ground = moves(&mut self.body);
        self.body.vx = vx;
        ground
    }

    fn jump(&mut self, rom: &Rom, dir: i32) {
        self.state = State::Air {
            gravity: JUMP_GRAVITY,
        };
        self.body.vx = dir * JUMP_DRIFT;
        // The first frame moves at full speed.
        self.body.vy = JUMP_SPEED - JUMP_GRAVITY;
        if dir != 0 {
            self.facing_left = dir < 0;
        }
        let pose = if dir == 0 {
            pose::JUMP_UP
        } else {
            pose::JUMP_FORWARD
        };
        self.play(rom, self.record(pose), 0);
    }

    fn in_air(
        &mut self,
        rom: &Rom,
        terrain: &Terrain,
        input: Input,
        pressed: Input,
        gravity: i32,
    ) -> Option<Throw> {
        let mut thrown = None;
        if input.dir() != 0 {
            self.facing_left = input.dir() < 0;
        }
        if self.throwing {
            let index = self.index;
            if self.keep_throwing() {
                if self.index != index {
                    self.play(rom, self.anim, self.index);
                }
            } else {
                let pose = if self.body.vx == 0 {
                    pose::JUMP_UP
                } else {
                    pose::JUMP_FORWARD
                };
                self.play(rom, self.record(pose), 0);
            }
        } else if self.duck == 0 && pressed.held(Input::FIRE) {
            thrown = Some(if input.held(Input::UP) {
                self.throw(rom, pose::THROW_UP, Aim::Up)
            } else if input.held(Input::DOWN) {
                self.throw(rom, pose::THROW_DOWN, Aim::Down)
            } else {
                self.throw(rom, pose::THROW, Aim::Forward)
            });
        }
        // Collide with the standing box, so that a pose change cannot push Arthur into a wall.
        let bounds = rom.anim_frame(self.record(pose::STAND)).body;
        if self.blown(|body| terrain.fly(body, bounds, gravity)) {
            let foot = (self.body.y >> 8) + bounds.y - bounds.hh;
            self.stand(rom);
            self.body.y += px(foot - self.foot(rom));
        }
        thrown
    }

    fn grab_ladder(&mut self, rom: &Rom, terrain: &Terrain, input: Input) -> bool {
        let center = (self.body.y >> 8) + self.frame(rom).body.y;
        if self.duck > 0 {
            return false;
        }
        if input.held(Input::UP) {
            if let Some(delta) = self.ladder(terrain, center + 4) {
                self.body.x += px(delta);
                self.state = State::Ladder;
                self.play(rom, self.record(pose::CLIMB), 0);
                return true;
            }
        } else if input.held(Input::DOWN) {
            if let Some(delta) = self.ladder(terrain, self.foot(rom) + 8) {
                self.body.x += px(delta);
                self.body.y -= px(0x13);
                self.state = State::LadderTop;
                self.play(rom, self.record(pose::LADDER_TOP), 0);
                return true;
            }
        }
        false
    }

    fn on_ladder(&mut self, rom: &Rom, terrain: &Terrain, input: Input) {
        let body = self.frame(rom).body;
        let center = (self.body.y >> 8) + body.y;
        self.body.vx = 0;
        if input.held(Input::UP) {
            let head = center + body.hh;
            if self
                .ladder_end(terrain, head)
                .is_some_and(|(_, row)| row <= 1)
            {
                self.state = State::LadderTop;
                self.play(rom, self.record(pose::LADDER_TOP), 1);
                self.body.y += px(4);
                return;
            }
            self.body.y += CLIMB_SPEED;
            self.animate(rom, self.record(pose::CLIMB), 4);
        } else if input.held(Input::DOWN) {
            if self
                .ladder_end(terrain, center + 4)
                .is_some_and(|(_, row)| row >= 7)
            {
                // Close to the ground: fall the last pixels.
                self.stand(rom);
                self.state = State::Air {
                    gravity: FALL_GRAVITY,
                };
                return;
            }
            self.body.y -= CLIMB_SPEED;
            self.animate(rom, self.record(pose::CLIMB), 4);
        }
    }

    fn over_ladder_top(&mut self, rom: &Rom, input: Input) {
        if self.timer > 0 {
            self.timer -= 1;
            return;
        }
        if input.held(Input::UP) {
            if self.index == 0 {
                self.body.y += px(0x13);
                self.stand(rom);
            } else {
                self.play(rom, self.anim, 0);
            }
        } else if input.held(Input::DOWN) {
            if self.index == 0 {
                self.play(rom, self.anim, 1);
            } else {
                self.body.y -= px(0xE);
                self.state = State::Ladder;
                self.play(rom, self.record(pose::CLIMB), 0);
            }
        }
    }

    pub(crate) fn sprite(&self) -> Option<Sprite> {
        // Blink while invulnerable.
        if self.state == State::Dead || (self.alive() && self.safe / 2 % 2 == 1) {
            return None;
        }
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            flip: self.facing_left,
            image: Image::Record(self.current()),
        })
    }
}
