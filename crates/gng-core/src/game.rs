//! Game flow: spawning, collisions between actors, scoring, lives and the camera.

use crate::{
    actors::{Actor, Flight, Item, Kind, Path, World},
    boss::Boss,
    camera::Height,
    input::Input,
    magic::{Charge, Double, Mirror, Spell},
    physics::{overlap, Block, Terrain},
    player::{Armor, Player, Throw, Weapon},
    stage1,
    tentacle::Tentacle,
    weapons::Shot,
    Rng, Sprite, SCREEN_W,
};
use gng_rom::{level::PLAYABLE_LEVELS, sprite::Bounds, Level, Rom};

const FRAMES_PER_SECOND: u32 = 60;
const LIVES: u32 = 3;
/// Frames under the clouds before the first drops, and before it pours.
const RAIN_DROPS: u32 = 60;
const RAIN_POURS: u32 = 240;
const READY_TIME: u32 = 120;
/// Feet below this height are in the water, or at the bottom of a pit.
const DROWN_Y: i32 = 22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Title,
    Ready,
    Play,
    Clear,
    GameOver,
}

/// Things that happened during a frame, for sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Start pressed on the title screen.
    Start,
    /// Arthur appears, at the beginning or after losing a life.
    Appear,
    Jump,
    Land,
    Throw,
    /// Energy gathers around Arthur.
    Charge,
    /// A part of the magic of a weapon starts.
    Magic(Weapon),
    /// The mirror stands on the ground.
    MirrorLands,
    /// A weapon hit something it cannot damage.
    Clang,
    Kill,
    Hurt,
    Die,
    /// Took a weapon or a statue, or it came out of a chest.
    Pickup,
    PickupArmor,
    ReaperRise,
    PlantSpit,
    NinjaFlight,
    PigmanGrunt,
    ChestRise,
    BossWake,
    BossHit,
    BossFire,
    BossDie,
    Clear,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hud {
    pub score: u32,
    pub best: u32,
    pub seconds: u32,
    pub lives: u32,
    /// `None` while Arthur cannot use it.
    pub weapon: Option<Weapon>,
    /// The magic of the gold armor, if Arthur has it.
    pub magic: Option<Charge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Armed,
    /// Its actor was created; it can come back once out of view.
    Used,
    Killed,
}

fn drops(rom: &Rom, current: Weapon) -> [Weapon; 16] {
    rom.weapon_drops(current as u32)
        .map(|i| Weapon::ALL[usize::from(i) % Weapon::ALL.len()])
}

pub struct Game {
    rom: Rom,
    level: Level,
    level_index: usize,
    phase: Phase,
    /// Frames spent in the current phase.
    time: u32,
    previous: Input,
    rng: Rng,
    player: Player,
    camera: (i32, i32),
    height: Height,
    size: (i32, i32),
    actors: Vec<(Actor, Option<usize>)>,
    shots: Vec<Shot>,
    spell: Option<Spell>,
    mirror: Option<Mirror>,
    double: Option<Double>,
    blocks: Vec<Block>,
    slots: Vec<Slot>,
    boss: Option<Boss>,
    checkpoint: usize,
    clock: u32,
    lives: u32,
    score: u32,
    best: u32,
    spawn_timer: u32,
    /// Frames that Arthur has been under the rain.
    rain: u32,
    /// Chance for the weather, apart so that it does not change the game.
    wind: Rng,
    /// Chests seen since the beginning of the stage.
    chests: u32,
    events: Vec<Event>,
}

impl Game {
    pub fn new(rom: Rom) -> Self {
        let level = Level::load(&rom, 0);
        let size = level.size();
        let mut game = Self {
            player: Player::new(
                stage1::START.0,
                stage1::START.1,
                Armor::Steel,
                Weapon::Lance,
            ),
            rom,
            level,
            level_index: 0,
            phase: Phase::Title,
            time: 0,
            previous: Input(0xFF),
            rng: Rng::new(0x6E47),
            camera: (0, 0),
            height: Height::default(),
            size,
            actors: Vec::new(),
            shots: Vec::new(),
            spell: None,
            mirror: None,
            double: None,
            blocks: Vec::new(),
            slots: Vec::new(),
            boss: None,
            checkpoint: 0,
            clock: 0,
            lives: LIVES,
            score: 0,
            best: 35_000,
            spawn_timer: 0,
            rain: 0,
            wind: Rng::new(0x1A11),
            chests: 0,
            events: Vec::new(),
        };
        game.reset_stage();
        game
    }

