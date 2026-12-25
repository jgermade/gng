//! The difficulty with the real ROM, given by the `GNG_ROM` environment variable. Without it these
//! tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Game, Image, Input, Phase};
use gng_rom::Rom;

const LEVELS: [usize; 6] = [0, 1, 3, 5, 7, 9];
/// Frames until the game cannot be harder.
const HARDEST: u32 = 20_000;

fn game(level: usize) -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    for _ in 0..20 {
        if game.level_index() == level {
            break;
        }
        game.step(Input(0));
        game.step(Input(Input::RIGHT));
    }
    assert_eq!(game.level_index(), level);
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

/// Highest speed of the reapers that walk near a place, in pixels per 100 frames.
fn fastest_reaper(game: &mut Game, x: i32, y: i32) -> i32 {
    const SPAN: i32 = 50;
    let walks = |i: Image| matches!(i, Image::Table(0x7_0408, 0..=2));
    // Where each one was seen first, where it is, and for how long.
    let mut tracks: Vec<(i32, i32, i32)> = Vec::new();
    let mut best = 0;
    for _ in 0..1500 {
        game.protect(9);
        game.hang(x, y);
        game.step(Input(0));
        let mut next = Vec::new();
        for s in game.sprites().iter().filter(|s| walks(s.image)) {
            let known = tracks.iter().find(|t| (t.1 - s.x).abs() <= 3);
            let (from, _, time) = known.copied().unwrap_or((s.x, s.x, -1));
            if time + 1 == SPAN {
                best = best.max((s.x - from).abs() * 100 / SPAN);
            }
            next.push((from, s.x, time + 1));
        }
        tracks = next;
    }
    best
}

#[test]
fn reapers_are_faster_when_the_game_is_harder() {
    let speed = |harder| {
        let mut game = game(0)?;
        game.harden(harder);
        Some(fastest_reaper(&mut game, 720, 100))
    };
    let (Some(first), Some(last)) = (speed(0), speed(HARDEST)) else {
        return;
    };
    assert!((66..=74).contains(&first), "{first}");
    assert!((136..=144).contains(&last), "{last}");
}

#[test]
fn a_lost_life_makes_the_game_easier() {
    let Some(mut game) = game(0) else { return };
    assert_eq!(game.rank(), 32);
    game.harden(10_000);
    assert!(game.rank() > 60);
    let lives = game.hud().lives;
    game.teleport(200, -100);
    for _ in 0..2000 {
        game.step(Input(0));
        if game.hud().lives < lives && game.phase() == Phase::Play {
            break;
        }
    }
    assert_eq!(game.rank(), 24);
}

#[test]
fn every_stage_can_be_played_at_its_hardest() {
    for level in LEVELS {
        let Some(mut game) = game(level) else { return };
        game.harden(HARDEST);
        assert_eq!(game.rank(), 120);
        let (width, _) = game.level().size();
        let mut x = 200;
        while x < width - 200 {
            let ground = (100..2000).step_by(60);
            for y in ground.take(if level == 0 { 3 } else { 12 }) {
                game.teleport(x, y);
                for _ in 0..12 {
                    game.protect(9);
                    game.hang(x, y);
                    game.step(Input(0));
                }
            }
            x += 170;
        }
    }
}
