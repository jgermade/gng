//! Fights against the last boss with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{EndingView, Event, Game, Image, Input, Phase, Ranking};
use gng_rom::Rom;

const LEVEL: usize = 9;
const BOSS: u32 = 0x5_360A;

fn game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    while game.level_index() != LEVEL {
        game.step(Input(0));
        game.step(Input(Input::RIGHT));
    }
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

/// Lets Arthur run in.
fn enter(g: &mut Game) {
    while g.player().body.px().0 < 190 {
        g.step(Input(Input::LEFT));
        assert!(g.phase_time() < 200, "at {:?}", g.player().body.px());
    }
}

fn shows(g: &Game, frames: std::ops::RangeInclusive<u16>) -> bool {
    g.sprites()
        .iter()
        .any(|s| matches!(s.image, Image::Table(BOSS, f) if frames.contains(&f)))
}

#[test]
fn the_floor_sinks_behind_arthur() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    let code = |g: &Game| {
        let floor = g.broken_floor().unwrap();
        floor.tile(g.level().front_tile(120, 47), 120, 47).code
    };
    let whole = code(&g);
    let mut breaks = 0;
    while g.phase_time() < 300 {
        g.protect(9);
        g.step(Input(0));
        breaks += g
            .events()
            .iter()
            .filter(|e| **e == Event::FloorBreaks)
            .count();
    }
    assert!(breaks >= 3);
    assert_ne!(code(&g), whole);
    // Who goes back falls into the lava.
    for _ in 0..200 {
        g.protect(9);
        g.step(Input(Input::LEFT));
    }
    assert!(!g.player().alive() || g.phase() != Phase::Play);
}

#[test]
fn the_rays_hurt_arthur() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    let mut gathers = false;
    for _ in 0..1500 {
        g.step(Input(0));
        gathers |= g.events().contains(&Event::RayGathers);
        if g.events().contains(&Event::Hurt) {
            assert!(gathers);
            return;
        }
    }
    panic!("nothing hit Arthur");
}

#[test]
fn strong_rays_break_the_floor_until_arthur_starts_again() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    let whole = |g: &Game| g.broken_floor().unwrap().blocks().count();
    let mut noises = 0;
    // The floor can also break where he stops.
    while g.player().body.px().0 < 287 {
        g.protect(9);
        g.step(Input(Input::RIGHT));
    }
    for _ in 0..4000 {
        // Even if it breaks under him.
        g.hang(287, 72);
        g.protect(9);
        g.step(Input(0));
        assert_eq!(g.phase(), Phase::Play);
        let breaks = |e: &&Event| **e == Event::FloorBreaks;
        noises += g.events().iter().filter(breaks).count();
    }
    // Behind Arthur, and then three strong rays and no more.
    assert_eq!(whole(&g), 9);
    assert!((3..=6).contains(&noises), "{noises} noises");
    // Arthur falls where the floor sank.
    for _ in 0..400 {
        g.protect(9);
        g.step(Input(Input::LEFT));
        if g.phase() != Phase::Play {
            break;
        }
    }
    assert_ne!(g.phase(), Phase::Play);
    for _ in 0..2000 {
        if g.phase() == Phase::Play && g.player().alive() {
            break;
        }
        g.step(Input(0));
    }
    assert_eq!(whole(&g), 15);
}

/// Counts the letters of each page, and looks for the last picture.
fn see_the_ending(g: &mut Game) {
    let (mut pages, mut before, mut pictures) = (Vec::new(), 0, 0);
    let (mut scenes, mut names) = (0, 0);
    while g.phase() != Phase::GameOver {
        g.step(Input(0));
        // Between the story and the picture there is a parade, with a single song.
        if g.phase() == Phase::Parade {
            scenes += g.events().iter().filter(|e| **e == Event::Parade).count();
            names = names.max(g.scene());
            continue;
        }
        let letters = match g.ending_view() {
            _ if g.phase() == Phase::GameOver => break,
            Some(EndingView::Scene { text, .. }) => text.len(),
            Some(EndingView::Picture { .. }) => {
                pictures += 1;
                0
            }
            None => 0,
        };
        if letters < before {
            pages.push(before);
        }
        before = letters;
    }
    // The first one is the greeting.
    assert_eq!(pages[1..], [284, 319, 302]);
    assert_eq!(pictures, 541);
    assert_eq!((scenes, names), (1, 12));
}

