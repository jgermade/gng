//! What comes after the last life, with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Input, OverView, Phase, Ranking, Weapon};
use gng_rom::Rom;

fn game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    game.step(Input(0));
    Some(game)
}

/// A ranking where any score has a place.
fn beginners() -> Ranking {
    Ranking::from_bytes(&b"AAA\0\0\0\0".repeat(5)).unwrap()
}

/// Arthur waits until he loses all his lives. With `at` he goes there first in each one.
fn lose(g: &mut Game, at: Option<(i32, i32)>) {
    g.step(Input(Input::START));
    for _ in 0..60_000 {
        match g.phase() {
            Phase::GameOver => return,
            Phase::Intro | Phase::Map => g.step(Input(g.phase_time() as u8 % 2 * Input::FIRE)),
            _ => g.step(Input(0)),
        }
        if let (Phase::Ready, 1, Some((x, y))) = (g.phase(), g.phase_time(), at) {
            g.teleport(x, y);
        }
    }
    panic!("still alive");
}

/// Steps until another phase, and returns the frames it took and how often an event happened.
fn wait(g: &mut Game, event: Event) -> (u32, usize) {
    let (phase, mut frames, mut events) = (g.phase(), 0, 0);
    while g.phase() == phase {
        g.step(Input(0));
        frames += 1;
        events += g.events().iter().filter(|e| **e == event).count();
        assert!(frames < 5_000);
    }
    (frames, events)
}

#[test]
fn the_first_ranking_is_in_the_rom() {
    let Some(g) = game() else { return };
    let rows = g.ranking().rows();
    let points = rows.map(|r| r.points);
    assert_eq!(points, [35_000, 30_000, 25_000, 20_000, 15_000]);
    assert!(rows.iter().all(|r| r.name[0].is_ascii_uppercase()));
    // What is kept can always come back.
    assert_eq!(
        Ranking::from_bytes(&g.ranking().to_bytes()),
        Some(*g.ranking())
    );
    assert_eq!(g.hud().best, 35_000);
}

#[test]
fn a_low_score_has_no_name_and_the_game_ends_with_the_book() {
    let Some(mut g) = game() else { return };
    lose(&mut g, None);
    assert_eq!(wait(&mut g, Event::Name), (200, 0));
    assert_eq!(g.phase(), Phase::Continue);
    let before = *g.ranking();
    assert_eq!(wait(&mut g, Event::Continue), (671, 1));
    assert_eq!((g.phase(), *g.ranking()), (Phase::Title, before));
}

#[test]
fn a_good_score_gets_a_name() {
    let Some(mut g) = game() else { return };
    g.set_ranking(beginners());
    lose(&mut g, None);
    wait(&mut g, Event::Name);
    assert_eq!((g.phase(), g.over_view()), (Phase::Name, None));
    for _ in 0..60 {
        g.step(Input(0));
    }
    assert!(matches!(g.over_view(), Some(OverView::Framed(_))));
    // From the end to the first sign, up to 0, and three times the same.
    for button in [Input::RIGHT, Input::UP]
        .into_iter()
        .chain([Input::FIRE; 3])
    {
        g.step(Input(button));
        g.step(Input(0));
    }
    assert_eq!(g.phase(), Phase::Ranking);
    assert_eq!(g.ranking().rows()[0].name, *b"000");
    let (_, songs) = wait(&mut g, Event::Ranking);
    assert_eq!((g.phase(), songs), (Phase::Continue, 1));
}

#[test]
fn the_name_does_not_wait_forever() {
    let Some(mut g) = game() else { return };
    g.set_ranking(beginners());
    lose(&mut g, None);
    wait(&mut g, Event::Name);
    assert_eq!(wait(&mut g, Event::Name), (40 + 21 * 64, 1));
    assert_eq!(g.phase(), Phase::Ranking);
    assert_eq!(g.ranking().rows()[0].name, *b"   ");
}

#[test]
fn who_continues_begins_at_the_checkpoint_without_points() {
    let Some(mut g) = game() else { return };
    // Past the middle of the stage.
    lose(&mut g, Some((2930, 90)));
    wait(&mut g, Event::Name);
    for _ in 0..100 {
        g.step(Input(0));
    }
    // Neither the fire nor the jump button continues.
    g.step(Input(Input::JUMP | Input::FIRE));
    assert_eq!(g.phase(), Phase::Continue);
    g.step(Input(Input::START));
    assert_eq!(g.phase(), Phase::Map);
    assert_eq!((g.hud().score, g.hud().lives), (0, 2));
    assert_eq!(g.hud().weapon, Some(Weapon::Lance));
    assert!(g.player().body.px().0 > 2500);
}
