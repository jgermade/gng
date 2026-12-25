//! Software renderer: draws a [`Game`] into an RGBA frame of 384x224 pixels.

mod hud;
mod over;
mod story;
mod title;
mod town;

use gng_core::{
    advice::TILE, stage6, Background, EndingView, Game, Image, ParadeView, Phase, Sprite,
    COUPLE_CAMERA, DEMON_CAMERA, ENDING_CAMERA, FACE_CAMERA, INTRO_CAMERA, LIGHT,
};
use gng_rom::{
    level::{Tile, LEVEL_COUNT},
    Letter, Level, Palette, Part, Rom, TRANSPARENT,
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
        for p in self.pixels.as_chunks_mut::<4>().0 {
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

    fn sprite(&mut self, rom: &Rom, palettes: &[Palette; 32], camera: (i32, i32), sprite: Sprite) {
        let (x, y) = (sprite.x - camera.0, screen_y(sprite.y, camera.1));
        let (mut palettes, mut stone) = (palettes, *palettes);
        if matches!(sprite.image, Image::Table(BRIDGE, _)) {
            stone[BRIDGE_PALETTE.0] = rom.palette(BRIDGE_PALETTE.1);
            palettes = &stone;
        }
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
            Image::Painted(at) => {
                for part in rom.painted_figure(at).into_iter().rev() {
                    self.part(rom, x, y, part, sprite.flip, palettes);
                }
            }
            Image::Centered(at) => {
                for part in rom.centered_figure(at).into_iter().rev() {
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
            self.sprite(rom, &world.sprite_palettes, camera, sprite);
        }
    }

    /// The scenes after the last boss.
    fn ending(&mut self, game: &Game) {
        let (rom, level) = (game.rom(), game.level());
        match game.ending_view() {
            None => {}
            Some(EndingView::Scene {
                light,
                sprites,
                text,
            }) => {
                self.golden_floor(rom, level, ENDING_CAMERA, light);
                let mut palettes = level.sprite_palettes;
                for color in &mut palettes[ARTHUR_PALETTE] {
                    shade(color, light);
                }
                for sprite in sprites.into_iter().rev() {
                    self.sprite(rom, &palettes, ENDING_CAMERA, sprite);
                }
                let mut palettes = level.text_palettes;
                palettes[STORY_COLOR.0][STORY_COLOR.1] = STORY_COLOR.2;
                dim(&mut palettes, light);
                self.message(rom, &text, &palettes);
            }
            Some(EndingView::Picture { light, letters }) => {
                let world = game.world();
                let mut palettes = world.back_palettes;
                dim(&mut palettes, light);
                palettes[END_PALETTE] = [[0; 3]; 16];
                if letters > 0 {
                    palettes[END_PALETTE][1..4].copy_from_slice(&END_COLORS);
                    for color in &mut palettes[END_PALETTE] {
                        shade(color, letters);
                    }
                }
                self.layer(
                    COUPLE_CAMERA,
                    32,
                    &palettes,
                    |x, y| world.back_tile(x, y),
                    |c, r| rom.tile32_row(c, r),
                );
                let index = LEVEL_COUNT - 1;
                let mut palettes = Level::picture_palettes(rom, index);
                dim(&mut palettes, light);
                self.layer(
                    FACE_CAMERA,
                    8,
                    &palettes,
                    |x, y| Level::text_tile(rom, index, x, y),
                    |c, r| rom.tile8_row(c, r),
                );
            }
        }
    }

    /// The old man, or the lady, in front of the stage.
    fn advice(&mut self, game: &Game) {
        let (rom, level, camera) = (game.rom(), game.level(), game.camera());
        let view = game.advice_view();
        let mut palettes = level.front_palettes;
        dim(&mut palettes, view.place);
        self.layer(
            camera,
            16,
            &palettes,
            |x, y| level.front_tile(x, y),
            |c, r| rom.tile16_row(c, r),
        );
        let mut palettes = [rom.palette(view.palette()); 32];
        dim(&mut palettes, view.light);
        for (row, column) in (0..8).flat_map(|r| (0..12).map(move |c| (r, c))) {
            let tile = view.tile(column, row);
            if tile != Tile::EMPTY {
                let (x, y) = (column as i32 * TILE, row as i32 * TILE - HIDDEN_LINES);
                self.tile(x, y, TILE, tile, &palettes, |line| {
                    rom.tile32_row(tile.code, line)
                });
            }
        }
        for sprite in game.sprites() {
            self.sprite(rom, &level.sprite_palettes, camera, sprite);
        }
        let mut palettes = level.text_palettes;
        palettes[STORY_COLOR.0][STORY_COLOR.1] = STORY_COLOR.2;
        dim(&mut palettes, view.light);
        self.message(rom, &view.text, &palettes);
    }

    fn message(&mut self, rom: &Rom, letters: &[Letter], palettes: &[Palette; 32]) {
        for Letter { column, row, tile } in letters {
            let (x, y) = (i32::from(*column) * 8, i32::from(*row) * 8 - HIDDEN_LINES);
            self.tile(x, y, 8, *tile, palettes, |line| {
                rom.tile8_row(tile.code, line)
            });
        }
    }

    /// What is over a scene of the parade: the weapon, and then a frame and a name.
    fn parade(&mut self, game: &Game, view: &ParadeView) {
        if !view.framed {
            // Nobody plays the scene of the princess.
            if !game.is_exploration() {
                self.weapon(game);
            }
            return;
        }
        let (left, right) = (FRAME.0 * 4, (WIDTH - FRAME.0) * 4);
        for (y, line) in self
            .pixels
            .as_chunks_mut::<{ WIDTH * 4 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let end = if y < HEIGHT - FRAME.1 { left } else { right };
            line[..end].as_chunks_mut::<4>().0.fill(BLACK);
            line[right..].as_chunks_mut::<4>().0.fill(BLACK);
        }
        self.message(game.rom(), &view.name, &game.level().text_palettes);
    }

    fn golden_floor(&mut self, rom: &Rom, level: &Level, camera: (i32, i32), light: u32) {
        let mut palettes = level.front_palettes;
        dim(&mut palettes, light);
        self.layer(camera, 16, &palettes, stage6::golden_tile, |c, r| {
            rom.tile16_row(c, r)
        });
    }

    pub fn draw(&mut self, game: &Game) {
        let (rom, level, camera) = (game.rom(), game.level(), game.camera());
        self.clear();
        if game.is_black() {
            return;
        }
        if game.phase() == Phase::Story {
            self.story(game);
            return;
        }
        if game.phase() == Phase::Title {
            self.title(game);
            return;
        }
        if game.phase() == Phase::Intro {
            self.intro(game);
            return;
        }
        if game.phase() == Phase::Advice {
            self.advice(game);
            return;
        }
        if game.phase() == Phase::Ending {
            self.ending(game);
            return;
        }
        if Self::is_burnt(game) {
            return;
        }
        if game.phase() == Phase::GameOver && game.finished() {
            self.game_over(game);
            return;
        }
        if game.phase() == Phase::Map {
            self.world_map(game);
            return;
        }
        if matches!(game.phase(), Phase::Name | Phase::Ranking | Phase::Continue) {
            self.after_game(game);
            return;
        }
        let parade = match game.phase() {
            Phase::Parade => match game.parade_view() {
                Some(view) => Some(view),
                None => return,
            },
            _ => None,
        };
        // The backdrop scrolls at half speed.
        let back = if game.level_index() == FOURTH_LEVEL {
            crystal_back(camera)
        } else {
            (camera.0 / 2, camera.1 / 2)
        };
        let shift = parade.as_ref().map_or((0, 0), |v| v.shift);
        let back = (back.0 + shift.0, back.1 + shift.1);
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
        let shell_dead = game.shell_dead();
        if game.level_index() == FOURTH_LEVEL {
            shimmer(rom, &mut front_palettes, time);
            if camera.0 >= CAVE_X {
                let glow = [0, 1, 2, 3, 2, 1][(time / 16 % 6) as usize];
                back_palettes[2] = rom.palette(0x6_0B88 + glow * 0x20);
            }
            if let Some(dead) = shell_dead {
                fade_shell(&mut front_palettes[SHELL_PALETTE], dead);
                for palette in &mut back_palettes {
                    fade_shell(palette, dead);
                }
            }
        }
        if let Some(dead) = game.last_boss_dead() {
            for palette in back_palettes.iter_mut().chain(&mut front_palettes) {
                fade_out(palette, dead, 0);
            }
        }
        if let Some(view) = &parade {
            dim(&mut back_palettes, LIGHT - view.darkness);
            dim(&mut front_palettes, LIGHT - view.darkness);
        }
        let shell_gone = shell_dead.is_some_and(|dead| dead >= SHELL_FADES);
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
            } else if let Some(floor) = game.broken_floor() {
                floor.tile(level.front_tile(x, y), x, y)
            } else {
                let tile = level.front_tile(x, y);
                // The wood behind the shell repeats, so it can be taken from beside it.
                let was_shell = BEHIND_SHELL.0.contains(&x) && BEHIND_SHELL.1.contains(&y);
                if shell_gone && was_shell {
                    level.front_tile(WOOD.0 + (x - WOOD.0) % WOOD.1, y)
                } else {
                    tile
                }
            }
        };
        let back_tile = |x, y| {
            let tile = level.back_tile(x, y);
            if second_level {
                town::back_tile(rom, tile, x, y, time)
            } else {
                tile
            }
        };
        let swapped = game.level_index() == FOURTH_LEVEL && over_water(camera);
        for is_back in [!swapped, swapped] {
            if !is_back {
                self.layer(camera, 16, &front_palettes, front, |c, r| {
                    rom.tile16_row(c, r)
                });
            } else if !(swapped && shell_gone) {
                self.layer(back, 32, &back_palettes, back_tile, |c, r| {
                    rom.tile32_row(c, r)
                });
            }
        }
        if second_level {
            let mut palettes = rom.palettes(town::FLAME_PALETTES);
            dim(
                &mut palettes,
                LIGHT - parade.as_ref().map_or(0, |v| v.darkness),
            );
            for (x, y, tile) in town::flames(rom, camera.0, time, game.door_open()) {
                let at = (x - camera.0, screen_y(y, camera.1));
                self.tile(at.0, at.1, 8, tile, &palettes, |row| {
                    rom.tile8_row(tile.code, row)
                });
            }
        }
        if game.last_boss_dead().is_some_and(|dead| dead >= GOLDEN) {
            self.golden_floor(rom, level, camera, 0);
        }
        let mut palettes = level.sprite_palettes;
        if let Some(dead) = game.last_boss_dead() {
            for i in DARKENED {
                fade_out(&mut palettes[i], dead, 60);
            }
        }
        for sprite in game.sprites() {
            self.sprite(rom, &palettes, camera, sprite);
        }
        if let Some(view) = parade {
            self.parade(game, &view);
            return;
        }
        // The original shows the rain instead of the text in one of every five frames.
        if game.pours() && game.phase_time().is_multiple_of(5) {
            self.rain(game);
        }
        self.hud(game);
        if game.phase() == Phase::GameOver {
            self.game_over(game);
        }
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

const FOURTH_GATE: Gate = Gate {
    patch: town::Patch {
        first: 0x5_AC2A,
        step: 0xE4,
        rows: 8,
        bank: 0x2000,
    },
    at: (256, 10),
    columns: 7,
};

impl Gate {
    fn of_level(index: usize) -> Option<&'static Self> {
        match index {
            0 => Some(&FIRST_GATE),
            3 => Some(&THIRD_GATE),
            FOURTH_LEVEL => Some(&FOURTH_GATE),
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

/// Number of the fourth stage in the ROM.
const FOURTH_LEVEL: usize = 5;
/// Its backdrop glows after the forest.
const CAVE_X: i32 = 1300;
/// The shell of its boss has a palette for itself.
const SHELL_PALETTE: usize = 15;
/// The bridge that the shell leaves, and the palette that it brings.
const BRIDGE: u32 = 0x4_3868;
const BRIDGE_PALETTE: (usize, u32) = (5, 0x4_36E8);
/// Where the wood appears when the shell is gone.
const BEHIND_SHELL: (std::ops::Range<i32>, std::ops::Range<i32>) = (3520..4048, 32..176);
/// A part of the wood that can be seen from the beginning, and its width.
const WOOD: (i32, i32) = (3392, 128);
/// Frames that the shell takes to disappear once it is dead.
const SHELL_FADES: u32 = 210;

/// The water of the fourth stage and the light in its crystals change colors.
fn shimmer(rom: &Rom, palettes: &mut [Palette; 32], time: u32) {
    /// The first color of the water lasts longer.
    const REST: u32 = 25;
    let wave = (time % (REST + 36)).saturating_sub(REST) / 6;
    palettes[3] = rom.palette(0x5_C348 + wave * 0x20);
    let glow = [2, 3, 2, 1, 0, 1][(time / 4 % 6) as usize];
    palettes[4] = rom.palette(0x5_C424 + glow * 0x40);
    palettes[5] = rom.palette(0x5_C444 + glow * 0x40);
    for (i, late) in [(28, 3), (29, 13), (30, 5)] {
        palettes[i] = rom.palette(0x5_DFB4 + (time + late) / 6 % 3 * 0x20);
    }
}

/// Whether the view shows the water of the fourth stage. The cracks and ends of the shell are
/// in the layer of the backdrop, which then goes in front and moves with the level.
fn over_water((x, y): (i32, i32)) -> bool {
    x >= 3090 && y < 600
}

/// The backdrop of the fourth stage is higher than others.
fn crystal_back(camera: (i32, i32)) -> (i32, i32) {
    if over_water(camera) {
        (camera.0 - 1536, camera.1 + 160)
    } else {
        (camera.0 / 2, camera.1 / 2 + 128)
    }
}

/// Black sides and bottom of the scenes of the parade.
const FRAME: (usize, usize) = (32, 32);
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// The floor of the last boss is another one when it is already dark, this long after his death.
const GOLDEN: u32 = 200;
/// Palette of the letters of the last picture, and its colors, which are not in the ROM.
const END_PALETTE: usize = 8;
const END_COLORS: [[u8; 3]; 3] = [[255, 0, 0], [221, 0, 0], [136, 0, 0]];

/// Palettes of the sprites that get darker when the last boss dies: Arthur and the body of the
/// boss, but not the fire.
const DARKENED: [usize; 2] = [ARTHUR_PALETTE, 23];
const ARTHUR_PALETTE: usize = 0;
/// The only color of the texts that is another one in the story: palette, place and value.
const STORY_COLOR: (usize, usize, [u8; 3]) = (2, 3, [136, 102, 0]);

/// When the last boss dies everything goes dark, down to some light in 1/200.
fn fade_out(palette: &mut Palette, time: u32, least: i32) {
    let light = (200 - (time.saturating_sub(10) as i32).min(200)).max(least);
    for channel in palette.iter_mut().flatten() {
        *channel = (i32::from(*channel) * light / 200) as u8;
    }
}

/// The dead shell gets darker, down to a third.
fn fade_shell(palette: &mut Palette, time: u32) {
    let light = 1000 - 635 * time.min(SHELL_FADES) / SHELL_FADES;
    for channel in palette.as_flattened_mut() {
        *channel = (u32::from(*channel) * light / 1000) as u8;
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
