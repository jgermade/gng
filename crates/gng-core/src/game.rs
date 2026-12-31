//! Game flow: spawning, collisions between actors, scoring, lives and the camera.

use crate::over::{self, Count, Ranking, Writing};
use crate::parade::Moment;
use crate::{
    actors::{fourth, second, third, Actor, ChestRules, Flight, Item, Kind, Path, World},
    advice,
    boss::{self, Boss},
    camera::Height,
    demo, ending,
    input::Input,
    intro,
    magic::{Charge, Double, Mirror, Spell},
    map, parade,
    physics::{overlap, Block, Terrain},
    player::{Armor, Player, Throw, Weapon},
    pots::{Pots, Prize},
    rank::{changed, Grade, Rank},
    save::{Move, Start, Tape},
    stage::{self, Stage},
    stage1,
    stage2::{self, Sand},
    stage3::{self, Floor},
    stage4, stage5, stage6, story,
    tentacle::Tentacle,
    view::View,
    weapons::{Hit, Shot},
    Image, Rng, Sprite, SCREEN_W,
};
use gng_rom::{level::PLAYABLE_LEVELS, sprite::Bounds, Level, Rom};

const FRAMES_PER_SECOND: u32 = 60;
const LIVES: u32 = 3;
/// Points for the first extra life, for the second one, and for each one after that.
pub const EXTRA_LIVES: [u32; 3] = [30_000, 60_000, 70_000];
/// Frames under the clouds before the first drops, and before it pours.
const RAIN_DROPS: u32 = 330;
const RAIN_POURS: u32 = 500;
/// Some drops still fall for so long once it has ended.
const RAIN_ENDS: u32 = 360;
const READY_TIME: u32 = 120;
/// Below this height Arthur is in the water, or at the bottom of a pit.
const DROWN_Y: i32 = 22;
/// Height of his center when he stands.
const ARTHUR_STANDS: i32 = 26;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The story that is told while nobody plays.
    Story,
    Title,
    /// A game that plays itself after the title.
    Demo,
    /// The scene before the first stage.
    Intro,
    /// The map of the world, before going on.
    Map,
    Ready,
    Play,
    Clear,
    /// The old man sends Arthur back to look for the right weapon.
    Advice,
    /// The scenes after the last boss.
    Ending,
    /// Between them, the enemies and their names.
    Parade,
    GameOver,
    /// The player writes a name for the ranking.
    Name,
    Ranking,
    /// A book counts while the game can go on.
    Continue,
}

/// Things that happened during a frame, for sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Start pressed on the title screen.
    Start,
    /// Arthur appears, at the beginning or after losing a life.
    Appear,
    /// The screen goes black and the song stops.
    Blackout,
    /// The map appears.
    Map,
    /// The opening scene appears.
    Intro,
    /// A thunderbolt in that scene.
    Thunder,
    Jump,
    Land,
    Throw,
    /// A bottle of fire breaks on the ground.
    Shatter,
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
    RockLands,
    AntlionClicks,
    DevilLaughs,
    /// A ball of fire is about to shoot its jet.
    FireBursts,
    ChestRise,
    BossWake,
    BossHit,
    BossFire,
    BossDie,
    LionLands,
    LionDies,
    KnightCrawls,
    GremlinDives,
    TongueSlaps,
    CloudRumbles,
    CloudRushes,
    CloudDies,
    FaceSpits,
    CaterpillarWakes,
    CaterpillarSpits,
    MoraySpits,
    CoinFlies,
    FlowerSinks,
    FlowerCloses,
    LouseHatches,
    WormComes,
    DragonComes,
    FlailFlies,
    DemonBreathes,
    MaggotFalls,
    RayGathers,
    RayFlies,
    FloorBreaks,
    LuciferDies,
    /// The old man calls Arthur.
    Advice,
    /// The princess comes back.
    Ending,
    Parade,
    Clear,
    GameOver,
    Name,
    Ranking,
    Continue,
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

fn drops(rom: &Rom, level: usize, current: Weapon) -> [Weapon; 16] {
    rom.weapon_drops(level as u32, current as u32)
        .map(|i| Weapon::ALL[usize::from(i) % Weapon::ALL.len()])
}

pub struct Game {
    rom: Rom,
    level: Level,
    /// The map of the world.
    world: Level,
    level_index: usize,
    phase: Phase,
    /// Frames spent in the current phase.
    time: u32,
    previous: Input,
    rng: Rng,
    player: Player,
    camera: (i32, i32),
    view: View,
    height: Height,
    size: (i32, i32),
    actors: Vec<(Actor, Option<usize>)>,
    shots: Vec<Shot>,
    spell: Option<Spell>,
    mirror: Option<Mirror>,
    double: Option<Double>,
    blocks: Vec<Block>,
    /// Arthur is still running into the room of the last boss.
    enters: bool,
    /// Solid boxes of the third stage, and its floor.
    walls: Vec<Block>,
    /// Boxes that kill whoever touches them.
    spikes: Vec<Block>,
    /// Left end of the bridge that the boss of the fourth stage leaves.
    bridge: Option<i32>,
    /// For how many frames Arthur has walked on ice, negative to the left.
    walked: i32,
    floor: Option<Floor>,
    /// Everything with a fixed place in the stage, and what happened to it.
    placements: Vec<crate::stage::Placement>,
    slots: Vec<Slot>,
    /// Frames until each of the next reapers of the first stage comes.
    haunts: Vec<u32>,
    boss: Option<Boss>,
    checkpoint: usize,
    clock: u32,
    lives: u32,
    /// Points for the next extra life.
    next_life: u32,
    score: u32,
    best: u32,
    spawn_timer: u32,
    /// Where the legs of the last boss were in the last frame.
    legs: Vec<Block>,
    /// Frames until the burning ceiling of the second stage spills.
    fire_timer: u32,
    /// Fire bats seen, which gives the pause until the next one.
    bats: usize,
    /// Insects seen in this part of the stage, and frames before the next one.
    insects: usize,
    insect_timer: u32,
    pots: Pots,
    /// The boss has left its key.
    key_falls: bool,
    /// Frames since Arthur went through the door.
    door_wait: u32,
    /// Frames since the rain began or, once it has ended, since then.
    rain: u32,
    rained: bool,
    /// Chance for the weather, apart so that it does not change the game.
    wind: Rng,
    /// How it pushes Arthur in the first stage.
    gale: stage1::Gale,
    /// Chests seen since the beginning of this half of the stage.
    chests: u32,
    rank: Rank,
    /// Which of the games that play themselves comes next.
    demo: usize,
    /// Scene of the parade, and its buttons in the last frame.
    scene: u32,
    acted: Input,
    /// The last boss was beaten.
    finished: bool,
    /// Times that all the stages were completed.
    rounds: u32,
    ranking: Ranking,
    /// The row of the ranking for the last game.
    place: Option<usize>,
    writing: Writing,
    count: Count,
    events: Vec<Event>,
    /// The current life, to save it.
    tape: Option<Tape>,
    /// Without the faults of the original, if the player wants.
    fixes: bool,
    /// The stage was just put in place.
    renewed: bool,
}

/// Points for the extra life that follows another one.
fn life_after(points: u32) -> u32 {
    let [first, second, others] = EXTRA_LIVES;
    if points == first {
        second
    } else {
        points + others
    }
}