#[test]
fn the_last_boss_can_be_beaten() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    let (mut hits, mut mouth) = (0, false);
    let mut won = None;
    for t in 0..6000 {
        let x = g.player().body.px().0;
        // The ball does not reach the head from the ground.
        let input = match 372 - x {
            4.. => Input::RIGHT,
            ..-3 => Input::LEFT,
            _ => match t % 60 {
                0..3 => Input::UP | Input::JUMP,
                8 | 20 => Input::UP | Input::FIRE,
                _ => Input::UP,
            },
        };
        g.protect(9);
        g.step(Input(input));
        assert!(g.player().alive(), "after {hits} hits");
        hits += g.events().iter().filter(|e| **e == Event::BossHit).count();
        mouth |= shows(&g, 34..=39);
        if g.events().contains(&Event::LuciferDies) {
            won = Some(t);
            break;
        }
    }
    println!("won after {won:?} frames, mouth {mouth}");
    assert!(won.is_some() && (5..=14).contains(&hits), "{hits} hits");
    let score = g.hud().score;
    let beginners = Ranking::from_bytes(&b"AAA\0\0\0\0".repeat(5));
    g.set_ranking(beginners.unwrap());
    assert!(score >= 10_000);
    // Then all goes dark, and the princess comes back.
    let clock = g.hud().seconds;
    for _ in 0..274 {
        g.step(Input(0));
        assert_eq!((g.phase(), g.hud().seconds), (Phase::Play, clock));
        assert!(g.player().alive());
    }
    let mut songs = 0;
    for _ in 0..3 {
        g.step(Input(0));
        songs += g.events().iter().filter(|e| **e == Event::Ending).count();
    }
    assert_eq!((g.phase(), songs), (Phase::Ending, 1));
    see_the_ending(&mut g);
    assert_eq!(g.phase(), Phase::GameOver);
    for _ in 0..200 {
        g.step(Input(0));
    }
    // Who beat him has a name in the ranking if the score is good, but nothing to continue.
    assert_eq!(g.phase(), Phase::Name);
    for _ in 0..1384 + 326 {
        g.step(Input(0));
    }
    assert_eq!(g.phase(), Phase::Title);
    assert_eq!(g.ranking().rows()[0].points, score);
    assert!(g.hud().best >= score);
}

#[test]
fn the_boards_of_the_door_fall_after_arthur() {
    const BOARD: u32 = 0x3_6816;
    let Some(mut g) = game() else { return };
    let boards = |g: &Game| {
        let board = |s: &&gng_core::Sprite| matches!(s.image, Image::Table(BOARD, _));
        g.sprites().iter().filter(board).count()
    };
    assert_eq!(boards(&g), 4);
    enter(&mut g);
    assert_eq!(boards(&g), 4);
    for _ in 0..200 {
        g.protect(9);
        g.step(Input(0));
    }
    assert_eq!(boards(&g), 0);
    assert!(g.player().alive());
}

#[test]
fn his_legs_carry_arthur() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    // Over a knee: he falls on it, and it takes him up, and down where the foot lands this time.
    g.hang(330, 170);
    let mut heights = Vec::new();
    for _ in 0..600 {
        g.protect(9);
        g.step(Input(0));
        let at = g.player().body.px();
        if heights.last() != Some(&at) && [152, 176, 200].contains(&at.1) {
            heights.push(at);
        }
    }
    println!("{heights:?}");
    assert_eq!(
        heights[..5],
        [(330, 152), (330, 176), (362, 200), (330, 176), (362, 152)]
    );
}

#[test]
fn feet_on_the_floor_stop_arthur() {
    let Some(mut g) = game() else { return };
    enter(&mut g);
    g.hang(264, 72);
    for _ in 0..60 {
        g.protect(9);
        g.step(Input(Input::RIGHT));
    }
    assert_eq!(g.player().body.px(), (287, 72));
    // He gets on the foot with a jump, and jumps through the knee.
    g.hang(320, 100);
    let mut top = 0;
    for t in 0..60 {
        g.protect(9);
        g.step(Input(if (20..23).contains(&t) {
            Input::JUMP
        } else {
            0
        }));
        if t == 19 {
            assert_eq!(g.player().body.px(), (320, 88));
        }
        top = top.max(g.player().body.px().1);
    }
    assert!((126..=130).contains(&top), "{top}");
}
