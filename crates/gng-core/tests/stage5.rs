//! Plays the fifth stage with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped, because the ROM cannot be part of the repository.

use gng_core::{Event, Game, Image, Input, Phase, Weapon};
use gng_rom::Rom;

const LEVEL: usize = 7;
const DEMON: u32 = 0x4_1BBE;
const TITAN: u32 = 0x2_44D8;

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
    game.step(Input(0));
    game.step(Input(Input::START));
    while game.phase() != Phase::Play {
        game.step(Input(0));
    }
    Some(game)
}

/// Parts of the way through the castle.
enum Part {
    /// Walks to an x.
    To(i32),
    /// Climbs the ladder at an x until this height.
    Up(i32, i32),
    /// Jumps to one side from where it is, and goes on to an x.
    Leap(i32),
}
use Part::{Leap, To, Up};

/// Follows the way and returns the frames that it took.
fn follow(g: &mut Game, way: &[Part]) -> u32 {
    let mut frames = 0;
    for (i, part) in way.iter().enumerate() {
        let (mut last, mut stuck) = (0, 0);
        for t in 0.. {
            let (x, y) = g.player().body.px();
            assert!(t < 2500, "part {i}: stuck at {x},{y}");
            stuck = if x == last { stuck + 1 } else { 0 };
            last = x;
            let toward = |goal: i32| if goal > x { Input::RIGHT } else { Input::LEFT };
            // Throws lances, which stop him, and jumps when something is in the way.
            let walk = |goal: i32| match t % 40 {
                0..3 if stuck > 6 => toward(goal) | Input::JUMP,
                20 if stuck > 6 => toward(goal) | Input::FIRE,
                0 => toward(goal) | Input::FIRE,
                _ => toward(goal),
            };
            let input = match *part {
                To(goal) | Leap(goal) if (x - goal).abs() <= 1 => break,
                Up(_, top) if y >= top => break,
                Leap(goal) if t < 3 => toward(goal) | Input::JUMP,
                Leap(goal) => toward(goal),
                To(goal) => walk(goal),
                Up(at, _) if (x - at).abs() > 1 => walk(at),
                Up(..) => Input::UP,
            };
            g.protect(9);
            g.step(Input(input));
            frames += 1;
            assert!(g.player().alive(), "part {i}: died at {x},{y}");
        }
    }
    frames
}

#[test]
fn the_castle_can_be_climbed() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    assert_eq!(g.stage_number(), Some(5));
    let lower = [
        Up(302, 200),
        To(784),
        Up(784, 176),
        Up(976, 288),
        Leap(900),
        Up(400, 500),
        Leap(520),
        Up(590, 578),
        Up(750, 658),
        Up(590, 742),
        To(1050),
    ];
    let frames = follow(g, &lower);
    println!("lower part: {frames}");
    let upper = [Up(1104, 980), Leap(1200), Up(1488, 1116)];
    println!("upper part: {}", follow(g, &upper));
    beat(g, TITAN);
    beat(g, TITAN);
    let last = [
        To(2640),
        Leap(2560),
        To(2440),
        Leap(2500),
        Up(2526, 1478),
        To(2590),
        Leap(2660),
        Up(2928, 1618),
        To(3180),
    ];
    println!("last part: {}", follow(g, &last));
}

/// Beats what has a picture of this table and is on the screen.
fn beat(g: &mut Game, table: u32) {
    for t in 0..6000 {
        let enemy = g.sprites().into_iter().find_map(|s| match s.image {
            Image::Table(at, _) if at == table => Some((s.x, s.y)),
            _ => None,
        });
        let Some((ex, _)) = enemy else { return };
        let (x, _) = g.player().body.px();
        let side = if ex >= x { Input::RIGHT } else { Input::LEFT };
        let away = (Input::LEFT | Input::RIGHT) & !side;
        let input = match t % 40 {
            // Not too near.
            _ if (ex - x).abs() < 60 => away,
            0 => side,
            1..3 => Input::JUMP,
            12 | 28 => Input::FIRE,
            _ => 0,
        };
        g.protect(9);
        g.step(Input(input));
        assert!(g.player().alive());
    }
    panic!("{table:x} is alive");
}

