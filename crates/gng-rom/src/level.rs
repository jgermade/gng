//! Level maps. The world uses the original convention: **Y grows upwards**, with tile row 0
//! at the bottom. Levels are grids of 384x256 blocks, stored column by column.

use crate::{Palette, Rom};

pub const LEVEL_COUNT: usize = 11;
/// Levels with ground to walk on: the maps of 6 and 8 are empty and 10 has no collision.
pub const PLAYABLE_LEVELS: [usize; 8] = [0, 1, 2, 3, 4, 5, 7, 9];
pub const BLOCK_W: i32 = 384;
pub const BLOCK_H: i32 = 256;

const TEXT_DESC: u32 = 0x8_9B00;
const FRONT_DESC: u32 = 0x8_9B58;
const BACK_DESC: u32 = 0x8_9BB0;
const TEXT_MAP: u32 = 0x8_9C88;
const FRONT_MAP: u32 = 0x8_C508;
const BACK_MAP: u32 = 0x9_1608;
const TEXT_BLOCKS: u32 = 0x9_3E88;
const FRONT_BLOCKS: u32 = 0xA_1088;
const BACK_BLOCKS: u32 = 0xF_4488;
/// Pieces of 2x2 tiles that make the blocks of text.
const TEXT_PIECES: u32 = 0xF_C288;
const TEXT_PALETTES: u32 = 0x8_0000;
const FRONT_PALETTES: u32 = 0x8_1600;
const BACK_PALETTES: u32 = 0x8_4200;
const SPRITE_PALETTES: u32 = 0x8_6E00;
/// This level replaces some palettes of its sprites with others.
const CRYSTAL_LEVEL: usize = 5;
const CRYSTAL_PALETTES: u32 = 0x3D42;
const CRYSTAL_SPRITES: [usize; 4] = [4, 23, 26, 27];
/// The last level has its own colors for all sprites.
const LAST_LEVEL: usize = 9;
const LAST_PALETTES: u32 = 0x3DE2;
const LAST_COUNT: usize = 31;
const SHAPES: u32 = 0x1_492A;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub code: u16,
    pub attr: u16,
}

impl Tile {
    pub const EMPTY: Self = Self {
        code: 0xFFFF,
        attr: 0,
    };

    pub fn palette(self) -> usize {
        usize::from(self.attr & 0x1F)
    }
    pub fn flip_x(self) -> bool {
        self.attr & 0x20 != 0
    }
    pub fn flip_y(self) -> bool {
        self.attr & 0x40 != 0
    }
    /// Front tiles only: whether Arthur can climb it, and on which side the ladder's center is.
    pub fn ladder(self) -> Option<LadderHalf> {
        match self.code {
            0x3600..=0x363F => Some(LadderHalf::Left),
            0x3700..=0x373F => Some(LadderHalf::Right),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LadderHalf {
    Left,
    Right,
}

struct Grid {
    width: i32,
    height: i32,
    /// Block numbers, 1-based; 0 means nothing.
    blocks: Vec<u8>,
}

impl Grid {
    fn block(&self, x: i32, y: i32) -> Option<u32> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return None;
        }
        u32::from(self.blocks[(y * self.width + x) as usize]).checked_sub(1)
    }
}

pub struct Level {
    front: Grid,
    back: Grid,
    /// Tile data copied out of the ROM so that a level is self-contained.
    front_blocks: Vec<u8>,
    back_blocks: Vec<u8>,
    shapes: [[u8; 8]; 64],
    pub text_palettes: [Palette; 32],
    pub front_palettes: [Palette; 32],
    pub back_palettes: [Palette; 32],
    pub sprite_palettes: [Palette; 32],
}

fn grid(rom: &Rom, desc: u32, map: u32, entry: u32) -> Grid {
    let (width, height) = (i32::from(rom.u8(desc)), i32::from(rom.u8(desc + 1)));
    let base = map + u32::from(rom.u16(desc + 2));
    let blocks = (0..(width * height) as u32)
        .map(|i| rom.u8(base + i * entry))
        .collect();
    Grid {
        width,
        height,
        blocks,
    }
}

fn tile_at(blocks: &[u8], at: usize, base: u16) -> Tile {
    match blocks.get(at..at + 4) {
        Some(b) => Tile {
            code: u16::from_be_bytes([b[0], b[1]]).wrapping_add(base),
            attr: u16::from_be_bytes([b[2], b[3]]),
        },
        None => Tile::EMPTY,
    }
}

impl Level {
    pub fn load(rom: &Rom, index: usize) -> Self {
        let i = index.min(LEVEL_COUNT - 1) as u32 * 8;
        let (fd, bd) = (FRONT_DESC + i, BACK_DESC + i);
        let front_pal = u32::from(rom.u16(fd + 4));
        let back_pal = u32::from(rom.u16(bd + 4));
        Self {
            // Front entries carry a second byte (purpose unknown, not needed to draw).
            front: grid(rom, fd, FRONT_MAP, 2),
            back: grid(rom, bd, BACK_MAP, 1),
            front_blocks: (FRONT_BLOCKS..BACK_BLOCKS).map(|a| rom.u8(a)).collect(),
            back_blocks: (BACK_BLOCKS..0x10_0000).map(|a| rom.u8(a)).collect(),
            shapes: std::array::from_fn(|s| {
                std::array::from_fn(|b| {
                    // In the last level nothing in the map holds Arthur: its floor is made of objects.
                    if s == 0 || index == LAST_LEVEL {
                        0
                    } else {
                        rom.u8(SHAPES + (s as u32 - 1) * 8 + b as u32)
                    }
                })
            }),
            text_palettes: rom.palettes(TEXT_PALETTES),
            front_palettes: rom.palettes(FRONT_PALETTES + front_pal),
            back_palettes: rom.palettes(BACK_PALETTES + back_pal),
            sprite_palettes: {
                let mut palettes = rom.palettes(SPRITE_PALETTES + front_pal);
                if index == CRYSTAL_LEVEL {
                    for (i, palette) in (0..).zip(CRYSTAL_SPRITES) {
                        palettes[palette] = rom.palette(CRYSTAL_PALETTES + i * 0x20);
                    }
                }
                if index == LAST_LEVEL {
                    for (i, palette) in (0..).zip(&mut palettes[..LAST_COUNT]) {
                        *palette = rom.palette(LAST_PALETTES + i * 0x20);
                    }
                }
                palettes
            },
        }
    }

