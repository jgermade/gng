//! Draws the first screens with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Game, Input, Phase};
use gng_render::{Frame, HEIGHT, WIDTH};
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

fn advance(game: &mut Game, frames: u32) -> Frame {
    for _ in 0..frames {
        game.step(Input(0));
    }
    let mut frame = Frame::default();
    frame.draw(game);
    frame
}

/// Pixels of some screen lines that are not black.
fn lit(frame: &Frame, lines: std::ops::Range<usize>) -> usize {
    frame.pixels[lines.start * WIDTH * 4..lines.end * WIDTH * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[..3] != [0, 0, 0])
        .count()
}

#[test]
fn the_logo_falls_and_flashes() {
    let Some(mut game) = game() else { return };
    let falling = advance(&mut game, 25);
    assert!(lit(&falling, 0..40) > 0);
    assert_eq!(lit(&falling, 40..224), 0, "the letters are still above");
    let flash = advance(&mut game, 55);
    let white = flash
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[..3] == [255; 3]);
    assert!(white.count() > 10_000);
    let done = advance(&mut game, 200);
    let white = done
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[..3] == [255; 3]);
    assert!(white.count() < 1_000 && lit(&done, 0..120) > 10_000);
}

#[test]
fn the_demon_waits_until_the_garden_is_gone() {
    let Some(mut game) = game() else { return };
    game.step(Input(0));
    game.step(Input(Input::START));
    assert_eq!(game.phase(), Phase::Intro);
    // Nothing in the garden has the blue of the clouds around the demon.
    let blue = |f: &Frame| {
        f.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3] == [0, 0, 85])
            .count()
    };
    let garden = advance(&mut game, 100);
    assert!(lit(&garden, 0..224) > 50_000);
    assert_eq!(blue(&garden), 0);
    let night = advance(&mut game, 328);
    assert_eq!(lit(&night, 0..128), 0);
    assert!(blue(&advance(&mut game, 100)) > 1_000);
}

#[test]
fn the_ending_goes_from_the_golden_floor_to_the_last_picture() {
    let Some(mut game) = game() else { return };
    while game.level_index() != 9 {
        game.step(Input(0));
        game.step(Input(Input::RIGHT));
    }
    game.step(Input(0));
    game.step(Input(Input::START));
    for t in 0..9000 {
        if game.phase() == Phase::Ending {
            break;
        }
        game.protect(9);
        let shoot = match t % 60 {
            0..3 => Input::JUMP,
            8 | 20 => Input::FIRE,
            _ => 0,
        };
        let far = game.player().body.px().0 < 370;
        game.step(Input(if far { Input::RIGHT } else { Input::UP | shoot }));
    }
    assert_eq!(game.phase(), Phase::Ending);
    let floor = 192..224;
    let dark = advance(&mut game, 1);
    let day = advance(&mut game, 799);
    let light = |f: &Frame| -> u32 {
        let floor = &f.pixels[floor.start * WIDTH * 4..floor.end * WIDTH * 4];
        floor
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[..3].iter().map(|c| u32::from(*c)).sum::<u32>())
            .sum()
    };
    assert!(light(&dark) > 0 && light(&day) > 2 * light(&dark));
    // Arthur and the princess stand on the floor, and nothing is written yet.
    assert!(lit(&day, 150..192) > 500);
    assert_eq!(lit(&day, 0..100), 0);
    assert!(lit(&advance(&mut game, 1800), 0..100) > 500);
    let black = advance(&mut game, 4205);
    assert_eq!(lit(&black, 0..224), 0);
    let red = |f: &Frame| {
        let red = [[255, 0, 0], [221, 0, 0]];
        f.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| red.iter().any(|c| p[..3] == *c))
            .count()
    };
    // The parade comes between them. Its first scene ends in a frame, with a name under it.
    while game.phase() == Phase::Ending {
        game.step(Input(0));
    }
    let frame = advance(&mut game, 22 + 236 + 100);
    assert_eq!(game.phase(), Phase::Parade);
    assert!(lit(&frame, 0..192) > 5_000);
    let name = lit(&frame, 192..224);
    assert!((50..1000).contains(&name), "{name} pixels");
    game.step(Input(0));
    game.step(Input(Input::START));
    assert_eq!(game.phase(), Phase::Ending);
    let picture = advance(&mut game, 300);
    assert!(lit(&picture, 0..224) > 15_000);
    assert!(red(&advance(&mut game, 200)) > red(&picture) + 500);
    // Any button ends it, and the letters burn on black.
    game.step(Input(Input::FIRE));
    assert_eq!(game.phase(), Phase::GameOver);
    assert_eq!(lit(&advance(&mut game, 1), 0..224), 0);
    let flames = lit(&advance(&mut game, 25), 80..112);
    let over = advance(&mut game, 50);
    let letters = lit(&over, 88..104);
    assert!(
        (500..1_500).contains(&letters) && flames > letters,
        "{flames}, {letters}"
    );
    assert_eq!(lit(&over, 0..224), letters);
    assert_eq!(lit(&advance(&mut game, 120), 0..224), 0, "all is gone");
}

