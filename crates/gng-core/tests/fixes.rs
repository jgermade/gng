//! What changes when the faults of the original are corrected, with the real ROM given by
//! `GNG_ROM`. Without it these tests are skipped.

use gng_core::{Game, Image, Input, Phase};
use gng_rom::{level::PLAYABLE_LEVELS, Rom};

const REAPER: u32 = 0x7_0408;
const GRAVE: u32 = 0x3_6FBA;
const INSECT: u32 = 0x3_BE3C;
const ITEMS: u32 = 0x4_A8BA;

fn game(level: usize, fixes: bool) -> Option<Game> {
    let path = std::env::var_os("GNG_ROM")?;
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    game.set_fixes(fixes);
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

/// Everything of a table in the picture: its place in the order, its frame and where it is.
fn seen(g: &Game, table: u32) -> Vec<(usize, u16, (i32, i32))> {
    let sprites = g.sprites();
    let found = sprites
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s.image {
            Image::Table(t, frame) if t == table => Some((i, frame, (s.x, s.y))),
            _ => None,
        });
    found.collect()
}

/// Heights over Arthur, who does not move, where insects of the last stage come.
fn insects(fixes: bool) -> Option<Vec<i32>> {
    let mut g = game(7, fixes)?;
    let at = (600, 560);
    g.teleport(at.0, at.1);
    let (mut heights, mut last) = (Vec::new(), 0);
    for _ in 0..6000 {
        g.protect(9);
        g.hang(at.0, at.1);
        g.step(Input(0));
        let now = seen(&g, INSECT);
        if let (0, Some((_, _, (_, y)))) = (last, now.first()) {
            // They go up and down a little.
            heights.push((y - at.1 + 10).div_euclid(20) * 20);
        }
        last = now.len();
    }
    heights.sort();
    heights.dedup();
    Some(heights)
}

#[test]
fn insects_come_at_the_right_heights() {
    let Some(original) = insects(false) else {
        return;
    };
    assert_eq!(original.len(), 1, "{original:?}");
    let fixed = insects(true).unwrap();
    assert_eq!(fixed.len(), 3, "{fixed:?}");
}

/// Height of a pot over its reaper, once it goes back into the ground.
fn sinking_pot(fixes: bool) -> Option<Vec<(u16, Option<i32>)>> {
    let mut g = game(0, fixes)?;
    let mut out = Vec::new();
    let mut carrier = None;
    for _ in 0..20_000 {
        g.protect(9);
        g.hang(700, 72);
        g.step(Input(0));
        let pot = seen(&g, ITEMS).first().map(|p| p.2);
        let reapers = seen(&g, REAPER);
        if let Some((x, _)) = pot {
            carrier = reapers.iter().map(|r| r.2 .0).find(|r| (r - x).abs() < 12);
        }
        let of_pot = |r: &&(usize, u16, (i32, i32))| Some(r.2 .0) == carrier;
        // Frames of the way down.
        let down = |f| matches!(f, 20 | 36 | 14 | 11);
        match reapers.iter().find(of_pot) {
            Some((_, f, (_, y))) if down(*f) => out.push((*f, pot.map(|p| p.1 - y))),
            _ if out.iter().any(|(f, _)| *f == 11) => return Some(out),
            _ => out.clear(),
        }
    }
    panic!("no reaper with a pot goes back into the ground");
}

#[test]
fn pots_do_not_stay_in_the_air() {
    let Some(original) = sinking_pot(false) else {
        return;
    };
    assert!(original.iter().all(|(_, pot)| *pot == Some(10)));
    let fixed = sinking_pot(true).unwrap();
    for (frame, pot) in &fixed {
        match frame {
            20 => assert_eq!(*pot, Some(5)),
            36 => assert!(matches!(pot, None | Some(5))),
            _ => assert_eq!(*pot, None, "frame {frame}"),
        }
    }
    assert!(fixed.iter().any(|(f, pot)| *f == 36 && pot.is_some()));
}

/// Whether the reapers that meet a grave are seen in front of it, for each time that it happens.
fn over_graves(fixes: bool) -> Option<Vec<bool>> {
    let mut g = game(0, fixes)?;
    let mut out = Vec::new();
    for _ in 0..6000 {
        g.protect(9);
        g.hang(700, 72);
        g.step(Input(0));
        for (grave, _, at) in seen(&g, GRAVE) {
            let meets = |r: &&(usize, u16, (i32, i32))| (r.2 .0 - at.0).abs() < 16;
            out.extend(seen(&g, REAPER).iter().filter(meets).map(|r| r.0 > grave));
        }
    }
    assert!(out.len() > 50);
    Some(out)
}

#[test]
fn reapers_pass_behind_the_graves() {
    let Some(original) = over_graves(false) else {
        return;
    };
    assert!(original.iter().all(|front| *front));
    assert!(over_graves(true).unwrap().iter().all(|front| !front));
}

/// The rules can be changed at any moment, and a saved game remembers when.
#[test]
fn a_saved_game_remembers_the_fixes() {
    let Some(mut g) = game(7, true) else { return };
    let mut press = 7u32;
    let mut play = |g: &mut Game, frames: u32| {
        for _ in 0..frames {
            press = press.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            g.step(Input(
                [1, 1, 17, 2, 9, 16, 0, 1][(press >> 20) as usize % 8],
            ));
        }
    };
    play(&mut g, 300);
    g.set_fixes(false);
    play(&mut g, 200);
    g.set_fixes(true);
    play(&mut g, 100);
    let saved = g.save().expect("somebody plays");
    let mut other = game(0, false).unwrap();
    assert!(other.restore(&saved, |_, _| ()));
    assert_eq!(other.sprites(), g.sprites());
    assert_eq!(other.save(), Some(saved));
    play(&mut g, 1);
}