#[test]
fn a_demon_lets_nobody_in() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(1200, 984);
    let mut burns = false;
    for t in 0..600 {
        // Not even by jumping.
        let jump = if t % 60 < 3 { Input::JUMP } else { 0 };
        burns |= g.events().contains(&Event::DemonBreathes);
        g.protect(9);
        g.step(Input(Input::RIGHT | jump));
        assert!(g.player().body.px().0 <= 1312);
    }
    assert!(burns);
    let score = g.hud().score;
    beat(g, DEMON);
    assert!(g.hud().score >= score + 1000);
    follow(g, &[To(1440)]);
}

#[test]
fn dragons_come_out_of_the_walls() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    let mut most = 0;
    for _ in 0..1200 {
        g.protect(9);
        g.step(Input(0));
        let head = |s: &&gng_core::Sprite| matches!(s.image, Image::Table(0x3_044A, 0..=9));
        most = most.max(g.sprites().iter().filter(head).count());
    }
    assert_eq!(most, 3);
}

/// Beats the boss and takes the key.
fn take_the_key(g: &mut Game) {
    g.teleport(3200, 1640);
    let (mut last, mut wins) = (0, 0);
    for t in 0..14_000 {
        let body = g.sprites().into_iter().find_map(|s| match s.image {
            // Only while it has its colors.
            Image::Table(0x4_C052, 0) => Some((s.x, s.y)),
            _ => None,
        });
        let (x, _) = g.player().body.px();
        let input = match body {
            None if x < 3400 => Input::RIGHT,
            None => 0,
            Some((bx, _)) if (bx - x).abs() > 70 => {
                if bx > x {
                    Input::RIGHT
                } else {
                    Input::LEFT
                }
            }
            Some(_) => match t % 36 {
                0..3 => Input::JUMP,
                10 | 16 | 22 => Input::UP | Input::FIRE,
                _ => Input::UP,
            },
        };
        g.protect(9);
        g.step(Input(input));
        assert!(g.player().alive());
        if g.events().contains(&Event::Clear) {
            wins = t;
        }
        // Then the key falls, and Arthur goes for it.
        if wins > 0 {
            last = t;
            break;
        }
    }
    assert!(wins > 0, "Arthur at {:?}", g.player().body.px());
    println!("won after {last} frames");
    for t in 0..900 {
        // It rests where it finds the floor, which depends on where the boss was.
        let key = |s: gng_core::Sprite| matches!(s.image, Image::Table(0x4_B066, _)).then_some(s.x);
        let key = g.sprites().into_iter().find_map(key).unwrap_or(3460);
        let input = match key - g.player().body.px().0 {
            3.. => Input::RIGHT,
            ..-3 => Input::LEFT,
            _ => 0,
        };
        g.protect(9);
        g.step(Input(if t < 150 { 0 } else { input }));
        if g.phase() == Phase::Clear {
            break;
        }
    }
    assert!(g.door_open().is_some(), "no key");
}

#[test]
fn the_old_man_sends_arthur_back_the_first_time() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    take_the_key(g);
    assert!(g.events().contains(&Event::Advice));
    let (mut said, mut before) = (Vec::new(), 0);
    for _ in 0..4000 {
        g.step(Input(0));
        let letters = match g.phase() {
            Phase::Advice => {
                let at = g.player().body.px();
                assert!(g.sprites().iter().any(|s| (s.x, s.y) == at));
                g.advice_view().text.len()
            }
            Phase::Clear => continue,
            _ => 0,
        };
        if letters < before {
            said.push(before);
        }
        before = letters;
        if g.phase() == Phase::Play {
            break;
        }
    }
    // What the old man says, and the lady.
    assert_eq!(said, [166, 148]);
    assert_eq!((g.phase(), g.level_index()), (Phase::Play, 0));
}

