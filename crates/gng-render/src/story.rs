//! The story before the title, whose pictures are in the level with the map of the world.

use crate::{dim, scenery, shade, Frame, WIDTH};
use gng_core::{Game, StoryPlace, CASTLE_CAMERA, WOODS_CAMERA};
use gng_rom::{level::Tile, Palette};

/// The colors of a memory: these four palettes take the place of the ones of the woods.
const MEMORY: [(usize, u32); 4] = [(5, 0x8E44), (6, 0x8E64), (8, 0x8E84), (9, 0x8EA4)];
/// "THREE YEARS SINCE": tiles of the two lines, and where the first one is.
const YEARS: [(u32, u32); 2] = [(0x8BB6, 12), (0x8BD4, 6)];
const YEARS_Y: i32 = 80;
const TILE: i32 = 32;
const RED: [[u8; 3]; 3] = [[0xFF, 0, 0], [0xBB, 0, 0], [0x88, 0, 0]];

impl Frame {
    pub(crate) fn story(&mut self, game: &Game) {
        let Some(view) = game.story_view() else {
            return;
        };
        let (rom, world) = (game.rom(), game.world());
        let mut palettes = world.front_palettes;
        let camera = match view.place {
            StoryPlace::Years => {
                self.years(game, view.light);
                return;
            }
            StoryPlace::Castle => CASTLE_CAMERA,
            StoryPlace::Memory => {
                for (i, at) in MEMORY {
                    palettes[i] = rom.lit_palette(at);
                }
                WOODS_CAMERA
            }
            StoryPlace::Woods => WOODS_CAMERA,
        };
        dim(&mut palettes, view.light);
        self.surround();
        self.layer(
            camera,
            16,
            &palettes,
            |x, y| scenery::front_tile(world, camera.0, x, y),
            |c, r| rom.tile16_row(c, r),
        );
        let mut palettes = world.sprite_palettes;
        dim(&mut palettes, view.light);
        for sprite in view.sprites.into_iter().rev() {
            self.sprite(rom, &palettes, camera, sprite);
        }
    }

    fn years(&mut self, game: &Game, light: u32) {
        let mut palette = Palette::default();
        palette[1..4].copy_from_slice(&RED);
        for color in &mut palette {
            shade(color, light);
        }
        let palettes = [palette; 32];
        for (y, (at, count)) in (0..).zip(YEARS) {
            for i in 0..count {
                let code = game.rom().u16(at + 2 * i);
                let (x, y) = (i as i32 * TILE, YEARS_Y + y * TILE);
                debug_assert!(x < WIDTH as i32);
                self.tile(x, y, TILE, Tile { code, attr: 0 }, &palettes, |row| {
                    game.rom().tile32_row(code, row)
                });
            }
        }
    }
}
