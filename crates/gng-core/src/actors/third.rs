//! Enemies and objects of the third stage. Movements, timings and frames were measured from the
//! original.

use super::{table, Actor, Kind, World};
use crate::{game::Event, physics::Block, px, sine, Image, Sprite, UNIT};

/// How each tongue moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lick {
    /// The first one. It takes Arthur into a mouth once he has stepped on it.
    Slide,
    /// Leaves its mouth and crawls through the air until nothing is left.
    Worm,
    /// Goes out and in all the time.
    Short,
    Still,
    Long,
    /// Grows when Arthur is on it.
    Last,
}

/// Left and right ends of a tongue, distance between its parts and speed of what is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reach {
    left: (i32, i32),
    right: (i32, i32),
    /// Whether the parts are placed from the right end.
    from_right: bool,
    step: i32,
    carry: i32,
}

mod knight {
    pub const HANGS: u8 = 0;
    pub const CRAWLS: u8 = 1;
    pub const GRIPS: u8 = 2;
}

/// Knights: where they crawl to, their speed, and whether they hang upside down.
const POSTS: [(i32, i32, bool); 10] = [
    (313, 153, false),
    (111, 153, false),
    (399, 256, true),
    (193, 256, false),
    (399, 256, false),
    (207, 153, false),
    (429, 153, true),
    (212, 153, false),
    (439, 256, false),
    (1271, 256, true),
];
/// The floor reaches a knight this far below its center, and then it is this far over it.
const KNIGHT_REACH: i32 = 26;
const KNIGHT_STANDS: i32 = 12;
/// The sword goes from here to here in front of the body.
const SWORD: (i32, i32) = (32, 64);
const SWORD_SPEED: i32 = 153;

mod gremlin {
    pub const COMES: u8 = 0;
    pub const HOVERS: u8 = 1;
    pub const DIVES: u8 = 2;
}

const STONE_SPEED: i32 = -512;
/// Frames that the first tongue waits with Arthur on it, and how fast it slides.
const SLIDE_WAIT: u32 = 30;
const SLIDE_SPEED: i32 = 204;
const SLIDE: (i32, i32) = (1943, 2344);
/// Surface of a tongue or a bone over its center.
const TONGUE_TOP: i32 = 3;
const WORM_PERIOD: u32 = 432;
const SHORT_PERIOD: u32 = 216;
const LONG_PERIOD: u32 = 610;
/// Frames between bones: they come at alternate distances.
const BONE_GAPS: (u32, u32) = (138, 246);
/// How far bones go.
const BONE_TRAVEL: i32 = 700;
/// Bones are already on their way when they come into view.
pub const BONES_AHEAD: i32 = 700;

pub fn health(kind: Kind) -> u8 {
    match kind {
        Kind::Gremlin { .. } | Kind::Stone | Kind::Stump => 1,
        Kind::Clam { .. } => 2,
        Kind::Knight { .. } => 3,
        _ => 0,
    }
}

pub fn score(kind: Kind) -> u32 {
    match kind {
        Kind::Gremlin { .. } | Kind::Clam { .. } => 100,
        Kind::Knight { .. } => 500,
        _ => 0,
    }
}

/// Table, first and last frame, and ticks of the effect that something leaves when it dies.
pub fn death(kind: Kind) -> Option<(u32, u16, u16, u16)> {
    Some(match kind {
        Kind::Gremlin { .. } => (table::GREMLIN, 17, 22, 3),
        Kind::Knight { .. } => (table::KNIGHT, 25, 29, 5),
        Kind::Clam { .. } => (table::CLAM, 3, 6, 4),
        Kind::Stump => (table::STUMP, 2, 4, 4),
        Kind::Stone => (table::SPARK, 2, 4, 4),
        _ => return None,
    })
}

