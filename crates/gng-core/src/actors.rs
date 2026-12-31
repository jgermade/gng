//! Enemies, hazards, items and effects. Behavior is a reimplementation: speeds, timings, health,
//! frame sequences and the conditions to attack were measured from the original.

use crate::{
    game::Event,
    physics::{bounds, overlap, Body, Terrain},
    player::{Armor, Weapon},
    pots::{Pots, Prize},
    px,
    rank::{changed, Grade},
    sine,
    tentacle::Tentacle,
    Image, Rng, Sprite, UNIT,
};
use gng_rom::{sprite::Bounds, Rom};

pub mod fifth;
pub mod fourth;
pub mod second;
pub mod third;

/// Composite sprite tables in the ROM.
pub mod table {
    pub const GRAVE: u32 = 0x3_6FBA;
    pub const REAPER: u32 = 0x7_0408;
    pub const VULTURE: u32 = 0x2_9922;
    pub const SPROUT: u32 = 0x3_5BBA;
    pub const RUBBLE: u32 = 0x2_34F0;
    pub const DUST: u32 = 0x2_3670;
    pub const FIRE: u32 = 0x3_0BF2;
    pub const SKULL: u32 = 0x2_7672;
    pub const BLADE: u32 = 0x1_D7D8;
    pub const PLANK: u32 = 0x2_DA1A;
    pub const BOARD: u32 = 0x3_6816;
    pub const NINJA: u32 = 0x7_07C0;
    pub const PIGMAN: u32 = 0x4_7C2E;
    pub const CHEST: u32 = 0x4_86E2;
    pub const ITEMS: u32 = 0x4_A8BA;
    pub const MOUND: u32 = 0x3_A4D4;
    pub const DROP: u32 = 0x4_FBFE;
    pub const LEAF: u32 = 0x2_DD62;
    pub const STEEL_ARMOR: u32 = 0x4_8A62;
    pub const GOLD_ARMOR: u32 = 0x4_8A66;
    pub const MAGICIAN: u32 = 0x4_8FB6;
    pub const SPELL_SMOKE: u32 = 0x4_9954;
    pub const STAR: u32 = 0x4_9C40;
    pub const SPARK: u32 = 0x7_19A0;
    pub const FIREBALL: u32 = 0x2_1D18;
    pub const ARMOR_PIECES: u32 = 0xC84E;
    pub const PILLAR: u32 = 0x3_F312;
    pub const SMOKE: u32 = 0x3_5038;
    pub const ROPE: u32 = 0x3_5128;
    pub const TRAP: u32 = 0x3_5ACE;
    pub const TURTLE: u32 = 0x7_098E;
    pub const ANTLION: u32 = 0x3_B176;
    pub const INSECT: u32 = 0x3_BE3C;
    pub const ARM: u32 = 0x4_5412;
    pub const LOW_ARM: u32 = 0x4_5422;
    pub const FLAME: u32 = 0x4_5D50;
    pub const DEVIL: u32 = 0x3_81A8;
    pub const THROWN_SKULL: u32 = 0x3_85FE;
    pub const STAR_MAN: u32 = 0x3_8460;
    pub const GLINT: u32 = 0x3_82CC;
    pub const COLUMN: u32 = 0x3_B7AE;
    pub const BAT: u32 = 0x4_70CE;
    pub const PLANT: u32 = 0x3_D9FA;
    pub const FURNACE: u32 = 0x4_65AA;
    pub const JET_HEAD: u32 = 0x4_690E;
    pub const JET: u32 = 0x4_691A;
    pub const JET_SPLASH: u32 = 0x4_6932;
    pub const EMBER: u32 = 0x3_4A46;
    pub const SPIT: u32 = 0x3_487A;
    pub const KEY: u32 = 0x4_B066;
    pub const FLOOR: u32 = 0x2_F0BA;
    pub const KNIGHT: u32 = 0x3_E982;
    pub const GREMLIN: u32 = 0x2_E83E;
    pub const STONE: u32 = 0x3_41DA;
    pub const CLAM: u32 = 0x2_ECB0;
    pub const STUMP: u32 = 0x3_562A;
    pub const SLAB: u32 = 0x3_D42C;
    pub const JAWS: u32 = 0x3_C96A;
    pub const BONE: u32 = 0x3_C410;
    pub const BLUE_FLAME: u32 = 0x2_F2FE;
    pub const TONGUE_SLIDE: u32 = 0x2_740A;
    pub const TONGUE_WORM: u32 = 0x2_97DA;
    pub const TONGUE_SHORT: u32 = 0x2_7E70;
    pub const TONGUE_STILL: u32 = 0x3_D36E;
    pub const TONGUE_LONG: u32 = 0x2_864E;
    pub const TONGUE_LAST: u32 = 0x2_8E48;
    pub const FLOWER: u32 = 0x3_1F0A;
    pub const CATERPILLAR: u32 = 0x3_1778;
    pub const PEARL: u32 = 0x3_42D2;
    pub const MORAY: u32 = 0x3_E336;
    pub const HAND: u32 = 0x4_06AC;
    pub const HOLE: u32 = 0x3_2488;
    pub const BUG: u32 = 0x3_2DF8;
    pub const ORB: u32 = 0x4_2D1E;
    pub const LOUSE: u32 = 0x4_12F4;
    pub const BRIDGE: u32 = 0x4_3868;
    pub const DRAGON: u32 = 0x3_044A;
    pub const FLAIL: u32 = 0x3_6468;
    pub const DEMON: u32 = 0x4_1BBE;
    pub const BREATH: u32 = 0x4_23EA;
    pub const TITAN: u32 = 0x2_44D8;
    pub const TITAN_ARM: u32 = 0x2_54A6;
    pub const FLARE: u32 = 0x2_4D24;
    pub const FOG: u32 = 0x3_3A5A;
    pub const BOSS_BURST: u32 = FOG;
    pub const RAY: u32 = 0x3_4502;
    pub const MAGGOT: u32 = 0x4_D8C2;
    pub const IMP: u32 = 0x2_E876;
}

