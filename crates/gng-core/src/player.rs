//! Arthur. Speeds, timings and animation tables come from the original game.

use crate::{
    input::Input,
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
const HURT_RECORDS: u32 = 0x1_47FA;
const DEATH_RECORDS: u32 = 0x1_481A;
const DEATH_LENGTH: u32 = 8;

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
}

impl Weapon {
    /// In the order of the original.
    pub const ALL: [Self; 6] = [
        Self::Lance,
        Self::Dagger,
        Self::Fire,
        Self::Sword,
        Self::Axe,
        Self::Disc,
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
    Hurt,
    Dying,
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
    /// Remaining frames as a duck.
    duck: u32,
    state: State,
    /// Address of the first record of the current animation, and position in it.
    anim: u32,
    index: u32,
    timer: u8,
    throwing: bool,
}

impl Player {
    pub(crate) fn new(x: i32, y: i32, armor: Armor, weapon: Weapon) -> Self {
        let mut p = Self {
            body: Body::at(x, y),
            armor,
            weapon,
            facing_left: false,
            safe: SAFE_TIME,
            duck: 0,
            state: State::Air {
                gravity: FALL_GRAVITY,
            },
            anim: 0,
            index: 0,
            timer: 0,
            throwing: false,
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
        !matches!(self.state, State::Dying | State::Dead)
    }

    /// True once the death animation is over.
    pub(crate) fn gone(&self) -> bool {
        self.state == State::Dead
    }

    pub(crate) fn vulnerable(&self) -> bool {
        self.safe == 0 && self.alive() && self.state != State::Hurt
    }

    pub fn is_duck(&self) -> bool {
        self.duck > 0
    }

    /// The magician's spell.
    pub(crate) fn enchant(&mut self, rom: &Rom) {
        if self.alive() && self.state != State::Hurt {
            self.transform(rom, DUCK_TIME);
        }
    }

    fn transform(&mut self, rom: &Rom, duck: u32) {
        let foot = self.foot(rom);
        self.duck = duck;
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
            self.duck = 0;
            self.throwing = false;
            self.body.vx = 0;
            self.body.vy = 0;
            self.play(rom, DEATH_RECORDS, 0);
        }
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
            State::Hurt => {
                let bounds = self.frame(rom).body;
                self.animate(rom, HURT_RECORDS, 1);
                if terrain.fly(&mut self.body, bounds, JUMP_GRAVITY) {
                    self.safe = SAFE_TIME;
                    self.stand(rom);
                }
                None
            }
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
            State::Dead => None,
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
                self.throwing = !(recovering && input.0 != 0);
            }
        }
        let dir = input.dir();
        self.body.vx = 0;
        if !self.throwing {
            if pressed.held(Input::JUMP) && !input.held(Input::DOWN) {
                self.jump(rom, dir);
                return None;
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
        if !terrain.walk(&mut self.body, bounds) {
            self.state = State::Air {
                gravity: FALL_GRAVITY,
            };
            self.throwing = false;
            self.body.vx = 0;
            self.play(rom, self.record(pose::STAND), 0);
        }
        thrown
    }

    fn jump(&mut self, rom: &Rom, dir: i32) {
        self.state = State::Air {
            gravity: JUMP_GRAVITY,
        };
        self.body.vx = dir * JUMP_DRIFT;
        self.body.vy = JUMP_SPEED;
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
        if terrain.fly(&mut self.body, bounds, gravity) {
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
