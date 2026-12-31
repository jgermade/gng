//! Plays the first stage with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Armor, Event, Game, Image, Input, Phase};
use gng_rom::{level::PLAYABLE_LEVELS, Rom};

fn game() -> Option<Game> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    let mut game = Game::new(Rom::from_zip(&zip).expect("GNG_ROM must be a valid set"));
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

/// Holds a direction until `done`, jumping when stuck. Panics if it takes too long.
fn travel(game: &mut Game, buttons: u8, done: impl Fn(i32, i32) -> bool) {
    let (mut stuck, mut last) = (0, 0);
    for t in 0..3000 {
        let (x, y) = game.player().body.px();
        if done(x, y) {
            return;
        }
        stuck = if x == last { stuck + 1 } else { 0 };
        last = x;
        let climbing = buttons & (Input::UP | Input::DOWN) != 0;
        let jump = if !climbing && stuck > 10 && t % 20 < 4 {
            Input::JUMP
        } else {
            0
        };
        game.protect(9);
        game.step(Input(buttons | jump));
        assert_eq!(game.phase(), Phase::Play, "died at {x},{y}");
    }
    panic!("stuck at {:?}", game.player().body.px());
}

/// Goes through the stage until the boss is dead.
fn defeat_the_boss(g: &mut Game) {
    travel(g, Input::RIGHT, |x, _| x >= 4222);
    travel(g, Input::UP, |_, y| y >= 250);
    travel(g, Input::RIGHT, |x, _| x >= 4510);
    travel(g, Input::UP, |_, y| y >= 376);
    travel(g, Input::LEFT, |x, _| x <= 4290);
    travel(g, Input::UP, |_, y| y >= 440);
    travel(g, Input::RIGHT, |x, _| x >= 5090);
    // Fight from a distance, jumping now and then to reach the head.
    let mut cleared = false;
    for t in 0..12_000 {
        let fire = if t % 18 < 2 { Input::FIRE } else { 0 };
        let jump = if t % 90 / 2 == 5 { Input::JUMP } else { 0 };
        let x = g.player().body.px().0;
        let aim = if x > 5060 {
            Input::LEFT
        } else if x < 4990 {
            Input::RIGHT
        } else {
            0
        };
        let turn = if t % 50 == 0 { Input::RIGHT } else { 0 };
        g.protect(9);
        g.step(Input(fire | jump | if turn != 0 { turn } else { aim }));
        if g.events().contains(&Event::Clear) {
            cleared = true;
            break;
        }
    }
    assert!(cleared, "boss alive, Arthur at {:?}", g.player().body.px());
}

#[test]
fn the_stage_can_be_completed() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    defeat_the_boss(g);
    let score = g.hud().score;
    // The key jumps out of the boss, and can be taken when it falls.
    assert!(g.key_waits());
    assert_eq!(g.hud().score, score);
    g.dress(Armor::None);
    let mut taken = None;
    for t in 0..400 {
        g.protect(9);
        g.step(Input(Input::RIGHT));
        if g.phase() == Phase::Clear {
            taken = Some(t);
            break;
        }
    }
    assert!(taken.is_some_and(|t| t > 60), "{taken:?}");
    let x = g.player().body.px().0;
    assert!((5185..=5195).contains(&x), "{x}");
    // Always the same points, whatever the clock says, and an armor.
    assert_eq!(g.hud().score, score + 5000);
    assert_eq!(g.player().armor, Armor::Steel);
    // He walks through the gate to the next stage.
    for _ in 0..211 {
        g.step(Input(0));
    }
    let walked = g.player().body.px().0 - x;
    assert!((76..=86).contains(&walked), "{walked}");
    for _ in 0..30 {
        g.step(Input(0));
    }
    assert_eq!((g.level_index(), g.phase()), (1, Phase::Map));
    assert_eq!(g.hud().score, score + 5000);
}

#[test]
fn enemies_strip_the_armor_and_then_kill() {
    let Some(mut game) = game() else { return };
    let mut seen = Vec::new();
    // Standing still is not safe: reapers come.
    for _ in 0..6000 {
        game.step(Input(0));
        seen.extend_from_slice(game.events());
        if seen.contains(&Event::Die) {
            break;
        }
    }
    assert!(seen.contains(&Event::Hurt) && seen.contains(&Event::Die));
    assert_eq!(game.player().armor, Armor::None);
    assert_eq!(game.hud().lives, 2);
}

