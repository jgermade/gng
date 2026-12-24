//! Text layer: score, time, lives and messages, with the original font.

use crate::{Frame, WIDTH};
use gng_core::{Game, Phase, Weapon};
use gng_rom::level::Tile;

const LABEL: u16 = 2;
const NUMBER: u16 = 3;
const BOX: u16 = 1;
const FACE: u16 = 4;

/// Letters use their ASCII code; digits and symbols have their own places in the font.
fn glyph(c: char, digits: bool) -> u16 {
    match c {
        '0'..='9' if digits => 0x2400 + (c as u16 - '0' as u16),
        ':' if digits => 0x243A,
        _ => 0x2400 + c as u16,
    }
}

impl Frame {
    fn cell(&mut self, game: &Game, col: i32, row: i32, code: u16, palette: u16) {
        let tile = Tile {
            code,
            attr: palette,
        };
        let palettes = &game.level().text_palettes;
        self.tile(col * 8, row * 8 - 16, 8, tile, palettes, |y| {
            game.rom().tile8_row(code, y)
        });
    }

    fn text(&mut self, game: &Game, col: i32, row: i32, text: &str, palette: u16) {
        for (i, c) in text.chars().enumerate().filter(|(_, c)| *c != ' ') {
            self.cell(
                game,
                col + i as i32,
                row,
                glyph(c, palette == NUMBER),
                palette,
            );
        }
    }

    fn centered(&mut self, game: &Game, row: i32, text: &str, palette: u16) {
        self.text(
            game,
            (WIDTH as i32 / 8 - text.len() as i32) / 2,
            row,
            text,
            palette,
        );
    }

    pub(crate) fn hud(&mut self, game: &Game) {
        let hud = game.hud();
        self.text(game, 2, 2, "PLAYER-1", LABEL);
        self.text(game, 2, 3, &format!("{:>8}", hud.score), NUMBER);
        self.text(game, 20, 2, "TOP SCORE", LABEL);
        self.text(game, 20, 3, &format!("{:>9}", hud.best), NUMBER);
        if !game.is_exploration() {
            // Frame of the time box: codes run in three columns.
            for (row, base) in [(4, 0x262D), (5, 0x263D)] {
                self.cell(game, 1, row, base, LABEL);
                self.cell(game, 6, row, base + 2, LABEL);
            }
            for (col, code) in [
                (1, 0x264D),
                (2, 0x264E),
                (3, 0x264E),
                (4, 0x264E),
                (5, 0x264E),
                (6, 0x264F),
            ] {
                self.cell(game, col, 6, code, LABEL);
            }
            self.text(game, 2, 4, "TIME", BOX);
            self.text(
                game,
                2,
                5,
                &format!("{}:{:02}", hud.seconds / 60, hud.seconds % 60),
                NUMBER,
            );
        }
        self.weapon_box(game, hud.weapon);
        for life in 0..hud.lives.min(5) as i32 {
            for (dx, dy, code) in [
                (0, 0, 0x2620),
                (1, 0, 0x2621),
                (0, 1, 0x2630),
                (1, 1, 0x2631),
            ] {
                self.cell(game, 45 - life * 2 + dx, 28 + dy, code, FACE);
            }
        }
        match game.phase() {
            Phase::Ready if game.phase_time() > 20 => self.centered(game, 18, "READY GO", BOX),
            Phase::Clear => {
                self.centered(game, 12, "STAGE CLEAR", BOX);
                self.centered(game, 15, "THE NEXT STAGE IS NOT READY YET", LABEL);
            }
            Phase::GameOver => self.centered(game, 14, "GAME OVER", BOX),
            _ => {}
        }
    }

    /// Covers the screen with rain.
    pub(crate) fn rain(&mut self, game: &Game) {
        const PALETTE: u16 = 6;
        let phase = game.phase_time() / 10 % 4;
        for row in 0..32 {
            for col in 0..WIDTH as i32 / 8 {
                let across = (col + row / 4 * 4) as u16 + phase as u16 * 4;
                let code = 0x2200 + row as u16 % 4 * 16 + across % 16;
                self.cell(game, col, row, code, PALETTE);
            }
        }
    }

    fn weapon_box(&mut self, game: &Game, weapon: Option<Weapon>) {
        let rows: [[u16; 4]; 4] = [
            [0x2580, 0x2581, 0x2582, 0x2583],
            [0x2590, 0, 0, 0x2592],
            [0x25A0, 0, 0, 0x25A2],
            [0x25B0, 0x25B1, 0x25B1, 0x25B2],
        ];
        // 2x2 cells for every weapon, spread over the font, and their palettes.
        let icon = weapon.map(|w| match w {
            Weapon::Lance => (0x25E5, BOX),
            Weapon::Dagger => (0x25E3, BOX),
            Weapon::Fire => (0x2605, FACE),
            Weapon::Sword => (0x2603, BOX),
            Weapon::Axe => (0x2607, BOX),
            Weapon::Disc => (0x2622, 0),
        });
        for (r, codes) in rows.iter().enumerate() {
            for (c, &code) in codes.iter().enumerate() {
                let (code, palette) = match (code, icon) {
                    (0, None) => continue,
                    (0, Some((icon, palette))) => {
                        (icon + (r as u16 - 1) * 16 + c as u16 - 1, palette)
                    }
                    _ => (code, BOX),
                };
                self.cell(game, 22 + c as i32, 26 + r as i32, code, palette);
            }
        }
    }

    pub(crate) fn title(&mut self, game: &Game) {
        self.centered(game, 9, "GHOULS N GHOSTS", BOX);
        self.centered(game, 11, "NEW ENGINE", LABEL);
        if (game.phase_time() / 32).is_multiple_of(2) {
            self.centered(game, 18, "PRESS START", BOX);
        }
        let name = match game.level_index() {
            0 => "STAGE 1".to_string(),
            n => format!("EXPLORE MAP {n}"),
        };
        self.centered(game, 21, &name, LABEL);
        self.centered(game, 23, "LEFT OR RIGHT TO CHOOSE", LABEL);
    }
}
