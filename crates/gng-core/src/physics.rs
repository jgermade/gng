//! Terrain collision, shared by Arthur and the enemies.

use crate::px;
use gng_rom::{sprite::Bounds, Level};

/// Tallest step that can be walked up or down without falling or being blocked.
const STEP: i32 = 2;
/// How deep a falling body may sink into the ground in one frame and still land on it.
const LANDING_DEPTH: i32 = 12;
/// Height above the feet where walls are detected.
const SHIN: i32 = 10;

/// A solid object that is not part of the map (gravestones, bridge planks).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Block {
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
    /// Only stops things that fall on it.
    pub platform: bool,
    /// Enemies go through it.
    pub only_arthur: bool,
    /// Things land on it, but who walks goes through it.
    pub crossed: bool,
    /// How much its top rises from the left end to the right one. `top` is its middle.
    pub rise: i32,
    /// Speed that it gives to who stands on it.
    pub carry: i32,
}

impl Block {
    fn top_at(&self, x: i32) -> i32 {
        let width = (self.right - self.left).max(1);
        self.top + self.rise * (2 * x - self.left - self.right) / (2 * width)
    }
}

pub struct Terrain<'a> {
    pub level: &'a Level,
    pub blocks: &'a [Block],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Body {
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
}

impl Body {
    pub fn at(x: i32, y: i32) -> Self {
        Self {
            x: px(x),
            y: px(y),
            vx: 0,
            vy: 0,
        }
    }
    pub fn px(&self) -> (i32, i32) {
        (self.x >> 8, self.y >> 8)
    }
    pub fn advance(&mut self) {
        self.x += self.vx;
        self.y += self.vy;
    }
}

impl Terrain<'_> {
    fn block(&self, x: i32, y: i32) -> Option<&Block> {
        self.blocks
            .iter()
            .find(|b| (b.left..b.right).contains(&x) && y <= b.top_at(x) && y > b.bottom)
    }

    /// Whether the point just below height `y` is inside something solid.
    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.level.solid(x, y - 1) || self.block(x, y).is_some()
    }

    /// Speed of the ground just below height `y`.
    pub fn carry(&self, x: i32, y: i32) -> i32 {
        self.block(x, y).map_or(0, |b| b.carry)
    }

    /// Whether the point is inside a solid object that stops things from below too.
    pub fn roof(&self, x: i32, y: i32) -> bool {
        self.block(x, y).is_some_and(|b| !b.platform)
    }

    /// Height of the surface at `x`, searching up to `up` pixels above and `down` below `y`.
    /// `None` if there is only air or only solid matter in that range.
    pub fn surface(&self, x: i32, y: i32, up: i32, down: i32) -> Option<i32> {
        (y - down..=y + up)
            .rev()
            .find(|&h| self.solid(x, h) && !self.solid(x, h + 1))
    }

    /// Thin platforms catch everything that begins to fall inside their row of the map.
    fn ledge(&self, x: i32, foot: i32) -> Option<i32> {
        const ROW: i32 = 16;
        let up = ROW - (foot - 1).rem_euclid(ROW);
        let top = self.surface(x, foot, up, 0)?;
        (!self.level.wall(x, top - 1)).then_some(top)
    }

    /// Whether the terrain stops a body that moves sideways through the air. As in the
    /// original only one point is tested, which lets heads and shoulders pass thin platforms.
    fn blocked(&self, x: i32, foot: i32) -> bool {
        let y = foot + SHIN;
        self.level.wall(x, y - 1) || self.block(x, y).is_some_and(|b| !b.platform)
    }

    /// Pushes the body out of walls on the side it moves towards. Returns true if it hit one.
    fn walls(&self, body: &mut Body, bounds: Bounds, dir: i32) -> bool {
        let foot = (body.y >> 8) + bounds.y - bounds.hh;
        let mut hit = false;
        for _ in 0..8 {
            let edge = (body.x >> 8) + bounds.x + dir * bounds.hw;
            if dir == 0 || !self.blocked(edge, foot) {
                break;
            }
            body.x -= px(dir);
            hit = true;
        }
        hit
    }

    /// Moves a body along the ground. Returns false when it no longer has ground under it.
    pub fn walk(&self, body: &mut Body, bounds: Bounds) -> bool {
        let dir = body.vx.signum();
        body.x += body.vx;
        let foot_offset = bounds.y - bounds.hh;
        let front = if dir == 0 { 1 } else { dir };
        let foot = (body.y >> 8) + foot_offset;
        let edge = |body: &Body, side: i32| (body.x >> 8) + bounds.x + side * bounds.hw;
        // Steps too tall to climb act as walls.
        for _ in 0..8 {
            let x = edge(body, front);
            if self.solid(x, foot + STEP + 1)
                && self.surface(x, foot, STEP, 0).is_none()
                && dir != 0
            {
                body.x -= px(dir);
            }
        }
        // Stand on the higher foot, so that ramps lift the body with its leading edge.
        let ground = [front, -front]
            .iter()
            .filter_map(|&side| self.surface(edge(body, side), foot, STEP, STEP))
            .max();
        if let Some(ground) = ground {
            body.y = px(ground - foot_offset);
            body.vy = 0;
        }
        ground.is_some()
    }

    /// Moves a body through the air. Returns true if it landed.
    pub fn fly(&self, body: &mut Body, bounds: Bounds, gravity: i32) -> bool {
        body.vy = (body.vy + gravity).max(-0x7FF);
        body.advance();
        self.walls(body, bounds, body.vx.signum());
        if body.vy > 0 {
            return false;
        }
        let foot_offset = bounds.y - bounds.hh;
        let foot = (body.y >> 8) + foot_offset;
        let depth = LANDING_DEPTH.min((-body.vy >> 8) + 4);
        let ground = [-bounds.hw, bounds.hw]
            .iter()
            .filter_map(|dx| {
                let x = (body.x >> 8) + bounds.x + dx;
                self.surface(x, foot, depth, 0)
                    .or_else(|| self.ledge(x, foot))
            })
            .max();
        if let Some(ground) = ground {
            body.y = px(ground - foot_offset);
            body.vy = 0;
        }
        ground.is_some()
    }
}