#[test]
fn the_same_inputs_give_the_same_game() {
    let (Some(mut a), Some(mut b)) = (game(), game()) else {
        return;
    };
    for t in 0u32..3000 {
        let input = Input((t / 16 * 7 % 64) as u8 & !Input::LEFT);
        a.step(input);
        b.step(input);
    }
    assert_eq!(a.player().body, b.player().body);
    assert_eq!(a.sprites(), b.sprites());
}

#[test]
fn every_level_has_a_place_to_stand() {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        return;
    };
    let rom = std::fs::read(path).unwrap();
    for (steps, index) in PLAYABLE_LEVELS.into_iter().enumerate().skip(1) {
        let mut game = Game::new(Rom::from_zip(&rom).unwrap());
        for _ in 0..steps {
            game.step(Input(0));
            game.step(Input(Input::RIGHT));
        }
        assert_eq!(game.level_index(), index);
        game.step(Input(Input::START));
        for _ in 0..200 {
            game.step(Input(0));
        }
        assert_eq!(game.phase(), Phase::Play, "level {index}");
        assert!(
            game.player().alive(),
            "level {index}: {:?}",
            game.player().body.px()
        );
    }
}

/// The kinds of every enemy are private; what they do is seen through events and the outcome.
#[test]
fn passing_enemies_cannot_be_ignored() {
    let Some(mut game) = game() else { return };
    let mut seen = Vec::new();
    for t in 0..2400 {
        game.protect(9);
        let jump = if t % 60 < 4 { Input::JUMP } else { 0 };
        game.step(Input(Input::RIGHT | jump));
        seen.extend_from_slice(game.events());
    }
    let count = |e| seen.iter().filter(|s| **s == e).count();
    assert!(
        count(Event::ReaperRise) >= 3,
        "{}",
        count(Event::ReaperRise)
    );
    assert!(!seen.contains(&Event::Hurt));
}

#[test]
fn the_magician_turns_arthur_into_a_duck() {
    let Some(mut game) = game() else { return };
    game.teleport(750, 110);
    let mut ducks = 0;
    let mut hold = |buttons: u8, frames| {
        for _ in 0..frames {
            game.protect(9);
            game.step(Input(buttons));
            if game.player().is_duck() {
                ducks += 1;
                assert_eq!(game.hud().weapon, None);
                assert!(!game.events().contains(&Event::Throw));
            }
        }
        ducks
    };
    // Walk past the first chest, turn, and throw until it breaks and the magician comes out.
    hold(0, 30);
    hold(Input::RIGHT, 92);
    hold(0, 60);
    hold(Input::LEFT, 2);
    let mut throws = 0;
    while hold(Input::FIRE, 2) == 0 && throws < 12 {
        // From the third on, leave time for the spell: the magician can be hit just before it.
        hold(0, if throws < 2 { 28 } else { 150 });
        throws += 1;
    }
    let frames = hold(Input::FIRE, 400);
    assert!((300..310).contains(&frames), "{frames} after {throws}");
    assert_eq!(game.player().armor, Armor::Steel);
}

#[test]
fn every_weapon_can_be_thrown_everywhere() {
    use gng_core::Weapon;
    let Some(mut game) = game() else { return };
    for weapon in Weapon::ALL {
        game.arm(weapon);
        for aim in [0, Input::UP, Input::DOWN] {
            let mut thrown = 0;
            for t in 0..240 {
                game.protect(9);
                let fire = if t % 4 < 2 { Input::FIRE } else { 0 };
                let jump = if t % 60 < 2 { Input::JUMP } else { 0 };
                game.step(Input(aim | fire | jump));
                thrown += game.events().iter().filter(|e| **e == Event::Throw).count();
            }
            assert!(thrown >= 3, "{weapon:?} {aim}: {thrown}");
        }
    }
}

#[test]
fn it_only_pours_in_the_hills() {
    let Some(mut game) = game() else { return };
    for (x, expected) in [(750, false), (3760, true), (4100, false)] {
        game.teleport(x, 110);
        for _ in 0..520 {
            game.protect(9);
            game.step(Input(0));
        }
        assert_eq!(game.pours(), expected, "at {x}");
    }
}

