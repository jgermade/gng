//! Plays the fourth stage with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Image, Input, Phase};
use gng_rom::Rom;

const LEVEL: usize = 5;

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
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

#[test]
fn the_forest_can_be_walked() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    assert_eq!(g.stage_number(), Some(4));
    let (mut last, mut stuck) = (0, 0);
    for t in 0..2500 {
        let (x, y) = g.player().body.px();
        if x > 2720 {
            return;
        }
        stuck = if x == last { stuck + 1 } else { 0 };
        last = x;
        // Tombs are in the way.
        let jumps = stuck > 6 && t % 20 < 3;
        g.protect(9);
        g.step(Input(if jumps { J } else { R }));
        assert!(g.player().alive(), "died at {x},{y}");
    }
    panic!("stuck at {:?}", g.player().body.px());
}

const L: u8 = Input::LEFT;
const R: u8 = Input::RIGHT;
const U: u8 = Input::JUMP;
const J: u8 = Input::RIGHT | Input::JUMP;
const K: u8 = Input::LEFT | Input::JUMP;

/// Ways up the ice and the flowers: where they start, buttons with their frames, and the area
/// that they reach. A search of random jumps found them.
type Way = ((i32, i32), &'static [(u32, u8)], [i32; 4]);
const WAYS: [Way; 17] = [
    (
        (2816, 1851),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (12, 0),
            (3, J),
            (30, R),
            (3, K),
            (30, L),
            (3, J),
            (15, R),
        ],
        [2776, 2860, 1700, 1790],
    ),
    (
        (2814, 1771),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (39, 0),
            (3, K),
            (30, L),
            (34, R),
        ],
        [2790, 2880, 1650, 1720],
    ),
    (
        (2791, 1705),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (13, L),
            (27, 0),
            (47, R),
            (3, J),
            (29, R),
        ],
        [3010, 3080, 1650, 1690],
    ),
    (
        (3014, 1661),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (27, 0),
            (3, J),
            (30, R),
            (12, 0),
            (3, J),
            (30, R),
            (76, L),
            (3, J),
            (30, R),
            (3, K),
            (30, L),
        ],
        [3140, 3220, 1590, 1670],
    ),
    (
        (3140, 1643),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (14, 0),
            (3, J),
            (30, R),
            (3, K),
            (14, L),
        ],
        [3140, 3240, 1530, 1575],
    ),
    (
        (3240, 1537),
        &[
            (1, 0),
            (3, K),
            (30, L),
            (19, 0),
            (3, K),
            (30, L),
            (3, K),
            (30, L),
            (3, U),
            (30, 0),
            (3, K),
            (30, L),
            (3, K),
            (30, L),
            (33, L),
        ],
        [2960, 3040, 1470, 1530],
    ),
    (
        (3039, 1517),
        &[
            (1, 0),
            (3, U),
            (30, 0),
            (3, K),
            (30, L),
            (3, U),
            (30, 0),
            (3, K),
            (30, L),
            (3, U),
            (8, 0),
        ],
        [2910, 3000, 1370, 1440],
    ),
    (
        (2956, 1399),
        &[
            (1, 0),
            (3, K),
            (30, L),
            (28, R),
            (3, J),
            (30, R),
            (3, J),
            (21, R),
        ],
        [3070, 3126, 1310, 1345],
    ),
    (
        (3103, 1325),
        &[(1, 0), (3, J), (30, R), (14, 0), (3, J), (6, R)],
        [3180, 3238, 1262, 1300],
    ),
    (
        (3199, 1277),
        &[(1, 0), (3, J), (30, R), (3, U), (18, 0)],
        [3276, 3334, 1215, 1252],
    ),
    (
        (3318, 1225),
        &[(1, 0), (50, R), (49, L), (12, L)],
        [3000, 3200, 1060, 1160],
    ),
    (
        (3200, 1131),
        &[
            (1, 0),
            (3, K),
            (30, L),
            (3, K),
            (30, L),
            (3, K),
            (30, L),
            (32, L),
            (3, K),
            (30, L),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
        ],
        [2880, 2905, 980, 1060],
    ),
    (
        (2905, 1057),
        &[
            (1, 0),
            (3, U),
            (30, 0),
            (3, K),
            (30, L),
            (44, 0),
            (43, 0),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (40, R),
            (41, R),
            (54, 0),
        ],
        [3060, 3120, 900, 960],
    ),
    (
        (3090, 950),
        &[
            (1, 0),
            (3, U),
            (30, 0),
            (3, U),
            (30, 0),
            (3, U),
            (30, 0),
            (3, K),
            (30, L),
            (13, L),
            (3, J),
            (30, R),
            (26, 0),
        ],
        [3110, 3160, 640, 871],
    ),
    (
        (3113, 869),
        &[(1, 0), (3, J), (30, R), (39, 0), (3, K), (30, L), (33, R)],
        [3045, 3100, 500, 711],
    ),
    (
        (3046, 565),
        &[
            (1, 0),
            (3, J),
            (30, R),
            (3, U),
            (30, 0),
            (3, U),
            (30, 0),
            (26, 0),
            (3, J),
            (30, R),
            (22, 0),
            (3, J),
            (30, R),
            (3, K),
            (30, L),
            (3, U),
            (30, 0),
            (3, J),
            (28, R),
        ],
        [3240, 3290, 60, 190],
    ),
    (
        (3252, 181),
        &[
            (1, 0),
            (23, 0),
            (3, J),
            (30, R),
            (3, U),
            (30, 0),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (3, J),
            (30, R),
            (3, U),
            (30, 0),
            (3, J),
            (14, R),
        ],
        [3560, 3700, 130, 190],
    ),
];