    /// Size of the used part of the front layer, in pixels.
    pub fn size(&self) -> (i32, i32) {
        let g = &self.front;
        let used = |x, y| g.block(x, y).is_some_and(|b| b > 0);
        let w = (0..g.width)
            .rev()
            .find(|&x| (0..g.height).any(|y| used(x, y)))
            .map_or(1, |x| x + 1);
        let h = (0..g.height)
            .rev()
            .find(|&y| (0..g.width).any(|x| used(x, y)))
            .map_or(1, |y| y + 1);
        (w * BLOCK_W, h * BLOCK_H)
    }

    /// Palettes of [`text_tile`](Self::text_tile). The text of the game uses others.
    pub fn picture_palettes(rom: &Rom, index: usize) -> [Palette; 32] {
        let desc = TEXT_DESC + index.min(LEVEL_COUNT - 1) as u32 * 8;
        rom.palettes(TEXT_PALETTES + u32::from(rom.u16(desc + 4)))
    }

    /// 8x8 tile containing the pixel (`x`, `y`) of the picture that the original keeps in the
    /// layer of the text. Only the opening scene uses it.
    pub fn text_tile(rom: &Rom, index: usize, x: i32, y: i32) -> Tile {
        let desc = TEXT_DESC + index.min(LEVEL_COUNT - 1) as u32 * 8;
        let Some(b) =
            grid(rom, desc, TEXT_MAP, 1).block(x.div_euclid(BLOCK_W), y.div_euclid(BLOCK_H))
        else {
            return Tile::EMPTY;
        };
        let (cx, cy) = (x.rem_euclid(BLOCK_W) / 8, y.rem_euclid(BLOCK_H) / 8);
        let piece = (cx / 2 * 16 + cy / 2) as u32;
        let piece = TEXT_PIECES + u32::from(rom.u16(TEXT_BLOCKS + b * 0x300 + piece * 2));
        // From the top, by columns.
        let at = piece + (cx % 2 * 2 + 1 - cy % 2) as u32 * 4;
        Tile {
            code: rom.u16(at).wrapping_add(0x2000),
            attr: rom.u16(at + 2),
        }
    }

    /// Front tile containing the world pixel (`x`, `y`).
    pub fn front_tile(&self, x: i32, y: i32) -> Tile {
        let Some(b) = self
            .front
            .block(x.div_euclid(BLOCK_W), y.div_euclid(BLOCK_H))
        else {
            return Tile::EMPTY;
        };
        let (cx, cy) = (x.rem_euclid(BLOCK_W) / 16, y.rem_euclid(BLOCK_H) / 16);
        tile_at(
            &self.front_blocks,
            b as usize * 0x600 + (cx * 16 + cy) as usize * 4,
            0x2000,
        )
    }