/// Solid part of an object, for the terrain.
pub fn block(a: &Actor) -> Option<Block> {
    let (x, y) = a.body.px();
    match a.kind {
        Kind::Bone { left } => Some(Block {
            left: x - 24,
            right: x + 24,
            bottom: y - 8,
            top: y + 7,
            platform: true,
            carry: if left { -256 } else { 256 },
            ..Block::default()
        }),
        Kind::Tongue { lick } => {
            let r = a.reach(lick)?;
            let middle = (r.left.1 + r.right.1) / 2 + TONGUE_TOP;
            Some(Block {
                left: r.left.0 - 8,
                right: r.right.0 + 8,
                bottom: r.left.1.min(r.right.1) - 24,
                top: middle,
                platform: true,
                rise: r.right.1 - r.left.1,
                carry: r.carry,
                ..Block::default()
            })
        }
        _ => None,
    }
}

/// Point of a line from the right end of a tongue to its left end.
fn along(right: (i32, i32), left: (i32, i32), x: i32) -> (i32, i32) {
    let y = left.1 + (right.1 - left.1) * (x - left.0) / (right.0 - left.0);
    (x, y)
}

impl Actor {
    /// Where a tongue is now, if it can be seen.
    fn reach(&self, lick: Lick) -> Option<Reach> {
        let time = self.time as i32;
        let still = |left, right, step| Reach {
            left,
            right,
            from_right: true,
            step,
            carry: 0,
        };
        Some(match lick {
            Lick::Slide => {
                let slid = (self.age as i32 * SLIDE_SPEED) >> 8;
                let left = SLIDE.0 + slid;
                if left >= SLIDE.1 {
                    return None;
                }
                Reach {
                    from_right: false,
                    carry: if self.age > 0 { SLIDE_SPEED } else { 0 },
                    ..still((left, 1600), (SLIDE.1, 1600), 15)
                }
            }
            Lick::Worm => {
                let time = time % WORM_PERIOD as i32;
                let length = match time {
                    ..98 => time.min(96),
                    98..175 => 64,
                    175..231 => 32,
                    231..=284 => 0,
                    _ => return None,
                };
                let at = |x| (x, 1640 + (x - 2152) / 10);
                let head = 2152 + time;
                Reach {
                    carry: 256,
                    ..still(at(head - length), at(head), 32)
                }
            }
            Lick::Short => {
                // It goes out in 70 frames, stays for a moment and goes back.
                let length = match time % SHORT_PERIOD as i32 {
                    t @ 0..90 => (t * 9 / 5).min(126),
                    t @ 90..152 => 126 - (t - 90) * 2,
                    _ => return None,
                };
                still((2680, 1704), (2680 + length, 1704 - length / 2), 16)
            }
            Lick::Still => still((2830, 1656), (3116, 1722), 32),
            Lick::Long => {
                let length = match time % LONG_PERIOD as i32 {
                    t @ 0..225 => (t * 8 / 5).min(318),
                    t @ 225..384 => 318 - (t - 225) * 2,
                    _ => return None,
                };
                let (left, right) = ((3418, 1646), (3736, 1720));
                Reach {
                    from_right: false,
                    ..still(along(right, left, right.0 - length), right, 32)
                }
            }
            Lick::Last => {
                let more = (self.age as i32).min(60);
                Reach {
                    from_right: false,
                    ..still((3621, 1608), (3696 + more, 1616 + more / 10), 30)
                }
            }
        })
    }

    pub(super) fn third_boxes(&self) -> Option<u32> {
        Some(match self.kind {
            Kind::Gremlin { .. } => 121,
            Kind::Stone => 122,
            Kind::Clam { .. } => 124,
            Kind::Stump => 127,
            Kind::BlueFlame => 128,
            Kind::KnightSword => 162,
            Kind::Knight { post } => match self.stage {
                knight::CRAWLS => 163,
                _ if POSTS[usize::from(post)].2 => 160,
                _ => 159,
            },
            _ => return None,
        })
    }