#[test]
fn the_name_the_ranking_and_the_book_are_drawn() {
    let Some(mut game) = game() else { return };
    game.set_ranking(gng_core::Ranking::from_bytes(&b"AAA\0\0\0\0".repeat(5)).unwrap());
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Name {
        let skips = matches!(game.phase(), Phase::Intro | Phase::Map);
        let fire = skips && game.phase_time() % 2 == 1;
        game.step(Input(u8::from(fire) * Input::FIRE));
    }
    assert_eq!(lit(&advance(&mut game, 30), 0..224), 0);
    // The golden frame, and the letters inside.
    let name = advance(&mut game, 50);
    assert!(lit(&name, 0..50) > 8_000);
    assert!((500..10_000).contains(&lit(&name, 160..224)));
    game.step(Input(Input::FIRE));
    let ranking = advance(&mut game, 20);
    assert_eq!(game.phase(), Phase::Ranking);
    assert!(lit(&ranking, 0..50) > 8_000);
    while game.phase() == Phase::Ranking {
        game.step(Input(0));
    }
    let book = advance(&mut game, 60);
    assert_eq!(game.phase(), Phase::Continue);
    assert_eq!(lit(&book, 0..60) + lit(&book, 164..224), 0);
    assert!(lit(&book, 112..160) > 3_000);
}

#[test]
fn the_story_is_gray_until_three_years_later() {
    let Some(mut game) = game() else { return };
    game.tell_story();
    let mut colors = |time: u32| {
        let frame = advance(&mut game, time);
        let lit = |p: &&[u8; 4]| p[..3] != [0, 0, 0];
        let pixels: Vec<_> = frame.pixels.as_chunks::<4>().0.iter().filter(lit).collect();
        let gray = pixels.iter().filter(|p| p[0] == p[1] && p[1] == p[2]);
        let red = pixels.iter().filter(|p| p[1] == 0 && p[2] == 0);
        (pixels.len(), gray.count(), red.count())
    };
    let (all, gray, _) = colors(80);
    assert!(all > 60_000 && gray == all, "the hall is empty");
    assert_eq!(colors(565).0, 0);
    let (all, gray, _) = colors(155);
    assert!(all > 40_000 && gray > all * 9 / 10);
    let (all, _, red) = colors(350);
    assert!((1_000..5_000).contains(&all) && red == all, "the text");
    let (all, gray, _) = colors(350);
    assert!(all > 40_000 && gray < all / 5);
}

