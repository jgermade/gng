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
            (3, J),
            (118, R),
            (3, J),
            (66, R),
            (48, 0),
            (24, L),
            (3, J),
            (223, 0),
            (22, R),
        ],
        2760,
    ),
    (
        (2690, 1735),
        &[(48, 0), (3, J), (54, R), (3, J), (23, R), (67, 0), (90, R)],
        3050,
    ),
    (
        (2900, 1730),
        &[
            (1, 0),
            (18, R),
            (6, J),
            (23, R),
            (3, J),
            (82, R),
            (6, L),
            (150, 0),
            (6, J),
            (40, R),
            (134, 0),
            (16, R),
            (4, L),
            (3, J),
            (30, R),
            (3, J),
            (23, R),
            (3, J),
            (26, R),
            (23, L),
            (3, J),
            (55, R),
            (3, J),
            (21, R),
            (43, 0),
            (6, J),
            (45, R),
            (9, L),
            (3, J),
            (52, R),
            (3, J),
            (51, R),
            (3, J),
            (51, 0),
            (3, J),
            (40, R),
            (50, 0),
            (3, J),
            (39, R),
            (3, J),
            (29, R),
            (3, J),
            (26, R),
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
            for t in 0..*frames {
                // The ways stop for a frame before every jump.
                let stops = t == 0 && input & Input::JUMP != 0;
                g.protect(9);
                g.step(Input(if stops { 0 } else { *input }));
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
    assert_eq!(g.next_level(), Some(5));
    for _ in 0..1500 {
        if (g.level_index(), g.phase()) == (5, Phase::Play) {
            return;
        }
        g.step(Input(0));
    }
    panic!("still in level {}", g.level_index());
}

#[test]
fn the_first_long_tongue_comes_out_only_once() {
    let Some(mut g) = game() else { return };
    let tongues = |g: &Game| {
        let worm = |s: &&gng_core::Sprite| (2170..2400).contains(&s.x) && s.y < 1660 && s.y > 1620;
        g.sprites().iter().filter(worm).count()
    };
    let mut visit = |x: i32| {
        // `teleport` would bring back everything, as a new life does.
        g.carry_to(x, 1700);
        for _ in 0..90 {
            g.protect(9);
            g.step(Input(0));
            g.carry_to(x, 1700);
        }
        tongues(&g)
    };
    let first = visit(2230);
    assert!(first > 0);
    visit(3300);
    assert_eq!(visit(2230), 0);
}

#[test]
fn clams_begin_their_circles_where_they_are() {
    let Some(mut g) = game() else { return };
    // One of them is at (1008, 1360). Measured: circles of radius 14, that take 96 frames.
    let place = (1008, 1360);
    let mut seen = Vec::new();
    g.teleport(1000, 1330);
    for _ in 0..96 {
        g.carry_to(1000, 1330);
        g.protect(9);
        g.step(Input(0));
        let near = |s: &gng_core::Sprite| (s.x - place.0).abs() + (s.y - place.1).abs();
        let clam = |s: &gng_core::Sprite| s.image == gng_core::Image::Table(0x2_ECB0, s_frame(s));
        let sprites = g.sprites();
        let at = sprites.iter().filter(|s| clam(s)).min_by_key(|s| near(s));
        seen.extend(at.map(|s| (s.x, s.y)));
    }
    let (x, y) = seen[0];
    assert!(
        (x - place.0).abs() < 4 && (y - place.1).abs() < 4,
        "{x} {y}"
    );
    let top = seen.iter().map(|p| p.1).max().unwrap();
    let bottom = seen.iter().map(|p| p.1).min().unwrap();
    assert!((26..=30).contains(&(top - bottom)), "{bottom} {top}");
}

fn s_frame(s: &gng_core::Sprite) -> u16 {
    match s.image {
        gng_core::Image::Table(_, frame) => frame,
        _ => 0,
    }
}
