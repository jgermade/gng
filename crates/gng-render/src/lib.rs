//! Software renderer: draws a [`Game`] into an RGBA frame of 384x224 pixels.

mod hud;
mod title;
mod town;

use gng_core::{Background, Game, Image, Phase, Sprite, DEMON_CAMERA, INTRO_CAMERA, LIGHT};
use gng_rom::{
    level::{Tile, LEVEL_COUNT},
    Level, Palette, Part, Rom, TRANSPARENT,
};

pub const WIDTH: usize = gng_core::SCREEN_W as usize;
pub const HEIGHT: usize = gng_core::SCREEN_H as usize;

/// The view is 256 pixels tall in world units; the screen shows its middle 224.
const HIDDEN_LINES: i32 = 16;

pub struct Frame {
    /// RGBA, row by row from the top.
    pub pixels: Vec<u8>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            pixels: vec![0xFF; WIDTH * HEIGHT * 4],
        }
    }
}

impl Frame {
    fn clear(&mut self) {
        for p in self.pixels.chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 0, 0, 0xFF]);
        }
    }

    /// Draws one row of palette indices, optionally mirrored.
    fn row(&mut self, x: i32, y: i32, pixels: &[u8], flip: bool, palette: &Palette) {
        if !(0..HEIGHT as i32).contains(&y) {
            return;
        }
        for i in 0..pixels.len() {
            let color = pixels[if flip { pixels.len() - 1 - i } else { i }];
            let px = x + i as i32;
            if color != TRANSPARENT && (0..WIDTH as i32).contains(&px) {
                let at = (y as usize * WIDTH + px as usize) * 4;
                self.pixels[at..at + 3].copy_from_slice(&palette[usize::from(color)]);
            }
        }
    }

    /// Draws a tile of `size` pixels whose rows come from `source`.
    fn tile<'a>(
        &mut self,
        x: i32,
        y: i32,
        size: i32,
        tile: Tile,
        palettes: &[Palette; 32],
        source: impl Fn(usize) -> &'a [u8],
    ) {
        for line in 0..size {
            let row = if tile.flip_y() { size - 1 - line } else { line } as usize;
            self.row(
                x,
                y + line,
                source(row),
                tile.flip_x(),
                &palettes[tile.palette()],
            );
        }
    }

    fn layer<'a>(
        &mut self,
        camera: (i32, i32),
        size: i32,
        palettes: &[Palette; 32],
        tile_at: impl Fn(i32, i32) -> Tile,
        source: impl Fn(u16, usize) -> &'a [u8],
    ) {
        let (cx, cy) = camera;
        for ty in cy.div_euclid(size)..=(cy + 256).div_euclid(size) {
            for tx in cx.div_euclid(size)..=(cx + WIDTH as i32).div_euclid(size) {
                let tile = tile_at(tx * size, ty * size);
                if tile != Tile::EMPTY {
                    let top = screen_y((ty + 1) * size, cy);
                    self.tile(tx * size - cx, top, size, tile, palettes, |row| {
                        source(tile.code, row)
                    });
                }
            }
        }
    }

    fn part(
        &mut self,
        rom: &Rom,
        x: i32,
        y: i32,
        part: Part,
        mirror: bool,
        palettes: &[Palette; 32],
    ) {
        let (w, h) = (i32::from(part.w), i32::from(part.h));
        let left = if mirror {
            x - part.x - w * 16
        } else {
            x + part.x
        };
        let flip = part.flip_x != mirror;
        for ty in 0..h {
            for tx in 0..w {
                // Big sprites wrap inside a 16-tile row of the sheet.
                let code = part.code & 0xFFF0 | (part.code + tx as u16) & 0xF;
                let code = Rom::sprite_tile(code.wrapping_add(ty as u16 * 16));
                let col = if flip { w - 1 - tx } else { tx };
                let row = if part.flip_y { h - 1 - ty } else { ty };
                for line in 0..16 {
                    let src = if part.flip_y { 15 - line } else { line } as usize;
                    self.row(
                        left + col * 16,
                        y + part.y + row * 16 + line,
                        rom.tile16_row(code, src),
                        flip,
                        &palettes[usize::from(part.palette)],
                    );
                }
            }
        }
    }

    fn sprite(&mut self, rom: &Rom, level: &Level, camera: (i32, i32), sprite: Sprite) {
        let (x, y) = (sprite.x - camera.0, screen_y(sprite.y, camera.1));
        let palettes = &level.sprite_palettes;
        match sprite.image {
            Image::Record(at) => {
                self.part(rom, x, y, rom.anim_frame(at).part, sprite.flip, palettes)
            }
            Image::Upside(table, frame) => {
                for mut part in rom.sprite_frame(table, frame).into_iter().rev() {
                    part.y = -part.y - i32::from(part.h) * 16;
                    part.flip_y = !part.flip_y;
                    self.part(rom, x, y, part, sprite.flip, palettes);
                }
            }
            Image::Figure(at) => {
                for part in rom.figure(at).into_iter().rev() {
                    self.part(rom, x, y, part, sprite.flip, palettes);
                }
            }
            // Earlier parts are in front.
            Image::Table(table, frame) => {
                for part in rom.sprite_frame(table, frame).into_iter().rev() {
                    self.part(rom, x, y, part, sprite.flip, palettes);
                }
            }
        }
    }

    /// The map of the world, unless the screen is black.
    fn world_map(&mut self, game: &Game) {
        let Some(view) = game.map_view() else { return };
        let (rom, world) = (game.rom(), game.world());
        self.layer(
            view.camera,
            16,
            &world.front_palettes,
            |x, y| world.front_tile(x, y),
            |c, r| rom.tile16_row(c, r),
        );
        if let Some((code, x, y)) = view.arthur {
            let part = Part {
                x: -8,
                y: -8,
                w: 1,
                h: 1,
                code,
                palette: 0,
                flip_x: false,
                flip_y: false,
            };
            let at = (x - view.camera.0, screen_y(y, view.camera.1));
            self.part(rom, at.0, at.1, part, false, &world.sprite_palettes);
        }
        if view.text {
            self.ready(game);
        }
    }

    /// The scene before the first stage, unless the screen is black.
    fn intro(&mut self, game: &Game) {
        let Some(view) = game.intro_view() else {
            return;
        };
        let (rom, world, camera) = (game.rom(), game.world(), INTRO_CAMERA);
        match view.background {
            Background::Garden => {
                let mut palettes = world.front_palettes;
                dim(&mut palettes, view.light);
                self.layer(
                    camera,
                    16,
                    &palettes,
                    |x, y| world.front_tile(x, y),
                    |c, r| rom.tile16_row(c, r),
                );
            }
            Background::Night => {}
            Background::Demon => {
                let index = LEVEL_COUNT - 1;
                let mut palettes = Level::picture_palettes(rom, index);
                dim(&mut palettes, view.light);
                self.layer(
                    DEMON_CAMERA,
                    8,
                    &palettes,
                    |x, y| Level::text_tile(rom, index, x, y),
                    |c, r| rom.tile8_row(c, r),
                );
            }
        }
        for sprite in view.sprites.into_iter().rev() {
            self.sprite(rom, world, camera, sprite);
        }
    }

    pub fn draw(&mut self, game: &Game) {
        let (rom, level, camera) = (game.rom(), game.level(), game.camera());
        self.clear();
        if game.phase() == Phase::Title {
            self.title(game);
            return;
        }
        if game.phase() == Phase::Intro {
            self.intro(game);
            return;
        }
        if game.phase() == Phase::Map {
            self.world_map(game);
            return;
        }
        // The backdrop scrolls at half speed.
        let back = (camera.0 / 2, camera.1 / 2);
        let first_level = game.level_index() == 0;
        let second_level = game.level_index() == 1;
        let time = game.phase_time();
        let mut back_palettes = level.back_palettes;
        let mut front_palettes = level.front_palettes;
        if first_level {
            flash(rom, &mut back_palettes, time);
            fade_clouds(&mut back_palettes, camera.0);
        } else if second_level {
            town::flow(&mut front_palettes, time);
        }
        self.layer(
            back,
            32,
            &back_palettes,
            |x, y| {
                let tile = level.back_tile(x, y);
                if second_level {
                    town::back_tile(rom, tile, x, y, time)
                } else {
                    tile
                }
            },
            |c, r| rom.tile32_row(c, r),
        );
        let opened = game.door_open();
        let gate = Gate::of_level(game.level_index());
        let front = |x, y| {
            let water = first_level && y == WATER_Y && x >= WATER_X;
            if water {
                water_tile(x, time)
            } else if let Some(tile) = gate.and_then(|g| g.tile(rom, x, y, opened)) {
                tile
            } else if second_level {
                town::front_tile(rom, level.front_tile(x, y), x, y, time)
            } else {
                level.front_tile(x, y)
            }
        };
        self.layer(camera, 16, &front_palettes, front, |c, r| {
            rom.tile16_row(c, r)
        });
        if second_level {
            let palettes = rom.palettes(town::FLAME_PALETTES);
            for (x, y, tile) in town::flames(rom, camera.0, time, game.door_open()) {
                let at = (x - camera.0, screen_y(y, camera.1));
                self.tile(at.0, at.1, 8, tile, &palettes, |row| {
                    rom.tile8_row(tile.code, row)
                });
            }
        }
        for sprite in game.sprites() {
            self.sprite(rom, level, camera, sprite);
        }
        // The original shows the rain instead of the text in one of every five frames.
        if game.pours() && game.phase_time().is_multiple_of(5) {
            self.rain(game);
        }
        self.hud(game);
    }
}