    pub fn rom(&self) -> &Rom {
        &self.rom
    }
    pub fn level(&self) -> &Level {
        &self.level
    }
    pub fn level_index(&self) -> usize {
        self.level_index
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn phase_time(&self) -> u32 {
        self.time
    }
    /// Bottom left corner of the view, in world pixels.
    pub fn camera(&self) -> (i32, i32) {
        self.camera
    }
    pub fn player(&self) -> &Player {
        &self.player
    }
    /// Events of the last frame.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn hud(&self) -> Hud {
        Hud {
            score: self.score,
            best: self.best.max(self.score),
            seconds: self.clock.div_ceil(FRAMES_PER_SECOND),
            lives: self.lives.saturating_sub(1),
            weapon: (!self.player.is_duck()).then_some(self.player.weapon),
            magic: (self.player.armor == Armor::Gold && !self.player.is_duck())
                .then_some(self.player.charge),
        }
    }

    /// Only the first level has its enemies implemented; the others can be explored.
    pub fn is_exploration(&self) -> bool {
        self.level_index != 0
    }

    /// Selects a level from the title screen.
    fn select_level(&mut self, index: usize) {
        self.level_index = index;
        self.level = Level::load(&self.rom, self.level_index);
        self.size = self.level.size();
        self.reset_stage();
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.time = 0;
    }

    fn start_position(&self) -> (i32, i32) {
        if self.level_index == 0 {
            return stage1::CHECKPOINTS[self.checkpoint];
        }
        // Lowest ground with room for Arthur, scanning from the left edge.
        let terrain = Terrain {
            level: &self.level,
            blocks: &[],
        };
        (64..self.size.0)
            .step_by(16)
            .find_map(|x| {
                (32..self.size.1)
                    .find(|&y| {
                        terrain.solid(x, y)
                            && (1..64)
                                .all(|h| !terrain.solid(x, y + h) && !terrain.solid(x - 12, y + h))
                    })
                    .map(|y| (x, y + 40))
            })
            .unwrap_or((192, self.size.1))
    }

    /// Puts everything back in place, keeping score, lives and checkpoint.
    fn reset_stage(&mut self) {
        let (x, y) = self.start_position();
        self.player = Player::new(x, y, Armor::Steel, self.player.weapon);
        self.actors.clear();
        self.shots.clear();
        self.clear_magic();
        self.blocks.clear();
        let stage = self.level_index == 0;
        self.slots = vec![Slot::Armed; if stage { stage1::PLACEMENTS.len() } else { 0 }];
        self.boss = stage.then(Boss::new);
        self.clock = stage1::TIME_LIMITS[self.checkpoint] * FRAMES_PER_SECOND;
        self.spawn_timer = 60;
        self.chests = 0;
        self.center_camera();
    }

    /// Highest position of the camera: the first stage does not scroll up before its hills.
    fn camera_top(&self) -> i32 {
        let flat = self.level_index == 0 && self.player.body.px().0 < stage1::HILLS;
        if flat {
            0
        } else {
            (self.size.1 - 256).max(0)
        }
    }

    /// Places the camera on Arthur at once.
    fn center_camera(&mut self) {
        let (x, y) = self.player.body.px();
        self.height = Height::at((y - 128).clamp(0, self.camera_top()));
        self.camera = (
            (x - SCREEN_W / 2).clamp(0, self.size.0 - SCREEN_W),
            self.height.px(),
        );
    }

    fn follow_player(&mut self) {
        let (x, y) = self.player.body.px();
        let top = self.camera_top();
        self.height.follow(y - 128, top, self.player.grounded());
        self.camera = (
            (x - SCREEN_W / 2).clamp(0, self.size.0 - SCREEN_W),
            self.height.px(),
        );
    }