impl Game {
    pub fn new(rom: Rom) -> Self {
        let level = Level::load(&rom, 0);
        let size = level.size();
        let world = Level::load(&rom, map::LEVEL);
        let ranking = Ranking::new(&rom);
        let mut game = Self {
            player: Player::new(
                stage1::START.0,
                stage1::START.1,
                Armor::Steel,
                Weapon::Lance,
            ),
            rom,
            level,
            world,
            level_index: 0,
            phase: Phase::Title,
            demo: 0,
            time: 0,
            previous: Input(0xFF),
            rng: Rng::new(0x6E47),
            camera: (0, 0),
            view: View::default(),
            height: Height::default(),
            size,
            actors: Vec::new(),
            shots: Vec::new(),
            spell: None,
            mirror: None,
            double: None,
            blocks: Vec::new(),
            enters: false,
            walls: Vec::new(),
            floor: None,
            placements: Vec::new(),
            slots: Vec::new(),
            haunts: Vec::new(),
            boss: None,
            checkpoint: 0,
            clock: 0,
            lives: LIVES,
            next_life: EXTRA_LIVES[0],
            score: 0,
            best: ranking.rows()[0].points,
            spawn_timer: 0,
            legs: Vec::new(),
            fire_timer: 0,
            bats: 0,
            insects: 0,
            insect_timer: 0,
            pots: Pots::new(),
            key_falls: false,
            spikes: Vec::new(),
            bridge: None,
            walked: 0,
            door_wait: 0,
            rain: 0,
            rained: false,
            wind: Rng::new(0x1A11),
            gale: stage1::Gale::Calm,
            chests: 0,
            rank: Rank::new(),
            scene: 0,
            acted: Input::default(),
            finished: false,
            rounds: 0,
            ranking,
            place: None,
            writing: Writing::new(),
            count: Count::default(),
            events: Vec::new(),
            tape: None,
            fixes: false,
            renewed: false,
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
    /// The map of the world, with its colors.
    pub fn world(&self) -> &Level {
        &self.world
    }
    /// What the opening scene shows now, or nothing if the screen is black.
    pub fn story_view(&self) -> Option<story::View> {
        story::view(&self.rom, self.time, self.margin())
    }
    /// The ranking under the title, when it takes the place of the bonuses.
    pub fn title_ranking(&self) -> Option<Vec<gng_rom::Letter>> {
        (self.phase == Phase::Title && self.time > demo::RANKING)
            .then(|| over::title_table(&self.rom, &self.ranking))
    }
    /// True if the title, or the game that plays itself, is black.
    pub fn is_black(&self) -> bool {
        match self.phase {
            Phase::Title => self.time > demo::TITLE_ENDS,
            Phase::Demo => !demo::is_seen(self.time),
            _ => false,
        }
    }
    pub fn intro_view(&self) -> Option<intro::View> {
        intro::view(self.time, self.margin())
    }
    /// How much more than the original screen the scenes show at each side.
    fn margin(&self) -> i32 {
        (self.width() - SCREEN_W) / 2
    }
    /// What the scenes after the last boss show now, or nothing if the screen is black.
    pub fn parade_view(&self) -> Option<parade::View> {
        parade::view(&self.rom, self.scene, self.time)
    }
    /// Whether the last boss was beaten in this game.
    pub fn finished(&self) -> bool {
        self.finished
    }
    pub fn ending_view(&self) -> Option<ending::View> {
        ending::view(&self.rom, self.time)
    }
    pub fn ranking(&self) -> &Ranking {
        &self.ranking
    }
    /// Brings back a ranking of another day.
    pub fn set_ranking(&mut self, ranking: Ranking) {
        self.ranking = ranking;
        self.best = self.best.max(ranking.rows()[0].points);
    }
    /// What the screens after the last life show now, or nothing if the screen is black.
    pub fn over_view(&self) -> Option<over::View> {
        let (rom, time) = (&self.rom, self.time);
        match self.phase {
            Phase::Name => over::writing_view(rom, &self.writing, time),
            Phase::Ranking => over::ranking_view(rom, &self.ranking, self.place, time),
            Phase::Continue => over::count_view(self.count, time),
            _ => None,
        }
    }
    /// What the old man, or the lady, shows now.
    pub fn advice_view(&self) -> advice::View {
        advice::view(&self.rom, self.time)
    }
    /// What the map shows now, or nothing if the screen is black.
    pub fn map_view(&self) -> Option<map::View> {
        map::view(&self.rom, self.time, self.level_index, self.checkpoint)
    }
    pub fn level_index(&self) -> usize {
        self.level_index
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn phase_time(&self) -> u32 {
        match self.phase {
            Phase::Parade => parade::frozen(&self.rom, self.scene, self.time),
            _ => self.time,
        }
    }
    /// Bottom left corner of the view, in world pixels.
    pub fn camera(&self) -> (i32, i32) {
        self.camera
    }
    /// Shows more of the stage at the sides, up to [`WIDEST`](crate::WIDEST) pixels.
    pub fn set_width(&mut self, width: i32) {
        let view = View::new(width);
        if view.width() == self.view.width() {
            return;
        }
        if let Some(tape) = &mut self.tape {
            tape.widen(view.width());
        }
        self.view = view;
        self.view.place(self.camera.0, self.scroll_end());
    }

    /// Corrects the faults of the original, or leaves them.
    pub fn set_fixes(&mut self, on: bool) {
        if on == self.fixes {
            return;
        }
        if let Some(tape) = &mut self.tape {
            tape.fix(on);
        }
        self.fixes = on;
    }

    /// Whether they are corrected now. What plays by itself is always as in the original.
    fn is_fixed(&self) -> bool {
        self.fixes && !matches!(self.phase, Phase::Demo | Phase::Parade)
    }

    /// Width of the whole picture.
    pub fn width(&self) -> i32 {
        self.view.width()
    }

    /// Left and right edges of the picture in a stage, in world pixels.
    pub fn view(&self) -> (i32, i32) {
        self.view.edges()
    }

    /// The edges for the enemies. The games that play themselves need those of the original, or
    /// they would go another way.
    fn edges(&self) -> (i32, i32) {
        if matches!(self.phase, Phase::Demo | Phase::Parade) {
            (self.camera.0, self.camera.0 + SCREEN_W)
        } else {
            // The tower is not wider than the original screen.
            let (left, right) = self.view();
            (left.max(0), right.min(self.scroll_end() + SCREEN_W))
        }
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
            magic: (self.player.armor == Armor::Gold
                && self.player.weapon != Weapon::Cannon
                && !self.player.is_duck())
            .then_some(self.player.charge),
        }
    }

    /// Only some levels have their enemies implemented; the others can be explored.
    pub fn is_exploration(&self) -> bool {
        self.stage().is_none()
    }

    fn stage(&self) -> Option<&'static Stage> {
        stage::of_level(self.level_index)
    }

    /// Selects a level from the title screen.
    fn select_level(&mut self, index: usize) {
        self.level_index = index;
        self.level = Level::load(&self.rom, self.level_index);
        self.size = self.level.size();
        self.reset_stage();
    }

    /// Number of the stage for the player, if it is implemented.
    pub fn stage_number(&self) -> Option<usize> {
        let mut order = stage::ORDER.iter();
        order.position(|l| *l == self.level_index).map(|i| i + 1)
    }

    /// The stage that follows this one, if it is implemented.
    pub fn next_level(&self) -> Option<usize> {
        let mut order = stage::ORDER.into_iter();
        order.find(|l| *l == self.level_index)?;
        order.next()
    }

    /// Leaves the current game, whose score counts, and goes back to the title.
    pub fn quit(&mut self) {
        self.best = self.best.max(self.score);
        self.tape = None;
        self.checkpoint = 0;
        self.select_level(0);
        self.enter(Phase::Title);
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.time = 0;
    }

    fn start_position(&self) -> (i32, i32) {
        if let Some(stage) = self.stage() {
            return stage.checkpoints[self.checkpoint];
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
        self.renewed = true;
        let (x, y) = self.start_position();
        self.player = Player::new(x, y, Armor::Steel, self.player.weapon);
        self.gale = stage1::Gale::Calm;
        (self.rain, self.rained) = (0, false);
        self.actors.clear();
        self.shots.clear();
        self.clear_magic();
        self.blocks.clear();
        let stage = self.stage();
        self.placements = stage.map_or(Vec::new(), |s| s.placements.to_vec());
        match self.level_index {
            0 => self.placements = stage1::placements(&self.rom, &self.level),
            stage4::LEVEL => self
                .placements
                .extend(stage4::placements(&self.rom, &self.level)),
            stage5::LEVEL => self.placements = stage5::placements(&self.rom, &self.level),
            _ => {}
        }
        self.haunts.clear();
        self.slots = vec![Slot::Armed; self.placements.len()];
        let third = self.level_index == stage3::LEVEL;
        self.floor = third.then(|| Floor::new(self.checkpoint));
        (self.walls, self.spikes) = match self.level_index {
            stage3::LEVEL => (stage3::walls(&self.rom), Vec::new()),
            stage4::LEVEL => (stage4::walls(&self.rom), stage4::spikes(&self.rom)),
            stage5::LEVEL => (stage5::walls(&self.rom), Vec::new()),
            _ => Default::default(),
        };
        self.bridge = None;
        self.boss = Boss::of_level(&self.rom, self.level_index);
        self.enters = self.level_index == stage6::LEVEL;
        self.clock = stage.map_or(0, |s| s.time_limits[self.checkpoint]) * FRAMES_PER_SECOND;
        self.fire_timer = 60;
        self.bats = 0;
        self.insects = 0;
        self.insect_timer = 60;
        self.pots.busy = false;
        self.key_falls = false;
        self.door_wait = 0;
        self.spawn_timer = 60;
        self.legs.clear();
        self.chests = 0;
        if self.enters {
            let boards = stage6::BOARDS.map(|(x, y, wait)| Actor::new(Kind::Board { wait }, x, y));
            self.actors.extend(boards.map(|b| (b, None)));
        }
        self.center_camera();
    }

    /// Lowest and highest positions of the camera where Arthur is, and how far below him it is.
    fn camera_limits(&self) -> (i32, i32, i32) {
        let x = self.player.body.px().0;
        let top = (self.size.1 - 256).max(0);
        match self.level_index {
            // The first stage does not scroll up before its hills.
            0 if x < stage1::HILLS => (0, 0, 128),
            1 => {
                // The view can go over the top of the map until its last line is at the edge.
                let over = top + 16;
                let (low, high) = match x {
                    ..stage2::VILLAGE => (0, over),
                    stage2::VILLAGE..stage2::TOWN => (top, over),
                    _ => (top, top),
                };
                (low, high, stage2::CAMERA_OFFSET)
            }
            stage5::LEVEL => (0, top + stage5::CAMERA_OVER, stage5::CAMERA_OFFSET),
            stage4::LEVEL if x < stage4::FOREST_END => (stage4::FOREST_CAMERA, top, 128),
            stage4::LEVEL if stage4::is_lake(x, self.player.body.px().1) => (0, 0, 128),
            _ => match self.floor.map(|f| f.camera()) {
                Some(y) => (y, y, 128),
                None => (0, top, 128),
            },
        }
    }

    /// The last place of the camera.
    fn scroll_end(&self) -> i32 {
        // The view does not show the door of the fourth stage before its boss dies.
        if self.floor.is_some_and(|f| f.is_in_tower()) {
            0
        } else if self.shell_stands() {
            stage4::BOSS_CAMERA
        } else if self.level_index == stage5::LEVEL {
            stage5::CAMERA_END
        } else {
            self.size.0 - SCREEN_W
        }
    }

    fn scroll_x(&self) -> i32 {
        (self.player.body.px().0 - SCREEN_W / 2).clamp(0, self.scroll_end())
    }

    /// Whether there is a shell that is alive.
    fn shell_stands(&self) -> bool {
        let shell = self.boss.as_ref().and_then(Boss::shell);
        shell.is_some_and(|s| s.dead().is_none())
    }

    /// Frames since the shell of the fourth stage died, if it did.
    pub fn shell_dead(&self) -> Option<u32> {
        self.boss.as_ref().and_then(Boss::shell)?.dead()
    }

    /// Places the camera on Arthur at once.
    fn center_camera(&mut self) {
        let (low, high, below) = self.camera_limits();
        let y = self.player.body.px().1;
        self.height = Height::at((y - below).clamp(low, high));
        self.camera = (self.scroll_x(), self.height.px());
        self.view.place(self.camera.0, self.scroll_end());
    }

    fn follow_player(&mut self) {
        let (low, high, below) = self.camera_limits();
        let goal = (self.player.body.px().1 - below).max(low);
        self.height.follow(goal, high, self.player.grounded());
        let before = self.camera.0;
        self.camera = (self.scroll_x(), self.height.px());
        self.view.follow(before, self.camera.0, self.scroll_end());
    }

    pub fn step(&mut self, input: Input) {
        let input = Input(input.0 & Input::ALL);
        if let Some(tape) = &mut self.tape {
            tape.hold(input.0);
        }
        self.advance(input);
        self.record();
    }

    /// A life that begins is saved from here. Once the game is over there is nothing to save.
    fn record(&mut self) {
        let renewed = std::mem::take(&mut self.renewed);
        match self.phase {
            Phase::Intro | Phase::Map | Phase::Ready if renewed => {
                self.tape = Some(Tape::new(self.life()));
            }
            Phase::Story | Phase::Title | Phase::Demo => self.tape = None,
            Phase::GameOver | Phase::Name | Phase::Ranking | Phase::Continue => self.tape = None,
            _ => {}
        }
    }

    /// How a life begins.
    fn life(&self) -> Start {
        let weapon = |w: &Weapon| *w == self.player.weapon;
        Start {
            phase: match self.phase {
                Phase::Intro => 0,
                Phase::Map => 1,
                _ => 2,
            },
            level: self.level_index as u8,
            checkpoint: self.checkpoint as u8,
            weapon: Weapon::ALL.iter().position(weapon).unwrap_or(0) as u8,
            armor: self.player.armor as u8,
            previous: self.previous.0,
            acted: self.acted.0,
            fixed: self.fixes.into(),
            width: self.width(),
            walked: self.walked,
            score: self.score,
            lives: self.lives,
            next_life: self.next_life,
            rounds: self.rounds,
            rng: self.rng.state(),
            wind: self.wind.state(),
            rank: self.rank.to_words(),
            pots: self.pots.to_word(),
        }
    }

    /// The game as bytes to keep, or nothing if nobody plays.
    pub fn save(&self) -> Option<Vec<u8>> {
        self.tape.as_ref().map(Tape::to_bytes)
    }

    /// Goes on with a saved game, and tells what happens until then. One that another version of
    /// the rules saved begins the life again. Returns false, and changes nothing, if the bytes are
    /// not a saved game.
    pub fn restore(&mut self, bytes: &[u8], mut happens: impl FnMut(&Self, Event)) -> bool {
        let Some(Tape { start, moves }) = Tape::from_bytes(bytes) else {
            return false;
        };
        let level = usize::from(start.level);
        let checkpoint = usize::from(start.checkpoint);
        let places = stage::of_level(level).map_or(1, |s| s.checkpoints.len());
        let armor = [Armor::None, Armor::Steel, Armor::Gold].get(usize::from(start.armor));
        let weapon = Weapon::ALL.get(usize::from(start.weapon));
        let (Some(&armor), Some(&weapon)) = (armor, weapon) else {
            return false;
        };
        if !PLAYABLE_LEVELS.contains(&level) || checkpoint >= places {
            return false;
        }
        self.quit();
        self.set_width(start.width);
        self.set_fixes(start.fixed != 0);
        self.checkpoint = checkpoint;
        self.player.weapon = weapon;
        self.select_level(level);
        if armor != self.player.armor {
            self.player.wear(&self.rom, armor);
        }
        self.previous = Input(start.previous);
        self.acted = Input(start.acted);
        self.walked = start.walked;
        self.score = start.score;
        self.lives = start.lives.max(1);
        self.next_life = start.next_life.max(EXTRA_LIVES[0]);
        self.rounds = start.rounds;
        self.finished = false;
        self.rng = Rng::new(start.rng);
        self.wind = Rng::new(start.wind);
        self.rank = Rank::from_words(start.rank);
        self.pots = Pots::from_word(start.pots);
        self.enter(match start.phase {
            0 => Phase::Intro,
            1 => Phase::Map,
            _ => Phase::Ready,
        });
        self.record();
        if self.phase == Phase::Ready {
            happens(self, Event::Appear);
        }
        for step in moves {
            match step {
                Move::Width(width) => self.set_width(width),
                Move::Fix(on) => self.set_fixes(on),
                Move::Hold(buttons, frames) => {
                    for _ in 0..frames {
                        self.step(Input(buttons));
                        self.events.iter().for_each(|e| happens(self, *e));
                    }
                }
            }
        }
        self.events.clear();
        true
    }

    fn advance(&mut self, input: Input) {
        self.events.clear();
        let pressed = input.pressed(self.previous);
        self.previous = input;
        self.time += 1;
        let start = pressed.held(Input::START | Input::FIRE | Input::JUMP);
        match self.phase {
            Phase::Story => {
                if start || story::is_over(self.time) {
                    self.quit();
                }
            }
            Phase::Demo => self.show_demo(start),
            Phase::Title => {
                if pressed.dir() != 0 {
                    // Who chooses a stage needs the title.
                    while self.time >= demo::CYCLE.end {
                        self.time -= demo::CYCLE.end - demo::CYCLE.start;
                    }
                    let current = PLAYABLE_LEVELS
                        .iter()
                        .position(|l| *l == self.level_index)
                        .unwrap_or(0);
                    let next =
                        (current as i32 + pressed.dir()).rem_euclid(PLAYABLE_LEVELS.len() as i32);
                    self.select_level(PLAYABLE_LEVELS[next as usize]);
                } else if start {
                    self.refill();
                    self.rank = Rank::new();
                    self.finished = false;
                    self.checkpoint = 0;
                    // Who begins with the last boss could not beat him with the lance.
                    let last = self.level_index == stage6::LEVEL;
                    self.rounds = u32::from(last);
                    self.player.weapon = if last { Weapon::Cannon } else { Weapon::Lance };
                    self.reset_stage();
                    self.events.push(Event::Start);
                    if self.level_index == 0 {
                        self.enter(Phase::Intro);
                    } else {
                        self.events.push(Event::Appear);
                        self.enter(Phase::Ready);
                    }
                } else if self.time > demo::BEGINS {
                    self.begin_demo();
                }
            }
            Phase::Intro => self.show_intro(pressed),
            Phase::Map => self.show_map(pressed),
            Phase::Ready => {
                // Let Arthur settle on the ground, without input.
                self.play(Input::default(), Input::default());
                if self.time >= READY_TIME {
                    self.enter(Phase::Play);
                }
            }
            Phase::Play => self.play(input, pressed),
            Phase::Clear => self.leave(start),
            Phase::Advice => self.show_advice(start),
            Phase::Ending => self.show_ending(start),
            Phase::Parade => self.show_parade(start),
            Phase::GameOver => {
                if self.time >= over::STAGE {
                    self.end_game();
                }
            }
            Phase::Name => self.write_name(input, pressed),
            Phase::Ranking => {
                if self.time == over::RANKING.start {
                    self.events.push(Event::Ranking);
                }
                if self.time >= over::RANKING.end {
                    self.offer_continue();
                }
            }
            Phase::Continue => self.wait_to_continue(pressed),
        }
        while self.score >= self.next_life {
            self.lives += 1;
            self.next_life = life_after(self.next_life);
        }
    }

    /// Lives and points of a new game.
    fn refill(&mut self) {
        self.score = 0;
        self.lives = LIVES;
        self.next_life = EXTRA_LIVES[0];
        self.pots = Pots::new();
    }

    /// Tells the story from its beginning. The title comes after it.
    pub fn tell_story(&mut self) {
        self.quit();
        self.enter(Phase::Story);
    }

    fn begin_demo(&mut self) {
        let demo = demo::game(self.demo);
        self.refill();
        self.rng = Rng::new(demo.seed);
        self.pots = Pots::new();
        self.rank = Rank::new();
        self.checkpoint = demo.checkpoint;
        self.player.weapon = Weapon::Lance;
        self.select_level(demo.level);
        let y = self.player.body.px().1;
        self.player = Player::new(demo.x, y, Armor::Steel, Weapon::Lance);
        self.player.safe = 0;
        // The first second is already over.
        self.clock -= FRAMES_PER_SECOND - 1;
        self.center_camera();
        self.acted = Input::default();
        self.enter(Phase::Demo);
    }

    fn show_demo(&mut self, start: bool) {
        if start {
            self.quit();
            return;
        }
        if demo::is_seen(self.time) {
            let input = demo::buttons(&self.rom, self.demo, self.time);
            let pressed = input.pressed(self.acted);
            self.acted = input;
            self.play(input, pressed);
            // It does not count.
            self.score = 0;
        } else if self.time == demo::STOPS {
            self.events.push(Event::Blackout);
        }
        if self.time >= demo::ENDS || self.player.gone() {
            self.demo = (self.demo + 1) % demo::COUNT;
            self.tell_story();
        }
    }

    /// After "GAME OVER", the best players write their names.
    fn end_game(&mut self) {
        self.best = self.best.max(self.score);
        self.place = self.ranking.place(self.score);
        if self.is_exploration() {
            self.quit();
        } else if self.place.is_some() {
            self.writing = Writing::new();
            self.events.push(Event::Blackout);
            self.enter(Phase::Name);
        } else {
            self.offer_continue();
        }
    }

    fn write_name(&mut self, input: Input, pressed: Input) {
        if self.time == Writing::BEFORE {
            self.events.push(Event::Name);
        }
        if self.writing.step(self.time, input, pressed) {
            if let Some(place) = self.place {
                let (name, points) = (self.writing.name(), self.score);
                self.ranking.insert(place, over::Row { name, points });
            }
            self.enter(Phase::Ranking);
        }
    }

    /// Who beat the last boss has nothing to continue.
    fn offer_continue(&mut self) {
        if self.finished {
            self.quit();
        } else {
            self.count = Count::default();
            self.events.push(Event::Blackout);
            self.enter(Phase::Continue);
        }
    }

    fn wait_to_continue(&mut self, pressed: Input) {
        if self.time == Count::BEFORE {
            self.events.push(Event::Continue);
        }
        if pressed.held(Input::START) {
            // Arthur keeps his weapon and the place where he was, and the game is a bit easier, as
            // when he loses any life.
            self.refill();
            self.rank.lose_life(self.rounds);
            self.reset_stage();
            self.events.push(Event::Blackout);
            self.enter(Phase::Map);
        } else if self.count.step(self.time, pressed) {
            self.quit();
        }
    }

    fn show_intro(&mut self, pressed: Input) {
        if intro::begins(self.time) {
            self.events.push(Event::Intro);
        }
        if intro::thunders(self.time) {
            self.events.push(Event::Thunder);
        }
        let mut ends = intro::ends(self.time);
        if pressed.held(Input::FIRE | Input::JUMP) {
            let next = intro::skip(self.time);
            ends |= next != self.time;
            self.time = next;
        }
        if ends {
            self.events.push(Event::Blackout);
        }
        if intro::is_over(self.time) {
            self.events.push(Event::Appear);
            self.enter(Phase::Ready);
        }
    }

    fn show_advice(&mut self, start: bool) {
        if start {
            self.time = advice::skip(&self.rom, self.time);
        }
        let first = self.rounds == 1;
        if advice::is_over(&self.rom, self.time, first) {
            // Later the last stage begins again until Arthur has the weapon.
            self.go_to(if first { 0 } else { stage5::LEVEL });
            self.events.push(Event::Appear);
            self.enter(Phase::Ready);
        }
    }

    /// Begins another stage. Arthur goes on as he is.
    fn go_to(&mut self, level: usize) {
        self.checkpoint = 0;
        self.rank.change_stage();
        let armor = self.player.armor;
        self.select_level(level);
        self.player.wear(&self.rom, armor);
    }

    /// True if the last door does not open for Arthur.
    fn is_sent_back(&self) -> bool {
        self.level_index == stage5::LEVEL
            && (self.rounds == 0 || self.player.weapon != Weapon::Cannon)
    }

    fn chest_rules(&self) -> ChestRules {
        ChestRules {
            halfway: self.checkpoint > 0,
            cannon: self.rounds > 0 && self.player.weapon != Weapon::Cannon,
        }
    }

    fn show_ending(&mut self, start: bool) {
        let story = self.time <= ending::NIGHT;
        if start {
            self.time = ending::skip(self.time);
        }
        if story && self.time >= ending::NIGHT {
            self.events.push(Event::Parade);
            self.begin_scene(0);
            self.enter(Phase::Parade);
        } else if ending::is_over(self.time) {
            self.events.push(Event::GameOver);
            self.enter(Phase::GameOver);
        }
    }

    /// Puts Arthur, or nobody, where a scene of the parade begins.
    fn begin_scene(&mut self, scene: u32) {
        let start = parade::start(&self.rom, scene);
        self.scene = scene;
        self.rng = Rng::new(parade::SEEDS[scene as usize]);
        self.pots = Pots::new();
        self.rank = Rank::new();
        self.checkpoint = start.checkpoint;
        self.select_level(start.level);
        self.player.weapon = Weapon::Lance;
        self.player = Player::new(start.at.0, start.at.1, Armor::Gold, Weapon::Lance);
        // The knights of the third stage do not take part.
        let knight = |k: Kind| matches!(k, Kind::Knight { .. });
        self.placements.retain(|p| !knight(p.kind));
        self.slots.truncate(self.placements.len());
        self.player.safe = 0;
        self.enters = false;
        self.center_camera();
        if scene == parade::PRINCESS {
            self.camera = parade::GARDEN;
        } else {
            self.update_blocks();
            let terrain = Terrain {
                level: &self.level,
                blocks: &self.blocks,
            };
            self.player.settle(&self.rom, &terrain);
        }
        // The bat, the worm and the fly come in time to be seen at the end.
        match scene {
            parade::BAT => self.spawn_timer = parade::BAT_COMES,
            parade::WORM => {
                if let Some(Boss::Shell(shell)) = &mut self.boss {
                    shell.call_worm(parade::WORM_COMES);
                }
            }
            parade::FLY => {
                if let Some(Boss::Fly(fly)) = &mut self.boss {
                    fly.wake();
                }
            }
            _ => {}
        }
    }

    /// Whether enemies come and Arthur does what the buttons say.
    fn acts(&self) -> bool {
        match self.phase {
            Phase::Play | Phase::Parade => true,
            Phase::Demo => self.time >= demo::game(self.demo).acts,
            _ => false,
        }
    }

    /// Nobody else is in the last scene of the parade.
    fn alone(&self) -> bool {
        self.phase == Phase::Parade && self.scene + 1 == parade::SCENES
    }

    fn show_parade(&mut self, start: bool) {
        // What happens in the scenes does not count.
        let (score, lives) = (self.score, self.lives);
        match parade::moment(&self.rom, self.scene, self.time - 1) {
            Moment::Plays(input) if self.scene != parade::PRINCESS => {
                let pressed = input.pressed(self.acted);
                self.acted = input;
                self.play(input, pressed);
            }
            Moment::Over if self.scene + 1 < parade::SCENES => {
                self.begin_scene(self.scene + 1);
                self.enter(Phase::Parade);
            }
            Moment::Over => {
                self.enter(Phase::Ending);
                self.time = ending::NIGHT;
            }
            _ => self.acted = Input::default(),
        }
        (self.score, self.lives) = (score, lives);
        // Their songs would hide the one of the parade.
        let song = |e: &Event| matches!(e, Event::BossWake | Event::BossDie | Event::Clear);
        self.events.retain(|e| !song(e));
        if start && self.phase == Phase::Parade {
            self.enter(Phase::Ending);
            self.time = ending::PICTURE;
        }
    }

    fn show_map(&mut self, pressed: Input) {
        if map::begins(self.time) {
            self.events.push(Event::Map);
        }
        let shown = self.map_view().is_some();
        if pressed.held(Input::FIRE | Input::JUMP) {
            self.time = map::skip(self.time);
        }
        if shown && (self.map_view().is_none() || map::ends(self.time)) {
            self.events.push(Event::Blackout);
        }
        if map::is_over(self.time) {
            self.events.push(Event::Appear);
            self.enter(Phase::Ready);
        }
    }

    /// With the key in his hand, Arthur celebrates and goes through the door.
    fn leave(&mut self, start: bool) {
        /// Frames until the map.
        const PAUSE: u32 = 3;
        /// Frames until the old man appears.
        const CALLS: u32 = 30;
        self.player.safe = 2;
        if self.is_sent_back() {
            if self.time > CALLS {
                self.rounds += 1;
                // He must not blink while everything is still.
                self.player.safe = 0;
                self.enter(Phase::Advice);
            } else {
                self.play(Input::default(), Input::default());
            }
            return;
        }
        let stands = self.stage().map_or(0, |s| s.ending.stands);
        let rests = stands + stage::CHEERS;
        if self.time > rests + stage::LEAVES {
            self.door_wait += 1;
            if let Some(next) = self.next_level() {
                if self.door_wait > PAUSE {
                    self.go_to(next);
                    if next == stage6::LEVEL {
                        // He is behind the door.
                        self.rounds += 1;
                        self.events.push(Event::Appear);
                        self.enter(Phase::Ready);
                    } else {
                        self.events.push(Event::Blackout);
                        self.enter(Phase::Map);
                    }
                }
            } else if self.door_wait > 60 && start || self.door_wait > 600 {
                // The next stage does not exist yet.
                self.quit();
            }
            return;
        }
        if self.time == stands {
            self.player.cheer(&self.rom);
        } else if self.time == rests {
            self.player.rest(&self.rom);
        }
        let input = if self.time > rests { Input::RIGHT } else { 0 };
        self.play(Input(input), Input::default());
    }

    /// The floor of the last boss, which is not in the map.
    pub fn broken_floor(&self) -> Option<&stage6::Floor> {
        Some(self.boss.as_ref().and_then(Boss::lucifer)?.floor())
    }

    /// Frames since the death of the last boss.
    pub fn last_boss_dead(&self) -> Option<u32> {
        self.boss.as_ref().and_then(Boss::lucifer)?.dead()
    }

    /// Whether the boss has left its key and nobody has taken it.
    pub fn key_waits(&self) -> bool {
        self.key_falls && self.phase == Phase::Play
    }

    /// Frames since the key opened the door of the stage.
    pub fn door_open(&self) -> Option<u32> {
        (self.phase == Phase::Clear).then_some(self.time)
    }

    /// True when Arthur has gone through that door.
    pub fn left(&self) -> bool {
        self.door_wait > 0
    }

    fn play(&mut self, input: Input, pressed: Input) {
        let playing = self.phase == Phase::Play || self.phase == Phase::Demo && self.acts();
        let floor = self.floor.as_mut();
        if let Some(floor) = floor.filter(|_| self.phase != Phase::Demo || playing) {
            floor.step();
        }
        self.update_blocks();
        self.step_player(input, pressed);
        self.step_magic(input, pressed);
        self.follow_player();
        if !self.alone() {
            self.place_actors();
        }
        self.blow();
        if self.acts() && !self.alone() {
            self.spawn();
        }
        self.step_actors();
        self.feed_flowers();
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
                Kind::Grave { .. } => self.blocks.push(Block {
                    left: x - 28,
                    right: x + 24,
                    bottom: y - 19,
                    top: y + 5,
                    platform: false,
                    only_arthur: false,
                    crossed: true,
                    rise: 0,
                    carry: 0,
                }),
                Kind::Chest => self.blocks.push(Block {
                    left: x - 14,
                    right: x + 14,
                    bottom: y - 16,
                    top: y + 13,
                    platform: false,
                    only_arthur: true,
                    crossed: false,
                    rise: 0,
                    carry: 0,
                }),
                Kind::Board { .. } if a.stage == 0 => self.blocks.push(Block {
                    left: x - 14,
                    right: x + 14,
                    bottom: y - 4,
                    top: y + 4,
                    ..Block::default()
                }),
                Kind::Plank if a.stage < 2 => self.blocks.push(Block {
                    left: x - 8,
                    right: x + 8,
                    bottom: y - 8,
                    top: y + 2,
                    platform: true,
                    only_arthur: false,
                    crossed: false,
                    rise: 0,
                    carry: 0,
                }),
                _ => self.blocks.extend(
                    second::block(a)
                        .or_else(|| third::block(a))
                        .or_else(|| fourth::block(a)),
                ),
            }
        }
        self.blocks.extend(self.floor.map(|f| f.block()));
        if self.shell_stands() {
            self.blocks.extend(stage4::shell());
        }
        self.blocks.extend(self.bridge.map(stage4::bridge));
        if let Some(lucifer) = self.boss.as_ref().and_then(Boss::lucifer) {
            self.blocks.extend(lucifer.floor().blocks());
            /// Height of Arthur over what he stands on.
            const STANDS: i32 = 24;
            let legs: Vec<_> = lucifer.legs().collect();
            let (x, y) = self.player.body.px();
            let on = |b: &Block| (b.left..b.right).contains(&x) && y == b.top + STANDS;
            let under = |b: &Block| {
                let feet = b.bottom + 1..b.top + STANDS;
                !b.platform && (b.left..b.right).contains(&x) && feet.contains(&y)
            };
            if let Some(i) = self.legs.iter().position(on) {
                // They take Arthur with them (the left of a knee can move alone), and there is nothing under him when they are gone.
                if let Some(leg) = legs.get(i) {
                    self.player.body.x += crate::px(leg.right - self.legs[i].right);
                    self.player.body.y += crate::px(leg.top - self.legs[i].top);
                }
            } else if let Some(foot) = legs.iter().find(|b| under(b)) {
                // Who is where a foot lands goes up with it.
                self.player.body.y = crate::px(foot.top + STANDS);
            }
            self.blocks.extend(&legs);
            self.legs = legs;
        }
        let cy = self.camera.1;
        let (left, right) = self.edges();
        // One wall of the fifth stage stays while a titan of that room is alive.
        let guards = self.placements.iter().zip(&self.slots);
        let closed = self.level_index == stage5::LEVEL
            && guards
                .into_iter()
                .any(|(p, slot)| stage5::is_guard(p) && *slot != Slot::Killed);
        let opens = self.level_index == stage5::LEVEL && !closed;
        self.blocks.extend(self.walls.iter().filter(|b| {
            !(opens && stage5::is_guarded(b))
                && (left - 160..right + 160).contains(&((b.left + b.right) / 2))
                && b.top > cy - 64
                && b.bottom < cy + 360
        }));
    }