#[test]
fn the_last_door_only_opens_for_the_cannon() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.set_rounds(1);
    take_the_key(g);
    // Only the old man comes now, and a button makes him go.
    let mut frames = 0;
    while g.phase() != Phase::Play {
        g.step(Input(if frames == 200 { Input::FIRE } else { 0 }));
        frames += 1;
        assert!(frames < 600);
    }
    assert_eq!(g.level_index(), LEVEL);
    g.arm(Weapon::Cannon);
    take_the_key(g);
    let mut maps = 0;
    for _ in 0..900 {
        if g.level_index() == 9 && g.phase() == Phase::Play {
            break;
        }
        g.step(Input(0));
        maps += usize::from(g.phase() == Phase::Map);
    }
    assert_eq!((g.level_index(), maps), (9, 0));
    assert_eq!(g.hud().weapon, Some(Weapon::Cannon));
}

#[test]
fn a_fog_goes_around_arthur_and_then_throws_rays() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(2400, 1290);
    // The nearest eye and the rays, from the time when the fog comes around him.
    let (mut path, mut rays) = (Vec::new(), Vec::new());
    for t in 0..1100 {
        g.protect(9);
        g.step(Input(0));
        let sprites = g.sprites();
        let count = |table| {
            let of = |s: &&gng_core::Sprite| matches!(s.image, Image::Table(t, _) if t == table);
            sprites.iter().filter(of).count()
        };
        let eye = |s: &&gng_core::Sprite| matches!(s.image, Image::Table(0x3_3A5A, 0));
        let Some(eye) = sprites.iter().find(eye) else {
            continue;
        };
        let at = g.player().body.px();
        path.push((eye.x - at.0, eye.y - at.1));
        if count(0x3_4502) > 0 {
            rays.push(t);
        }
    }
    // An ellipse, as wide as in the original.
    let around = &path[70..330];
    let wide = around.iter().map(|p| p.0.abs()).max().unwrap();
    let high = around.iter().map(|p| p.1.abs()).max().unwrap();
    assert!(
        (115..=130).contains(&wide) && (74..=95).contains(&high),
        "{wide} {high}"
    );
    // Then it stops twice, and only the next time there are rays.
    let still = path.windows(2).filter(|p| p[0] == p[1]).count();
    assert!(still >= 119, "{still}");
    assert!(rays.len() > 100 && rays[0] > 700, "{rays:?}");
}

#[test]
fn the_clouds_of_a_fog_follow_it_and_turn_around_it() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(2400, 1290);
    // In each frame, how far the large clouds are from the eye.
    let (mut together, mut late, mut rings) = (0, 0, 0);
    for _ in 0..1100 {
        g.protect(9);
        g.step(Input(0));
        let sprites = g.sprites();
        let of = |frames: std::ops::Range<u16>| {
            let is = move |s: &&gng_core::Sprite| matches!(s.image, Image::Table(0x3_3A5A, f) if frames.contains(&f));
            sprites
                .iter()
                .filter(is)
                .map(|s| (s.x, s.y))
                .collect::<Vec<_>>()
        };
        let Some(&eye) = of(0..1).first() else {
            continue;
        };
        let far = |at: &(i32, i32)| ((at.0 - eye.0).pow(2) + (at.1 - eye.1).pow(2)).isqrt();
        let clouds: Vec<_> = of(3..12).iter().map(far).filter(|d| *d < 60).collect();
        let ring = clouds.iter().filter(|d| (22..=25).contains(*d)).count();
        let small = clouds.iter().filter(|d| (14..=16).contains(*d)).count();
        rings += u32::from(ring >= 8 && small >= 4);
        late += u32::from(clouds.iter().any(|d| *d > 38));
        together += u32::from(clouds.iter().all(|d| *d <= 32));
    }
    assert!(
        rings > 150 && late > 20 && together > 400,
        "{rings} {late} {together}"
    );
}

