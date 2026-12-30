//! Rules that players describe in their guides and that the original confirms, with the real ROM
//! given by `GNG_ROM`. Without it these tests are skipped.

use gng_core::{Event, Game, Image, Input, Phase};
use gng_rom::{level::PLAYABLE_LEVELS, Rom};

const INSECT: u32 = 0x3_BE3C;
const ITEMS: u32 = 0x4_A8BA;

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

/// Pictures of a table.
fn frames(g: &Game, table: u32) -> Vec<(u16, i32, i32)> {
    let mut out = Vec::new();
    for s in g.sprites() {
        if let Image::Table(t, frame) = s.image {
            if t == table {
                out.push((frame, s.x, s.y));
            }
        }
    }
    out
}

#[test]
fn a_giant_hand_kills_with_any_armor() {
    let Some(mut g) = game(5) else { return };
    // One of those that throw nothing.
    let hand = (2984, 1464);
    g.teleport(hand.0 - 60, hand.1 + 40);
    for _ in 0..60 {
        g.protect(9);
        g.hang(hand.0 - 60, hand.1 + 40);
        g.step(Input(0));
    }
    for t in 0..60 {
        g.hang(hand.0, hand.1 + 40 - t);
        g.protect(0);
        g.step(Input(0));
        if g.events().contains(&Event::Die) {
            return assert!(!g.player().alive());
        }
        assert!(!g.events().contains(&Event::Hurt));
    }
    panic!("the hand does nothing");
}

#[test]
fn insects_cross_the_last_stage() {
    let Some(mut g) = game(7) else { return };
    let at = (600, 560);
    g.teleport(at.0, at.1);
    let (mut sides, mut last) = (Vec::new(), 0);
    for _ in 0..4000 {
        g.protect(9);
        g.hang(at.0, at.1);
        g.step(Input(0));
        let seen = frames(&g, INSECT);
        assert!(seen.len() <= 1);
        if let (0, Some((_, x, y))) = (last, seen.first()) {
            assert!((y - at.1).abs() < 5, "{y}");
            sides.push(*x > at.0);
        }
        last = seen.len();
    }
    // They come from both sides, more from the right.
    let right = sides.iter().filter(|r| **r).count();
    let left = sides.len() - right;
    assert!(left > 0 && right > left, "{sides:?}");
}

/// Arthur stays where reapers come and throws to both sides, and goes for what they leave.
#[test]
fn pots_give_prizes_that_are_written() {
    let Some(mut g) = game(0) else { return };
    let (mut score, mut prizes, mut written) = (0, Vec::new(), Vec::new());
    let mut was_written = false;
    for t in 0..12_000u32 {
        if g.phase() != Phase::Play {
            g.step(Input(0));
            continue;
        }
        g.protect(9);
        let items = frames(&g, ITEMS);
        let prize = items.iter().find(|(f, ..)| (19..23).contains(f)).copied();
        if let Some((_, x, y)) = prize {
            g.hang(x, y + 4);
        } else {
            g.hang(700, 72);
        }
        let button = if t % 16 < 3 { Input::FIRE } else { 0 };
        g.step(Input(
            button
                | if t % 80 < 40 {
                    Input::LEFT
                } else {
                    Input::RIGHT
                },
        ));
        let now = g.hud().score;
        let sum = frames(&g, ITEMS).iter().find(|(f, ..)| *f > 50).copied();
        if let (Some((frame, ..)), Some(_), false) = (sum, prize, was_written) {
            prizes.push(now - score);
            written.push(frame);
        }
        score = now;
        was_written = sum.is_some();
    }
    assert!(!prizes.is_empty());
    for (points, frame) in prizes.iter().zip(&written) {
        let expected = if *frame < 53 { 200 } else { 500 };
        assert!(
            *points >= expected && (points - expected) % 100 == 0,
            "{prizes:?} {written:?}"
        );
    }
}