    /// Who goes past the end of the top of a grave is pushed out at once, and falls then.
    fn leave_grave(&mut self) {
        /// Where he still stands, from the center, and where he is pushed.
        const STANDS: std::ops::Range<i32> = -29..27;
        const OUT: std::ops::RangeInclusive<i32> = -33..=29;
        /// His height over the one of the grave.
        const HEIGHT: i32 = 29;
        let (x, y) = self.player.body.px();
        for (grave, _) in &self.actors {
            let (center, height) = grave.body.px();
            let from = x - center;
            let is_there = matches!(grave.kind, Kind::Grave { .. }) && y == height + HEIGHT;
            if is_there && OUT.contains(&from) && !STANDS.contains(&from) {
                let out = if from < 0 { *OUT.start() } else { *OUT.end() };
                self.player.body.x += crate::px(out - from);
                break;
            }
        }
    }

    fn step_player(&mut self, mut input: Input, mut pressed: Input) {
        self.enters &= self.player.body.px().0 < stage6::ENTRANCE;
        if self.enters {
            (input, pressed) = (Input(Input::RIGHT), Input::default());
        } else if self.last_boss_dead().is_some() {
            (input, pressed) = (Input::default(), Input::default());
        }
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let (was_grounded, was_alive) = (self.player.grounded(), self.player.alive());
        // He moves his arm in vain when too many weapons are in flight.
        // Those that only a wide screen shows do not count, or he would throw less with it.
        let near = self.camera.0 - 32..=self.camera.0 + SCREEN_W + 16;
        let counts = |s: &&Shot| s.counts() && near.contains(&s.body.px().0);
        let flying = self.shots.iter().filter(counts).count();
        let can_throw = flying < Shot::limit(self.player.weapon);
        let throw = self.player.step(&self.rom, &terrain, input, pressed);
        if let Some(throw) = throw.filter(|_| can_throw) {
            // The double throws too. A sword only turns around its owner.
            let double = self.double.as_ref().and_then(Double::hand);
            if let Some((x, y)) = double.filter(|_| self.player.weapon != Weapon::Sword) {
                let mut echo = Shot::new(self.player.weapon, Throw { x, y, ..throw }, true);
                echo.echo = true;
                self.shots.push(echo);
            }
            self.shots.push(Shot::new(
                self.player.weapon,
                throw,
                self.player.armor == Armor::Gold,
            ));
            self.events.push(Event::Throw);
        }
        if was_grounded && self.player.body.vy > 0 {
            self.events.push(Event::Jump);
        }
        if !was_grounded && was_alive && self.player.grounded() && self.acts() {
            self.events.push(Event::Land);
        }
        let limit = if self.shell_stands() {
            stage4::SHELL_END
        } else {
            self.size.0 - 8
        };
        self.player.body.x = self.player.body.x.clamp(crate::px(8), crate::px(limit));
        let (x, y) = self.player.body.px();
        // A demon stops him, even if he jumps over it.
        let bars = self.actors.iter().filter_map(|(a, _)| a.bars_way());
        if let Some(bar) = bars.filter(|bar| (1..64).contains(&(x - bar))).min() {
            self.player.body.x = crate::px(bar);
        }
        if self.level_index == 1 && self.player.alive() {
            let floor = self.level.front_tile(x, y - ARTHUR_STANDS - 2);
            match stage2::sand(x, y, floor.palette()) {
                Some(Sand::Slope(speed)) if self.player.grounded() => {
                    self.player.body.x += speed;
                }
                Some(Sand::Slope(speed)) if was_grounded && self.player.body.vy > 0 => {
                    self.player.drag(speed.signum());
                }
                Some(Sand::Bottom) => {
                    self.player.sink();
                    self.events.push(Event::Die);
                }
                _ => {}
            }
        }
        if was_grounded && self.player.grounded() {
            self.leave_grave();
        }
        if self.floor.is_some() {
            self.squeeze_player();
        }
        if self.level_index == stage4::LEVEL {
            self.slide_player(input);
        }
        let (x, y) = self.player.body.px();
        let drown_height = match self.level_index {
            1 => stage2::drown_height(x),
            stage3::LEVEL => stage3::drown_height(x),
            stage4::LEVEL => stage4::drown_height(x),
            _ => DROWN_Y,
        };
        // Nothing can happen to Arthur once the last boss is dead.
        if y < drown_height && self.player.alive() && self.last_boss_dead().is_none() {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
    }

    /// The ground of the third stage moves Arthur, its ceilings stop him and its mouths eat him.
    fn squeeze_player(&mut self) {
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let (x, y) = self.player.body.px();
        let grounded = self.player.grounded();
        if grounded {
            self.player.body.x += terrain.carry(x, y - ARTHUR_STANDS - 1);
        } else if self.player.body.vy > 0 && terrain.roof(x, y + stage3::HEAD) {
            self.player.body.vy = 0;
        }
        let rises = x < stage3::FLOOR_END;
        let crushed = rises && grounded && terrain.roof(x, y + stage3::CRUSH);
        if self.player.alive() && (crushed || stage3::swallows(x, y)) {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
    }

    /// The ice of the fourth stage moves Arthur, its ceilings stop him and its spikes kill him.
    fn slide_player(&mut self, input: Input) {
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let (x, y) = self.player.body.px();
        if self.player.grounded() {
            if stage4::is_ice(x, y) && !self.player.throws() {
                // He slides too when he crouches.
                let walks = self.player.body.vx.signum() * input.dir().abs();
                let foot = y - stage4::ARTHUR_STANDS;
                self.walked = if self.walked.signum() == walks {
                    self.walked + walks
                } else {
                    walks
                };
                let slip = stage4::slide(&terrain, x, foot, self.walked);
                self.player.body.x += slip;
            }
        } else if self.player.body.vy > 0 && terrain.roof(x, y + stage3::HEAD) {
            self.player.body.vy = 0;
        }
        let hurt = self.player.frame(&self.rom).hurt;
        let pierced = self.spikes.iter().any(|b| {
            let center = ((b.left + b.right) / 2, (b.bottom + b.top) / 2);
            let (hw, hh) = ((b.right - b.left) / 2, (b.top - b.bottom) / 2);
            overlap((x, y), hurt, center, crate::physics::bounds(0, 0, hw, hh))
        });
        if pierced && self.player.alive() {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
    }

    /// Flowers catch Arthur, chew and throw him away.
    fn feed_flowers(&mut self) {
        let Some((flower, _)) = self.actors.iter().find(|(a, _)| a.holds().is_some()) else {
            return;
        };
        if flower.bites() {
            self.hurt_player();
        } else if let Some(x) = flower.holds() {
            self.player.catch(x);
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
        let cy = self.camera.1;
        let (left, end) = self.edges();
        let more_caterpillars = self.grade().byte(0x3_0EDA).max(0) as usize;
        for (i, p) in self.placements.iter().enumerate() {
            let margin = match p.kind {
                Kind::Bones { .. } => third::BONES_AHEAD,
                _ => 48,
            };
            // The original looks at the map each time that a column of tiles comes in.
            let right = (left & !15) + (end - left) + 32 + margin - 48;
            let near = (left - margin..=right).contains(&p.x) && (cy - 32..cy + 340).contains(&p.y);
            match self.slots[i] {
                Slot::Armed if near => {
                    self.slots[i] = Slot::Used;
                    let long = |k: &Kind| *k == Kind::Caterpillar;
                    if long(&p.kind)
                        && self.actors.iter().filter(|(a, _)| long(&a.kind)).count()
                            >= stage4::MOST_CATERPILLARS + more_caterpillars
                    {
                        continue;
                    }
                    if stage::restarts_chests(self.level_index, p) {
                        self.chests = 0;
                    }
                    self.actors.push((Actor::new(p.kind, p.x, p.y), Some(i)));
                }
                Slot::Used if !near && !self.actors.iter().any(|(_, s)| *s == Some(i)) => {
                    self.slots[i] = Slot::Armed;
                }
                _ => {}
            }
        }
        // These two tongues come out only once.
        for (actor, slot) in &self.actors {
            let once = matches!(actor.kind, Kind::Tongue { lick } if lick.is_single());
            if let Some(slot) = slot.filter(|_| once && actor.stage > 0) {
                self.slots[slot] = Slot::Killed;
            }
        }
    }

    /// Creates the enemies that keep coming.
    fn spawn(&mut self) {
        self.spawn_timer = self.spawn_timer.saturating_sub(1);
        self.fire_timer = self.fire_timer.saturating_sub(1);
        self.pots.busy = self.actors.iter().any(|(a, _)| a.pot.is_some());
        self.pots.fixed = self.is_fixed();
        self.pots.many = self.level_index == stage3::LEVEL && self.checkpoint == 0;
        if self.is_exploration() || !self.player.alive() {
            return;
        }
        match self.level_index {
            1 => return self.spawn_second(),
            stage3::LEVEL => return self.spawn_third(),
            stage4::LEVEL => return self.spawn_fourth(),
            stage5::LEVEL => return self.spawn_fifth(),
            _ => {}
        }
        self.haunt(stage1::REAPERS);
        if self.spawn_timer > 0 {
            return;
        }
        let (x, y) = self.player.body.px();
        let right = self.edges().1;
        let count = |f: fn(&Kind) -> bool| self.actors.iter().filter(|(a, _)| f(&a.kind)).count();
        if stage1::NINJAS.contains(&x) {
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
                .push((Actor::new(Kind::Ninja(flight), right, y), None));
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

    /// There are always two reapers after Arthur in a part of the stage. Tombs let more out.
    fn haunt(&mut self, free: std::ops::Range<i32>) {
        /// Frames between reapers of the same tomb, and how many stop it.
        const TOMB_PERIOD: u32 = 242;
        const CROWD: usize = 3;
        /// Tombs do nothing when Arthur is this near.
        const TOO_NEAR: i32 = 60;
        /// Where reapers rise around Arthur, and where they come walking.
        const RISES: [i32; 4] = [96, 144, 192, -144];
        const COMES: i32 = 216;
        let (x, y) = self.player.body.px();
        let comes = COMES + self.edges().1 - (self.camera.0 + SCREEN_W);
        let reaper = |a: &Actor| matches!(a.kind, Kind::Reaper { .. } | Kind::Lurker { .. });
        let mut alive = self.actors.iter().filter(|(a, _)| reaper(a)).count();
        let mut born = Vec::new();
        for (tomb, _) in &self.actors {
            let Kind::Tomb { wait } = tomb.kind else {
                continue;
            };
            let at = tomb.body.px();
            if tomb.time % TOMB_PERIOD == 8 && alive < CROWD && (at.0 - x).abs() > TOO_NEAR {
                alive += 1;
                let lurker = Kind::Lurker { stone: true, wait };
                born.push(Actor::new(lurker, at.0, at.1));
            }
        }
        let most = changed(2, self.grade().byte(0x1_C014)) as usize;
        let sooner = self.grade().word(0x1_C33C, 16);
        if !free.contains(&x) {
            self.haunts.clear();
        } else if alive + self.haunts.len() < most {
            let pause = 3 + self.rng.below(26);
            let wait = [46, 66, 81, 94][self.rng.below(4) as usize];
            self.haunts.push(changed(pause + wait, sooner));
        }
        for i in (0..self.haunts.len()).rev() {
            self.haunts[i] -= 1;
            if self.haunts[i] > 0 {
                continue;
            }
            self.haunts.remove(i);
            let walks = self.rng.below(2) == 0;
            let side = if walks {
                comes
            } else {
                RISES[self.rng.below(4) as usize]
            };
            let terrain = Terrain {
                level: &self.level,
                blocks: &[],
            };
            let from = x + side;
            let ground = terrain.surface(from, y, 80, 100).filter(|_| from > 16);
            if let Some(ground) = ground {
                let mut reaper = Actor::new(
                    Kind::Reaper { stone: false },
                    from,
                    ground + stage::REAPER_STANDS,
                );
                reaper.stage = u8::from(walks);
                born.push(reaper);
            }
        }
        self.actors.extend(born.into_iter().map(|a| (a, None)));
    }

    /// The same for the second stage.
    fn spawn_second(&mut self) {
        let (x, y) = self.player.body.px();
        let cy = self.camera.1;
        let (left, right) = self.edges();
        if stage2::INSECTS.contains(&x) {
            return self.send_insect();
        }
        let count = |f: fn(&Kind) -> bool| self.actors.iter().filter(|(a, _)| f(&a.kind)).count();
        let mut born = Vec::new();
        if self.spawn_timer > 0 {
        } else if stage2::TURTLES.contains(&x) {
            self.spawn_timer = 120 + self.rng.below(60);
            if count(|k| matches!(k, Kind::Rock { .. } | Kind::Turtle)) < 3 {
                let from_left = x > 200 && self.rng.below(4) == 0;
                let from = if from_left { left - 8 } else { right };
                let terrain = Terrain {
                    level: &self.level,
                    blocks: &[],
                };
                if let Some(ground) = terrain.surface(from, y, 120, 120) {
                    let at = ground + 14;
                    born.push(match self.rng.below(3) {
                        _ if from_left => Actor::runner(from, at, true),
                        0 => Actor::new(Kind::Rock { turtle: false }, from, at),
                        1 => Actor::new(Kind::Rock { turtle: true }, from, at),
                        _ => Actor::runner(from, at, false),
                    });
                }
            }
        } else if stage2::BATS.contains(&x) {
            // Under the burning ceiling there are fewer, from both sides.
            const PAUSES: [u32; 4] = [83, 103, 203, 123];
            let town = stage2::SPILLS.contains(&x);
            self.spawn_timer = if town {
                380 + self.rng.below(66)
            } else {
                PAUSES[self.bats % PAUSES.len()]
            };
            let sooner = self.grade().half(0x4_6C4A);
            self.spawn_timer = changed(self.spawn_timer, sooner);
            self.bats += 1;
            let height = self.rng.below(5) as usize;
            let from_left = town && self.rng.below(2) == 0;
            let from = if from_left { left + 2 } else { right - 2 };
            let mut bat = Actor::bat(from, cy, height, from_left);
            bat.pot = self.pots.next(&mut self.rng);
            born.push(bat);
        }
        if self.fire_timer == 0 && stage2::SPILLS.contains(&x) {
            self.fire_timer = 70 + 35 * self.rng.below(5);
            let at = x - 144 + 48 * self.rng.below(8) as i32;
            born.push(Actor::new(Kind::Furnace { rises: false }, at, 480));
        }
        self.actors.extend(born.into_iter().map(|a| (a, None)));
    }

    /// The same for the third stage.
    fn spawn_third(&mut self) {
        const MOST_GREMLINS: usize = 5;
        let x = self.player.body.px().0;
        if stage3::INSECTS.contains(&x) {
            return self.send_insect();
        }
        if self.spawn_timer > 0 || !stage3::GREMLINS.contains(&x) {
            return;
        }
        let cy = self.camera.1;
        let (left, right) = self.edges();
        let count = |f: fn(&Kind) -> bool| self.actors.iter().filter(|(a, _)| f(&a.kind)).count();
        self.spawn_timer = 60 + self.rng.below(100);
        if count(|k| matches!(k, Kind::Gremlin { .. })) >= MOST_GREMLINS {
            return;
        }
        // They come from the same places, if the screen shows them.
        let place = self.rng.below(stage3::NESTS.len() as u32) as usize;
        let nest = stage3::NESTS[place].clamp(left + 16, right - 16);
        let height = crate::actors::HOVER_HEIGHTS[self.rng.below(2) as usize];
        let mut gremlin = Actor::gremlin_at(false, nest, cy, height);
        gremlin.pot = self.pots.next(&mut self.rng);
        self.actors.push((gremlin, None));
    }

    /// Insects cross the screen, one at a time in the easiest games: the next one waits for the
    /// other to leave.
    fn send_insect(&mut self) {
        /// What is added to the height of Arthur in the second stage.
        const HEIGHTS: [i32; 16] = [56, 0, 56, 0, -40, 0, 56, 0, 0, 0, -40, -40, -40, 56, 56, 56];
        let most = changed(1, self.grade().byte(0x3_B8C0)) as usize;
        let insect = |(a, _): &&(Actor, Option<usize>)| a.kind == Kind::Insect;
        if self.actors.iter().filter(insect).count() >= most {
            return;
        }
        self.insect_timer = self.insect_timer.saturating_sub(1);
        if self.insect_timer > 0 {
            return;
        }
        let caves = self.level_index == 1;
        let pause = match (caves, self.rng.below(16)) {
            (true, 0..6) => 48,
            (true, _) | (false, 0..8) => 66,
            _ => 126,
        };
        self.insect_timer = changed(pause, self.grade().byte(0x3_BA0C));
        // The first and the third of each four come from the right, the last one from the left.
        let turn = self.insects % 4;
        self.insects += 1;
        let from_left = turn == 3 || turn == 1 && self.rng.below(16) >= 7;
        let place = self.rng.below(16) as usize;
        let pot = if caves {
            None
        } else {
            self.pots.next(&mut self.rng)
        };
        // After the second stage the original reads the wrong place: four of these heights are
        // so far up that nobody sees the insect, and the others are all the same. The right ones
        // are there too, and are those of the second stage.
        let height = match HEIGHTS[place] {
            height if caves || self.is_fixed() => height,
            -40 => return,
            _ => 2,
        };
        let (left, right) = self.edges();
        let from = if from_left { left - 24 } else { right };
        let y = self.player.body.px().1 + height;
        let pace = match self.level_index {
            stage5::LEVEL => 2,
            _ => usize::from(turn == 3),
        };
        let mut insect = Actor::insect(pace, from, y, from_left);
        insect.pot = pot;
        self.actors.push((insect, None));
    }

    /// The same for the fourth stage: reapers in the forest, and bugs under the ice.
    fn spawn_fourth(&mut self) {
        self.haunt(stage4::REAPERS);
        if self.spawn_timer > 0 {
            return;
        }
        self.spawn_timer = stage4::BUG_PERIOD;
        let bug = |a: &Actor| matches!(a.kind, Kind::Hole | Kind::Bug);
        let bugs = || self.actors.iter().map(|(a, _)| a).filter(|a| bug(a));
        if bugs().count() >= stage4::MOST_BUGS {
            return;
        }
        let cy = self.camera.1;
        let (left, right) = self.edges();
        let holes: Vec<_> = stage4::HOLES
            .into_iter()
            .filter(|h| (left..right).contains(&h.0) && (cy..cy + 224).contains(&h.1))
            .filter(|&h| bugs().all(|b| b.kind == Kind::Bug || b.body.px() != h))
            .collect();
        if holes.is_empty() {
            return;
        }
        let (from, y) = holes[self.rng.below(holes.len() as u32) as usize];
        let mut hole = Actor::new(Kind::Hole, from, y);
        hole.right = self.player.body.px().0 > from;
        self.actors.push((hole, None));
    }

    /// The same for the fifth stage: dragons, the balls of the skulls, and imps.
    fn spawn_fifth(&mut self) {
        let (x, y) = self.player.body.px();
        if stage5::has_insects(x, y) {
            self.send_insect();
        }
        let (cx, cy) = self.camera;
        let (left, right) = self.edges();
        if stage5::is_gauntlet(x, y) && self.time.is_multiple_of(stage5::VOLLEY_PERIOD) {
            let volley = (self.time / stage5::VOLLEY_PERIOD) as usize % stage5::VOLLEYS.len();
            for &(y, right) in stage5::VOLLEYS[volley] {
                let flail = Actor::new(Kind::Flail { right }, stage5::skull(y, right), y);
                self.actors.push((flail, None));
            }
        }
        if self.spawn_timer > 0 {
            return;
        }
        let count = |f: fn(&Kind) -> bool| self.actors.iter().filter(|(a, _)| f(&a.kind)).count();
        let born = if stage5::has_imps(x, y) {
            self.spawn_timer = 20 + self.rng.below(100);
            if count(|k| matches!(k, Kind::Gremlin { .. })) >= stage5::MOST_IMPS {
                return;
            }
            let from = cx + stage5::IMPS_COME[self.rng.below(4) as usize];
            let height = crate::actors::HOVER_HEIGHTS[self.rng.below(2) as usize];
            let mut imp = Actor::gremlin_at(true, from, cy, height);
            imp.pot = self.pots.next(&mut self.rng);
            imp
        } else {
            self.spawn_timer = stage5::DRAGON_PERIOD;
            if count(|k| *k == Kind::Dragon) >= stage5::MOST_DRAGONS {
                return;
            }
            // Any hole that the screen shows, but not one where Arthur is.
            let holes: Vec<_> = stage5::HOLES
                .into_iter()
                .filter(|h| {
                    (left..right).contains(&h.0)
                        && (cy..cy + 224).contains(&h.1)
                        && ((h.0 - x).abs() > 48 || (h.1 - y).abs() > 48)
                })
                .collect();
            if holes.is_empty() {
                return;
            }
            let hole = holes[self.rng.below(holes.len() as u32) as usize];
            Actor::new(Kind::Dragon, hole.0, hole.1)
        };
        self.actors.push((born, None));
    }

    /// Wind and rain. They change nothing in the game.
    fn blow(&mut self) {
        if self.level_index != 0 {
            return;
        }
        let x = self.player.body.px().0;
        if self.acts() {
            self.gale = self.gale.step(x);
            self.player.wind = self.gale.force();
        }
        let cy = self.camera.1;
        let (left, right) = self.edges();
        // Arthur starts it and ends it, and it does not stop nor come back if he turns around.
        if !self.rained && x >= stage1::RAIN.end {
            (self.rain, self.rained) = (u32::from(self.rain > 0), true);
        } else if self.rain > 0 || !self.rained && x >= stage1::RAIN.start {
            self.rain += 1;
        }
        let falls = if self.rained {
            (1..RAIN_ENDS).contains(&self.rain)
        } else {
            self.rain > RAIN_DROPS
        };
        let pause = if self.pours() { 7 } else { 28 };
        if falls && self.wind.below(pause) == 0 {
            let look = [0, 1, 3][self.wind.below(3) as usize];
            let at = left + 60 + self.wind.below((right - left + 16) as u32) as i32;
            self.actors
                .push((Actor::new(Kind::Drop { look }, at, cy + 258), None));
        }
        if stage1::LEAVES.contains(&x) && self.wind.below(30) == 0 {
            let at = cy + 100 + self.wind.below(110) as i32;
            self.actors
                .push((Actor::new(Kind::Leaf, right + 8, at), None));
        }
    }

    /// Whether it rains hard enough to cover the screen.
    pub fn pours(&self) -> bool {
        !self.rained && self.rain > RAIN_POURS
    }

    fn step_actors(&mut self) {
        let blocks: Vec<_> = self
            .blocks
            .iter()
            .filter(|b| !b.only_arthur)
            .copied()
            .collect();
        let uncrossed: Vec<_> = blocks.iter().filter(|b| !b.crossed).copied().collect();
        let rules = self.chest_rules();
        let terrain = Terrain {
            level: &self.level,
            blocks: &blocks,
        };
        let open = Terrain {
            level: &self.level,
            blocks: &uncrossed,
        };
        let view = self.edges();
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            floor: self.floor.map(|f| f.surface()),
            camera: self.camera,
            view,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.level_index, self.player.weapon),
            pots: &mut self.pots,
            level: self.level_index,
            chests: &mut self.chests,
            rules,
            grade: Grade::new(&self.rom, self.rank),
        };
        for (a, _) in &mut self.actors {
            world.terrain = if a.crosses() { &open } else { &terrain };
            a.step(&mut world);
        }
        world.terrain = &terrain;
        if let Some(boss) = &mut self.boss {
            if let Boss::Shell(shell) = boss {
                let louse = |a: &&(Actor, Option<usize>)| a.0.kind == Kind::Louse;
                shell.lice = self.actors.iter().filter(louse).count();
            }
            boss.step(&mut world);
            if let Some(shell) = boss.shell() {
                self.score += shell.points();
                // The bridge starts under Arthur, who falls to it.
                if shell.dead() == Some(1) {
                    self.bridge = Some(self.camera.0 + stage4::BRIDGE_AT);
                }
            }
        }
        let spawned = world.spawned;
        self.actors.retain(|(a, _)| !a.remove);
        self.actors.extend(spawned.into_iter().map(|a| (a, None)));
        if let Some(lucifer) = self.boss.as_ref().and_then(Boss::lucifer) {
            if lucifer.dead() == Some(1) {
                self.score += stage6::BOSS_POINTS;
            }
        }
    }

    fn step_shots(&mut self) {
        let rules = self.chest_rules();
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let view = self.edges();
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            floor: self.floor.map(|f| f.surface()),
            camera: self.camera,
            view,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.level_index, self.player.weapon),
            pots: &mut self.pots,
            level: self.level_index,
            chests: &mut self.chests,
            rules,
            grade: Grade::new(&self.rom, self.rank),
        };
        let mut flames = Vec::new();
        for shot in &mut self.shots {
            shot.step(&terrain, view, self.camera.1, world.target, &mut flames);
            if shot.shatters() {
                world.events.push(Event::Shatter);
            }
            let Some(bounds) = shot.bounds(&self.rom).filter(|_| !shot.remove) else {
                continue;
            };
            let at = shot.body.px();
            let struck = self
                .boss
                .as_mut()
                .and_then(|b| b.struck(at, bounds, b.hurt_by(shot.power(), shot.is_cannon())));
            let mut killed = false;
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
                killed = actor.damage(&mut world, shot.power());
                if killed {
                    self.score += actor.score();
                }
                if let (true, Some(slot)) = (actor.remove, *slot) {
                    self.slots[slot] = Slot::Killed;
                }
                killed |= actor.remove;
                if killed {
                    world.events.push(Event::Kill);
                } else if world.events.last() != Some(&Event::BossHit) {
                    world.events.push(Event::Clang);
                }
            } else {
                continue;
            }
            let hit = match (struck, killed) {
                (Some(_), _) => Hit::Boss,
                (_, true) => Hit::Killed,
                _ => Hit::Survived,
            };
            shot.hit(hit);
            let spark = shot.spark();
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
        let rules = self.chest_rules();
        let terrain = Terrain {
            level: &self.level,
            blocks: &self.blocks,
        };
        let view = self.edges();
        let mut world = World {
            terrain: &terrain,
            target: self.player.body.px(),
            floor: self.floor.map(|f| f.surface()),
            camera: self.camera,
            view,
            rng: &mut self.rng,
            events: &mut self.events,
            spawned: Vec::new(),
            armor: self.player.armor,
            drops: drops(&self.rom, self.level_index, self.player.weapon),
            pots: &mut self.pots,
            level: self.level_index,
            chests: &mut self.chests,
            rules,
            grade: Grade::new(&self.rom, self.rank),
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
                let power = boss.hurt_by(spell.power(), false);
                let struck = hits
                    .iter()
                    .filter_map(|(at, b)| boss.struck(*at, *b, power))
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
        let (mut picked, mut sum) = (None, None);
        for (a, _) in &mut self.actors {
            if let Kind::Item(item) = a.kind {
                let reach = crate::physics::bounds(0, 0, 12, 22);
                if overlap(a.body.px(), reach, at, hurt) && a.time > 20 {
                    a.remove = true;
                    picked = Some(item);
                    if matches!(item, Item::Prize(_)) {
                        let (x, y) = a.body.px();
                        sum = Some(a.sum_of_prize(x, y));
                    }
                }
            }
        }
        self.actors.extend(sum.map(|s| (s, None)));
        // Measured: larger than the box that the key has in the ROM.
        let reach = crate::physics::bounds(0, 0, 22, 12);
        let key = self
            .actors
            .iter_mut()
            .find(|(a, _)| a.offers_key() && overlap(a.body.px(), reach, at, hurt));
        if let Some((key, _)) = key {
            key.remove = true;
            self.score += stage::KEY_BONUS;
            if self.player.armor == Armor::None {
                self.player.wear(&self.rom, Armor::Steel);
            }
            self.events.push(Event::Pickup);
            if self.is_sent_back() {
                self.events.push(Event::Advice);
            }
            self.enter(Phase::Clear);
            return;
        }
        match picked {
            Some(Item::Weapon(w)) => self.player.weapon = w,
            Some(Item::Armor(armor)) => self.player.wear(&self.rom, armor),
            Some(Item::Prize(prize)) => {
                self.score += prize.points();
                self.lives += u32::from(prize == Prize::Life);
            }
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
        let crushed = attacker.as_ref().is_some_and(|(a, _)| a.crushes());
        if let Some((attacker, _)) = attacker {
            attacker.connected();
        }
        if crushed {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        } else if touched {
            self.hurt_player();
        }
    }

    /// Takes the armor of Arthur, or his life.
    fn hurt_player(&mut self) {
        let at = self.player.body.px();
        let armored = self.player.armor != Armor::None;
        self.player.hit(&self.rom);
        if armored {
            for (i, vx) in [-0x100, 0x100, -0xC0, 0xC0, -0x60, 0x60]
                .into_iter()
                .enumerate()
            {
                let mut piece = Actor::new(Kind::ArmorPiece, at.0, at.1 - 10 + i as i32 / 2 * 10);
                piece.frame = i as u16;
                (piece.body.vx, piece.body.vy) = (vx, 0x2CD);
                self.actors.push((piece, None));
            }
        }
        self.events
            .push(if armored { Event::Hurt } else { Event::Die });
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
        if self.phase == Phase::Demo {
            if self.player.alive() {
                self.clock = self.clock.saturating_sub(1);
                self.rank.step();
            }
            return;
        }
        if self.player.gone() {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.events.push(Event::GameOver);
                self.enter(Phase::GameOver);
            } else {
                self.rank.lose_life(self.rounds);
                self.reset_stage();
                if self.is_exploration() {
                    self.events.push(Event::Appear);
                    self.enter(Phase::Ready);
                } else {
                    self.events.push(Event::Blackout);
                    self.enter(Phase::Map);
                }
            }
            return;
        }
        if self.is_exploration() || !self.player.alive() {
            return;
        }
        if let Some(dead) = self.last_boss_dead() {
            // The game ends when all is dark.
            if dead >= boss::lucifer::DIES {
                self.events.push(Event::Ending);
                self.finished = true;
                self.enter(Phase::Ending);
            }
            return;
        }
        self.clock = self.clock.saturating_sub(1);
        self.rank.step();
        let Some(stage) = self.stage() else {
            return;
        };
        let (x, y) = self.player.body.px();
        // The fifth stage goes up more than to the right.
        let reached = stage.checkpoints.iter().rposition(|c| {
            c.0 <= x && (self.level_index != stage5::LEVEL || c.1 <= y + ARTHUR_STANDS)
        });
        if self.checkpoint < 1 && reached == Some(1) {
            self.clock = self.clock.max(stage.time_limits[1] * FRAMES_PER_SECOND);
        }
        if let Some(reached) = reached {
            self.checkpoint = self.checkpoint.max(reached);
        }
        if self.clock == 0 {
            self.player.die(&self.rom);
            self.events.push(Event::Die);
        }
        // The stage goes on until Arthur takes the key.
        let defeated = self.boss.as_ref().filter(|b| b.defeated());
        if let Some(boss) = defeated.filter(|_| !self.key_falls) {
            let from = stage.ending.key_from.unwrap_or(boss.position());
            self.actors.push((Actor::key(from, &stage.ending), None));
            self.key_falls = true;
            self.events.push(Event::Clear);
        }
    }

    /// Everything to draw in front of the level, back to front.
    pub fn sprites(&self) -> Vec<Sprite> {
        let mut out = Vec::new();
        if matches!(self.phase, Phase::Title | Phase::Story) {
            return out;
        }
        if self.phase == Phase::Parade && self.scene == parade::PRINCESS {
            return vec![parade::princess(&self.rom, self.time)];
        }
        if let Some(from) = self.bridge {
            boss::bridge(from, &mut out);
        }
        if let Some(boss) = &self.boss {
            if boss.position().0 < self.view().1 + 160 {
                boss.sprites(&mut out);
            }
        }
        let scenery = |k: Kind| {
            matches!(
                k,
                Kind::Grave { .. }
                    | Kind::Plank
                    | Kind::Blade { .. }
                    | Kind::Chest
                    | Kind::Pillar
                    | Kind::Decor { .. }
                    | Kind::Trap { .. }
                    | Kind::Column { .. }
                    | Kind::Slab
                    | Kind::Face
                    | Kind::Headstone
                    | Kind::Orb { .. }
                    | Kind::Hole
            )
        };
        let fixed = self.is_fixed();
        let behind = |a: &Actor| fixed && a.passes_behind();
        for (a, _) in self.actors.iter().filter(|(a, _)| behind(a)) {
            a.extra_sprites(&mut out, fixed);
            out.extend(a.sprite());
        }
        out.extend(
            self.actors
                .iter()
                .filter(|(a, _)| scenery(a.kind))
                .filter_map(|(a, _)| a.sprite()),
        );
        for (a, _) in self.actors.iter().filter(|(a, _)| !behind(a)) {
            a.extra_sprites(&mut out, fixed);
        }
        if let Some(floor) = &self.floor {
            let (left, right) = self.view();
            let tiles = floor.tiles(left, right - left);
            out.extend(tiles.map(|(x, y, frame)| Sprite {
                x,
                y,
                flip: false,
                image: Image::Table(crate::actors::table::FLOOR, frame),
            }));
        }
        out.extend(
            self.actors
                .iter()
                .filter(|(a, _)| !scenery(a.kind) && !behind(a))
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

    /// How hard the game is, from 0 to 120.
    pub fn rank(&self) -> u32 {
        self.rank.value()
    }

    fn grade(&self) -> Grade<'_> {
        Grade::new(&self.rom, self.rank)
    }

    /// Lets time pass only for the difficulty, for tests and debugging.
    #[doc(hidden)]
    pub fn harden(&mut self, frames: u32) {
        for _ in 0..frames {
            self.rank.step();
        }
    }

    /// Changes how many times the stages were completed, for tests.
    #[doc(hidden)]
    pub fn set_rounds(&mut self, rounds: u32) {
        self.rounds = rounds;
    }

    /// Goes to one of the games that play themselves, for tests.
    pub fn show_demo_game(&mut self, which: usize) {
        self.demo = which;
        self.begin_demo();
    }

    /// Goes to a scene of the parade, for tests.
    #[doc(hidden)]
    pub fn show_scene(&mut self, scene: u32) {
        self.begin_scene(scene);
        self.enter(Phase::Parade);
    }

    /// Scene of the parade, which is only valid during it.
    pub fn scene(&self) -> u32 {
        self.scene
    }

    /// Gives points, for tests.
    #[doc(hidden)]
    pub fn award(&mut self, points: u32) {
        self.score += points;
    }

    /// Changes the armor, for tests and debugging.
    #[doc(hidden)]
    pub fn dress(&mut self, armor: Armor) {
        self.player.wear(&self.rom, armor);
    }

    /// Holds Arthur in a place without changing anything else, for tests.
    #[doc(hidden)]
    pub fn hang(&mut self, x: i32, y: i32) {
        self.player = Player::new(x, y, self.player.armor, self.player.weapon);
    }

    /// Moves Arthur, for tests and debugging.
    #[doc(hidden)]
    pub fn teleport(&mut self, x: i32, y: i32) {
        self.actors.clear();
        self.slots.fill(Slot::Armed);
        self.carry_to(x, y);
    }

    /// The same, but all else goes on as it was.
    #[doc(hidden)]
    pub fn carry_to(&mut self, x: i32, y: i32) {
        self.player = Player::new(x, y, self.player.armor, self.player.weapon);
        self.floor = self.floor.map(|_| Floor::under(x, y));
        self.center_camera();
    }
}