/// The river of the first level is not part of its map: it fills this row to the right end.
const WATER_X: i32 = 2736;
const WATER_Y: i32 = 16;

fn water_tile(x: i32, time: u32) -> Tile {
    const CODES: [[u16; 2]; 3] = [[0x224F, 0x2247], [0x2257, 0x2256], [0x225F, 0x225E]];
    let code = CODES[(time / 10 % 3) as usize][(x / 16 % 2) as usize];
    Tile { code, attr: 0x18 }
}

/// A gate behind a boss, made of large tiles.
struct Gate {
    patch: town::Patch,
    /// Left column and top row, in tiles.
    at: (i32, i32),
    columns: i32,
}

const FIRST_GATE: Gate = Gate {
    patch: town::Patch {
        first: 0x5_A356,
        step: 0xE4,
        rows: 8,
        bank: 0x2000,
    },
    at: (328, 11),
    columns: 7,
};
const THIRD_GATE: Gate = Gate {
    patch: town::Patch {
        first: 0x5_A8BC,
        step: 0x90,
        rows: 7,
        bank: 0x2000,
    },
    at: (281, 109),
    columns: 5,
};

impl Gate {
    fn of_level(index: usize) -> Option<&'static Self> {
        match index {
            0 => Some(&FIRST_GATE),
            3 => Some(&THIRD_GATE),
            _ => None,
        }
    }

    /// The gate falls apart when Arthur takes the key.
    fn tile(&self, rom: &Rom, x: i32, y: i32, opened: Option<u32>) -> Option<Tile> {
        const FRAMES: u32 = 6;
        let time = opened?.checked_sub(2)?;
        let (column, row) = (x.div_euclid(16) - self.at.0, self.at.1 - y.div_euclid(16));
        ((0..self.columns).contains(&column) && (0..self.patch.rows).contains(&row)).then(|| {
            self.patch
                .tile(rom, (time / 8).min(FRAMES - 1), column, row)
        })
    }
}