#[test]
fn every_weapon_has_magic_with_the_gold_armor() {
    use gng_core::Weapon;
    let Some(mut game) = game() else { return };
    let charge = |game: &mut Game, frames| {
        for t in 0..frames {
            game.protect(9);
            game.step(Input(if t < 5 { 0 } else { Input::FIRE }));
        }
    };
    for weapon in Weapon::ALL {
        if weapon == Weapon::Cannon {
            // It has no magic, but it goes further.
            continue;
        }
        for (armor, held, expected) in [
            (Armor::Steel, 110, false),
            (Armor::Gold, 60, false),
            (Armor::Gold, 110, true),
        ] {
            game.teleport(740, 110);
            game.dress(armor);
            game.arm(weapon);
            charge(&mut game, held);
            let lights = game.hud().magic.map(|m| m.lights());
            assert_eq!(lights.is_some(), armor == Armor::Gold);
            assert_eq!(lights == Some(16), expected);
            let mut cast = false;
            for _ in 0..80 {
                game.protect(9);
                game.step(Input(0));
                cast |= game
                    .events()
                    .iter()
                    .any(|e| matches!(e, Event::Magic(_) | Event::MirrorLands));
            }
            assert_eq!(cast, expected, "{weapon:?} {armor:?} {held}");
        }
    }
}

#[test]
fn magic_kills_and_arthur_is_safe_while_casting() {
    use gng_core::Weapon;
    let Some(mut game) = game() else { return };
    // Next to the vulture of the first bridge.
    game.teleport(860, 170);
    game.dress(Armor::Gold);
    game.arm(Weapon::Lance);
    for t in 0..300 {
        if t < 150 {
            game.protect(9);
        }
        game.step(Input(if (40..150).contains(&t) {
            Input::FIRE
        } else {
            0
        }));
        if (151..214).contains(&t) {
            assert_eq!(game.player().armor, Armor::Gold, "hit at {t}");
        }
    }
    assert!(game.hud().score >= 100);
}

#[test]
fn the_double_throws_with_arthur() {
    use gng_core::Weapon;
    let Some(mut game) = game() else { return };
    let mut flying = Vec::new();
    for armor in [Armor::Steel, Armor::Gold] {
        game.teleport(740, 110);
        game.dress(armor);
        game.arm(Weapon::Dagger);
        for t in 0..190 {
            game.protect(9);
            game.step(Input(if (20..120).contains(&t) {
                Input::FIRE
            } else {
                0
            }));
        }
        let count = |game: &Game| {
            let dagger =
                |s: &gng_core::Sprite| matches!(s.image, gng_core::Image::Table(0x7_0DA8, _));
            game.sprites().iter().filter(|s| dagger(s)).count()
        };
        assert_eq!(count(&game), 0);
        game.step(Input(Input::FIRE));
        flying.push(count(&game));
    }
    assert_eq!(flying, [1, 2]);
}

#[test]
fn the_map_shows_where_arthur_is_after_losing_a_life() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    let die = |g: &mut Game| {
        for _ in 0..12_000 {
            g.step(Input(0));
            if g.phase() == Phase::Map {
                return;
            }
        }
        panic!("still alive");
    };
    die(g);
    // Black, map and black again. It slides to the end of the world.
    let (mut views, mut songs, mut frames) = (Vec::new(), 0, 0);
    while g.phase() == Phase::Map {
        views.extend(g.map_view());
        songs += g.events().iter().filter(|e| **e == Event::Map).count();
        frames += 1;
        g.step(Input(0));
    }
    assert_eq!((g.phase(), songs), (Phase::Ready, 1));
    assert_eq!((frames, views.len()), (275, 235));
    assert_eq!((views[0].camera.0, views[234].camera.0), (0, 304));
    let start = views[2].arthur.expect("Arthur is on the map");
    // Farther on after the checkpoint, and with a button there is no need to wait.
    while g.phase() != Phase::Play {
        g.step(Input(0));
    }
    g.teleport(2930, 90);
    die(g);
    for _ in 0..30 {
        g.step(Input(0));
    }
    let next = g.map_view().and_then(|v| v.arthur).expect("on the map");
    assert!(next.1 > start.1, "{next:?} {start:?}");
    g.step(Input(Input::START));
    assert!(g.map_view().is_some());
    g.step(Input(Input::FIRE));
    assert_eq!((g.phase(), g.map_view()), (Phase::Map, None));
    assert!(g.events().contains(&Event::Blackout));
    for _ in 0..21 {
        g.step(Input(0));
    }
    assert_eq!(g.phase(), Phase::Ready);
}