    pub fn step(&mut self, input: Input) {
        self.events.clear();
        let pressed = input.pressed(self.previous);
        self.previous = input;
        self.time += 1;
        let start = pressed.held(Input::START | Input::FIRE | Input::JUMP);
        match self.phase {
            Phase::Title => {
                if pressed.dir() != 0 {
                    let current = PLAYABLE_LEVELS
                        .iter()
                        .position(|l| *l == self.level_index)
                        .unwrap_or(0);
                    let next =
                        (current as i32 + pressed.dir()).rem_euclid(PLAYABLE_LEVELS.len() as i32);
                    self.select_level(PLAYABLE_LEVELS[next as usize]);
                } else if start {
                    self.score = 0;
                    self.lives = LIVES;
                    self.checkpoint = 0;
                    self.player.weapon = Weapon::Lance;
                    self.reset_stage();
                    self.events.extend([Event::Start, Event::Appear]);
                    self.enter(Phase::Ready);
                }
            }
            Phase::Ready => {
                // Let Arthur settle on the ground, without input.
                self.play(Input::default(), Input::default());
                if self.time >= READY_TIME {
                    self.enter(Phase::Play);
                }
            }
            Phase::Play => self.play(input, pressed),
            Phase::Clear | Phase::GameOver => {
                if self.time > 120 && start || self.time > 900 {
                    self.best = self.best.max(self.score);
                    self.checkpoint = 0;
                    self.select_level(0);
                    self.enter(Phase::Title);
                }
            }
        }
    }

    fn play(&mut self, input: Input, pressed: Input) {
        let playing = self.phase == Phase::Play;
        self.update_blocks();
        self.step_player(input, pressed);
        self.step_magic(input, pressed);
        self.follow_player();
        self.place_actors();
        self.blow();
        if playing {
            self.spawn();
        }
        self.step_actors();
        self.step_shots();
        self.strike_with_magic();
        if playing {
            self.touch_player();
            self.check_end();
        }
    }

    fn update_blocks(&mut self) {
        self.blocks.clear();
        for (a, _) in &self.actors {
            let (x, y) = a.body.px();
            match a.kind {
                Kind::Grave => self.blocks.push(Block {
                    left: x - 28,
                    right: x + 25,
                    bottom: y - 19,
                    top: y + 5,
                    platform: false,
                    only_arthur: false,
                }),
                Kind::Chest if a.stage > 0 => self.blocks.push(Block {
                    left: x - 14,
                    right: x + 14,
                    bottom: y - 16,
                    top: y + 13,
                    platform: false,
                    only_arthur: true,
                }),
                Kind::Plank if a.stage < 2 => self.blocks.push(Block {
                    left: x - 8,
                    right: x + 8,
                    bottom: y - 8,
                    top: y + 2,
                    platform: true,
                    only_arthur: false,
                }),
                _ => {}
            }
        }
    }