/// Lightning is painted in the clouds with dark colors that light up for five frames.
fn flash(rom: &Rom, palettes: &mut [Palette; 32], time: u32) {
    const PERIOD: u32 = 290;
    const FRAMES: u32 = 5;
    /// Bytes between the palettes of consecutive frames.
    const STEP: u32 = 0x26;
    /// Start of each flash, palette, and address of its colors in the first frame.
    const FLASHES: [(u32, usize, u32); 4] = [
        (82, 7, 0x5_6522),
        (177, 7, 0x5_6522),
        (212, 5, 0x5_6522),
        (277, 6, 0x5_6614),
    ];
    for (start, palette, colors) in FLASHES {
        let frame = (time % PERIOD).wrapping_sub(start);
        if frame < FRAMES {
            palettes[palette] = rom.palette(colors + frame * STEP);
        }
    }
}

/// The storm clouds of the first level darken before their map ends.
fn fade_clouds(palettes: &mut [Palette; 32], camera_x: i32) {
    let darkness = (camera_x - 2130).clamp(0, 232);
    for channel in palettes[4..8].as_flattened_mut().as_flattened_mut() {
        *channel = (i32::from(*channel) * (348 - darkness) / 348) as u8;
    }
}

/// Each color of the hardware has a brightness. The lowest one is a third of the highest.
fn shade(color: &mut [u8; 3], light: u32) {
    for channel in color {
        *channel = (u32::from(*channel) * (LIGHT + 2 * light) / (3 * LIGHT)) as u8;
    }
}

fn dim(palettes: &mut [Palette; 32], light: u32) {
    for color in palettes.as_flattened_mut() {
        shade(color, light);
    }
}

/// Screen line of a world height.
fn screen_y(y: i32, camera_y: i32) -> i32 {
    256 - HIDDEN_LINES - (y - camera_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_clipped_and_skip_transparent_pixels() {
        let mut f = Frame::default();
        f.clear();
        let mut palette = [[0; 3]; 16];
        palette[1] = [9, 8, 7];
        f.row(-1, 0, &[1, 1, TRANSPARENT, 1], false, &palette);
        assert_eq!(f.pixels[..12], [9, 8, 7, 255, 0, 0, 0, 255, 9, 8, 7, 255]);
        f.row(0, -1, &[1], false, &palette);
        f.row(WIDTH as i32 - 1, HEIGHT as i32 - 1, &[1, 1], true, &palette);
        assert_eq!(f.pixels[f.pixels.len() - 4..], [9, 8, 7, 255]);
    }

    #[test]
    fn clouds_fade_to_a_third() {
        let mut p = [[[90; 3]; 16]; 32];
        fade_clouds(&mut p, 0);
        assert_eq!(p[5][3], [90; 3]);
        fade_clouds(&mut p, 5000);
        assert_eq!((p[5][3], p[8][3]), ([30; 3], [90; 3]));
    }

    #[test]
    fn the_world_origin_is_below_the_visible_area() {
        assert_eq!(screen_y(0, 0), HEIGHT as i32 + 16);
        assert_eq!(screen_y(16, 0), HEIGHT as i32);
    }
}