/// Terrain box of walking creatures.
const WALKER: Bounds = bounds(0, 0, 6, 15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Weapon(Weapon),
    Armor(Armor),
    /// What was in a pot, if it is not a weapon.
    Prize(Prize),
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
    Grave {
        look: u8,
    },
    Reaper {
        /// Breaks through the stone of high places instead of rising from the grass.
        stone: bool,
    },
    /// A reaper that waits this many frames before it comes out: of the stone of high places, or
    /// from behind a tree, where it peeks out first.
    Lurker {
        stone: bool,
        wait: u32,
    },
    /// Invisible. Stones like this one let another reaper out from time to time.
    Tomb {
        wait: u32,
    },
    /// Invisible. When Arthur goes over it, a chest rises this far from it.
    Bait {
        shift: (i32, i32),
        /// Arthur must be nearer to its height.
        low: bool,
    },
    /// Falls off the first guardian when it wakes up: stones, or dust.
    Crumb {
        dust: bool,
    },
    /// Carried by some enemies.
    Pot,
    /// What a prize gave, written where it was.
    Sum,
    /// Comes out of a chest to turn Arthur into a duck.
    Magician,
    /// A ring of stars.
    Spell,
    Vulture,
    Fire,
    /// A plant that comes out of the ground when Arthur is near.
    Sprout,
    Skull,
    Blade {
        large: bool,
    },
    Plank,
    /// Between the door and the floor of the last boss. It holds Arthur for a while.
    Board {
        wait: u32,
    },
    Ninja(Flight),
    Tentacle(Tentacle),
    /// Rain and leaves carried by the wind: only decoration.
    Drop {
        look: u16,
    },
    Leaf,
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
    // From here on, those of the second stage (see `second`).
    Pillar,
    Decor {
        look: second::Look,
        frame: u16,
    },
    /// A plank of a bridge that opens under Arthur. `look` is its closed frame.
    Trap {
        look: u16,
    },
    Rock {
        /// It becomes a turtle when it lands.
        turtle: bool,
    },
    Turtle,
    Antlion,
    Insect,
    Windmill,
    /// Fire that the arms of the windmill throw.
    Flame,
    Devil {
        /// Throws skulls from the top of a tower until Arthur gets there.
        perched: bool,
    },
    ThrownSkull,
    /// Three at a time, thrown by a devil in the air.
    StarMan,
    Glint,
    /// Ground that goes up or down.
    Column {
        look: u16,
    },
    Bat,
    Plant,
    Eye,
    /// A ball of fire that shoots a jet, up from the lava or down from the burning ceiling.
    Furnace {
        rises: bool,
    },
    Jet {
        rises: bool,
        head: bool,
    },
    /// Falls after the boss.
    Ember,
    /// Fire that the boss breathes.
    Spit,
    /// Opens the door that the boss guarded.
    Key,
    // From here on, those of the third stage (see `third`).
    /// Hangs from a wall or a ceiling until the floor reaches it.
    Knight {
        post: u8,
    },
    KnightSword,
    Gremlin {
        /// Those of the fifth stage are gray and carry stones.
        gray: bool,
    },
    Stone,
    /// A flying shell. Those far into the cave are faster.
    Clam {
        far: bool,
    },
    /// Closes the way in the cave.
    Stump,
    /// The drawing of a floating stone, which is solid by itself.
    Slab,
    /// The mouth of a statue.
    Jaws {
        look: u8,
    },
    Tongue {
        lick: third::Lick,
    },
    BlueFlame,
    /// Where bones come from.
    Bones {
        left: bool,
    },
    Bone {
        left: bool,
    },
    // From here on, those of the fourth stage (see `fourth`).
    /// It goes down under Arthur, to a mouth that is `depth` pixels lower.
    Flower {
        depth: i16,
    },
    /// A stone face, and another stone that does nothing.
    Face,
    Headstone,
    Ball {
        thrower: fourth::Thrower,
    },
    /// Comes out of a bud and turns to Arthur.
    Caterpillar,
    /// Lives in the walls of the shaft.
    Moray {
        slides: bool,
        right: bool,
    },
    /// A golden hand. Some are flat until Arthur comes.
    Hand {
        throws: bool,
        right: bool,
    },
    /// A hole in the ice, and what comes out of it.
    Hole,
    Bug,
    /// Only decoration.
    Orb {
        look: u16,
    },
    /// Born in the hearts of the boss.
    Louse,
    // From here on, those of the fifth stage (see `fifth`).
    /// Made of bones. It comes out of a hole.
    Dragon,
    /// A ball with a chain that a skull throws, from the right or from the left.
    Flail {
        right: bool,
    },
    /// Breathes fire in front of a door, and does not let Arthur in.
    Demon,
    /// A head at the end of an arm that comes out of a wall. The slow ones stop for longer.
    Titan {
        right: bool,
        slow: bool,
    },
    /// Its fire: steep, gentle or level.
    Flare {
        class: u8,
    },
    /// An eye in a cloud.
    Fog,
    /// What the boss lays.
    Maggot,
    /// Leaves the last boss when he dies. It does nothing.
    Soul,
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
    /// Whether a reaper carries a pot.
    /// What is in the pot that it carries, or in the pot itself.
    pub pot: Option<Prize>,
    /// Last segment of a tentacle that was hit.
    part: usize,
    /// When a fog begins to throw rays, and 0 if it does not.
    rays: u32,
    /// Last places or directions, latest first, of what follows its own head.
    trail: Vec<(i32, i32)>,
    /// The clouds of a fog, in 256ths of a pixel.
    clouds: Vec<(i32, i32)>,
    /// Frames left before magic can hit it again.
    pub guard: u32,
    pub remove: bool,
}

