//! What happens while nobody plays, with the real ROM, given by the `GNG_ROM` environment
//! variable. Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Input, Phase, StoryPlace};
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

fn wait_for(g: &mut Game, phase: Phase) -> u32 {
    for t in 0..3000 {
        if g.phase() == phase {
            return t;
        }
        g.step(Input(0));
    }
    panic!("{phase:?} does not come");
}

#[test]
fn the_story_the_title_and_the_games_take_turns() {
    let Some(mut g) = game() else { return };
    g.tell_story();
    let mut levels = Vec::new();
    for _ in 0..5 {
        assert_eq!(wait_for(&mut g, Phase::Title), 1940);
        assert_eq!(g.level_index(), 0);
        assert_eq!(wait_for(&mut g, Phase::Demo), 995);
        levels.push(g.level_index());
        assert_eq!(wait_for(&mut g, Phase::Story), 1306);
    }
    assert_eq!(levels, [0, 0, 1, 3, 0]);
}

#[test]
fn the_story_has_its_pictures_in_order() {
    let Some(mut g) = game() else { return };
    g.tell_story();
    let mut places = Vec::new();
    while g.phase() == Phase::Story {
        g.step(Input(0));
        let place = g.story_view().map(|v| v.place);
        if places.last() != Some(&place) {
            places.push(place);
        }
        assert!(g.sprites().is_empty());
    }
    assert_eq!(
        places,
        [
            None,
            Some(StoryPlace::Castle),
            None,
            Some(StoryPlace::Memory),
            Some(StoryPlace::Years),
            None,
            Some(StoryPlace::Woods),
            None,
        ]
    );
}

#[test]
fn a_button_brings_the_title() {
    let Some(mut g) = game() else { return };
    for which in [None, Some(0)] {
        match which {
            None => g.tell_story(),
            Some(which) => g.show_demo_game(which),
        }
        for _ in 0..300 {
            g.step(Input(0));
        }
        g.step(Input(Input::START));
        assert_eq!(g.phase(), Phase::Title);
        assert!(!g.events().contains(&Event::Start));
        g.step(Input(0));
        g.step(Input(Input::START));
        assert_eq!(g.phase(), Phase::Intro);
        assert_eq!(g.hud().score, 0);
    }
}

#[test]
fn who_chooses_a_stage_is_not_interrupted() {
    let Some(mut g) = game() else { return };
    for t in 0..3000 {
        g.step(Input(if t % 300 == 0 { Input::RIGHT } else { 0 }));
        assert_eq!(g.phase(), Phase::Title);
    }
}

/// Where Arthur is in the games of the original.
const PLACES: [&[(u32, (i32, i32))]; 4] = [
    &[
        (300, (322, 74)),
        (500, (414, 72)),
        (800, (774, 105)),
        (970, (866, 95)),
    ],
    &[(200, (3023, 74)), (500, (3156, 77)), (800, (3360, 87))],
    &[(200, (377, 89)), (500, (594, 143)), (1280, (836, 244))],
    &[
        (300, (193, 161)),
        (600, (166, 266)),
        (900, (225, 370)),
        (1280, (221, 502)),
    ],
];

#[test]
fn arthur_plays_as_in_the_original() {
    let Some(mut g) = game() else { return };
    for (which, places) in PLACES.into_iter().enumerate() {
        g.show_demo_game(which);
        for (time, (x, y)) in places {
            while g.phase_time() < *time {
                g.step(Input(0));
                assert_eq!(g.phase(), Phase::Demo);
            }
            let at = g.player().body.px();
            let near = (at.0 - x).abs() <= 6 && (at.1 - y).abs() <= 6;
            assert!(near, "game {which}, frame {time}: {at:?}");
        }
        assert_eq!(g.hud().score, 0);
        wait_for(&mut g, Phase::Story);
    }
}

#[test]
fn the_ranking_comes_under_the_title() {
    let Some(mut g) = game() else { return };
    for _ in 0..794 {
        g.step(Input(0));
        assert!(g.title_ranking().is_none());
    }
    g.step(Input(0));
    let ranking = g.title_ranking().expect("a ranking");
    let row = |row| ranking.iter().filter(move |l| l.row == row);
    // Every row has its name and its points, all of them in the same color.
    for line in [19, 21, 23, 25, 27] {
        assert!(row(line).count() >= 3 + 3 + 5 + 3, "row {line}");
        let color = row(line).next().map(|l| l.tile.attr);
        assert!(row(line).all(|l| Some(l.tile.attr) == color));
    }
}
