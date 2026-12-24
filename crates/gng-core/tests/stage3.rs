//! Plays the third stage with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Input, Phase};
use gng_rom::Rom;

const LEVEL: usize = 3;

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

/// Where a careful player is while the floor rises, by height.
const WAY: [(i32, i32); 14] = [
    (0, 192),
    (700, 192),
    (750, 296),
    (1030, 296),
    (1085, 390),
    (1110, 430),
    (1130, 480),
    (1185, 620),
    (1260, 900),
    (1360, 1160),
    (1500, 1420),
    (1560, 1768),
    (1600, 1768),
    (1622, 1960),
];

fn way(height: i32) -> i32 {
    let i = WAY.iter().rposition(|w| w.0 <= height).unwrap_or(0);
    let Some(next) = WAY.get(i + 1) else {
        return WAY[i].1;
    };
    WAY[i].1 + (next.1 - WAY[i].1) * (height - WAY[i].0) / (next.0 - WAY[i].0)
}

/// Rides the floor until Arthur is at `goal`, with a careful player or one that stands still.
fn ride(g: &mut Game, goal: i32) {
    for t in 0..8000 {
        let (x, y) = g.player().body.px();
        if x >= goal {
            return;
        }
        let aim = way(y) - x;
        let mut input = match aim {
            4.. => Input::RIGHT,
            ..-4 => Input::LEFT,
            _ => 0,
        };
        if t % 30 < 2 {
            input |= Input::FIRE;
        }
        if t % 60 < 3 && y > 1130 {
            input |= Input::JUMP;
        }
        g.protect(9);
        g.step(Input(input));
        assert!(g.player().alive(), "died at {x},{y}");
    }
    panic!("stuck at {:?}", g.player().body.px());
}

#[test]
fn the_floor_takes_arthur_to_the_cliff() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    assert_eq!(g.stage_number(), Some(3));
    ride(g, 1890);
}

#[test]
fn who_does_not_move_is_crushed() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    for _ in 0..3000 {
        g.protect(9);
        g.step(Input(0));
        if !g.player().alive() {
            break;
        }
    }
    // Under the first ledge. In the original he dies at this height too.
    assert!(!g.player().alive() && !g.events().contains(&Event::Hurt));
    let (x, y) = g.player().body.px();
    assert!(x == 192 && (y - 836).abs() <= 1, "{x},{y}");
}

const L: u8 = Input::LEFT;
const R: u8 = Input::RIGHT;
const J: u8 = Input::RIGHT | Input::JUMP;

/// Ways over the tongues: where they start, buttons with their frames, and how far they get.
/// A search of random jumps found them.
type Way = ((i32, i32), &'static [(u32, u8)], i32);
const BRIDGE: [Way; 3] = [
    (
        (2050, 1640),
        &[
            (1, 0),
            (30, R),
            (3, J),
            (61, R),
            (4, L),
            (24, R),
            (3, J),
            (81, R),
            (3, J),
            (85, R),
            (3, J),
            (111, R),
            (3, J),
            (32, R),
            (11, L),
            (50, R),
        ],
        2760,
    ),
    (
        (2690, 1735),
        &[
            (1, 0),
            (22, R),
            (3, J),
            (30, R),
            (16, L),
            (1, R),
            (3, J),
            (57, R),
            (3, J),
            (62, R),
            (77, 0),
            (25, L),
            (13, R),
            (3, J),
            (36, R),
        ],
        3050,
    ),
    (
        (2900, 1730),
        &[
            (1, 0),
            (11, R),
            (3, J),
            (106, R),
            (160, 0),
            (4, R),
            (3, J),
            (27, R),
            (48, 0),
            (14, R),
            (3, J),
            (58, R),
            (3, J),
            (42, R),
            (3, J),
            (40, R),
            (20, L),
            (9, R),
            (3, J),
            (53, R),
            (3, J),
            (51, R),
            (3, J),
            (114, R),
            (3, J),
            (68, R),
            (3, J),
            (24, R),
            (15, L),
        ],
        3900,
    ),
];

#[test]
fn the_tongues_can_be_crossed() {
    for (start, plan, goal) in BRIDGE {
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
        assert!(g.player().body.px().0 >= goal);
    }
}

/// The eye of the boss, if it can be seen.
fn eye(g: &Game) -> Option<(i32, i32)> {
    let is_eye = |s: &&gng_core::Sprite| s.image == gng_core::Image::Table(0x2_BED6, 0);
    g.sprites().iter().find(is_eye).map(|s| (s.x, s.y))
}

fn fight(g: &mut Game) -> bool {
    for t in 0..20_000 {
        let (x, y) = g.player().body.px();
        let mut input = 0;
        if let Some((ex, ey)) = eye(g) {
            let (dx, dy) = (ex - x, ey - y);
            // Turns to it, and shoots up when it is above.
            input = match dx {
                _ if t % 12 != 0 => 0,
                0.. if x < 4500 => Input::RIGHT,
                _ if x > 4100 => Input::LEFT,
                _ => 0,
            };
            if dx.abs() < 24 && dy > 0 {
                input |= Input::UP;
            }
            if t % 12 == 4 && (dy.abs() < 24 || dx.abs() < 24) {
                input |= Input::FIRE;
            }
        }
        g.protect(9);
        g.step(Input(input));
        if g.events().contains(&Event::Clear) {
            println!("won after {t} frames");
            return true;
        }
    }
    false
}

#[test]
fn the_boss_leaves_the_key_of_the_door() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(4300, 1720);
    assert!(fight(g), "boss alive, Arthur at {:?}", g.player().body.px());
    for t in 0..600 {
        // The key falls at x 4437.
        let input = match 4437 - g.player().body.px().0 {
            3.. => Input::RIGHT,
            ..-3 => Input::LEFT,
            _ => 0,
        };
        g.protect(9);
        g.step(Input(if t < 80 { 0 } else { input }));
        if g.phase() == Phase::Clear {
            break;
        }
    }
    assert!(g.door_open().is_some());
    for _ in 0..300 {
        g.step(Input(0));
    }
    // The next stage does not exist yet.
    assert!(g.left() && g.next_level().is_none());
    g.step(Input(Input::START));
    assert_eq!(g.phase(), Phase::Title);
}
