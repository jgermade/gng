//! Sprite frames. Two formats exist: fixed 16-byte records (Arthur) and tables of composite
//! frames (everything else).

use crate::Rom;

/// One hardware sprite: `w` x `h` tiles placed at (`x`, `y`) from the object, Y down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    pub code: u16,
    pub palette: u8,
    pub flip_x: bool,
    pub flip_y: bool,
    pub w: u8,
    pub h: u8,
}

impl Part {
    fn new(x: i32, y: i32, code: u16, attr: u16) -> Self {
        Self {
            x,
            y,
            code,
            palette: (attr & 0x1F) as u8,
            flip_x: attr & 0x20 != 0,
            flip_y: attr & 0x40 != 0,
            w: (attr >> 8 & 0xF) as u8 + 1,
            h: (attr >> 12) as u8 + 1,
        }
    }
}

/// Axis-aligned box relative to its object: center and half extents, Y up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub hw: i32,
    pub hh: i32,
}

/// A 16-byte animation record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimFrame {
    pub duration: u8,
    /// Box used against the terrain.
    pub body: Bounds,
    /// Box used against enemies.
    pub hurt: Bounds,
    pub part: Part,
}

const SHAPES: u32 = 0xEF30;
/// Places of the tiles in the figures of the opening scene.
const FIGURE_SHAPES: u32 = 0x6_844C;

const CONTACT_BOXES: u32 = 0x1_4BA2;
const STAGE_DROPS: u32 = 0x4_A06C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContactBoxes {
    pub weapon: Bounds,
    pub arthur: Bounds,
}

impl Rom {
    pub fn anim_frame(&self, at: u32) -> AnimFrame {
        let bounds = |a: u32| Bounds {
            y: i32::from(self.i8(a)),
            x: i32::from(self.i8(a + 1)),
            hh: i32::from(self.u8(a + 2)),
            hw: i32::from(self.u8(a + 3)),
        };
        let attr = self.u16(at + 12);
        let (w, h) = ((attr >> 8 & 0xF) as i32 + 1, (attr >> 12) as i32 + 1);
        AnimFrame {
            duration: self.u8(at),
            body: bounds(at + 2),
            hurt: bounds(at + 6),
            // These sprites are centered on the object.
            part: Part::new(-8 * w, -8 * h, self.u16(at + 10), attr),
        }
    }

    /// Frame `index` of the composite sprite table at `table`.
    /// Boxes used when things touch: against Arthur's weapons and against Arthur.
    /// X points forward for something facing left.
    pub fn contact_boxes(&self, index: u32) -> ContactBoxes {
        let at = CONTACT_BOXES + 8 * index;
        let bounds = |a: u32| Bounds {
            y: i32::from(self.i8(a)),
            x: i32::from(self.i8(a + 1)),
            hh: i32::from(self.u8(a + 2)),
            hw: i32::from(self.u8(a + 3)),
        };
        ContactBoxes {
            weapon: bounds(at),
            arthur: bounds(at + 4),
        }
    }

    /// Weapons that can be found in a level when carrying `current`, all with the same chance.
    pub fn weapon_drops(&self, level: u32, current: u32) -> [u8; 16] {
        let stage = STAGE_DROPS + u32::from(self.u16(STAGE_DROPS + 2 * level));
        let list = stage + u32::from(self.u16(stage + 2 * current));
        std::array::from_fn(|i| self.u8(list + i as u32))
    }

    /// A figure of the opening scene: tile count, shape, attribute, duration and tiles. Each
    /// place in the shape is relative to the previous one, with Y growing upwards.
    pub fn figure(&self, at: u32) -> Vec<Part> {
        self.plain_figure(at, true)
    }

    /// The same, for the monsters of the story: places are relative to the center.
    pub fn centered_figure(&self, at: u32) -> Vec<Part> {
        self.plain_figure(at, false)
    }

    fn plain_figure(&self, at: u32, chained: bool) -> Vec<Part> {
        let attr = self.u16(at + 4);
        let shape = FIGURE_SHAPES + u32::from(self.u16(at + 2));
        let mut place = FIGURE_SHAPES.wrapping_add_signed(self.i16(shape).into());
        // Size bits describe a single big sprite.
        let n = if attr & 0xFF00 != 0 { 1 } else { self.u16(at) };
        let (mut x, mut y) = (0, 0);
        let mut parts = Vec::new();
        for i in 0..u32::from(n) {
            if !chained {
                (x, y) = (0, 0);
            }
            x += i32::from(self.i16(place));
            y -= i32::from(self.i16(place + 2));
            place += 4;
            let code = self.u16(at + 8 + 2 * i);
            if code != 0 {
                parts.push(Part::new(x, y, code, attr));
            }
        }
        parts
    }

    /// Like [`figure`](Self::figure), for the ones of the ending: each tile has its own
    /// attribute, both are counted, and places are relative to the center.
    pub fn painted_figure(&self, at: u32) -> Vec<Part> {
        let attr = self.u16(at + 4);
        if attr & 0xFF00 != 0 {
            return self.figure(at);
        }
        let shape = FIGURE_SHAPES + u32::from(self.u16(at + 2));
        let place = FIGURE_SHAPES.wrapping_add_signed(self.i16(shape).into());
        (0..u32::from(self.u16(at)) / 2)
            .map(|i| {
                let (x, y) = (self.i16(place + 4 * i), self.i16(place + 4 * i + 2));
                let (code, attr) = (self.u16(at + 8 + 4 * i), self.u16(at + 10 + 4 * i));
                Part::new(x.into(), -i32::from(y), code, attr)
            })
            .collect()
    }