/// What an actor sees of the game while thinking.
pub struct World<'a> {
    pub terrain: &'a Terrain<'a>,
    /// Arthur's position.
    pub target: (i32, i32),
    /// Surface of the floor that rises, in the third stage.
    pub floor: Option<i32>,
    /// Bottom left corner of the screen of the original.
    pub camera: (i32, i32),
    /// Left and right edges of what is seen, which may be more.
    pub view: (i32, i32),
    pub rng: &'a mut Rng,
    pub events: &'a mut Vec<Event>,
    pub spawned: Vec<Actor>,
    pub armor: Armor,
    /// Weapons that can be found now, all with the same chance.
    pub drops: [Weapon; 16],
    /// Chests seen since the beginning of this half of the stage.
    pub chests: &'a mut u32,
    pub rules: ChestRules,
    pub pots: &'a mut Pots,
    /// The current level.
    pub level: usize,
    /// How hard the enemies are.
    pub grade: Grade<'a>,
}

impl World<'_> {
    fn draw_weapon(&mut self) -> Item {
        let place = self.rng.below(16) as usize;
        Item::Weapon(self.pots.draw(&self.drops, place))
    }
}

/// What changes the content of the chests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestRules {
    /// Arthur has passed the first checkpoint.
    pub halfway: bool,
    /// The gold armor finds the cannon.
    pub cannon: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Magician,
    Armor(Armor),
    Weapon,
    Cannon,
}

