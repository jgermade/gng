//! Plays the parade of enemies with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Image, Input, Phase};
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

/// Frames of game of each scene, and where Arthur stops in the original.
const STOPS: [(u32, (i32, i32)); 13] = [
    (236, (282, 70)),
    (266, (367, 88)),
    (126, (3631, 366)),
    (311, (5473, 356)),
    (340, (198, 204)),
    (249, (5073, 78)),
    (410, (6300, 330)),
    (133, (4359, 1690)),
    (450, (3737, 202)),
    (690, (3194, 1610)),
    (162, (391, 71)),
    (144, (0, 0)),
    (211, (803, 106)),
];
const PRINCESS: u32 = 11;
/// Black and still frames before the game.
const BEFORE: u32 = 22;

/// Tables of the pictures of who gives its name to each scene.
const STARS: [u32; 11] = [
    0x7_0408, 0x7_098E, 0x3_81A8, 0x4_70CE, 0x2_E83E, 0x2_23CC, 0x2_9A80, 0x2_BED6, 0x4_3CBE,
    0x4_C052, 0x5_360A,
];

#[test]
fn arthur_does_the_same_as_in_the_original() {
    let Some(mut g) = game() else { return };
    for (scene, (frames, (x, y))) in (0..).zip(STOPS) {
        g.show_scene(scene);
        for _ in 0..=BEFORE + frames {
            g.step(Input(0));
        }
        if scene == PRINCESS {
            continue;
        }
        let at = g.player().body.px();
        let near = (at.0 - x).abs() <= 5 && (at.1 - y).abs() <= 5;
        assert!(near && g.player().alive(), "scene {scene}: {at:?}");
        // Nothing moves any more, and who is named can be seen.
        let left = g.camera().0;
        if let Some(star) = STARS.get(scene as usize) {
            let seen = g.sprites().iter().any(|s| {
                matches!(s.image, Image::Table(t, _) if t == *star)
                    && (left + 32..left + 352).contains(&s.x)
            });
            assert!(seen, "scene {scene}: {star:x} is not there");
        }
        for _ in 0..60 {
            g.step(Input(0));
        }
        assert_eq!(g.player().body.px(), at);
    }
}

#[test]
fn a_scene_gets_dark_and_shows_a_name() {
    let Some(mut g) = game() else { return };
    g.show_scene(PRINCESS);
    let (mut black, mut framed, mut letters) = (0, None, Vec::new());
    for t in 1.. {
        g.step(Input(0));
        if g.scene() != PRINCESS {
            break;
        }
        let Some(view) = g.parade_view() else {
            black += 1;
            continue;
        };
        if view.framed && framed.is_none() {
            framed = Some(t);
            assert_eq!(view.darkness, 7);
        }
        if view.name.len() > letters.len() {
            letters.push(t);
        }
    }
    assert!((19..=21).contains(&black), "{black} black frames");
    // She has two lines.
    assert_eq!(letters.len(), 34);
    assert!(letters.windows(2).all(|w| w[1] - w[0] == 6));
    assert_eq!(letters[0] - framed.unwrap(), 31);
}

#[test]
fn start_leaves_the_parade_and_nothing_counts() {
    let Some(mut g) = game() else { return };
    let (score, lives) = (g.hud().score, g.hud().lives);
    g.show_scene(5);
    for _ in 0..200 {
        g.step(Input(0));
        let songs = [Event::BossWake, Event::BossDie, Event::Clear];
        assert!(!g.events().iter().any(|e| songs.contains(e)));
    }
    assert_eq!((g.hud().score, g.hud().lives), (score, lives));
    g.step(Input(Input::START));
    assert_eq!(g.phase(), Phase::Ending);
}