    /// How long a figure lasts, and the address of the one that comes after it.
    pub fn next_figure(&self, at: u32, painted: bool) -> (u32, u32) {
        let (count, attr, duration) = (self.u16(at), self.u16(at + 4), self.u16(at + 6));
        let tiles = match (attr & 0xFF00 != 0, painted) {
            (true, false) => 1,
            _ => u32::from(count),
        };
        let end = at + 8 + 2 * tiles;
        // The last one of a circle has the address of the first one.
        let next = if duration & 0x8000 != 0 {
            u32::from(self.u16(end)) << 16 | u32::from(self.u16(end + 2))
        } else {
            end
        };
        (u32::from(duration & 0x7FFF), next)
    }

    pub fn sprite_frame(&self, table: u32, index: u16) -> Vec<Part> {
        let signed = |base: u32, at: u32| base.wrapping_add_signed(i32::from(self.i16(at)));
        let head = signed(table, table + u32::from(index) * 2);
        let count = self.u16(head);
        if count & 0x8000 != 0 {
            return Vec::new();
        }
        let shared = self.u16(head + 2);
        let shape = signed(SHAPES, signed(SHAPES, head + 4));
        let own_attrs = count & 0x80 != 0;
        // A shared attribute with size bits describes a single big sprite.
        let n = if !own_attrs && shared & 0xFF00 != 0 {
            1
        } else {
            u32::from(count >> 8) + 1
        };
        (0..n)
            .map(|i| {
                let (code, attr) = if own_attrs {
                    (self.u16(head + 6 + i * 4), self.u16(head + 8 + i * 4))
                } else {
                    (self.u16(head + 6 + i * 2), shared)
                };
                let (x, y) = (self.i16(shape + i * 4), self.i16(shape + i * 4 + 2));
                Part::new(x.into(), y.into(), code, attr)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(chunks: &[(usize, &[u16])]) -> Rom {
        let mut p = vec![0; 0x10_0000];
        for (at, words) in chunks {
            for (i, w) in words.iter().enumerate() {
                p[at + i * 2..at + i * 2 + 2].copy_from_slice(&w.to_be_bytes());
            }
        }
        Rom::from_regions(p, &[])
    }

    #[test]
    fn anim_record_is_decoded_and_centered() {
        let r = rom(&[(
            0x100,
            &[0x0300, 0xFE00, 0x1605, 0xF9FE, 0x0F04, 0x0040, 0x2200, 0],
        )]);
        let f = r.anim_frame(0x100);
        assert_eq!(f.duration, 3);
        assert_eq!(
            f.body,
            Bounds {
                x: 0,
                y: -2,
                hw: 5,
                hh: 22
            }
        );
        assert_eq!(
            f.hurt,
            Bounds {
                x: -2,
                y: -7,
                hw: 4,
                hh: 15
            }
        );
        assert_eq!((f.part.w, f.part.h, f.part.x, f.part.y), (3, 3, -24, -24));
    }

    #[test]
    fn figures_chain_their_places_and_skip_missing_tiles() {
        let r = rom(&[
            (0x6_844E, &[0x20]),
            (0x6_846C, &[0xFFF0, 16, 0, 0xFFF0, 16, 16]),
            (0x100, &[3, 2, 0x25, 9, 0x111, 0, 0x222]),
            (0x120, &[6, 2, 0x2101, 9, 0x333]),
        ]);
        let centered = r.centered_figure(0x100);
        assert_eq!((centered[1].x, centered[1].y), (16, -16));
        let small = r.figure(0x100);
        assert_eq!(small.len(), 2);
        assert_eq!((small[0].x, small[0].y), (-16, -16));
        assert_eq!((small[1].x, small[1].y, small[1].code), (0, -16, 0x222));
        assert!(small[1].flip_x && small[1].palette == 5);
        let big = r.figure(0x120);
        assert_eq!((big.len(), big[0].w, big[0].h), (1, 2, 3));
    }

    #[test]
    fn composite_frames_support_the_three_layouts() {
        // SHAPES[0x10] -> +0x40 -> offsets (-16,-8), (0,-8).
        let shape: (usize, &[u16]) = (0xEF40, &[0x40]);
        let offsets: (usize, &[u16]) = (0xEF70, &[0xFFF0, 0xFFF8, 0, 0xFFF8]);
        let r = rom(&[
            shape,
            offsets,
            (0x2000, &[8, 0x20, 0x40, 0x60]),
            (0x2008, &[0x0100, 0x0003, 0x10, 0x111, 0x222]),
            (
                0x2020,
                &[0x0180, 0x0000, 0x10, 0x111, 0x0021, 0x222, 0x1002],
            ),
            (0x2040, &[0x0500, 0x1204, 0x10, 0x333]),
            (0x2060, &[0x8000]),
        ]);
        let shared = r.sprite_frame(0x2000, 0);
        assert_eq!(shared.len(), 2);
        assert_eq!(
            (shared[1].x, shared[1].y, shared[1].code, shared[1].palette),
            (0, -8, 0x222, 3)
        );
        let own = r.sprite_frame(0x2000, 1);
        assert!(own[0].flip_x && own[0].palette == 1 && own[1].h == 2);
        let big = r.sprite_frame(0x2000, 2);
        assert_eq!((big.len(), big[0].w, big[0].h), (1, 3, 2));
        assert!(r.sprite_frame(0x2000, 3).is_empty());
    }
}