    /// Back tile containing the pixel (`x`, `y`) of the backdrop.
    pub fn back_tile(&self, x: i32, y: i32) -> Tile {
        let Some(b) = self
            .back
            .block(x.div_euclid(BLOCK_W), y.div_euclid(BLOCK_H))
        else {
            return Tile::EMPTY;
        };
        let (cx, cy) = (x.rem_euclid(BLOCK_W) / 32, y.rem_euclid(BLOCK_H) / 32);
        tile_at(
            &self.back_blocks,
            b as usize * 0x180 + (cx * 8 + cy) as usize * 4,
            0x1000,
        )
    }

    /// Whether a solid point also stops sideways movement. Thin platforms do not.
    pub fn wall(&self, x: i32, y: i32) -> bool {
        self.front_tile(x, y).attr & 0x200 == 0 && self.solid(x, y)
    }

    /// Whether the world pixel is solid ground. The six high attribute bits of a front tile
    /// select a shape: 4-pixel wide columns, one bit per vertical pixel.
    pub fn solid(&self, x: i32, y: i32) -> bool {
        let shape = usize::from(self.front_tile(x, y).attr >> 10);
        let row = 15 - y.rem_euclid(16);
        let column = self.shapes[shape][((row & 8) / 2 + x.rem_euclid(16) / 4) as usize];
        column >> (row & 7) & 1 == 1
    }
}

/// Builds the program region of a tiny one-level ROM for tests in this workspace.
///
/// `tile(cx, cy)` gives the (code, attr) of each tile of a single block, which is repeated
/// over a map `width` blocks wide.
#[doc(hidden)]
pub fn synthetic_program(width: u8, tile: impl Fn(u32, u32) -> (u16, u16)) -> Vec<u8> {
    let mut p = vec![0u8; 0x10_0000];
    for desc in [FRONT_DESC, BACK_DESC] {
        p[desc as usize] = width;
        p[desc as usize + 1] = 1;
    }
    for x in 0..usize::from(width) {
        p[FRONT_MAP as usize + x * 2] = 2;
    }
    for cx in 0..24 {
        for cy in 0..16 {
            let (code, attr) = tile(cx, cy);
            let at = (FRONT_BLOCKS + 0x600 + (cx * 16 + cy) * 4) as usize;
            p[at..at + 2].copy_from_slice(&code.wrapping_sub(0x2000).to_be_bytes());
            p[at + 2..at + 4].copy_from_slice(&attr.to_be_bytes());
        }
    }
    // Shape 1: full block. Shapes 2 and 3: ramp rising 16 pixels over two tiles.
    let shapes: [[u8; 8]; 3] = [
        [0xFF; 8],
        [0, 0, 0, 0, 0xC0, 0xF0, 0xFC, 0xFF],
        [0xC0, 0xF0, 0xFC, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
    ];
    p[SHAPES as usize..SHAPES as usize + 24].copy_from_slice(shapes.as_flattened());
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        let p = synthetic_program(3, |cx, cy| match (cx, cy) {
            (_, 0) => (0x2005, 1 << 10),
            (4, 1) => (0x3601, 2 << 10 | 0x23),
            _ => (0x2000, 0),
        });
        Level::load(&Rom::from_regions(p, &[]), 0)
    }

    #[test]
    fn y_grows_upwards_and_blocks_repeat() {
        let l = level();
        assert_eq!(l.front_tile(0, 15).code, 0x2005);
        assert_eq!(l.front_tile(0, 16).code, 0x2000);
        assert_eq!(l.front_tile(384 + 64, 16).code, 0x3601);
        assert_eq!(l.front_tile(-1, 0), Tile::EMPTY);
        assert_eq!(l.front_tile(3 * 384, 0), Tile::EMPTY);
        assert_eq!(l.size(), (3 * 384, 256));
    }

    #[test]
    fn attributes_are_decoded() {
        let t = level().front_tile(64, 16);
        assert_eq!((t.palette(), t.flip_x(), t.flip_y()), (3, true, false));
        assert_eq!(t.ladder(), Some(LadderHalf::Left));
    }

    #[test]
    fn solidity_follows_the_shape() {
        let l = level();
        assert!(l.solid(10, 0) && l.solid(10, 15) && !l.solid(10, 16));
        // The ramp occupies x 64..80, y 16..32: low on the left, high on the right.
        assert!(l.solid(64, 17) && !l.solid(64, 18));
        assert!(l.solid(79, 23) && !l.solid(79, 24));
    }
}
