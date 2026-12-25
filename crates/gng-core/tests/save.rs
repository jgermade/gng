//! Saves games and goes on with them, with the real ROM, given by the `GNG_ROM` environment
//! variable. Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Input, Phase};
use gng_rom::Rom;

fn new_game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    Some(Game::new(
        Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"),
    ))
}

/// Begins to play in one of the levels that can be chosen.
fn begin(level: usize) -> Option<Game> {
    let mut game = new_game()?;
    while game.level_index() != level {
        game.step(Input(0));
        game.step(Input(Input::RIGHT));
    }
    game.step(Input(0));
    game.step(Input(Input::START));
    Some(game)
}

/// Somebody who runs, jumps and throws without looking.
struct Bot(u32, u8);

impl Bot {
    fn buttons(&mut self) -> Input {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let chance = self.0 >> 16;
        if chance.is_multiple_of(12) {
            self.1 = [1, 1, 1, 2, 9, 8, 4, 33][(chance >> 4) as usize % 8];
        }
        Input(self.1 | if chance & 0x300 == 0 { Input::FIRE } else { 0 })
    }
}

fn assert_same(a: &Game, b: &Game, when: &str) {
    assert_eq!(
        (a.phase(), a.phase_time()),
        (b.phase(), b.phase_time()),
        "{when}"
    );
    assert_eq!(a.level_index(), b.level_index(), "{when}");
    assert_eq!((a.camera(), a.view()), (b.camera(), b.view()), "{when}");
    assert_eq!((a.hud(), a.rank()), (b.hud(), b.rank()), "{when}");
    assert_eq!(a.sprites(), b.sprites(), "{when}");
}

#[test]
fn a_game_goes_on_from_where_it_was_saved() {
    for level in [0, 1, 3, 5, 7, 9] {
        let Some(mut game) = begin(level) else { return };
        let mut other: Option<Game> = None;
        let (mut bot, mut lives) = (Bot(level as u32 + 1, 0), 0);
        for t in 1..=8000 {
            let when = format!("level {level}, frame {t}");
            if t % 700 == 0 {
                game.set_width(384 + t / 30);
                if let Some(other) = &mut other {
                    other.set_width(384 + t / 30);
                }
            }
            let buttons = bot.buttons();
            game.step(buttons);
            if let Some(other) = &mut other {
                other.step(buttons);
                assert_same(&game, other, &when);
            }
            let Some(saved) = game.save() else { break };
            lives += u32::from(game.phase() == Phase::Map && game.phase_time() == 0);
            if t % 900 == 0 {
                let mut again = begin(0).unwrap();
                assert!(again.restore(&saved, |_, _| {}), "{when}");
                assert_same(&game, &again, &when);
                assert_eq!(again.save(), Some(saved), "{when}");
                other = Some(again);
            }
        }
        assert!(lives > 0, "level {level}: nothing happened");
    }
}

#[test]
fn only_a_game_that_somebody_plays_is_saved() {
    let Some(mut game) = new_game() else { return };
    let mut seen = Vec::new();
    game.tell_story();
    for _ in 0..4000 {
        game.step(Input(0));
        assert!(game.save().is_none());
        if seen.last() != Some(&game.phase()) {
            seen.push(game.phase());
        }
    }
    assert!(seen.contains(&Phase::Demo));
    let mut game = begin(1).unwrap();
    assert!(game.save().is_some());
    game.quit();
    assert!(game.save().is_none());
}

#[test]
fn what_is_not_a_saved_game_changes_nothing() {
    let Some(mut game) = begin(3) else { return };
    assert!(!game.restore(b"nothing", |_, _| {}));
    assert_eq!(game.level_index(), 3);
}

#[test]
fn it_tells_what_happened_before() {
    let Some(mut game) = begin(1) else { return };
    for _ in 0..200 {
        game.step(Input(0));
    }
    game.step(Input(Input::JUMP));
    let saved = game.save().unwrap();
    let mut events = Vec::new();
    let mut other = new_game().unwrap();
    assert!(other.restore(&saved, |_, e| events.push(e)));
    assert_eq!(events.first(), Some(&Event::Appear));
    assert!(events.contains(&Event::Jump));
    assert!(other.events().is_empty());
}