    fn step_player(&mut self, input: Input, pressed: Input) {
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let (was_grounded, was_alive) = (self.player.grounded(), self.player.alive());
        // Ignore the button when too many weapons are in flight.
        let mut pressed = pressed;
        if self.shots.iter().filter(|s| s.counts()).count() >= Shot::limit(self.player.weapon) {
            pressed.0 &= !Input::FIRE;
        }
        if let Some(throw) = self.player.step(&self.rom, &terrain, input, pressed) {
            // The double throws too. A sword only turns around its owner.
            let double = self.double.as_ref().and_then(Double::hand);
            if let Some((x, y)) = double.filter(|_| self.player.weapon != Weapon::Sword) {
                let mut echo = Shot::new(self.player.weapon, Throw { x, y, ..throw });
                echo.echo = true;
                self.shots.push(echo);
            }
            self.shots.push(Shot::new(self.player.weapon, throw));
            self.events.push(Event::Throw);
        }
        if was_grounded && self.player.body.vy > 0 {
            self.events.push(Event::Jump);
        }
        if !was_grounded && was_alive && self.player.grounded() && self.phase == Phase::Play {
            self.events.push(Event::Land);
        }
        let limit = self.size.0 - 8;
        self.player.body.x = self.player.body.x.clamp(crate::px(8), crate::px(limit));
        if self.player.body.px().1 < DROWN_Y && self.player.alive() {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
    }

    fn clear_magic(&mut self) {
        self.spell = None;
        self.mirror = None;
        self.double = None;
    }

    fn step_magic(&mut self, input: Input, pressed: Input) {
        let (held, pressed) = (input.held(Input::FIRE), pressed.held(Input::FIRE));
        let starts = self.player.conjure(&self.rom, pressed, held);
        self.player.move_cape();
        if self.player.charge.gathers() {
            self.events.push(Event::Charge);
        }
        let (at, weapon) = (self.player.body.px(), self.player.weapon);
        let echo = self.player.echo();
        if starts {
            match weapon {
                Weapon::Dagger => self.double = Some(Double::new(echo)),
                Weapon::Disc => self.mirror = Some(Mirror::new(at, echo.left)),
                _ => self.spell = Spell::new(weapon, at),
            }
            if weapon == Weapon::Dagger {
                self.events.push(Event::Magic(weapon));
            }
        }
        if let Some(spell) = &mut self.spell {
            spell.step(at);
            if spell.sounds() {
                self.events.push(Event::Magic(spell.weapon()));
            }
        }
        self.spell.take_if(|s| s.over());
        if let Some(double) = &mut self.double {
            double.step(echo, self.player.throws());
        }
        self.double.take_if(|d| d.over());
        if let Some(mirror) = &mut self.mirror {
            let terrain = Terrain {
                level: &self.level,
                blocks: &self.blocks,
            };
            if mirror.step(&terrain) {
                self.events.push(Event::MirrorLands);
            }
        }
        self.mirror.take_if(|m| m.over());
    }

    /// Creates the fixed objects and enemies that are about to come into view.
    fn place_actors(&mut self) {
        if self.level_index != 0 {
            return;
        }
        let (cx, cy) = self.camera;
        for (i, p) in stage1::PLACEMENTS.iter().enumerate() {
            let near =
                (cx - 48..cx + SCREEN_W + 48).contains(&p.x) && (cy - 32..cy + 340).contains(&p.y);
            match self.slots[i] {
                Slot::Armed if near => {
                    self.slots[i] = Slot::Used;
                    self.actors.push((Actor::new(p.kind, p.x, p.y), Some(i)));
                }
                Slot::Used if !near && !self.actors.iter().any(|(_, s)| *s == Some(i)) => {
                    self.slots[i] = Slot::Armed;
                }
                _ => {}
            }
        }
    }

    /// Creates the enemies that keep coming.
    fn spawn(&mut self) {
        self.spawn_timer = self.spawn_timer.saturating_sub(1);
        if self.is_exploration() || self.spawn_timer > 0 || !self.player.alive() {
            return;
        }
        let (x, y) = self.player.body.px();
        let cx = self.camera.0;
        let count = |f: fn(&Kind) -> bool| self.actors.iter().filter(|(a, _)| f(&a.kind)).count();
        if stage1::REAPERS.contains(&x) {
            self.spawn_timer = 250 + self.rng.below(230);
            if count(|k| matches!(k, Kind::Reaper { .. })) < 3 {
                let rx = x + [96, 144, 216, -96][self.rng.below(4) as usize];
                let terrain = Terrain {
                    level: &self.level,
                    blocks: &[],
                };
                if let Some(ground) = terrain.surface(rx, y, 80, 60) {
                    if rx > 16 {
                        let kind = Kind::Reaper { stone: false };
                        self.actors.push((Actor::new(kind, rx, ground + 18), None));
                    }
                }
            }
        } else if stage1::NINJAS.contains(&x) {
            self.spawn_timer = 120;
            let (y, path) = match self.rng.below(4) {
                0 => (66 + 38 * self.rng.below(2) as i32, Path::Straight),
                1 => (127, Path::Dive([120, 64][self.rng.below(2) as usize])),
                2 => (167, Path::Dive([120, 96, 64][self.rng.below(3) as usize])),
                _ => (
                    127 + 40 * self.rng.below(2) as i32,
                    Path::Bounce(55 + self.rng.below(30) as i32),
                ),
            };
            let flight = Flight {
                path,
                spin: [0, 4, 12][self.rng.below(3) as usize],
                // Half of them never stop spinning.
                open_at: [73, 91, 109, 139].get(self.rng.below(8) as usize).copied(),
            };
            self.actors
                .push((Actor::new(Kind::Ninja(flight), cx + SCREEN_W, y), None));
        } else if stage1::TENTACLES.contains(&x) {
            self.spawn_timer = 90 + self.rng.below(80);
            let is_big = |k: &Kind| *k == Kind::Tentacle(Tentacle::new(true));
            let (all, big) = (count(|k| matches!(k, Kind::Tentacle(_))), count(is_big));
            if all < 2 {
                let side = [112, 80, 128, -96, -80, -112][self.rng.below(6) as usize];
                let terrain = Terrain {
                    level: &self.level,
                    blocks: &[],
                };
                if let Some(ground) = terrain.surface(x + side, y, 40, 90) {
                    let kind = Kind::Tentacle(Tentacle::new(big == 0 && self.rng.below(3) == 0));
                    self.actors.push((Actor::new(kind, x + side, ground), None));
                }
            }
        }
    }

    /// Wind and rain. They change nothing in the game.
    fn blow(&mut self) {
        if self.level_index != 0 {
            return;
        }
        let x = self.player.body.px().0;
        let (cx, cy) = self.camera;
        self.rain = if stage1::RAIN.contains(&x) {
            self.rain + 1
        } else {
            0
        };
        if self.rain > RAIN_DROPS && self.wind.below(28) == 0 {
            let look = [0, 1, 3][self.wind.below(3) as usize];
            let at = cx + 60 + self.wind.below(400) as i32;
            self.actors
                .push((Actor::new(Kind::Drop { look }, at, cy + 258), None));
        }
        if stage1::LEAVES.contains(&x) && self.wind.below(30) == 0 {
            let at = cy + 100 + self.wind.below(110) as i32;
            self.actors
                .push((Actor::new(Kind::Leaf, cx + SCREEN_W + 8, at), None));
        }
    }

    /// Whether it rains hard enough to cover the screen.
    pub fn pours(&self) -> bool {
        self.rain > RAIN_POURS
    }

    fn step_actors(&mut self) {
        let blocks: Vec<_> = self
            .blocks
            .iter()
            .filter(|b| !b.only_arthur)
            .copied()
            .collect();
        let terrain = Terrain {
            level: &self.level,
            blocks: &blocks,
        };
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            camera: self.camera,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.player.weapon),
            chests: &mut self.chests,
        };
        for (a, _) in &mut self.actors {
            a.step(&mut world);
        }
        if let Some(boss) = &mut self.boss {
            boss.step(&mut world);
        }
        let spawned = world.spawned;
        self.actors.retain(|(a, _)| !a.remove);
        self.actors.extend(spawned.into_iter().map(|a| (a, None)));
    }

    fn step_shots(&mut self) {
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            camera: self.camera,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.player.weapon),
            chests: &mut self.chests,
        };
        let mut flames = Vec::new();
        for shot in &mut self.shots {
            shot.step(&terrain, self.camera, world.target, &mut flames);
            let Some(bounds) = shot.bounds(&self.rom).filter(|_| !shot.remove) else {
                continue;
            };
            let at = shot.body.px();
            let struck = self
                .boss
                .as_mut()
                .and_then(|b| b.struck(at, bounds, shot.power()));
            let hit = self.actors.iter_mut().find_map(|(a, slot)| {
                (!a.remove && a.struck(&self.rom, at, bounds)).then_some((a, slot))
            });
            if let Some(damaged) = struck {
                world.events.push(if damaged {
                    Event::BossHit
                } else {
                    Event::Clang
                });
            } else if let Some((actor, slot)) = hit {
                let killed = actor.damage(&mut world, shot.power());
                if killed {
                    self.score += actor.score();
                }
                if let (true, Some(slot)) = (actor.remove, *slot) {
                    self.slots[slot] = Slot::Killed;
                }
                world.events.push(if actor.remove || killed {
                    Event::Kill
                } else {
                    Event::Clang
                });
            } else {
                continue;
            }
            shot.hit();
            let spark = Kind::Effect {
                table: crate::actors::table::SPARK,
                first: 2,
                last: 4,
                ticks: 3,
            };
            world.spawned.push(Actor::new(spark, at.0, at.1));
        }
        let spawned = world.spawned;
        self.shots.retain(|s| !s.remove);
        self.shots.extend(flames);
        self.actors.retain(|(a, _)| !a.remove);
        self.actors.extend(spawned.into_iter().map(|a| (a, None)));
    }

    /// Spells hit everything they touch, and the mirror stops and hurts who runs into it.
    fn strike_with_magic(&mut self) {
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            camera: self.camera,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.player.weapon),
            chests: &mut self.chests,
        };
        let hits = self.spell.as_ref().map(|s| s.hits(&self.rom));
        for (actor, slot) in &mut self.actors {
            actor.guard = actor.guard.saturating_sub(1);
            if actor.remove {
                continue;
            }
            let (mut power, mut immunity) = (0, 0);
            if let (Some(hits), Some(spell), 0) = (&hits, &self.spell, actor.guard) {
                if hits.iter().any(|(at, b)| actor.struck(&self.rom, *at, *b)) {
                    (power, immunity) = (spell.power(), spell.immunity());
                }
            }
            if let Some(mirror) = &mut self.mirror {
                let runs_into = |b: Bounds| actor.touches(&self.rom, mirror.body.px(), b);
                if mirror.bounds().is_some_and(runs_into) {
                    mirror.touched();
                    if actor.flies() {
                        actor.remove = true;
                        continue;
                    }
                    (power, immunity) = (power.max(1), 4);
                }
            }
            if power == 0 {
                continue;
            }
            actor.guard = immunity;
            if actor.damage(&mut world, power) {
                self.score += actor.score();
                world.events.push(Event::Kill);
            }
            if let (true, Some(slot)) = (actor.remove, *slot) {
                self.slots[slot] = Slot::Killed;
            }
        }
        if let (Some(boss), Some(spell), Some(hits)) = (&mut self.boss, &mut self.spell, hits) {
            if spell.spent == 0 {
                let struck = hits
                    .iter()
                    .filter_map(|(at, b)| boss.struck(*at, *b, spell.power()))
                    .reduce(|a, b| a || b);
                if let Some(damaged) = struck {
                    spell.spent = spell.immunity();
                    world.events.push(if damaged {
                        Event::BossHit
                    } else {
                        Event::Clang
                    });
                }
            }
        }
        let spawned = world.spawned;
        self.actors.retain(|(a, _)| !a.remove);
        self.actors.extend(spawned.into_iter().map(|a| (a, None)));
    }

    fn touch_player(&mut self) {
        if !self.player.alive() {
            return;
        }
        let at = self.player.body.px();
        let hurt = self.player.frame(&self.rom).hurt;
        let mut picked = None;
        for (a, _) in &mut self.actors {
            if let Kind::Item(item) = a.kind {
                let reach = crate::physics::bounds(0, 0, 12, 22);
                if overlap(a.body.px(), reach, at, hurt) && a.time > 20 {
                    a.remove = true;
                    picked = Some(item);
                }
            }
        }
        match picked {
            Some(Item::Weapon(w)) => self.player.weapon = w,
            Some(Item::Armor(armor)) => self.player.wear(&self.rom, armor),
            Some(Item::Statue) => self.score += 200,
            None => {}
        }
        if let Some(item) = picked {
            self.events.push(match item {
                Item::Armor(_) => Event::PickupArmor,
                _ => Event::Pickup,
            });
        }
        self.touch_spell(at, hurt);
        if !self.player.vulnerable() {
            return;
        }
        let attacker = self
            .actors
            .iter_mut()
            .find(|(a, _)| a.touches(&self.rom, at, hurt));
        let touched = attacker.is_some() || self.boss.as_ref().is_some_and(|b| b.harms(at, hurt));
        if let Some((attacker, _)) = attacker {
            attacker.connected();
        }
        if touched {
            let armored = self.player.armor != Armor::None;
            self.player.hit(&self.rom);
            if armored {
                for (i, vx) in [-0x100, 0x100, -0xC0, 0xC0, -0x60, 0x60]
                    .into_iter()
                    .enumerate()
                {
                    let mut piece =
                        Actor::new(Kind::ArmorPiece, at.0, at.1 - 10 + i as i32 / 2 * 10);
                    piece.frame = i as u16;
                    (piece.body.vx, piece.body.vy) = (vx, 0x2CD);
                    self.actors.push((piece, None));
                }
            }
            self.events
                .push(if armored { Event::Hurt } else { Event::Die });
        }
    }

    fn touch_spell(&mut self, at: (i32, i32), hurt: Bounds) {
        let reach = crate::physics::bounds(0, 0, 6, 6);
        let spell = self
            .actors
            .iter_mut()
            .find(|(a, _)| a.kind == Kind::Spell && overlap(a.body.px(), reach, at, hurt));
        if let Some((spell, _)) = spell {
            spell.remove = true;
            self.player.enchant(&self.rom);
            let smoke = Kind::Effect {
                table: crate::actors::table::SPELL_SMOKE,
                first: 1,
                last: 6,
                ticks: 5,
            };
            self.actors.push((Actor::new(smoke, at.0, at.1), None));
        }
    }

    fn check_end(&mut self) {
        if self.player.gone() {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.events.push(Event::GameOver);
                self.enter(Phase::GameOver);
            } else {
                self.reset_stage();
                self.events.push(Event::Appear);
                self.enter(Phase::Ready);
            }
            return;
        }
        if self.is_exploration() || !self.player.alive() {
            return;
        }
        self.clock = self.clock.saturating_sub(1);
        let x = self.player.body.px().0;
        if self.checkpoint < 1 && x >= stage1::CHECKPOINTS[1].0 {
            self.clock = stage1::TIME_LIMITS[1] * FRAMES_PER_SECOND;
        }
        if let Some(reached) = stage1::CHECKPOINTS.iter().rposition(|c| c.0 <= x) {
            self.checkpoint = self.checkpoint.max(reached);
        }
        if self.clock == 0 {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
        if self.boss.as_ref().is_some_and(Boss::defeated) {
            self.score += 10_000 + self.hud().seconds * 100;
            self.events.push(Event::Clear);
            self.enter(Phase::Clear);
        }
    }

    /// Everything to draw in front of the level, back to front.
    pub fn sprites(&self) -> Vec<Sprite> {
        let mut out = Vec::new();
        if self.phase == Phase::Title {
            return out;
        }
        if let Some(boss) = &self.boss {
            if (boss.position().0 - self.camera.0) < SCREEN_W + 160 {
                boss.sprites(&mut out);
            }
        }
        let scenery = |k: Kind| {
            matches!(
                k,
                Kind::Grave | Kind::Plank | Kind::Blade { .. } | Kind::Chest
            )
        };
        out.extend(
            self.actors
                .iter()
                .filter(|(a, _)| scenery(a.kind))
                .filter_map(|(a, _)| a.sprite()),
        );
        for (a, _) in &self.actors {
            a.extra_sprites(&mut out);
        }
        out.extend(
            self.actors
                .iter()
                .filter(|(a, _)| !scenery(a.kind))
                .filter_map(|(a, _)| a.sprite()),
        );
        out.extend(self.shots.iter().filter_map(Shot::sprite));
        out.extend(self.mirror.as_ref().map(Mirror::sprite));
        out.extend(self.double.as_ref().and_then(Double::sprite));
        self.player.extra_sprites(&mut out);
        out.extend(self.player.sprite());
        if let Some(spell) = &self.spell {
            spell.sprites(&mut out);
        }
        out
    }

    /// Keeps Arthur invulnerable for a while, for tests and debugging.
    #[doc(hidden)]
    pub fn protect(&mut self, frames: u32) {
        self.player.safe = frames;
    }

    /// Changes the weapon, for tests and debugging.
    #[doc(hidden)]
    pub fn arm(&mut self, weapon: Weapon) {
        self.player.weapon = weapon;
    }

    /// Changes the armor, for tests and debugging.
    #[doc(hidden)]
    pub fn dress(&mut self, armor: Armor) {
        self.player.wear(&self.rom, armor);
    }

    /// Moves Arthur, for tests and debugging.
    #[doc(hidden)]
    pub fn teleport(&mut self, x: i32, y: i32) {
        self.player = Player::new(x, y, self.player.armor, self.player.weapon);
        self.actors.clear();
        self.slots.fill(Slot::Armed);
        self.center_camera();
    }
}
