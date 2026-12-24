//! Plays the second stage with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Armor, Event, Game, Input, Phase, Weapon};
use gng_rom::Rom;

fn game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    game.step(Input(0));
    game.step(Input(Input::RIGHT));
    assert_eq!(game.level_index(), 1);
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

/// Walks to the right until `goal`, jumping at the given places or when stuck.
fn walk(game: &mut Game, goal: i32, jumps: &[i32]) {
    let (mut last, mut stuck) = (0, 0);
    for t in 0..4000 {
        let (x, y) = game.player().body.px();
        if x >= goal {
            return;
        }
        stuck = if x == last { stuck + 1 } else { 0 };
        last = x;
        let here = jumps.iter().any(|j| (*j..*j + 6).contains(&x));
        let jump = if here && t % 2 == 0 || stuck > 10 && t % 20 < 4 {
            Input::JUMP
        } else {
            0
        };
        game.protect(9);
        game.step(Input(Input::RIGHT | jump));
        assert!(game.player().alive(), "died at {x},{y}");
    }
    panic!("stuck at {:?}", game.player().body.px());
}

/// Holds a button until Arthur is this high.
fn climb(game: &mut Game, goal: i32) {
    for _ in 0..300 {
        if game.player().body.px().1 >= goal {
            return;
        }
        game.protect(9);
        game.step(Input(Input::UP));
    }
    panic!("stuck at {:?}", game.player().body.px());
}

fn fight(g: &mut Game) -> bool {
    for t in 0..12_000 {
        let fire = if t % 14 < 2 { Input::FIRE } else { 0 };
        let x = g.player().body.px().0;
        // Turns around now and then, because the lion is at one side or the other.
        let aim = match t % 80 {
            0..4 if x > 6290 => Input::LEFT,
            40..44 if x < 6370 => Input::RIGHT,
            _ => 0,
        };
        let up = if t % 28 < 14 { Input::UP } else { 0 };
        g.protect(9);
        g.step(Input(fire | aim | if aim == 0 { up } else { 0 }));
        if g.events().contains(&Event::Clear) {
            return true;
        }
    }
    false
}

#[test]
fn the_stage_can_be_completed() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    // Over the bridges, because the pits of quicksand are too wide.
    walk(
        g,
        2800,
        &[1498, 1623, 1691, 1878, 1942, 2205, 2267, 2422, 2518, 2590],
    );
    // In the town the ground moves.
    walk(g, 5200, &[4151, 4375, 4499, 4626, 4672, 4678, 4736]);
    climb(g, 378);
    walk(g, 6330, &[5370, 5510, 5720]);
    let score = g.hud().score;
    assert!(fight(g), "boss alive, Arthur at {:?}", g.player().body.px());
    assert!(g.hud().score >= score + 10_000);
}

#[test]
fn the_pits_cannot_be_jumped() {
    for (start, last_step) in [(1700, 1812), (2300, 2378)] {
        let Some(mut game) = game() else { return };
        let g = &mut game;
        g.teleport(start, 290);
        while g.player().body.px().0 < last_step {
            g.protect(9);
            g.step(Input(Input::RIGHT));
        }
        for t in 0..120 {
            g.protect(9);
            g.step(Input(Input::RIGHT | if t < 4 { Input::JUMP } else { 0 }));
        }
        assert!(!g.player().alive(), "{:?}", g.player().body.px());
    }
}

#[test]
fn arthur_keeps_his_things_from_the_first_stage() {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        return;
    };
    let zip = std::fs::read(path).unwrap();
    let mut game = Game::new(Rom::from_zip(&zip).unwrap());
    let g = &mut game;
    g.step(Input(0));
    g.step(Input(Input::START));
    while g.phase() != Phase::Play {
        g.step(Input(0));
    }
    g.arm(Weapon::Dagger);
    g.dress(Armor::Gold);
    g.teleport(5090, 440);
    for t in 0..12_000 {
        let fire = if t % 14 < 2 { Input::FIRE } else { 0 };
        let jump = if t % 90 < 2 { Input::JUMP } else { 0 };
        let aim = match g.player().body.px().0 {
            _ if t % 50 == 0 => Input::RIGHT,
            5061.. => Input::LEFT,
            ..4990 => Input::RIGHT,
            _ => 0,
        };
        g.protect(9);
        g.step(Input(fire | jump | aim));
        if g.phase() == Phase::Clear {
            break;
        }
    }
    let score = g.hud().score;
    for _ in 0..400 {
        g.step(Input(0));
    }
    assert_eq!((g.level_index(), g.phase()), (1, Phase::Ready));
    assert_eq!(g.player().armor, Armor::Gold);
    assert_eq!(g.hud().weapon, Some(Weapon::Dagger));
    assert_eq!(g.hud().score, score);
    assert_eq!(g.player().body.px().0, 192);
}