    pub(super) fn third_step(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Knight { post } => self.knight(w, POSTS[usize::from(post)]),
            // Whoever holds it puts it again in its place on every frame.
            Kind::KnightSword => self.remove = true,
            Kind::Gremlin { .. } => self.gremlin(w),
            Kind::Stone => {
                self.body.vy = STONE_SPEED;
                self.body.advance();
                self.remove |= w.terrain.solid(x, y - 6);
            }
            Kind::Clam { far } => {
                // It draws circles that drift to the right.
                let (radius, period, drift) = if far { (16, 100, 95) } else { (14, 96, 51) };
                let seed = self.home.0 / 8 + self.home.1 / 16;
                let turn = self.time as i32 * 720 / period + seed * 90;
                let angle = if seed % 2 == 0 { turn } else { -turn };
                let shift = self.time as i32 * drift;
                self.body.x = px(self.home.0) + shift + sine(angle + 180) * 256 / UNIT * radius;
                self.body.y = px(self.home.1) + sine(angle) * 256 / UNIT * radius;
                self.cycle(0, 2, 16);
            }
            Kind::BlueFlame => self.cycle(0, 3, 8),
            Kind::Bones { left } => {
                let time = self.time % BONE_GAPS.1;
                if time == 1 || time == BONE_GAPS.0 {
                    w.spawned.push(Actor::new(Kind::Bone { left }, x, y));
                }
            }
            Kind::Bone { left } => {
                self.body.vx = if left { -256 } else { 256 };
                self.body.advance();
                self.remove |= (self.body.px().0 - self.home.0).abs() >= BONE_TRAVEL;
            }
            Kind::Tongue { lick } => {
                let on_it = self.carries(lick, w.target);
                match lick {
                    Lick::Slide => {
                        // `stage` tells whether it has started.
                        if self.stage == 0 {
                            self.time = if on_it { self.time } else { 0 };
                            if self.time >= SLIDE_WAIT {
                                self.enter(1);
                            }
                        } else {
                            self.age += 1;
                        }
                    }
                    Lick::Last if on_it => self.age = (self.age + 1).min(60),
                    Lick::Last if !on_it => self.age = self.age.saturating_sub(1),
                    Lick::Short if self.time % SHORT_PERIOD == 1 => {
                        w.events.push(Event::TongueSlaps);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Whether Arthur, whose position is given, stands on the tongue.
    fn carries(&self, lick: Lick, target: (i32, i32)) -> bool {
        self.reach(lick).is_some_and(|r| {
            (r.left.0 - 12..r.right.0 + 12).contains(&target.0)
                && (r.left.1.min(r.right.1)..r.left.1.max(r.right.1) + 36).contains(&target.1)
        })
    }

    fn knight(&mut self, w: &mut World, (goal, speed, hangs): (i32, i32, bool)) {
        let (x, y) = self.body.px();
        let floor = w.floor.unwrap_or(i32::MIN);
        if self.stage != knight::GRIPS {
            self.right = goal > self.home.0;
        }
        match self.stage {
            knight::HANGS => {
                let idle = [1, 0, 1, 2][(self.time / 16 % 4) as usize];
                self.frame = if hangs { idle + 3 } else { idle };
                if floor >= y - KNIGHT_REACH {
                    self.enter(knight::CRAWLS);
                } else if !hangs {
                    let (near, far) = (px(SWORD.0), px(SWORD.1));
                    let way = (self.time as i32 * SWORD_SPEED) % (2 * (far - near));
                    let ahead = near + way.min(2 * (far - near) - way);
                    let mut sword =
                        Actor::new(Kind::KnightSword, x + self.side() * (ahead >> 8), y + 4);
                    sword.right = self.right;
                    sword.cycle_at(6, 4, 10, self.time);
                    w.spawned.push(sword);
                }
            }
            knight::CRAWLS => {
                if self.time == 1 {
                    w.events.push(Event::KnightCrawls);
                }
                self.cycle(10, 3, 10);
                self.body.x += self.side() * speed;
                self.body.y = px(floor + KNIGHT_STANDS);
                if (self.body.px().0 - goal) * self.side() >= 0 {
                    self.right = !self.right;
                    self.enter(knight::GRIPS);
                }
            }
            _ => {
                self.frame = [1, 0, 1, 2][(self.time / 16 % 4) as usize];
                // The floor covers it.
                self.remove |= floor > y + 20;
            }
        }
    }

    fn cycle_at(&mut self, first: u16, count: u16, ticks: u32, time: u32) {
        self.frame = first + (time / ticks % u32::from(count)) as u16;
    }

    /// It flies over Arthur, lets its stone fall and sometimes dives.
    fn gremlin(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        self.frame = [0, 1, 2, 1][(self.time / 5 % 4) as usize];
        match self.stage {
            gremlin::COMES => {
                self.body.vy = -384;
                // `home` is where it hovers, on the screen.
                if y - w.camera.1 <= self.home.1 {
                    self.enter(gremlin::HOVERS);
                }
            }
            gremlin::HOVERS => {
                self.age += 1;
                if self.time >= 40 {
                    self.home.0 = w.target.0 + w.rng.below(160) as i32 - 80;
                    self.home.1 = 190 + w.rng.below(60) as i32;
                    self.enter(gremlin::HOVERS);
                }
                let (dx, dy) = (self.home.0 - x, w.camera.1 + self.home.1 - y);
                self.body.vx += (dx.signum() * 320 - self.body.vx) / 16;
                self.body.vy += (dy.signum() * 192 - self.body.vy) / 16;
                if self.age % 150 == 90 && (w.target.0 - x).abs() < 100 {
                    if w.rng.below(3) == 0 {
                        self.right = w.target.0 > x;
                        self.home.0 = w.target.0;
                        self.enter(gremlin::DIVES);
                        w.events.push(Event::GremlinDives);
                    } else {
                        w.spawned.push(Actor::new(Kind::Stone, x, y - 14));
                    }
                }
            }
            _ => {
                // Down in an arc that is lowest where Arthur was, and away.
                self.frame = 7 + (self.time / 5).min(4) as u16;
                self.body.vx = self.side() * 384;
                let deep = w.target.1 - 6;
                if self.age != 0 {
                    self.body.vy = -640;
                    if y <= deep {
                        self.age = 0;
                    }
                } else {
                    self.body.vy = (self.body.vy + 24).min(640);
                }
            }
        }
        self.body.advance();
    }

    pub(super) fn third_hit(&mut self, w: &mut World) {
        if matches!(self.kind, Kind::Knight { .. } | Kind::Clam { .. }) {
            w.events.push(Event::BossHit);
        }
    }

    pub(super) fn third_extra_sprites(&self, out: &mut Vec<Sprite>) {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Gremlin { pot: true } => out.push(Sprite {
                x,
                y: y + 16,
                flip: false,
                image: Image::Table(table::ITEMS, 0),
            }),
            Kind::Jaws { look } => {
                // The two halves, open, half open and closed.
                const HEADS: [[(u16, u16); 3]; 4] = [
                    [(0, 8), (0, 8), (0, 8)],
                    [(2, 11), (3, 12), (20, 13)],
                    [(4, 14), (4, 14), (4, 14)],
                    [(6, 17), (7, 18), (20, 19)],
                ];
                let (period, shuts) = match look {
                    3 => (LONG_PERIOD, 405),
                    _ => (SHORT_PERIOD, 189),
                };
                let state = match (self.time % period).checked_sub(shuts) {
                    Some(0..6) => 1,
                    Some(6..25) => 2,
                    _ => 0,
                };
                let (one, other) = HEADS[usize::from(look)][state];
                for frame in [one, other] {
                    out.push(Sprite {
                        x,
                        y,
                        flip: look >= 2,
                        image: Image::Table(table::JAWS, frame),
                    });
                }
            }
            Kind::Tongue { lick } => {
                let Some(r) = self.reach(lick) else {
                    return;
                };
                let address = match lick {
                    Lick::Slide => table::TONGUE_SLIDE,
                    Lick::Worm => table::TONGUE_WORM,
                    Lick::Short => table::TONGUE_SHORT,
                    Lick::Still => table::TONGUE_STILL,
                    Lick::Long => table::TONGUE_LONG,
                    Lick::Last => table::TONGUE_LAST,
                };
                let length = r.right.0 - r.left.0;
                let wave = (self.time / 6) as u16;
                for i in 0..=length / r.step {
                    let from_tip = i as u16;
                    let x = if r.from_right {
                        r.right.0 - i * r.step
                    } else {
                        r.left.0 + i * r.step
                    };
                    let at = if length == 0 {
                        r.left
                    } else {
                        along(r.right, r.left, x)
                    };
                    // The first part is the tip, and the others alternate as it ripples.
                    let frame = match lick {
                        Lick::Slide => 1 + (wave / 2 % 3) * 2 + from_tip % 2,
                        Lick::Short if i == 0 => [0, 3][usize::from(wave / 2 % 2)],
                        Lick::Short => 1 + (wave / 2 % 2) * 3 + from_tip % 2,
                        Lick::Still if at.0 < r.left.0 + r.step => (wave / 2 % 2) * 2,
                        Lick::Still => 1 + (wave / 2 % 2) * 2,
                        _ if i == 0 => (wave / 2 % 2) * 2,
                        _ => 1 + (wave / 2 % 2) * 2,
                    };
                    out.push(Sprite {
                        x: at.0,
                        y: at.1,
                        flip: lick == Lick::Last,
                        image: Image::Table(address, frame),
                    });
                }
            }
            _ => {}
        }
    }

    pub(super) fn third_sprite(&self) -> Option<Sprite> {
        let table = match self.kind {
            Kind::Knight { .. } | Kind::KnightSword => table::KNIGHT,
            Kind::Gremlin { .. } => table::GREMLIN,
            Kind::Stone => table::STONE,
            Kind::Clam { .. } => table::CLAM,
            Kind::Stump => table::STUMP,
            Kind::Slab => table::SLAB,
            Kind::BlueFlame => table::BLUE_FLAME,
            Kind::Bone { .. } => table::BONE,
            _ => return None,
        };
        let (x, y) = self.body.px();
        Some(Sprite {
            x,
            y,
            flip: self.right,
            image: Image::Table(table, self.frame),
        })
    }

    /// A gremlin that comes from the top of the screen to hover at a height of the screen.
    pub fn gremlin_at(pot: bool, x: i32, camera_y: i32, height: i32) -> Self {
        let mut gremlin = Self::new(Kind::Gremlin { pot }, x, camera_y + 271);
        gremlin.home.1 = height;
        gremlin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tongue(lick: Lick, time: u32) -> Option<Reach> {
        let mut t = Actor::new(Kind::Tongue { lick }, 0, 0);
        t.time = time;
        t.reach(lick)
    }

    #[test]
    fn the_first_tongue_disappears_in_its_mouth() {
        let mut t = Actor::new(Kind::Tongue { lick: Lick::Slide }, 0, 0);
        assert_eq!(t.reach(Lick::Slide).unwrap().left.0, 1943);
        t.age = 250;
        let r = t.reach(Lick::Slide).unwrap();
        assert_eq!((r.left.0, r.carry), (1943 + 199, 204));
        t.age = 504;
        assert_eq!(t.reach(Lick::Slide), None);
    }

    #[test]
    fn tongues_go_out_and_in() {
        let length = |lick, time| tongue(lick, time).map(|r| r.right.0 - r.left.0);
        assert_eq!(length(Lick::Short, 80), Some(126));
        assert_eq!(length(Lick::Short, 160), None);
        assert_eq!(length(Lick::Long, 210), Some(318));
        assert_eq!(length(Lick::Long, 500), None);
        // The worm gets shorter as it goes away.
        let worm: Vec<_> = [40, 97, 120, 200, 280]
            .map(|t| length(Lick::Worm, t))
            .into();
        assert_eq!(worm, [Some(40), Some(96), Some(64), Some(32), Some(0)]);
        assert_eq!(length(Lick::Worm, 300), None);
    }

    #[test]
    fn tongues_can_be_walked_on() {
        let mut t = Actor::new(Kind::Tongue { lick: Lick::Still }, 0, 0);
        t.time = 5;
        let b = block(&t).unwrap();
        assert_eq!((b.left, b.right, b.rise), (2822, 3124, 66));
        assert!(b.platform);
    }
}