#[test]
fn the_opening_scene_comes_before_the_first_stage_only() {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        return;
    };
    let zip = std::fs::read(path).unwrap();
    let mut game = Game::new(Rom::from_zip(&zip).unwrap());
    let g = &mut game;
    let begin = |g: &mut Game| {
        g.step(Input(0));
        g.step(Input(Input::START));
    };
    begin(g);
    // The whole scene: its song, two thunderbolts and silence at the end.
    let (mut events, mut frames, mut shown) = (Vec::new(), 0, 0);
    while g.phase() == Phase::Intro {
        g.step(Input(0));
        events.extend(g.events().iter().copied());
        frames += 1;
        shown += usize::from(g.intro_view().is_some() && g.phase() == Phase::Intro);
    }
    assert_eq!((g.phase(), frames, shown), (Phase::Ready, 638, 602));
    let expected = [
        Event::Intro,
        Event::Thunder,
        Event::Thunder,
        Event::Blackout,
        Event::Appear,
    ];
    assert_eq!(events, expected);

    // A button cuts it, but start does not.
    let mut game = Game::new(Rom::from_zip(&zip).unwrap());
    let g = &mut game;
    begin(g);
    for _ in 0..100 {
        g.step(Input(0));
    }
    g.step(Input(Input::START));
    assert!(g.intro_view().is_some());
    g.step(Input(Input::JUMP));
    assert_eq!((g.phase(), g.intro_view()), (Phase::Intro, None));
    assert!(g.events().contains(&Event::Blackout));
    for _ in 0..20 {
        g.step(Input(0));
    }
    assert_eq!(g.phase(), Phase::Ready);

    // Practising another stage goes straight to it.
    let mut game = Game::new(Rom::from_zip(&zip).unwrap());
    game.step(Input(0));
    game.step(Input(Input::RIGHT));
    begin(&mut game);
    assert_eq!((game.level_index(), game.phase()), (1, Phase::Ready));
}

#[test]
fn points_give_extra_lives() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    let start = g.hud().lives;
    let mut after = |points| {
        let missing = points - g.hud().score;
        g.award(missing);
        g.step(Input(0));
        g.hud().lives - start
    };
    let points = [29_900, 30_000, 59_900, 60_000, 129_900, 130_000, 200_000];
    assert_eq!(points.map(&mut after), [0, 1, 1, 2, 2, 3, 4]);
}

#[test]
fn quitting_goes_back_to_the_title() {
    let Some(mut g) = game() else { return };
    g.quit();
    assert_eq!(g.phase(), Phase::Title);
    assert_eq!(g.level_index(), 0);
}

#[test]
fn plants_come_out_when_arthur_is_near() {
    let Some(mut game) = game() else { return };
    game.teleport(3720, 130);
    let seen = |game: &Game, table| {
        let plant = |s: &gng_core::Sprite| {
            s.x == 3870 && matches!(s.image, gng_core::Image::Table(t, _) if t == table)
        };
        game.sprites().iter().any(plant)
    };
    let (sprout, plant) = (0x3_5BBA, 0x3_0BF2);
    let mut wait = |x, frames| {
        for _ in 0..frames {
            game.protect(9);
            game.hang(x, 130);
            game.step(Input(0));
        }
        (seen(&game, sprout), seen(&game, plant))
    };
    assert_eq!(wait(3720, 100), (false, false));
    assert_eq!(wait(3730, 30), (true, false));
    assert_eq!(wait(3730, 60), (false, true));
}

#[test]
fn reapers_do_not_crowd() {
    let mut most = 0;
    for x in [200, 720, 1000, 1700, 2200] {
        // A new game, because later there are more.
        let Some(mut game) = game() else { return };
        game.teleport(x, 100);
        for _ in 0..1500 {
            game.protect(9);
            game.hang(x, 100);
            game.step(Input(0));
            // Frames of the living.
            let reaper =
                |s: &&gng_core::Sprite| matches!(s.image, gng_core::Image::Table(0x7_0408, 0..=36));
            most = most.max(game.sprites().iter().filter(reaper).count());
        }
    }
    assert!((2..=5).contains(&most), "{most}");
}

#[test]
fn the_key_is_as_near_from_both_sides() {
    let Some(mut g) = game() else { return };
    defeat_the_boss(&mut g);
    let wait = |g: &mut Game| {
        for _ in 0..300 {
            g.protect(9);
            g.step(Input(0));
        }
    };
    wait(&mut g);
    // Measured: 24 pixels, and the key rests at 5215.
    g.carry_to(5290, 82);
    wait(&mut g);
    for _ in 0..200 {
        g.step(Input(Input::LEFT));
        if g.phase() == Phase::Clear {
            let x = g.player().body.px().0;
            assert!((5236..=5242).contains(&x), "{x}");
            return;
        }
    }
    panic!("no key at {:?}", g.player().body.px());
}

