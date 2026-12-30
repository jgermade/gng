//! Checks where chests rise in every stage, with the real ROM given by `GNG_ROM`.

use gng_core::{Event, Game, Image, Input, Phase};
use gng_rom::{level::PLAYABLE_LEVELS, Rom};

/// Level in the ROM, point that Arthur crosses, and the chest that rises in the original.
type Case = (usize, (i32, i32), (i32, i32));

// The one of (1304, 968) in the last stage is missing, because a demon stands there.
#[rustfmt::skip]
const CASES: [Case; 43] = [
    (0, (870, 72), (790, 95)), (0, (1388, 100), (1488, 94)), (0, (2150, 196), (2230, 61)),
    (0, (3676, 80), (3596, 66)), (0, (3772, 288), (3872, 215)), (0, (4196, 424), (4296, 252)),
    (0, (4352, 174), (4452, 165)), (0, (32, 112), (132, 61)), (0, (3280, 104), (3180, 72)),
    (1, (684, 208), (584, 135)), (1, (1092, 164), (992, 153)), (1, (2676, 353), (2576, 306)),
    (1, (4421, 308), (4321, 353)), (1, (4748, 432), (4828, 327)), (1, (5149, 356), (5229, 369)),
    (1, (5796, 406), (5696, 357)),
    (3, (304, 368), (304, 458)), (3, (176, 624), (176, 714)), (3, (224, 912), (224, 1002)),
    (3, (600, 1200), (600, 1270)), (3, (2090, 1650), (2190, 1650)), (3, (2592, 1640), (2672, 1640)),
    (3, (2788, 1624), (2888, 1624)), (3, (3432, 1608), (3352, 1608)),
    (5, (208, 1904), (308, 1865)), (5, (768, 1936), (868, 1975)), (5, (1056, 1904), (1156, 1904)),
    (5, (1536, 1976), (1456, 1953)), (5, (1920, 1904), (1860, 1863)), (5, (2776, 1856), (2876, 1831)),
    (5, (2976, 1800), (2916, 1790)), (5, (3040, 1696), (3140, 1642)), (5, (3008, 1392), (2928, 1412)),
    (5, (3024, 1120), (2924, 1056)),
    (7, (112, 80), (212, 73)), (7, (952, 208), (852, 177)), (7, (624, 336), (704, 329)),
    (7, (592, 504), (512, 497)), (7, (1056, 712), (976, 673)),
    (7, (1960, 1224), (1880, 1217)), (7, (2432, 1328), (2532, 1363)), (7, (2648, 1496), (2568, 1476)),
    (7, (2880, 1632), (2980, 1649)),
];

fn game(level: usize) -> Option<Game> {
    let path = std::env::var_os("GNG_ROM")?;
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    for _ in PLAYABLE_LEVELS.iter().take_while(|l| **l != level) {
        game.step(Input(0));
        game.step(Input(Input::RIGHT));
    }
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    assert_eq!(game.level_index(), level);
    Some(game)
}

/// Takes Arthur over a point in a direction, and returns where a chest rises and when.
fn cross(game: &mut Game, (x, y): (i32, i32), dir: i32) -> Option<(i32, (i32, i32))> {
    game.teleport(x - 30 * dir, y);
    for step in -30..30 {
        game.protect(9);
        game.hang(x + step * dir, y);
        game.step(Input(0));
        if game.events().contains(&Event::ChestRise) {
            let chest = |s: &gng_core::Sprite| matches!(s.image, Image::Table(0x4_86E2, _));
            let at = game.sprites().into_iter().find(chest).map(|s| (s.x, s.y));
            return at.map(|at| (step, at));
        }
    }
    None
}

#[test]
fn chests_rise_when_arthur_crosses_a_point() {
    for level in [0, 1, 3, 5, 7] {
        let Some(mut game) = game(level) else { return };
        for (_, point, expected) in CASES.into_iter().filter(|c| c.0 == level) {
            for dir in [1, -1] {
                let found = cross(&mut game, point, dir);
                let near = found.is_some_and(|(step, at)| {
                    (10..15).contains(&step) && at.0 == expected.0 && (at.1 - expected.1).abs() <= 5
                });
                assert!(near, "{level} {point:?} {dir}: {found:?} {expected:?}");
            }
        }
    }
}

#[test]
fn chests_need_arthur_at_their_height() {
    let Some(mut game) = game(0) else { return };
    // From the ground under the windmill, and from high over a point that is not so strict.
    for (point, rises) in [((2150, 62), false), ((870, 120), true), ((870, 160), false)] {
        assert_eq!(cross(&mut game, point, 1).is_some(), rises, "{point:?}");
    }
}

#[test]
fn the_second_half_begins_again_with_the_magician() {
    let Some(mut game) = game(0) else { return };
    for point in [(870, 72), (1388, 100), (3280, 104)] {
        assert!(cross(&mut game, point, 1).is_some(), "{point:?}");
    }
    // The chest is at the left. Weapons only reach it from the ground if he crouches.
    let mut found = Vec::new();
    for t in 0..600 {
        game.protect(9);
        let buttons = match t {
            ..60 => Input::LEFT,
            _ if t % 30 < 3 => Input::DOWN | Input::FIRE,
            _ => Input::DOWN,
        };
        game.step(Input(buttons));
        found.extend(game.sprites().iter().filter_map(|s| match s.image {
            Image::Table(table @ (0x4_8FB6 | 0x4_A8BA), _) => Some(table),
            _ => None,
        }));
        if !found.is_empty() {
            break;
        }
    }
    assert_eq!(found.first(), Some(&0x4_8FB6));
}