/// Content of the `n`th chest of a half of the stage for what Arthur wears.
fn chest_content(n: u32, armor: Armor, rules: ChestRules) -> Content {
    match (n % 8, armor) {
        (1..=3 | 5..=7, Armor::Gold) if rules.cannon => Content::Cannon,
        (6, _) if rules.halfway => Content::Weapon,
        (0 | 4 | 6, _) | (1 | 5, Armor::None) => Content::Magician,
        (2, _) | (_, Armor::Gold) => Content::Weapon,
        (_, Armor::Steel) => Content::Armor(Armor::Gold),
        (_, Armor::None) => Content::Armor(Armor::Steel),
    }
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
/// Behind a tree: it peeks out, once or twice, and comes out.
const REAPER_PEEK: [(u16, u32); 8] = [
    (29, 9),
    (28, 9),
    (33, 9),
    (30, 13),
    (32, 13),
    (30, 13),
    (32, 14),
    (22, 10),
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

/// Heights of the screen where gremlins hover.
pub const HOVER_HEIGHTS: [i32; 2] = [201, 229];

impl Actor {
    pub fn new(kind: Kind, x: i32, y: i32) -> Self {
        let health = match kind {
            Kind::Ninja(_) | Kind::Reaper { .. } | Kind::Lurker { .. } | Kind::Magician => 1,
            Kind::Vulture | Kind::Fire => 2,
            Kind::Chest => 3,
            Kind::Pigman => 6,
            _ => second::health(kind)
                .max(third::health(kind))
                .max(fourth::health(kind))
                .max(fifth::health(kind)),
        };
        let frame = match kind {
            Kind::Effect { first, .. } => first,
            Kind::Grave { look } => look.into(),
            _ => 0,
        };
        Self {
            kind,
            body: Body::at(x, y),
            home: (x, y),
            stage: 0,
            time: 0,
            age: 0,
            frame,
            right: false,
            health,
            pot: None,
            part: 0,
            rays: 0,
            trail: Vec::new(),
            clouds: Vec::new(),
            guard: 0,
            remove: false,
        }
    }

    pub fn moving(mut self, vx: i32, vy: i32) -> Self {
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
            Kind::Reaper { stone: false } | Kind::Lurker { .. } => 0,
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
            _ => {
                return self
                    .second_boxes()
                    .or_else(|| self.third_boxes())
                    .or_else(|| self.fourth_boxes())
                    .or_else(|| self.fifth_boxes())
            }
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
            Kind::Lurker { .. } => true,
            Kind::Fire | Kind::Chest | Kind::Key => true,
            Kind::Pigman => self.stage == pig::HIT,
            Kind::Fireball { .. } => return Some(bounds(0, 0, 6, 6)),
            Kind::Pillar => true,
            _ => false,
        };
        (!harmless)
            .then_some(self.boxes())?
            .map(|i| self.turned(rom.contact_boxes(i).arthur))
    }

    /// Box that Arthur's weapons can hit, if any.
    pub fn target(&self, rom: &Rom) -> Option<Bounds> {
        let untouchable = match self.kind {
            Kind::Grave { .. } => return Some(bounds(-2, -7, 22, 11)),
            Kind::Headstone => return Some(bounds(0, 8, 14, 24)),
            Kind::Ball { .. } => true,
            Kind::Pillar => return Some(bounds(0, 8, 14, 24)),
            // It has no box in the ROM, but weapons bounce on it.
            Kind::Rock { .. } => return Some(bounds(0, 0, 12, 12)),
            Kind::Flame
            | Kind::Jet { .. }
            | Kind::Furnace { .. }
            | Kind::Eye
            | Kind::Spit
            | Kind::ThrownSkull
            | Kind::Key
            | Kind::Glint => true,
            // Only when it opens its cape.
            Kind::Magician => return (self.stage == 1).then_some(bounds(0, 0, 10, 18)),
            Kind::Reaper { stone } => match self.stage {
                0 => at_time(rise(stone), self.time)
                    .is_some_and(|i| i < REAPER_OUT - usize::from(stone)),
                3 => at_time(&REAPER_SINK, self.time).is_some_and(|i| i >= REAPER_IN),
                _ => false,
            },
            // Once its body can be seen.
            Kind::Lurker { wait, .. } => self.time < wait + 27,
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

    /// Projectiles vanish against the mirror.
    pub fn flies(&self) -> bool {
        matches!(
            self.kind,
            Kind::Skull
                | Kind::Vomit
                | Kind::Spell
                | Kind::Fireball { .. }
                | Kind::ThrownSkull
                | Kind::Stone
                | Kind::StarMan
                | Kind::Glint
                | Kind::Eye
                | Kind::Ember
                | Kind::Spit
                | Kind::Ball { .. }
                | Kind::Flare { .. }
                | Kind::Maggot
        )
    }

    /// Whether it hurts Arthur, whose box is `hurt`.
    pub fn touches(&self, rom: &Rom, at: (i32, i32), hurt: Bounds) -> bool {
        if let Kind::Tentacle(t) = &self.kind {
            return t
                .placed(self.time, self.body.px())
                .any(|s| overlap((s.x, s.y), Tentacle::harm(rom, &s), at, hurt));
        }
        if self.has_pieces() {
            return self.pieces_touch(rom, at, hurt);
        }
        self.harm(rom)
            .is_some_and(|h| overlap(self.body.px(), h, at, hurt))
    }

    /// Whether a weapon reaches it. Remembers which part, for `damage`.
    pub fn struck(&mut self, rom: &Rom, at: (i32, i32), weapon: Bounds) -> bool {
        if let Kind::Tentacle(t) = &self.kind {
            let part = t
                .placed(self.time, self.body.px())
                .find(|s| overlap((s.x, s.y), Tentacle::target(rom, s), at, weapon));
            self.part = part.map_or(0, |s| s.index);
            return part.is_some();
        }
        if self.has_pieces() {
            return self.pieces_struck(rom, at, weapon);
        }
        self.target(rom)
            .is_some_and(|t| overlap(self.body.px(), t, at, weapon))
    }

    /// Called when it has just hurt Arthur.
    pub fn connected(&mut self) {
        if matches!(self.kind, Kind::Reaper { .. }) {
            self.enter(2);
        }
    }

    /// Whether touching it kills, with any armor.
    pub fn crushes(&self) -> bool {
        matches!(self.kind, Kind::Hand { .. })
    }

    pub fn score(&self) -> u32 {
        match self.kind {
            Kind::Reaper { .. } | Kind::Lurker { .. } | Kind::Fire => 100,
            Kind::Ninja(_) | Kind::Vulture | Kind::Magician | Kind::Tentacle(_) => 200,
            Kind::Pigman => 500,
            _ => second::score(self.kind)
                .max(third::score(self.kind))
                .max(fourth::score(self.kind))
                .max(fifth::score(self.kind)),
        }
    }

    /// Reacts to a weapon. Returns true if this kills it.
    pub fn damage(&mut self, w: &mut World, power: u8) -> bool {
        if let Kind::Tentacle(t) = &mut self.kind {
            let before: Vec<_> = t.placed(self.time, self.body.px()).collect();
            let Some(lost) = t.damage(self.part, power) else {
                return false;
            };
            self.remove = t.dead();
            for segment in before.iter().filter(|s| s.index >= lost).step_by(2) {
                let burst = Kind::Effect {
                    table: table::SPARK,
                    first: 2,
                    last: 4,
                    ticks: 4,
                };
                w.spawned.push(Actor::new(burst, segment.x, segment.y));
            }
            return true;
        }
        let spinning = matches!(self.kind, Kind::Ninja(_)) && !self.open();
        let armored = self.has_pieces() && !self.head_is_hit();
        if self.health == 0 || spinning || armored {
            return false;
        }
        self.health = self.health.saturating_sub(power);
        if self.health > 0 {
            if self.kind == Kind::Pigman {
                self.enter(pig::HIT);
            }
            self.second_hit(w);
            self.third_hit(w);
            self.fourth_hit(w);
            self.fifth_hit(w);
            return false;
        }
        self.remove = true;
        let (x, y) = self.body.px();
        let right = self.right;
        let effect = |table, first, last, ticks| {
            let mut effect = Actor::new(
                Kind::Effect {
                    table,
                    first,
                    last,
                    ticks,
                },
                x,
                y,
            );
            effect.right = right;
            effect
        };
        match self.kind {
            Kind::Reaper { .. } | Kind::Lurker { .. } => {
                w.spawned.push(effect(table::REAPER, 37, 42, 4));
                if let Some((x, y)) = self.pot_position() {
                    let away = if self.right { 256 } else { -256 };
                    w.spawned
                        .push(self.with_same_pot(Kind::Pot, x, y).moving(away, 1024));
                }
            }
            Kind::Magician => w.spawned.push(effect(table::MAGICIAN, 15, 15, 24)),
            Kind::Vulture => w.spawned.push(effect(table::VULTURE, 26, 31, 4)),
            Kind::Ninja(_) => w.spawned.push(effect(table::NINJA, 17, 22, 4)),
            Kind::Fire => w.spawned.push(effect(table::FIRE, 15, 20, 5)),
            Kind::Pigman => w.spawned.push(effect(table::PIGMAN, 12, 22, 4)),
            Kind::Chest => {
                w.spawned.push(effect(table::CHEST, 7, 11, 4));
                let content = chest_content(self.age, w.armor, w.rules);
                let found = match content {
                    Content::Magician => Actor::new(Kind::Magician, x, y + 2),
                    Content::Armor(a) => {
                        Actor::new(Kind::Item(Item::Armor(a)), x, y + 12).moving(0, 0x480)
                    }
                    Content::Cannon => {
                        w.events.push(Event::Pickup);
                        Actor::new(Kind::Item(Item::Weapon(Weapon::Cannon)), x, y + 16)
                            .moving(0, 0x320)
                    }
                    Content::Weapon => {
                        w.events.push(Event::Pickup);
                        Actor::new(Kind::Item(w.draw_weapon()), x, y + 16).moving(0, 0x320)
                    }
                };
                w.spawned.push(found);
                return false;
            }
            _ => {
                let death = second::death(self.kind)
                    .or_else(|| third::death(self.kind))
                    .or_else(|| fourth::death(self.kind))
                    .or_else(|| fifth::death(self.kind));
                self.burn_pieces(w);
                if let Some((table, first, last, ticks)) = death {
                    w.spawned.push(effect(table, first, last, ticks));
                }
                if let Some((x, y)) = self.pot_position() {
                    w.spawned.push(self.with_same_pot(Kind::Pot, x, y));
                }
            }
        }
        true
    }

    pub fn step(&mut self, w: &mut World) {
        self.time += 1;
        let (x, y) = self.body.px();
        let (dx, dy) = (w.target.0 - x, w.target.1 - y);
        match self.kind {
            Kind::Grave { .. } => {}
            Kind::Reaper { stone } => self.reaper(w, stone, dx),
            Kind::Lurker { stone, wait } => self.lurk(w, stone, wait),
            Kind::Tomb { .. } => {}
            Kind::Bait { shift, low } => self.bait(w, shift, low),
            Kind::Crumb { dust } => self.crumble(dust),
            Kind::Vulture => self.vulture(w, dx),
            Kind::Fire => self.fire(w, dx),
            Kind::Sprout => self.sprout(w, dx),
            Kind::Skull => {
                // Gravity 25/256 px per frame squared, slowing down sideways.
                self.body.vy -= 25;
                self.body.vx -= self.body.vx.signum() * 4;
                self.body.advance();
                self.cycle(0, 4, 7);
            }
            Kind::Blade { large } => self.blade(large),
            Kind::Plank => self.plank(w),
            Kind::Board { wait } => self.board(wait),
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
            Kind::Tentacle(t) => self.remove |= t.gone(self.time),
            Kind::Drop { look } => self.rain(w, look),
            Kind::Leaf => {
                // Frames and velocity of each part of its path.
                const PATH: [(u16, u32); 7] =
                    [(0, 17), (0, 6), (0, 12), (0, 8), (1, 12), (2, 10), (1, 8)];
                const SPEED: [(i32, i32); 7] = [
                    (-720, -720),
                    (-900, -500),
                    (-930, -390),
                    (-980, -150),
                    (0, 790),
                    (930, -200),
                    (-250, -790),
                ];
                let step = at_time(&PATH, self.time % 73).unwrap_or(0);
                self.frame = PATH[step].0;
                (self.body.vx, self.body.vy) = SPEED[step];
                self.body.advance();
            }
            Kind::Pot => self.pot(w),
            Kind::Sum => {
                let look = self.pot.map_or(0, Prize::sum);
                self.frame = look + (self.time / 5 % 2) as u16;
                self.remove |= self.time > 120;
            }
            Kind::Magician => self.magician(w),
            Kind::Spell => {
                self.body.advance();
                self.remove |= self.time > 60;
            }
            Kind::Chest => {
                self.frame = (self.time / 6).min(5) as u16 + u16::from(self.health == 1);
            }
            Kind::Item(item) => {
                // Those of a chest jump out of it. Nothing moves them once they rest.
                let gravity = if matches!(item, Item::Armor(_)) {
                    -0x80
                } else {
                    -0x50
                };
                if self.stage == 0 && w.terrain.fly(&mut self.body, bounds(0, 0, 8, 16), gravity) {
                    self.stage = 1;
                }
                let blink = (self.time / 5 % 2) as u16;
                self.frame = match item {
                    Item::Weapon(weapon) => 5 + 2 * weapon as u16 + blink,
                    Item::Prize(prize) => prize.look(w.level) + blink,
                    Item::Armor(_) => 0,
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
            _ => {
                self.second_step(w);
                self.third_step(w);
                self.fourth_step(w);
                self.fifth_step(w);
            }
        }
        // Forget things that are far away; placed ones come back with the level.
        let (x, sy) = (self.body.px().0, self.body.px().1 - w.camera.1);
        // The windmill is wider than its place.
        // A devil that flies finds Arthur by itself.
        let margin = match self.kind {
            Kind::Windmill => 100,
            // Tongues are placed at one of their ends.
            Kind::Tongue { .. } => 320,
            // Flowers are placed at their crown, and their mouth is far below.
            Kind::Flower { .. } => 500,
            // Without it the stage would have no end.
            Kind::Key => 1000,
            Kind::Bones { .. } | Kind::Bone { .. } => third::BONES_AHEAD,
            Kind::Devil { .. } if self.stage > 0 => 300,
            // The arms are long, and dragons and fogs follow Arthur.
            Kind::Titan { .. } | Kind::Demon | Kind::Dragon | Kind::Fog => 100,
            _ => 0,
        };
        let (left, right) = (w.view.0 - 96 - margin, w.view.1 + 96 + margin);
        self.remove |= !(left..right).contains(&x) || !(-48 - margin / 2..=460).contains(&sy);
    }

    /// Whether it goes through the graves.
    pub fn crosses(&self) -> bool {
        !matches!(self.kind, Kind::Vomit)
    }

    /// A reaper. One of its pictures in the ground is higher than the others.
    fn reaper(&mut self, w: &mut World, stone: bool, dx: i32) {
        const HIGH: u16 = 24;
        const HIGHER: i32 = px(8);
        let was = i32::from(self.frame == HIGH);
        self.prowl(w, stone, dx);
        self.body.y += HIGHER * (i32::from(self.frame == HIGH) - was);
    }

    fn prowl(&mut self, w: &mut World, stone: bool, dx: i32) {
        match self.stage {
            0 => {
                if self.time == 1 {
                    w.events.push(Event::ReaperRise);
                }
                if self.time == 1 {
                    self.pot = w.pots.next(w.rng);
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
                let speed = 179 - w.grade.word(0x1_C5E6, 2);
                self.body.vx = self.side() * speed;
                let before = self.body;
                self.fall_or_walk(w, WALKER);
                let expected = before.x + self.side() * speed;
                let blocked = self.body.vy == 0 && (self.body.x - expected).abs() >= px(1) / 2;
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

    fn lurk(&mut self, w: &mut World, stone: bool, wait: u32) {
        let Some(time) = self.time.checked_sub(wait) else {
            // This frame of the table is empty.
            self.frame = 35;
            return;
        };
        self.face(w.target.0);
        if stone {
            self.kind = Kind::Reaper { stone };
            self.enter(0);
            self.reaper(w, stone, 0);
            return;
        }
        if time == 1 {
            self.pot = w.pots.next(w.rng);
            // Half of them peek only once.
            self.part = w.rng.below(2) as usize;
        }
        // The second time is left out.
        const ONCE: usize = 4;
        let skipped = self.part as u32 * 26;
        let end = REAPER_PEEK[..ONCE].iter().map(|p| p.1).sum::<u32>();
        let time = if time > end { time + skipped } else { time };
        match at_time(&REAPER_PEEK, time) {
            Some(i) => self.frame = REAPER_PEEK[i].0,
            None => {
                self.kind = Kind::Reaper { stone };
                self.part = 0;
                self.enter(1);
            }
        }
    }

    fn sprout(&mut self, w: &mut World, dx: i32) {
        const NEAR: i32 = 143;
        /// Frames until the plant can be seen, over what it comes from.
        const PLANT: u32 = 45;
        const RISE: i32 = 8;
        if self.stage == 0 {
            if dx.abs() <= NEAR {
                self.enter(1);
            }
            return;
        }
        self.frame = (self.time / 15) as u16;
        if self.time >= PLANT {
            let rest = Kind::Effect {
                table: table::SPROUT,
                first: 3,
                last: 4,
                ticks: 15,
            };
            let (x, y) = self.body.px();
            w.spawned.push(Self::new(rest, x, y));
            self.kind = Kind::Fire;
            self.health = 2;
            self.body = Body::at(x, y + RISE);
            self.home = (x, y + RISE);
            self.enter(0);
        }
    }

    fn bait(&mut self, w: &mut World, shift: (i32, i32), low: bool) {
        /// Half of its width.
        const REACH: i32 = 10;
        let (x, y) = self.body.px();
        let heights = if low { -16..=32 } else { -40..=56 };
        if (w.target.0 - x).abs() <= REACH {
            // Arthur is on it: `stage` remembers it until he leaves by any side.
            self.stage = u8::from(heights.contains(&(w.target.1 - y)));
        } else if self.stage == 1 {
            self.kind = Kind::Chest;
            self.health = 3;
            self.body = Body::at(x + shift.0, y + shift.1);
            w.events.push(Event::ChestRise);
            // What it holds depends on how many came before.
            self.age = *w.chests;
            *w.chests += 1;
            self.enter(1);
        }
    }

    fn crumble(&mut self, dust: bool) {
        self.body.vy -= if dust { 34 } else { 70 };
        self.body.advance();
        if dust {
            const FRAMES: [u16; 6] = [5, 5, 1, 2, 3, 4];
            // It blinks.
            let step = (self.time - 1) / 8;
            self.frame = if (self.time - 1) % 8 < 5 {
                FRAMES[step.min(5) as usize]
            } else {
                0
            };
            self.remove |= self.time > 42;
        } else {
            self.frame = (2 + (self.time - 1) / 11).min(4) as u16;
            self.remove |= self.time > 33;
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
                let speed = 416 + w.grade.word_by_address(0x2_C8B6);
                self.body.vx = speed * self.side();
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
                let speed = 205 + w.grade.word_by_byte(0x3_0772, 0x3_0782);
                self.body.vx = self.side() * speed;
                let walked = w.terrain.walk(&mut self.body, bounds(0, 0, 8, 16));
                let away = (self.body.px().0 - self.home.0) * self.side();
                if !walked || away >= RANGE {
                    if !walked {
                        self.body = before;
                    }
                    self.right = !self.right;
                }
                if self.time >= changed(WALK, w.grade.byte(0x3_0B96)) {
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

    /// It falls into the lava by itself after a while.
    fn board(&mut self, wait: u32) {
        /// First speed and gravity.
        const FALL: (i32, i32) = (64, 29);
        const LAVA: i32 = 34;
        const SPLASH: u32 = 10;
        if self.stage == 0 {
            if let Some(time) = self.time.checked_sub(wait) {
                self.body.vy = -FALL.0 - FALL.1 * time as i32;
                self.body.advance();
                if self.body.px().1 <= LAVA {
                    self.body.y = px(LAVA);
                    self.enter(1);
                    self.frame = 1;
                }
            }
        } else {
            self.frame = 1 + (self.time / SPLASH) as u16;
            self.remove |= self.frame > 4;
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
                    _ => (332 + w.grade.word(0x4_7A82, 2), 7, 28),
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

    fn rain(&mut self, w: &World, look: u16) {
        if self.stage == 0 {
            self.frame = look;
            (self.body.vx, self.body.vy) = match look {
                0 => (-790, -1150),
                1 => (-530, -1280),
                _ => (-770, -1790),
            };
            self.body.advance();
            let (x, y) = self.body.px();
            if let Some(ground) = w.terrain.surface(x, y, 8, 0) {
                self.body.y = px(ground);
                self.enter(1);
            }
        } else {
            self.frame = 4 + (self.time / 7) as u16;
            self.remove |= self.frame > 5;
        }
    }

    fn pot(&mut self, w: &mut World) {
        if self.stage == 0 {
            self.body.vy = self.body.vy.max(0x50 - 1024);
            if w.terrain.fly(&mut self.body, bounds(0, 0, 8, 18), -0x50) {
                self.body.vx = 0;
                self.enter(1);
            }
        } else {
            self.frame = (self.time / 4) as u16;
            if self.frame > 4 {
                self.remove = true;
                let item = match self.pot {
                    Some(prize) if prize != Prize::Weapon => Item::Prize(prize),
                    _ => w.draw_weapon(),
                };
                let (x, y) = self.body.px();
                // It stays where the pot was.
                let mut item = self.with_same_pot(Kind::Item(item), x, y);
                item.stage = 1;
                w.spawned.push(item);
            }
        }
    }

    fn magician(&mut self, w: &mut World) {
        const BLANK: u16 = 14;
        self.face(w.target.0);
        let flicker = |frame, time: u32| if time.is_multiple_of(2) { frame } else { BLANK };
        match self.stage {
            0 => {
                self.frame = match self.time {
                    ..=5 => 0,
                    6..=48 => flicker(1, self.time),
                    _ => 2,
                };
                if self.time >= 53 {
                    self.enter(1);
                }
            }
            1 => {
                self.frame = 4;
                if self.time >= 8 {
                    self.enter(2);
                    let (x, y) = self.body.px();
                    let (dx, dy) = (w.target.0 - x, w.target.1 - y);
                    // Straight at Arthur, at 580/256 pixels per frame.
                    let distance = (dx * dx + dy * dy).isqrt().max(1);
                    let spell = Actor::new(Kind::Spell, x, y);
                    w.spawned
                        .push(spell.moving(dx * 580 / distance, dy * 580 / distance));
                }
            }
            _ => {
                self.frame = flicker(3, self.time);
                self.remove |= self.time >= 110;
            }
        }
    }

    /// Where an enemy carries its pot.
    fn pot_position(&self) -> Option<(i32, i32)> {
        self.pot?;
        let (x, y) = self.body.px();
        match self.kind {
            // Behind it, once it is out of the ground.
            Kind::Reaper { .. } | Kind::Lurker { .. } => {
                let out = self.stage != 0 || self.time > 52;
                out.then_some((x - 6 * self.side(), y + 10))
            }
            Kind::Bat => Some((x, y - 12)),
            Kind::Gremlin { .. } => Some((x, y + 24)),
            Kind::Insect => Some((x + 12 * self.side(), y - 16)),
            _ => None,
        }
    }

    /// How far down the pot of a reaper that goes back into the ground should be, or nothing if it
    /// should not be seen. In the original it stays in the air until the end.
    fn sunk_pot(&self) -> Option<i32> {
        if !matches!(self.kind, Kind::Reaper { .. }) || self.stage != 3 {
            return Some(0);
        }
        match at_time(&REAPER_SINK, self.time) {
            Some(0..REAPER_IN) => Some(0),
            // Down to the ground, and then it fades out with the hood.
            Some(REAPER_IN) => Some(5),
            Some(4) => self.time.is_multiple_of(2).then_some(5),
            _ => None,
        }
    }

    /// Whether it should be seen behind the graves, which it goes through.
    pub(crate) fn passes_behind(&self) -> bool {
        // Those that break a tomb are in front of it.
        matches!(self.kind, Kind::Reaper { stone } if !stone || self.stage != 0)
    }

    /// What the prize of this one gave, written.
    pub(crate) fn sum_of_prize(&self, x: i32, y: i32) -> Actor {
        let mut sum = self.with_same_pot(Kind::Sum, x, y);
        sum.frame = self.pot.map_or(0, Prize::sum);
        sum
    }

    /// What follows from the pot of this one.
    pub(crate) fn with_same_pot(&self, kind: Kind, x: i32, y: i32) -> Actor {
        let mut other = Actor::new(kind, x, y);
        other.pot = self.pot;
        other
    }

    /// Pictures besides the main one.
    pub fn extra_sprites(&self, out: &mut Vec<Sprite>, fixed: bool) {
        let sunk = if fixed { self.sunk_pot() } else { Some(0) };
        if let (Some((x, y)), Some(sunk)) = (self.pot_position(), sunk) {
            let y = y - sunk;
            out.push(Sprite {
                x,
                y,
                flip: self.right,
                image: Image::Table(table::ITEMS, 0),
            });
        }
        if let Kind::Tentacle(t) = &self.kind {
            let (x, y) = self.body.px();
            out.extend(t.placed(self.time, (x, y)).map(|s| Sprite {
                x: s.x,
                y: s.y,
                flip: s.left,
                image: Image::Table(s.table, s.frame),
            }));
            out.extend(Tentacle::mound_frame(self.time).map(|frame| Sprite {
                x,
                y,
                flip: false,
                image: Image::Table(table::MOUND, frame),
            }));
        }
        self.second_extra_sprites(out);
        self.third_extra_sprites(out);
        self.fourth_extra_sprites(out);
        if self.kind == Kind::Spell {
            let (x, y) = self.body.px();
            for star in 0..6 {
                let turn = star * 120 + self.time as i32 * 25;
                let radius = 14 + self.time as i32 / 8;
                out.push(Sprite {
                    x: x + radius * sine(turn + 180) / UNIT,
                    y: y + radius * sine(turn) / UNIT,
                    flip: false,
                    image: Image::Table(table::STAR, (self.time % 7) as u16),
                });
            }
        }
    }

    pub fn sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Grave { .. } => table::GRAVE,
            Kind::Reaper { .. } | Kind::Lurker { .. } => table::REAPER,
            Kind::Crumb { dust: false } => table::RUBBLE,
            Kind::Crumb { dust: true } => table::DUST,
            Kind::Tomb { .. } | Kind::Bait { .. } => return None,
            Kind::Vulture => table::VULTURE,
            Kind::Fire => table::FIRE,
            Kind::Sprout if self.stage == 0 => return None,
            Kind::Sprout => table::SPROUT,
            Kind::Skull => table::SKULL,
            Kind::Blade { .. } => table::BLADE,
            Kind::Plank => table::PLANK,
            Kind::Board { .. } => table::BOARD,
            Kind::Ninja(_) => table::NINJA,
            Kind::Pigman | Kind::Vomit => table::PIGMAN,
            Kind::Chest => table::CHEST,
            Kind::Item(Item::Armor(Armor::Gold)) => table::GOLD_ARMOR,
            Kind::Item(Item::Armor(_)) => table::STEEL_ARMOR,
            Kind::Item(_) | Kind::Pot | Kind::Sum => table::ITEMS,
            Kind::Magician => table::MAGICIAN,
            // Drawn by `extra_sprites`.
            Kind::Spell | Kind::Tentacle(_) => return None,
            Kind::Drop { .. } => table::DROP,
            Kind::Leaf => table::LEAF,
            Kind::Fireball { .. } => table::FIREBALL,
            Kind::Effect { table, .. } => table,
            Kind::ArmorPiece => table::ARMOR_PIECES,
            _ => {
                return self
                    .second_sprite()
                    .or_else(|| self.third_sprite())
                    .or_else(|| self.fourth_sprite())
                    .or_else(|| self.fifth_sprite())
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_ROUND: ChestRules = ChestRules {
        halfway: false,
        cannon: false,
    };

    #[test]
    fn the_second_round_has_the_cannon_for_the_gold_armor() {
        let rules = ChestRules {
            halfway: true,
            cannon: true,
        };
        let row = |armor, rules| [0, 1, 2, 3, 4, 5, 6, 7].map(|n| chest_content(n, armor, rules));
        use Content::{Cannon, Magician};
        assert_eq!(
            row(Armor::Gold, rules),
            [Magician, Cannon, Cannon, Cannon, Magician, Cannon, Cannon, Cannon]
        );
        assert!(!row(Armor::Steel, rules).contains(&Cannon));
        assert_eq!(row(Armor::Steel, rules)[6], Content::Weapon);
        assert_eq!(row(Armor::Steel, FIRST_ROUND)[6], Magician);
    }

    #[test]
    fn chests_hold_what_arthur_needs() {
        let row = |armor| [0, 1, 2, 3].map(|n| chest_content(n, armor, FIRST_ROUND));
        use Content::{Magician, Weapon};
        assert_eq!(
            row(Armor::None),
            [Magician, Magician, Weapon, Content::Armor(Armor::Steel)]
        );
        let gold = Content::Armor(Armor::Gold);
        assert_eq!(row(Armor::Steel), [Magician, gold, Weapon, gold]);
        assert_eq!(row(Armor::Gold), [Magician, Weapon, Weapon, Weapon]);
    }
}