#[test]
fn the_rain_ends_only_where_arthur_passes_it() {
    let Some(mut g) = game() else { return };
    let mut stay = |x: i32, frames: u32| {
        for _ in 0..frames {
            g.carry_to(x, 130);
            g.protect(9);
            g.step(Input(0));
        }
        g.pours()
    };
    assert!(!stay(3200, 600));
    assert!(!stay(3300, 400) && stay(3300, 200));
    assert!(stay(3000, 600));
    assert!(!stay(4100, 1));
    assert!(!stay(3600, 600));
}

#[test]
fn arthur_is_pushed_when_he_goes_off_a_grave() {
    let Some(mut g) = game() else { return };
    // Measured: he stands on the one at x 360 from 331 to 386. A step further takes him to 327 or
    // 389, where he also stops when he walks against it, and then he falls.
    for (from, button, last, out) in [
        (366, Input::RIGHT, 383..387, 389),
        (354, Input::LEFT, 331..335, 327),
    ] {
        g.teleport(from, 100);
        while g.player().body.px().1 != 90 {
            g.step(Input(0));
        }
        let mut before = g.player().body.px();
        while before.0 != out {
            assert_eq!(before.1, 90, "{before:?}");
            g.step(Input(button));
            let at = g.player().body.px();
            assert!(
                at.0 == out || at.0.abs_diff(before.0) <= 2,
                "{before:?} {at:?}"
            );
            assert!(at.0 != out || last.contains(&before.0), "{before:?} {at:?}");
            before = at;
        }
        g.step(Input(button));
        g.step(Input(button));
        assert!(g.player().body.px().1 < 90);
    }
    for (from, button, out) in [(300, Input::RIGHT, 327), (420, Input::LEFT, 389)] {
        g.teleport(from, 80);
        for _ in 0..120 {
            g.protect(9);
            g.step(Input(button));
        }
        assert!(g.player().body.px().0.abs_diff(out) <= 1);
    }
}

#[test]
fn reapers_go_through_the_graves() {
    const REAPER: u32 = 0x7_0408;
    let Some(mut game) = game() else { return };
    let mut on_graves = 0;
    // From these places they rise, or come walking, where a grave is.
    for x in [136, 168, 216, 264, 376, 952] {
        game.teleport(x, 120);
        for _ in 0..700 {
            game.protect(9);
            game.step(Input(0));
            for s in game.sprites() {
                if s.image != Image::Table(REAPER, 1) {
                    continue;
                }
                // It may be falling from a ledge, but there is always a floor below.
                let solid = |y: i32| [-6, 6].iter().any(|dx| game.level().solid(s.x + dx, y - 1));
                let floor = (1..=s.y - 13).any(solid);
                assert!(floor, "a reaper at {:?} for {x}", (s.x, s.y));
                on_graves += u32::from((350..370).contains(&s.x));
            }
        }
    }
    assert!(on_graves > 20, "nobody went through: {on_graves}");
}

#[test]
fn a_wide_screen_does_not_make_him_throw_less() {
    let Some(mut game) = game() else { return };
    let mut throws = |width| {
        game.set_width(width);
        game.teleport(192, 69);
        let mut count = 0;
        for t in 0..600 {
            game.protect(9);
            game.step(Input(if t % 10 < 4 { Input::FIRE } else { 0 }));
            count += game.events().iter().filter(|e| **e == Event::Throw).count();
        }
        count
    };
    let (narrow, wide) = (throws(384), throws(640));
    assert!(wide.abs_diff(narrow) <= narrow / 5, "{narrow} and {wide}");
}

#[test]
fn what_reapers_carry_rests_on_the_ground() {
    let Some(mut game) = game() else { return };
    let mut seen = Vec::new();
    for x in [192, 360, 584, 700] {
        game.teleport(x, 90);
        for t in 0..4000u32 {
            game.protect(9);
            let turn = if t / 40 % 2 == 0 {
                Input::LEFT
            } else {
                Input::RIGHT
            };
            game.step(Input(if t % 12 < 3 { Input::FIRE } else { turn }));
            if (game.player().body.px().0 - x).abs() > 24 {
                game.teleport(x, 90);
            }
            for s in game.sprites() {
                // A statue, that never moves.
                if matches!(s.image, Image::Table(0x4_A8BA, 19 | 20)) {
                    seen.push((s.x, s.y));
                }
            }
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert!(!seen.is_empty(), "none was seen");
    for (x, y) in seen {
        let top = (0..y).rev().find(|h| game.level().solid(x, *h));
        let height = y - top.unwrap_or(0) - 1;
        assert!(
            (18..=26).contains(&height),
            "{height} over the ground at {x}"
        );
    }
}
