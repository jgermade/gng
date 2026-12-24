//! Draws the first screens with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Game, Input, Phase};
use gng_render::{Frame, WIDTH};
use gng_rom::Rom;

fn game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    Some(Game::new(
        Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"),
    ))
}

fn advance(game: &mut Game, frames: u32) -> Frame {
    for _ in 0..frames {
        game.step(Input(0));
    }
    let mut frame = Frame::default();
    frame.draw(game);
    frame
}

/// Pixels of some screen lines that are not black.
fn lit(frame: &Frame, lines: std::ops::Range<usize>) -> usize {
    frame.pixels[lines.start * WIDTH * 4..lines.end * WIDTH * 4]
        .chunks_exact(4)
        .filter(|p| p[..3] != [0, 0, 0])
        .count()
}

#[test]
fn the_logo_falls_and_flashes() {
    let Some(mut game) = game() else { return };
    let falling = advance(&mut game, 25);
    assert!(lit(&falling, 0..40) > 0);
    assert_eq!(lit(&falling, 40..224), 0, "the letters are still above");
    let flash = advance(&mut game, 55);
    let white = flash.pixels.chunks_exact(4).filter(|p| p[..3] == [255; 3]);
    assert!(white.count() > 10_000);
    let done = advance(&mut game, 200);
    let white = done.pixels.chunks_exact(4).filter(|p| p[..3] == [255; 3]);
    assert!(white.count() < 1_000 && lit(&done, 0..120) > 10_000);
}

#[test]
fn the_demon_waits_until_the_garden_is_gone() {
    let Some(mut game) = game() else { return };
    game.step(Input(0));
    game.step(Input(Input::START));
    assert_eq!(game.phase(), Phase::Intro);
    // Nothing in the garden has the blue of the clouds around the demon.
    let blue = |f: &Frame| {
        f.pixels
            .chunks_exact(4)
            .filter(|p| p[..3] == [0, 0, 85])
            .count()
    };
    let garden = advance(&mut game, 100);
    assert!(lit(&garden, 0..224) > 50_000);
    assert_eq!(blue(&garden), 0);
    let night = advance(&mut game, 328);
    assert_eq!(lit(&night, 0..128), 0);
    assert!(blue(&advance(&mut game, 100)) > 1_000);
}