/// Whether two boxes attached to two positions overlap.
pub fn overlap(a: (i32, i32), ab: Bounds, b: (i32, i32), bb: Bounds) -> bool {
    (a.0 + ab.x - b.0 - bb.x).abs() <= ab.hw + bb.hw
        && (a.1 + ab.y - b.1 - bb.y).abs() <= ab.hh + bb.hh
}

pub const fn bounds(x: i32, y: i32, hw: i32, hh: i32) -> Bounds {
    Bounds { x, y, hw, hh }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gng_rom::{level::synthetic_program, Rom};

    const BODY: Bounds = bounds(0, 0, 5, 20);

    /// Flat ground 16 px high with a ramp at x 64..96 leading to a 32 px high plateau that
    /// ends at x 160, a wall from x 256 and a pit at 320..352.
    pub fn level() -> Level {
        let p = synthetic_program(1, |cx, cy| {
            let shape = match (cx, cy) {
                (20 | 21, _) => 0,
                (_, 0) => 1,
                (4, 1) => 2,
                (5, 1) => 3,
                (6..=9, 1) => 1,
                (16..=19, 1..=5) => 1,
                _ => 0,
            };
            (0x2000, shape << 10)
        });
        Level::load(&Rom::from_regions(p, &[]), 0)
    }

    #[test]
    fn walking_follows_ramps_and_stops_at_walls() {
        let level = level();
        let t = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut b = Body::at(20, 36);
        b.vx = px(1);
        for _ in 0..90 {
            assert!(t.walk(&mut b, BODY));
        }
        assert_eq!(b.px().1, 52);
        let mut b = Body::at(200, 36);
        b.vx = px(2);
        for _ in 0..60 {
            t.walk(&mut b, BODY);
        }
        assert_eq!(b.px(), (250, 36));
    }

    #[test]
    fn walking_off_a_ledge_loses_the_ground() {
        let level = level();
        let t = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut b = Body::at(150, 52);
        b.vx = px(2);
        let steps = (0..40).take_while(|_| t.walk(&mut b, BODY)).count();
        assert!((5..12).contains(&steps), "{steps}");
        let landed = (0..60).any(|_| t.fly(&mut b, BODY, -0x40));
        assert!(landed);
        assert_eq!(b.px().1, 36);
    }

    #[test]
    fn a_fast_fall_lands_on_the_surface() {
        let level = level();
        let t = Terrain {
            level: &level,
            blocks: &[],
        };
        let mut b = Body::at(30, 200);
        assert!((0..200).any(|_| t.fly(&mut b, BODY, -0x85)));
        assert_eq!(b.px(), (30, 36));
    }

    #[test]
    fn blocks_can_slope() {
        let block = Block {
            left: 0,
            right: 32,
            bottom: 0,
            top: 50,
            platform: true,
            only_arthur: false,
            crossed: false,
            rise: 8,
            carry: 0,
        };
        assert_eq!([0, 16, 31].map(|x| block.top_at(x)), [46, 50, 53]);
    }

    #[test]
    fn blocks_are_solid() {
        let level = level();
        let blocks = [Block {
            left: 20,
            right: 40,
            bottom: 16,
            top: 50,
            platform: false,
            only_arthur: false,
            crossed: false,
            rise: 0,
            carry: 0,
        }];
        let t = Terrain {
            level: &level,
            blocks: &blocks,
        };
        let mut b = Body::at(5, 36);
        b.vx = px(1);
        for _ in 0..30 {
            t.walk(&mut b, BODY);
        }
        assert_eq!(b.px().0, 14);
        let mut b = Body::at(30, 120);
        assert!((0..100).any(|_| t.fly(&mut b, BODY, -0x38)));
        assert_eq!(b.px().1, 70);
    }
}