#[test]
fn the_ice_and_the_flowers_can_be_climbed() {
    std::thread::scope(|threads| {
        for (start, plan, goal) in WAYS {
            threads.spawn(move || {
                let Some(mut game) = game() else { return };
                let g = &mut game;
                g.teleport(start.0, start.1);
                for (frames, input) in plan {
                    for _ in 0..*frames {
                        g.protect(9);
                        g.step(Input(*input));
                        let at = g.player().body.px();
                        assert!(g.player().alive(), "died at {at:?} from {start:?}");
                    }
                }
                let (x, y) = g.player().body.px();
                let [left, right, bottom, top] = goal;
                assert!(
                    (left..=right).contains(&x) && (bottom..=top).contains(&y),
                    "at {x},{y} from {start:?}"
                );
            });
        }
    });
}

#[test]
fn the_spikes_kill_at_once() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(2950, 1420);
    for _ in 0..200 {
        g.protect(9);
        // Off the end of the ice.
        g.step(Input(R));
        if !g.player().alive() {
            assert!(!g.events().contains(&Event::Hurt));
            return;
        }
    }
    panic!("alive at {:?}", g.player().body.px());
}

#[test]
fn a_flower_catches_who_stays_on_it() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(3072, 740);
    let (mut sinks, mut closes, mut hurt) = (false, false, false);
    for _ in 0..900 {
        g.step(Input(0));
        sinks |= g.events().contains(&Event::FlowerSinks);
        closes |= g.events().contains(&Event::FlowerCloses);
        hurt |= closes && g.events().contains(&Event::Hurt);
        if hurt {
            return;
        }
        if !closes {
            g.protect(9);
        }
    }
    panic!("sinks {sinks}, closes {closes}, hurt {hurt}");
}

/// The hearts of the boss that are open.
fn hearts(g: &Game) -> Vec<i32> {
    let table = 0x3_FB02;
    let open = |s: &gng_core::Sprite| {
        s.image == gng_core::Image::Table(table, 2) || s.image == gng_core::Image::Table(table, 3)
    };
    g.sprites()
        .iter()
        .filter(|s| open(s))
        .map(|s| s.x)
        .collect()
}

