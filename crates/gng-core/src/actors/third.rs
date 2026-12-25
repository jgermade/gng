//! Enemies and objects of the third stage. Movements, timings and frames were measured from the
//! original.

use super::{table, Actor, Kind, World};
use crate::{game::Event, physics::Block, px, sine, Image, Sprite, UNIT};

/// How each tongue moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lick {
    /// The first one. It takes Arthur into a mouth once he has stepped on it.
    Slide,
    /// Comes out of its mouth when Arthur is near, waits and goes back.
    Worm,
    /// Goes out and in all the time.
    Short,
    Still,
    /// Goes out and in once Arthur has come near.
    Long,
    /// Grows when Arthur steps on it, and then goes away.
    Last,
}

impl Lick {
    /// Whether it comes out only once.
    pub fn is_single(self) -> bool {
        matches!(self, Self::Worm | Self::Last)
    }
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
    /// Goes down to Arthur and up again on the other side.
    pub const DIVES: u8 = 2;
    /// Goes down from side to side until it leaves the screen.
    pub const SWINGS: u8 = 3;
    /// Goes away up, and soon comes back swinging.
    pub const LEAVES: u8 = 4;
    /// Stays still after a dive.
    pub const RESTS: u8 = 5;
    /// Goes away down.
    pub const SINKS: u8 = 6;
}
/// Speed of a gremlin that comes or goes straight.
const CLIMB: i32 = 384;
/// Each time that it can choose to stop hovering, and one of how many times it does.
const CHOICE: (u32, u32) = (32, 16);
/// Frames that it stays still after a dive, besides the two in which it stops and begins to go.
const DIVE_REST: u32 = 255;
/// How high over the bottom of the screen it goes before it comes back.
const OVER: i32 = 300;
/// Speed of a gremlin that dives or swings.
const DIVE_SPEED: i32 = 530;
/// Frames of a swing to both sides, and its widest angle from the vertical in half degrees.
const SWING_PERIOD: i32 = 126;
const SWING_ANGLE: i32 = 134;
/// Frames that a gremlin hovers before its first stone, and between stones.
const STONE_WAIT: u32 = 173;
const STONE_PERIOD: u32 = 192;

const STONE_SPEED: i32 = -512;
/// Frames that the first tongue waits with Arthur on it, and how fast it slides.
const SLIDE_WAIT: u32 = 30;
const SLIDE_SPEED: i32 = 204;
const SLIDE: (i32, i32) = (1943, 2344);
/// Surface of a tongue or a bone over its center.
const TONGUE_TOP: i32 = 3;
/// The worm and its base: Arthur wakes it from here, and it loses its base when the screen does.
const WORM: (i32, i32) = (2152, 2436);
const WORM_WAKES: i32 = 2208;
/// Frame at which the worm starts to go back.
const WORM_BACK: i32 = 405;
/// Arthur wakes the long tongue from here.
const LONG_WAKES: i32 = 3396;
/// Ends of the last tongue, its speed, and the frame at which it starts to go back.
const LAST: (i32, i32, i32) = (3616, 3696, 3795);
const LAST_SPEED: i32 = 307;
const LAST_BACK: i32 = 115;
const SHORT_PERIOD: u32 = 216;
const LONG_PERIOD: u32 = 687;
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

/// Angle of a gremlin that dives, from the vertical in half degrees: to a side, back, and up.
fn dive_angle(time: i32) -> i32 {
    match time {
        ..14 => 0,
        14..52 => ((time - 14) * 49 / 10).min(170),
        _ => (170 - (time - 52) * 37 / 10).max(-360),
    }
}

