//! Plays a scripted game without a window, for development.
//!
//! `play <rom.zip> <script> [out-prefix]`
//!
//! The script is a comma separated list of steps:
//! `<frames>[buttons]` holds buttons (`r l d u f j s`), `@x:y` teleports, `!` saves a PPM
//! image to `<out-prefix>N.ppm`, `wN` changes the weapon, `g` gives the gold armor, `pN` goes to a scene of the parade, `xN` sets the
//! width, `e` changes the edges: hard, soft, bright, `?` prints the state and `i` toggles invulnerability.

use gng_core::{Armor, Game, Input, Weapon};
use gng_render::{Edges, Frame, HEIGHT};
use gng_rom::Rom;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [rom, script, rest @ ..] = &args[..] else {
        return Err("usage: play <rom.zip> <script> [out-prefix]".into());
    };
    let prefix = rest.first().map_or("frame", String::as_str);
    let mut game = Game::new(Rom::from_zip(&std::fs::read(rom)?)?);
    let (mut frame, mut shots) = (Frame::default(), 0);
    let mut protected = false;
    for step in script.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(to) = step.strip_prefix('@') {
            let (x, y) = to.split_once(':').ok_or("teleport needs x:y")?;
            game.teleport(x.parse()?, y.parse()?);
        } else if step == "!" {
            frame.draw(&game);
            let mut ppm = format!("P6 {} {HEIGHT} 255\n", frame.width()).into_bytes();
            ppm.extend(frame.pixels.as_chunks::<4>().0.iter().flat_map(|p| &p[..3]));
            std::fs::write(format!("{prefix}{shots}.ppm"), ppm)?;
            shots += 1;
        } else if let Some(n) = step.strip_prefix('p') {
            game.show_scene(n.parse()?);
        } else if let Some(n) = step.strip_prefix('x') {
            game.set_width(n.parse()?);
        } else if step == "e" {
            frame.edges = match frame.edges {
                Edges::Hard => Edges::Soft,
                Edges::Soft => Edges::Bright,
                Edges::Bright => Edges::Hard,
            };
        } else if step == "g" {
            game.dress(Armor::Gold);
        } else if step == "i" {
            protected = !protected;
        } else if let Some(n) = step.strip_prefix('w') {
            game.arm(Weapon::ALL[n.parse::<usize>()?]);
        } else if step == "?" {
            let p = game.player();
            println!(
                "{:?} {:?} {:?} cam {:?} {:?}",
                game.phase(),
                p.body.px(),
                p.armor,
                game.camera(),
                game.hud()
            );
        } else {
            let split = step
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(step.len());
            let (count, buttons) = step.split_at(split);
            let mask = buttons.chars().try_fold(0, |m, c| {
                Ok::<u8, String>(
                    m | match c {
                        'r' => Input::RIGHT,
                        'l' => Input::LEFT,
                        'd' => Input::DOWN,
                        'u' => Input::UP,
                        'f' => Input::FIRE,
                        'j' => Input::JUMP,
                        's' => Input::START,
                        _ => return Err(format!("unknown button {c}")),
                    },
                )
            })?;
            for _ in 0..count.parse::<u32>()? {
                if protected {
                    game.protect(9);
                }
                game.step(Input(mask));
            }
        }
    }
    Ok(())
}
