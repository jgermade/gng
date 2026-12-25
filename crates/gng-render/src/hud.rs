//! Text layer: score, time, lives and messages, with the original font.

use crate::{Frame, WIDTH};
use gng_core::{blinks, Game, Phase, Weapon, EXTRA_LIVES};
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
        let wider = (self.width - WIDTH) as i32;
        self.next_layer();
        // On a wider screen each part stays at its side.
        self.spread(wider / 2);
        self.text(game, 20, 2, "TOP SCORE", LABEL);
        self.text(game, 20, 3, &format!("{:>9}", hud.best), NUMBER);
        self.spread(0);
        self.text(game, 2, 2, "PLAYER-1", LABEL);
        self.text(game, 2, 3, &format!("{:>8}", hud.score), NUMBER);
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
        self.center();
        self.weapon(game);
        self.spread(wider);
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
        self.center();
        match game.phase() {
            Phase::Ready if game.phase_time() > 20 => self.centered(game, 18, "READY GO", BOX),
            Phase::Demo if blinks(game.phase_time()) => {
                self.centered(game, 19, "PRESS START BUTTON", LABEL);
            }
            Phase::Play if game.key_waits() => {
                self.text(game, 19, 11, "TAKE A KEY", LABEL);
                // Only the text of the second stage has this space.
                if game.level_index() != 1 {
                    self.text(game, 17, 12, "FOR COMING IN!", LABEL);
                } else {
                    self.text(game, 16, 12, "FOR COMING IN !", LABEL);
                }
                if (game.phase_time() / 4).is_multiple_of(2) {
                    self.arrow(game, 22, 14);
                }
            }
            Phase::Clear => {
                if game.level_index() != 1 {
                    self.text(game, 18, 11, "CLEAR BONUS!", LABEL);
                } else {
                    self.text(game, 17, 11, "CLEAR BONUS !", LABEL);
                }
                self.text(game, 26, 13, "5000", NUMBER);
                if game.left() && game.next_level().is_none() {
                    self.centered(game, 16, "THE NEXT STAGE IS NOT READY YET", LABEL);
                }
            }
            _ => {}
        }
    }

    /// The weapon and the magic that it has.
    pub(crate) fn weapon(&mut self, game: &Game) {
        self.next_element();
        let hud = game.hud();
        self.weapon_box(game, hud.weapon, hud.magic.and_then(|m| m.full()));
        if let Some(charge) = hud.magic {
            self.magic_bar(game, charge.lights());
        }
    }

    /// Text over the map of the world.
    pub(crate) fn ready(&mut self, game: &Game) {
        self.centered(game, 11, "PLAYER ONE READY", BOX);
    }

    /// Points to the door.
    fn arrow(&mut self, game: &Game, col: i32, row: i32) {
        for dy in 0..2 {
            for dx in 0..4 {
                let code = 0x2624 + (dy * 16 + dx) as u16;
                self.cell(game, col + dx, row + dy, code, LABEL);
            }
        }
    }

    /// Covers the screen with rain.
    pub(crate) fn rain(&mut self, game: &Game) {
        const PALETTE: u16 = 6;
        self.next_layer();
        self.spread(0);
        let phase = game.phase_time() / 10 % 4;
        for row in 0..32 {
            for col in 0..=self.width as i32 / 8 {
                let across = (col + row / 4 * 4) as u16 + phase as u16 * 4;
                let code = 0x2200 + row as u16 % 4 * 16 + across % 16;
                self.cell(game, col, row, code, PALETTE);
            }
        }
    }

    /// Sixteen lights that end at the weapon box, bigger the closer they are to it.
    fn magic_bar(&mut self, game: &Game, lights: usize) {
        const FIRST: i32 = 6;
        const ON: [u16; 16] = [
            0x84, 0x84, 0x85, 0x85, 0x86, 0x86, 0x87, 0x87, 0x88, 0x88, 0x88, 0x88, 0x89, 0x88,
            0x88, 0x88,
        ];
        const OFF: [u16; 16] = [
            0x8A, 0x8A, 0x8B, 0x8B, 0x8C, 0x8C, 0x8D, 0x8D, 0x8E, 0x8E, 0x8E, 0x8E, 0x8F, 0x8F,
            0x8F, 0x8F,
        ];
        for i in 0..16 {
            let code = 0x2500 + if i < lights { ON[i] } else { OFF[i] };
            self.cell(game, FIRST + i as i32, 27, code, BOX);
            self.cell(game, FIRST + i as i32, 28, code + 0x10, BOX);
        }
    }

    /// The weapon, or its spell if the bar has been full for `full` frames.
    fn weapon_box(&mut self, game: &Game, weapon: Option<Weapon>, full: Option<u32>) {
        if let (Some(weapon), Some(time)) = (weapon, full) {
            // Three pictures, each with its own frame of the box. Codes of the first corner.
            let (icon, palette) = match weapon {
                Weapon::Lance => (0x260A, 2),
                Weapon::Dagger => (0x25CA, BOX),
                Weapon::Fire => (0x25C4, FACE),
                Weapon::Sword => (0x25A4, 3),
                Weapon::Axe => (0x25AA, 2),
                Weapon::Disc => (0x25EA, FACE),
                // It has no magic.
                Weapon::Cannon => return,
            };
            let turn = (time % 3) as u16;
            let (left, right, base) = [
                ([0x25C1, 0x25D1], [0x2592, 0x25A2], 0x25B0),
                ([0x25C0, 0x25D0], [0x25C2, 0x25D2], 0x25E0),
                ([0x25F0, 0x2600], [0x25F2, 0x2602], 0x2610),
            ][turn as usize];
            for col in 0..4 {
                self.cell(game, 22 + col, 26, 0x2580 + col as u16, BOX);
                self.cell(game, 22 + col, 29, base + [0, 1, 1, 2][col as usize], BOX);
            }
            for row in 0..2 {
                self.cell(game, 22, 27 + row, left[row as usize], BOX);
                self.cell(game, 25, 27 + row, right[row as usize], BOX);
                for col in 0..2 {
                    let code = icon + turn * 2 + row as u16 * 16 + col as u16;
                    self.cell(game, 23 + col, 27 + row, code, palette);
                }
            }
            return;
        }
        let rows: [[u16; 4]; 4] = [
            [0x2580, 0x2581, 0x2582, 0x2583],
            [0x2590, 0, 0, 0x2592],
            [0x25A0, 0, 0, 0x25A2],
            [0x25B0, 0x25B1, 0x25B1, 0x25B2],
        ];
        // 2x2 cells for every weapon, spread over the font, and their palettes.
        let icon = weapon.map(|w| match w {
            Weapon::Lance => (0x25E5, BOX),
            Weapon::Dagger => (0x25E3, 0),
            Weapon::Fire => (0x2605, FACE),
            Weapon::Sword => (0x2603, 3),
            Weapon::Axe => (0x2607, 3),
            Weapon::Disc => (0x2622, 0),
            Weapon::Cannon => (0x25E7, 3),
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

    pub(crate) fn title_text(&mut self, game: &Game, blink: bool) {
        if blink {
            self.centered(game, 17, "PRESS START BUTTON", LABEL);
        }
        for (row, (name, points)) in ["1ST BONUS", "2ND BONUS", "AND EVERY"]
            .into_iter()
            .zip(EXTRA_LIVES)
            .enumerate()
        {
            let row = 20 + 2 * row as i32;
            self.text(game, 15, row, name, LABEL);
            self.text(game, 26, row, &points.to_string(), NUMBER);
            self.text(game, 32, row, "PTS", LABEL);
        }
        // This is the copyright sign in the font.
        self.text(game, 18, 27, "} CAPCOM 1988", FACE);
        self.title_footer(game);
    }

    /// The last line of the title, where the original has the credits.
    pub(crate) fn title_footer(&mut self, game: &Game) {
        self.text(game, 1, 29, "NEW ENGINE", BOX);
        let name = match game.stage_number() {
            None => format!("EXPLORE MAP {}", game.level_index()),
            Some(n) => format!("SELECT STAGE {n}"),
        };
        self.text(game, 47 - name.len() as i32, 29, &name, BOX);
    }
}