fn fight(g: &mut Game) -> bool {
    for t in 0..12_000 {
        let (x, _) = g.player().body.px();
        let near = hearts(g).into_iter().min_by_key(|h| (h - x).abs());
        let input = match near.map_or(0, |h| h - x) {
            6.. => R,
            ..-6 => L,
            // Above it: jumps and throws down.
            _ if near.is_some() => match t % 40 {
                0..3 => U,
                20 | 28 => Input::DOWN | Input::FIRE,
                _ => Input::DOWN,
            },
            _ => 0,
        };
        g.protect(9);
        g.step(Input(input));
        assert!(g.player().alive(), "died at {x}");
        if g.events().contains(&Event::Clear) {
            println!("won after {t} frames");
            return true;
        }
    }
    false
}

#[test]
fn the_boss_leaves_a_bridge_to_the_door() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(3660, 180);
    assert!(fight(g), "boss alive, Arthur at {:?}", g.player().body.px());
    for t in 0..900 {
        // The key falls at x 4081.
        let input = match 4081 - g.player().body.px().0 {
            3.. => R,
            ..-3 => L,
            _ => 0,
        };
        g.protect(9);
        g.step(Input(if t < 300 { 0 } else { input }));
        assert!(g.player().alive(), "fell at {:?}", g.player().body.px());
        if g.phase() == Phase::Clear {
            break;
        }
    }
    assert!(g.shell_dead().is_some());
    assert!(g.door_open().is_some());
    assert_eq!(g.next_level(), Some(7));
    for _ in 0..900 {
        g.step(Input(0));
    }
    assert_eq!(g.level_index(), 7);
}

/// Where the pictures of a table are first seen, with Arthur still in a place.
fn first_places(g: &mut Game, at: (i32, i32), table: u32, frames: u32) -> Vec<(u32, (i32, i32))> {
    g.teleport(at.0, at.1);
    let (mut last, mut found): (Vec<(i32, i32)>, Vec<_>) = (Vec::new(), Vec::new());
    for t in 0..frames {
        g.protect(9);
        g.step(Input(0));
        let of = |s: &gng_core::Sprite| matches!(s.image, Image::Table(t, _) if t == table);
        let now: Vec<_> = g.sprites().into_iter().filter(of).collect();
        let now: Vec<_> = now.into_iter().map(|s| (s.x, s.y)).collect();
        let near = |a: &(i32, i32), b: &(i32, i32)| (a.0 - b.0).abs() < 4 && (a.1 - b.1).abs() < 12;
        found.extend(
            now.iter()
                .filter(|n| !last.iter().any(|l| near(n, l)))
                .map(|&n| (t, n)),
        );
        last = now;
    }
    found
}

#[test]
fn reapers_come_from_the_tombs_of_the_list() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    // One each 242 frames, while there are less than three.
    let tomb = first_places(g, (1700, 1900), 0x7_0408, 1500);
    let tomb: Vec<_> = tomb.into_iter().filter(|(_, at)| at.0 == 1832).collect();
    assert!((4..=7).contains(&tomb.len()), "{tomb:?}");
    // Nobody comes after Arthur in the last part of the forest.
    let end = first_places(g, (2550, 1937), 0x7_0408, 900);
    assert!(end.is_empty(), "{end:?}");
}

#[test]
fn bugs_come_from_the_holes_of_the_ice() {
    const HOLE: u32 = 0x3_2488;
    let Some(mut game) = game() else { return };
    let g = &mut game;
    let places = first_places(g, (3300, 1180), HOLE, 2500);
    // Arthur slides from the first ones to the others.
    let known = [
        (3232, 1120),
        (3168, 1104),
        (3088, 1084),
        (2992, 1060),
        (2960, 960),
        (3056, 912),
    ];
    assert!(places.len() >= 2, "{places:?}");
    assert!(
        places.iter().all(|(_, at)| known.contains(at)),
        "{places:?}"
    );
}