#[test]
fn imps_come_only_to_the_rooms_before_the_boss() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    let mut most_at = |x, y| {
        g.teleport(x, y);
        (0..1500)
            .map(|_| {
                g.protect(9);
                g.step(Input(0));
                let imp = |s: &gng_core::Sprite| matches!(s.image, Image::Table(0x2_E876, _));
                g.sprites().into_iter().filter(imp).count()
            })
            .max()
    };
    assert_eq!(most_at(2400, 1290), Some(0));
    assert_eq!(most_at(2900, 1620), Some(3));
}

#[test]
fn an_imp_waits_after_its_dive_and_goes_away_down() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(2900, 1620);
    // The imp that has been longest in the same place.
    let (mut at, mut still) = ((0, 0), 0);
    for _ in 0..12_000 {
        g.protect(9);
        g.step(Input(0));
        let imps: Vec<_> = g
            .sprites()
            .into_iter()
            .filter(|s| matches!(s.image, Image::Table(0x2_E876, _)))
            .map(|s| (s.x, s.y))
            .collect();
        if imps.contains(&at) {
            still += 1;
        } else if still >= 200 {
            assert_eq!(still, 257);
            assert!(imps.iter().any(|&(x, y)| x == at.0 && y < at.1));
            return;
        } else {
            still = 0;
            at = imps.into_iter().find(|i| i.1 > 1700).unwrap_or(at);
        }
    }
    panic!("no imp has dived");
}

#[test]
fn the_fly_stays_in_the_screen_and_comes_back_at_the_other_side_of_arthur() {
    let Some(mut game) = game() else { return };
    let g = &mut game;
    g.teleport(3420, 1620);
    let mut last: Option<(i32, i32)> = None;
    let (mut gone, mut flights) = (0, 0);
    for _ in 0..6000 {
        g.protect(9);
        g.step(Input(0));
        let head = |s: &gng_core::Sprite| matches!(s.image, Image::Table(0x4_C052, _));
        let Some(head) = g.sprites().into_iter().find(head) else {
            gone += 1;
            continue;
        };
        let (at, camera) = ((head.x, head.y), g.camera());
        assert!(
            (-26..=410).contains(&(at.0 - camera.0)),
            "{at:?} {camera:?}"
        );
        assert!((47..=261).contains(&(at.1 - camera.1)), "{at:?} {camera:?}");
        let x = g.player().body.px().0;
        match last {
            // The gray pictures flicker.
            Some(last) if gone > 20 => {
                flights += 1;
                assert_ne!(last.0 < x, at.0 < x, "{last:?} {at:?} {x}");
            }
            // It goes at the same speed to all sides.
            Some(last) if gone == 0 => {
                let far = (at.0 - last.0).abs().max((at.1 - last.1).abs());
                assert!(far <= 2, "{last:?} {at:?}");
            }
            _ => {}
        }
        (last, gone) = (Some(at), 0);
    }
    assert!(flights >= 8, "{flights}");
}

#[test]
fn dragons_do_not_come_from_a_hole_next_to_arthur() {
    let Some(mut game) = game() else { return };
    // From here he sees three holes. The nearest one is 44 pixels away, and was never used in 38
    // dragons of the original. The other two were, by chance.
    let (near, others) = ((464, 80), [(368, 80), (368, 144)]);
    let mut used = Vec::new();
    game.teleport(420, 88);
    for _ in 0..8000 {
        game.carry_to(420, 88);
        game.protect(9);
        game.step(Input(0));
        let dragon = |s: &gng_core::Sprite| matches!(s.image, Image::Table(0x3_044A, _));
        let pieces: Vec<_> = game.sprites().into_iter().filter(dragon).collect();
        // All its pieces are together only when it is born.
        let born = |(x, y): (i32, i32)| {
            let at = |s: &&gng_core::Sprite| (s.x - x).abs() < 6 && (s.y - y).abs() < 6;
            pieces.iter().filter(at).count() >= 8
        };
        assert!(!born(near));
        used.extend(others.into_iter().filter(|hole| born(*hole)));
    }
    assert!(others.iter().all(|hole| used.contains(hole)), "{used:?}");
}