fn swing_angle(time: i32) -> i32 {
    let angle = sine(time * 720 / SWING_PERIOD) * 215 / UNIT;
    angle.clamp(-SWING_ANGLE, SWING_ANGLE)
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
                let full = WORM.1 - WORM.0;
                let (tail, head, carry) = match self.stage {
                    1 if time < full => (0, time, 256),
                    1 if time < WORM_BACK => (0, full, 0),
                    1 if time < WORM_BACK + full => (0, WORM_BACK + full - time, -256),
                    // Without its base it goes on until its end.
                    2 if time < full => (time, (self.age as i32 + time).min(full), 256),
                    _ => return None,
                };
                let at = |x| (WORM.0 + x, 1640 + x / 10);
                Reach {
                    carry,
                    ..still(at(tail), at(head), 32)
                }
            }
            Lick::Short => {
                // It goes out in 70 frames, stays for a moment and goes back.
                let (length, carry) = match time % SHORT_PERIOD as i32 {
                    t @ 0..70 => (t * 9 / 5, 460),
                    70..90 => (126, 0),
                    t @ 90..152 => (126 - (t - 90) * 2, -512),
                    _ => return None,
                };
                Reach {
                    carry,
                    ..still((2680, 1704), (2680 + length, 1704 - length / 2), 16)
                }
            }
            Lick::Still => still((2830, 1656), (3116, 1722), 32),
            Lick::Long => {
                let (length, carry) = match time % LONG_PERIOD as i32 {
                    _ if self.stage == 0 => return None,
                    t @ 0..199 => (t * 8 / 5, -410),
                    199..225 => (318, 0),
                    t @ 225..384 => (318 - (t - 225) * 2, 512),
                    _ => return None,
                };
                let (left, right) = ((3418, 1646), (3736, 1720));
                Reach {
                    from_right: false,
                    carry,
                    ..still(along(right, left, right.0 - length), right, 32)
                }
            }
            Lick::Last => {
                let longest = LAST.2;
                let (tip, carry) = if self.stage == 0 {
                    (LAST.1, 0)
                } else if time < LAST_BACK {
                    let tip = LAST.1 + time * LAST_SPEED / 256;
                    let moves = if tip < longest { LAST_SPEED } else { 0 };
                    (tip.min(longest), moves)
                } else {
                    let back = (time - LAST_BACK) * LAST_SPEED / 256;
                    (longest - back, -LAST_SPEED)
                };
                if tip <= LAST.0 {
                    return None;
                }
                let at = |x| (x, 1608 + (x - LAST.0) / 9);
                Reach {
                    carry,
                    ..still(at(LAST.0), at(tip), 30)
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
                // It draws circles that drift to the right. It begins anywhere in one of them,
                // in any direction.
                let (radius, period, drift) = if far { (16, 100, 95) } else { (14, 96, 51) };
                if self.stage == 0 {
                    self.stage = 1;
                    self.part = w.rng.below(48) as usize;
                }
                let (begins, turn) = (self.part as i32 / 2 * 30, self.time as i32 * 720 / period);
                let angle = begins
                    + if self.part.is_multiple_of(2) {
                        turn
                    } else {
                        -turn
                    };
                let at = |angle| {
                    let radius = 256 * radius;
                    (
                        sine(angle + 180) * radius / UNIT,
                        sine(angle) * radius / UNIT,
                    )
                };
                let ((x, y), first) = (at(angle), at(begins));
                let shift = self.time as i32 * (drift + w.grade.clam());
                self.body.x = px(self.home.0) + shift + x - first.0;
                self.body.y = px(self.home.1) + y - first.1;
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
            // This mouth moves with the long tongue.
            Kind::Jaws { look: 3 } if self.stage == 0 => {
                self.time = 0;
                if w.target.0 >= LONG_WAKES {
                    self.enter(1);
                }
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
                    Lick::Worm => match self.stage {
                        0 if w.target.0 >= WORM_WAKES => self.enter(1),
                        1 if w.camera.0 > WORM.0 + 8 => {
                            if let Some(r) = self.reach(lick) {
                                self.age = (r.right.0 - WORM.0) as u32;
                                self.enter(2);
                            }
                        }
                        _ => {}
                    },
                    Lick::Long if self.stage == 0 && w.target.0 >= LONG_WAKES => self.enter(1),
                    Lick::Last if self.stage == 0 && on_it => self.enter(1),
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

    /// It hovers, lets stones fall, and sometimes dives. Others only swing down.
    fn gremlin(&mut self, w: &mut World) {
        let (x, y) = self.body.px();
        let time = self.time as i32;
        self.frame = [0, 1, 2, 1][(self.time / 5 % 4) as usize];
        match self.stage {
            gremlin::COMES => {
                self.body.vy = -CLIMB;
                // `home` is where it hovers, on the screen.
                if y - w.camera.1 <= self.home.1 {
                    self.enter(gremlin::HOVERS);
                }
            }
            gremlin::HOVERS => {
                self.age += 1;
                // It wanders without looking for Arthur.
                if self.time % 10 == 1 {
                    let pull = (self.home.1 + w.camera.1 - y).clamp(-20, 20) * 8;
                    self.body.vx = w.rng.below(400) as i32 - 200;
                    self.body.vy = w.rng.below(400) as i32 - 200 + pull;
                }
                let near = (w.target.0 - x).abs() < 260;
                let throws =
                    self.age >= STONE_WAIT && (self.age - STONE_WAIT).is_multiple_of(STONE_PERIOD);
                if throws && near && w.rng.below(4) > 0 {
                    w.spawned.push(Actor::new(Kind::Stone, x, y - 14));
                }
                if self.age > CHOICE.0
                    && self.age.is_multiple_of(CHOICE.0)
                    && w.rng.below(CHOICE.1) == 0
                {
                    self.enter(match w.rng.below(4) {
                        0 => gremlin::LEAVES,
                        1 => gremlin::DIVES,
                        _ => gremlin::SWINGS,
                    });
                }
            }
            gremlin::DIVES => {
                // Down, towards Arthur, and then up at the other side.
                self.sets_off(w);
                let angle = dive_angle(time);
                self.glide(angle);
                if angle == -360 && y - w.camera.1 >= self.home.1 {
                    (self.body.vx, self.body.vy) = (0, 0);
                    self.enter(gremlin::RESTS);
                }
            }
            gremlin::SWINGS => {
                self.sets_off(w);
                self.glide(swing_angle(time));
            }
            gremlin::LEAVES => {
                self.body.vy = CLIMB;
                if y > w.camera.1 + OVER {
                    self.enter(gremlin::SWINGS);
                }
            }
            gremlin::RESTS => {
                if self.time > DIVE_REST {
                    self.enter(gremlin::SINKS);
                }
            }
            _ => self.body.vy = -CLIMB,
        }
        self.body.advance();
    }

    /// Begins to dive or swing to the side of Arthur, that `home.0` keeps.
    fn sets_off(&mut self, w: &mut World) {
        if self.time > 1 {
            return;
        }
        w.events.push(Event::GremlinDives);
        self.home.0 = if w.target.0 > self.body.px().0 { 1 } else { -1 };
    }

    /// Flies at an angle from the vertical, in half degrees. Positive is the side in `home.0`.
    fn glide(&mut self, angle: i32) {
        self.body.vx = self.home.0 * sine(angle) * DIVE_SPEED / UNIT;
        self.body.vy = -sine(angle + 180) * DIVE_SPEED / UNIT;
        self.right = self.body.vx > 0;
        self.frame = match angle.abs().min(360 - angle.abs()) {
            ..30 => 7,
            30..80 => 8,
            80..124 => 9,
            124..160 => 10,
            _ => 11,
        };
    }

    pub(super) fn third_hit(&mut self, w: &mut World) {
        if matches!(self.kind, Kind::Knight { .. } | Kind::Clam { .. }) {
            w.events.push(Event::BossHit);
        }
    }

    pub(super) fn third_extra_sprites(&self, out: &mut Vec<Sprite>) {
        let (x, y) = self.body.px();
        match self.kind {
            Kind::Gremlin { pot: true, .. } => out.push(Sprite {
                x,
                y: y + 24,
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
                        flip: look < 2,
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
                        Lick::Worm | Lick::Last if i == 0 => wave / 2 % 2,
                        Lick::Worm | Lick::Last => 2 + wave / 2 % 2,
                        _ if i == 0 => (wave / 2 % 2) * 2,
                        _ => 1 + (wave / 2 % 2) * 2,
                    };
                    out.push(Sprite {
                        x: at.0,
                        y: at.1,
                        flip: false,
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
            Kind::Gremlin { gray: true, .. } => table::IMP,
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
    pub fn gremlin_at(pot: bool, gray: bool, x: i32, camera_y: i32, height: i32) -> Self {
        let mut gremlin = Self::new(Kind::Gremlin { pot, gray }, x, camera_y + 271);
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
        t.stage = 1;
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
        // They take who stands on them in both directions.
        let carry = |lick, time| tongue(lick, time).unwrap().carry;
        assert_eq!([30, 80, 100].map(|t| carry(Lick::Short, t)), [460, 0, -512]);
        assert_eq!([30, 210, 300].map(|t| carry(Lick::Long, t)), [-410, 0, 512]);
    }

    #[test]
    fn gremlins_swing_and_dive_as_in_the_original() {
        let fly = |angles: &mut dyn Iterator<Item = i32>| {
            let mut g = Actor::gremlin_at(false, false, 0, 17, 0);
            g.home.0 = 1;
            let path: Vec<_> = angles
                .map(|angle| {
                    g.glide(angle);
                    g.body.advance();
                    g.body.px()
                })
                .collect();
            path
        };
        let swing = fly(&mut (0..126).map(swing_angle));
        let widest = swing.iter().map(|p| p.0).max().unwrap();
        let fall = swing[0].1 - swing[125].1;
        // Measured: 105 pixels wide, and 146 down in a period.
        assert!(
            (widest - 105).abs() < 10 && (fall - 146).abs() < 12,
            "{widest} {fall}"
        );
        let dive = fly(&mut (0..220).map(dive_angle));
        let widest = dive.iter().map(|p| p.0).max().unwrap();
        let deepest = 288 - dive.iter().map(|p| p.1).min().unwrap();
        // Measured: 120 to a side, and 203 down.
        assert!(
            (widest - 120).abs() < 12 && (deepest - 203).abs() < 15,
            "{widest} {deepest}"
        );
    }

    #[test]
    fn the_worm_comes_out_once() {
        let ends = |time| tongue(Lick::Worm, time).map(|r| (r.left.0, r.right.0, r.carry));
        assert_eq!(ends(100), Some((2152, 2252, 256)));
        assert_eq!(ends(350), Some((2152, 2436, 0)));
        assert_eq!(ends(505), Some((2152, 2336, -256)));
        assert_eq!(ends(690), None);
        // Without its base it goes on, and gets shorter at the end.
        let mut t = Actor::new(Kind::Tongue { lick: Lick::Worm }, 0, 0);
        (t.stage, t.age, t.time) = (2, 180, 60);
        let r = t.reach(Lick::Worm).unwrap();
        assert_eq!((r.left.0, r.right.0), (2212, 2392));
        t.time = 200;
        let r = t.reach(Lick::Worm).unwrap();
        assert_eq!((r.left.0, r.right.0), (2352, 2436));
    }

    #[test]
    fn the_last_tongue_grows_and_goes_away() {
        let tip = |time| tongue(Lick::Last, time).map(|r| r.right.0);
        assert_eq!(tip(40), Some(3743));
        assert_eq!(tip(100), Some(3795));
        assert_eq!(tip(200), Some(3694));
        assert_eq!(tip(300), None);
    }

    #[test]
    fn tongues_have_one_tip() {
        // The first picture of each pair is the tip, which is at the free end.
        for (lick, time) in [(Lick::Worm, 200), (Lick::Last, 100)] {
            let mut t = Actor::new(Kind::Tongue { lick }, 0, 0);
            (t.stage, t.time) = (1, time);
            let mut parts = Vec::new();
            t.third_extra_sprites(&mut parts);
            let is_tip = |s: &Sprite| matches!(s.image, Image::Table(_, 0 | 1));
            let right = parts.iter().map(|s| s.x).max();
            let tips: Vec<_> = parts.iter().filter(|s| is_tip(s)).map(|s| s.x).collect();
            assert_eq!(tips, [right.unwrap()]);
        }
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