#[test]
fn a_wide_screen_shows_the_same_and_more() {
    let Some(mut game) = game() else { return };
    // The second stage has no scene before it.
    game.step(Input(0));
    game.step(Input(Input::RIGHT));
    game.step(Input(0));
    game.step(Input(Input::START));
    // Before the text in the middle.
    let narrow = advance(&mut game, 15);
    game.set_width(640);
    let mut wide = Frame::default();
    wide.draw(&game);
    assert_eq!((narrow.width(), wide.width()), (WIDTH, 640));
    // At the beginning of a stage there is nothing at the left. The score and the weapon are at other places.
    for y in 48..192 {
        let line = |f: &Frame| f.pixels[y * f.width() * 4..][..WIDTH * 4].to_vec();
        assert!(line(&narrow) == line(&wide), "line {y}");
        let more = &wide.pixels[(y * 640 + WIDTH) * 4..(y + 1) * 640 * 4];
        let lit = more.as_chunks::<4>().0.iter().any(|p| p[..3] != [0; 3]);
        assert!(lit || y < 150, "line {y} goes on");
    }
    wide.edges = gng_render::Edges::Soft;
    let hard = wide.pixels.clone();
    wide.draw(&game);
    let same = hard
        .as_chunks::<4>()
        .0
        .iter()
        .zip(wide.pixels.as_chunks::<4>().0);
    let changed = same.filter(|(a, b)| a != b).count();
    assert!((5_000..100_000).contains(&changed), "{changed} pixels");
}

#[test]
fn the_games_that_play_themselves_do_not_change() {
    let (Some(mut narrow), Some(mut wide)) = (game(), game()) else {
        return;
    };
    wide.set_width(640);
    for t in 0..2300 {
        narrow.step(Input(0));
        wide.step(Input(0));
        let place = |g: &Game| (g.phase(), g.player().body.px());
        assert_eq!(place(&narrow), place(&wide), "frame {t}");
    }
    assert_eq!(narrow.phase(), Phase::Demo);
}

#[test]
fn the_scenes_of_one_screen_fill_a_wide_one() {
    let (Some(mut narrow), Some(mut wide)) = (game(), game()) else {
        return;
    };
    wide.set_width(640);
    let side = (640 - WIDTH) / 2;
    // The castle, the farewell, the woods, and the opening scene with the demon.
    let story = [300, 850, 1400].map(|t| (Phase::Story, t));
    let intro = [40, 300, 600].map(|t| (Phase::Intro, t));
    for (phase, time) in story.into_iter().chain(intro) {
        let mut pictures = Vec::new();
        for g in [&mut narrow, &mut wide] {
            if phase == Phase::Story && g.phase() != phase {
                g.tell_story();
            } else if phase == Phase::Intro && g.phase() != phase {
                g.quit();
                g.step(Input(0));
                g.step(Input(Input::START));
            }
            while g.phase_time() < time {
                g.step(Input(0));
            }
            assert_eq!(g.phase(), phase);
            let mut frame = Frame::default();
            frame.draw(g);
            pictures.push(frame);
        }
        let (mut left, mut right) = (0, 0);
        for y in 0..HEIGHT {
            let line = &pictures[1].pixels.as_chunks::<4>().0[y * 640..][..640];
            let old = &pictures[0].pixels.as_chunks::<4>().0[y * WIDTH..][..WIDTH];
            assert!(line[side..side + WIDTH] == *old, "{phase:?} {time}, {y}");
            let lit = |p: &[[u8; 4]]| p.iter().filter(|p| p[..3] != [0; 3]).count();
            left += lit(&line[..side]);
            right += lit(&line[side + WIDTH..]);
        }
        // The demon is mostly night.
        let least = if time == 600 { 500 } else { 5_000 };
        assert!(left > least && right > least, "{phase:?} {time}");
    }
}

#[test]
fn who_comes_from_the_side_is_seen_before_in_a_wide_screen() {
    let Some(mut game) = game() else { return };
    game.set_width(640);
    game.step(Input(0));
    game.step(Input(Input::START));
    // The horse, Arthur and his hand go at two pixels per frame, and appear out of the picture.
    let riders = |g: &Game| {
        let view = g.intro_view()?;
        let left = |s: &gng_core::Sprite| ((588..=602).contains(&s.y) && s.x < 100).then_some(s.x);
        view.sprites.iter().filter_map(left).min()
    };
    while riders(&game).is_none() {
        game.step(Input(0));
    }
    let first = riders(&game).unwrap();
    assert!(first < -128, "appears at {first}");
    for i in 1..60 {
        game.step(Input(0));
        let now = riders(&game).unwrap();
        assert!((now - first - 2 * i).abs() <= 48, "frame {i}: {now}");
    }
}
