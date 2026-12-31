//! WebAssembly boundary. A handful of C-style functions over linear memory, so that no
//! binding generator is needed; `web/engine.js` is the only caller.
//!
//! The module is single threaded and each function borrows the state only while it runs.

use gng_audio::Player;
use gng_core::{Event, Game, Input, Phase, Ranking, Weapon};
use gng_render::{Edges, Frame};
use gng_rom::Rom;
use std::cell::RefCell;

#[derive(Default)]
struct State {
    /// Scratch buffer that JavaScript fills with the ZIP file.
    upload: Vec<u8>,
    message: String,
    sounds: Vec<u8>,
    game: Option<Game>,
    player: Option<Player>,
    /// Left channel followed by right channel.
    audio: Vec<f32>,
    frame: Frame,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}

/// Reserves `size` bytes for the ZIP file and returns their address.
#[no_mangle]
pub extern "C" fn upload_buffer(size: usize) -> *mut u8 {
    with(|s| {
        s.upload = vec![0; size];
        s.upload.as_mut_ptr()
    })
}

/// Starts a game with the uploaded ZIP. Returns 1, or 0 leaving a message.
#[no_mangle]
pub extern "C" fn load() -> u32 {
    with(|s| {
        let upload = std::mem::take(&mut s.upload);
        match Rom::from_zip(&upload) {
            Ok(rom) => {
                let mut game = Game::new(rom);
                game.tell_story();
                s.game = Some(game);
                1
            }
            Err(e) => {
                s.message = e.to_string();
                0
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn message_ptr() -> *const u8 {
    with(|s| s.message.as_ptr())
}

#[no_mangle]
pub extern "C" fn message_len() -> usize {
    with(|s| s.message.len())
}

/// Leaves the current game and shows the title.
#[no_mangle]
pub extern "C" fn restart() {
    with(|s| {
        if let Some(game) = &mut s.game {
            game.quit();
        }
    });
}

/// 1 while the title, or the book of "CONTINUE", waits for the start button, which then is not for
/// the menu.
#[no_mangle]
pub extern "C" fn waits_for_start() -> u32 {
    let waits = |g: &Game| {
        matches!(
            g.phase(),
            Phase::Title | Phase::Continue | Phase::Story | Phase::Demo
        )
    };
    with(|s| u32::from(s.game.as_ref().is_some_and(waits)))
}

/// Whether the last game is over, also for who could continue it.
#[no_mangle]
pub extern "C" fn nobody_plays() -> u32 {
    let nobody = |g: &Game| matches!(g.phase(), Phase::Story | Phase::Title | Phase::Demo);
    with(|s| u32::from(s.game.as_ref().is_some_and(nobody)))
}

/// Copies the ranking to the buffer of the ZIP file and returns its address. It has
/// [`ranking_len`] bytes.
#[no_mangle]
pub extern "C" fn ranking_ptr() -> *const u8 {
    with(|s| {
        s.upload = s
            .game
            .as_ref()
            .map_or(Vec::new(), |g| g.ranking().to_bytes().to_vec());
        s.upload.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn ranking_len() -> usize {
    Ranking::SIZE
}

/// Takes the ranking of another day from the buffer. What is not a ranking is ignored.
#[no_mangle]
pub extern "C" fn ranking_load() {
    with(|s| {
        let kept = Ranking::from_bytes(&std::mem::take(&mut s.upload));
        if let (Some(game), Some(ranking)) = (&mut s.game, kept) {
            game.set_ranking(ranking);
        }
    });
}

/// Copies the current game to the buffer of the ZIP file and returns how many bytes it has, or 0
/// if nobody plays. [`upload_ptr`] says where they are.
#[no_mangle]
pub extern "C" fn save() -> usize {
    with(|s| {
        s.upload = s.game.as_ref().and_then(Game::save).unwrap_or_default();
        s.upload.len()
    })
}

#[no_mangle]
pub extern "C" fn upload_ptr() -> *const u8 {
    with(|s| s.upload.as_ptr())
}

/// Goes on with the saved game of the buffer. Returns 0 if it is not one, or else how many sounds
/// to play, as [`step`]: the song that was heard.
#[no_mangle]
pub extern "C" fn restore() -> usize {
    with(|s| {
        let saved = std::mem::take(&mut s.upload);
        let Some(game) = &mut s.game else { return 0 };
        let mut song = SILENCE;
        let restored = game.restore(&saved, |game, event| {
            let sound = sound(event, game.level_index(), None);
            if sound < FIRST_EFFECT || sound == SILENCE {
                song = sound;
            }
        });
        s.sounds.clear();
        if restored {
            s.sounds.push(song);
        }
        s.sounds.len()
    })
}

/// Number of the stage, from 1.
#[no_mangle]
pub extern "C" fn stage() -> usize {
    with(|s| s.game.as_ref().and_then(Game::stage_number).unwrap_or(0))
}

#[no_mangle]
pub extern "C" fn score() -> u32 {
    with(|s| s.game.as_ref().map_or(0, |g| g.hud().score))
}

/// Lives that are left, as the game shows them.
#[no_mangle]
pub extern "C" fn lives() -> u32 {
    with(|s| s.game.as_ref().map_or(0, |g| g.hud().lives))
}

/// Column of the picture where Arthur is.
#[no_mangle]
pub extern "C" fn arthur_at() -> i32 {
    let column = |g: &Game| g.player().body.px().0 - g.view().0;
    with(|s| s.game.as_ref().map_or(0, column))
}

/// Sound numbers of the original game: below 32 are songs, from 32 on effects.
const FIRST_EFFECT: u8 = 32;
const SILENCE: u8 = 0xF0;

fn sound(event: Event, level: usize, weapon: Option<Weapon>) -> u8 {
    // Each stage has its song, followed by the one of its boss.
    let songs = match level {
        0 => 0x0C,
        1 => 0x0E,
        5 => 0x12,
        7 => 0x14,
        9 => 0x16,
        _ => 0x10,
    };
    match event {
        // Heard in the original at the same moments.
        Event::Appear => songs,
        Event::Start | Event::Blackout => SILENCE,
        Event::Intro => 0x00,
        Event::Thunder => 0x4C,
        Event::Map => 0x0A,
        Event::Jump => 0x3D,
        Event::Land => 0x3E,
        Event::Throw => match weapon {
            Some(Weapon::Dagger) => 0x31,
            Some(Weapon::Sword | Weapon::Axe) => 0x32,
            Some(Weapon::Disc) => 0x44,
            _ => 0x30,
        },
        Event::Shatter => 0x34,
        Event::Charge => 0x3A,
        Event::Magic(weapon) => match weapon {
            Weapon::Lance => 0x3F,
            Weapon::Dagger => 0x44,
            Weapon::Sword => 0x42,
            Weapon::Fire | Weapon::Axe => 0x43,
            Weapon::Disc => 0x41,
            // It has no magic.
            Weapon::Cannon => SILENCE,
        },
        Event::MirrorLands => 0x41,
        Event::Clang => 0x36,
        Event::Kill if level > 0 => 0x6A,
        Event::Kill => 0x4F,
        Event::Hurt => 0x45,
        Event::Die => 0x08,
        Event::Pickup => 0x65,
        Event::PickupArmor => 0x39,
        Event::ReaperRise => 0x4E,
        Event::PlantSpit => 0x52,
        Event::NinjaFlight => 0x54,
        Event::PigmanGrunt => 0x68,
        Event::RockLands => 0x59,
        Event::AntlionClicks => 0x55,
        Event::DevilLaughs => 0x5F,
        Event::FireBursts => 0x60,
        Event::LionLands => 0x61,
        Event::LionDies => 0x62,
        Event::KnightCrawls => 0x24,
        Event::GremlinDives => 0x6D,
        Event::TongueSlaps => 0x6E,
        Event::CloudRumbles => 0x27,
        Event::CloudRushes => 0x28,
        Event::CloudDies => 0x70,
        Event::CaterpillarWakes => 0x71,
        Event::CaterpillarSpits => 0x72,
        Event::FaceSpits => 0x73,
        Event::CoinFlies => 0x76,
        Event::MoraySpits => 0x78,
        Event::FlowerSinks => 0x79,
        Event::FlowerCloses => 0x7A,
        Event::LouseHatches => 0x7E,
        Event::WormComes => 0x2A,
        Event::DragonComes => 0x20,
        Event::FlailFlies => 0x21,
        Event::DemonBreathes => 0x60,
        Event::MaggotFalls => 0x25,
        Event::RayGathers => 0x2C,
        Event::RayFlies => 0x2D,
        Event::FloorBreaks => 0x56,
        Event::LuciferDies => 0x2F,
        Event::Advice => 0x17,
        Event::Ending => 0x19,
        Event::Parade => 0x0C,
        Event::ChestRise => 0x50,
        Event::BossWake => songs + 1,
        Event::BossHit if level == 9 => 0x2E,
        Event::BossHit => 0x67,
        Event::BossFire => 0x58,
        Event::BossDie => 0x57,
        Event::Clear => 0x02,
        Event::GameOver => 0x01,
        Event::Name => 0x04,
        Event::Ranking => 0x06,
        Event::Continue => 0x0B,
    }
}

/// Asks for a wider picture, from 384 pixels, and returns the width that it has.
#[no_mangle]
pub extern "C" fn set_width(width: u32) -> u32 {
    with(|s| match &mut s.game {
        Some(game) => {
            game.set_width(width.min(10_000) as i32);
            game.width() as u32
        }
        None => 0,
    })
}

/// Rounds the steps of the outlines, or shows the pixels of the original.
#[no_mangle]
pub extern "C" fn set_edges(edges: u32) {
    with(|s| {
        s.frame.edges = match edges {
            0 => Edges::Hard,
            1 => Edges::Soft,
            _ => Edges::Bright,
        };
    });
}

/// Corrects the faults of the original (1), or leaves them (0).
#[no_mangle]
pub extern "C" fn set_fixes(on: u32) {
    with(|s| {
        if let Some(game) = &mut s.game {
            game.set_fixes(on != 0);
        }
    });
}

/// Advances one frame with the given buttons (see `gng_core::Input`).
/// Returns how many sounds to play, found at [`sounds_ptr`].
#[no_mangle]
pub extern "C" fn step(buttons: u32) -> usize {
    with(|s| {
        let Some(game) = &mut s.game else { return 0 };
        let playing = game.phase() != Phase::Title;
        game.step(Input(buttons as u8));
        s.sounds.clear();
        if playing && game.phase() == Phase::Title {
            s.sounds.push(SILENCE);
        }
        let (level, weapon) = (game.level_index(), game.hud().weapon);
        // The cannon is silent.
        let silent = |e: &&Event| **e == Event::Throw && weapon == Some(Weapon::Cannon);
        let events = game.events().iter().filter(|e| !silent(e));
        s.sounds.extend(events.map(|e| sound(*e, level, weapon)));
        s.sounds.len()
    })
}

#[no_mangle]
pub extern "C" fn sounds_ptr() -> *const u8 {
    with(|s| s.sounds.as_ptr())
}

/// Prepares a separate instance of the module to play sound only, from the uploaded ZIP.
#[no_mangle]
pub extern "C" fn audio_load(sample_rate: f64) -> u32 {
    with(|s| {
        let upload = std::mem::take(&mut s.upload);
        s.player = gng_rom::sound_from_zip(&upload)
            .ok()
            .map(|rom| Player::new(rom, sample_rate));
        u32::from(s.player.is_some())
    })
}

#[no_mangle]
pub extern "C" fn audio_play(sound: u32) {
    with(|s| {
        let Some(player) = &mut s.player else { return };
        match sound as u8 {
            SILENCE => player.stop_song(),
            song @ ..FIRST_EFFECT => player.play_song(song),
            effect => player.play_effect(effect - FIRST_EFFECT),
        }
    })
}

/// Produces `count` samples per channel and returns the address of the left channel, as
/// 32-bit floats; the right channel follows it.
#[no_mangle]
pub extern "C" fn audio_render(count: usize) -> *const f32 {
    with(|s| {
        s.audio.resize(count * 2, 0.0);
        let (left, right) = s.audio.split_at_mut(count);
        if let Some(player) = &mut s.player {
            player.render(left, right);
        }
        s.audio.as_ptr()
    })
}

/// Draws the current state and returns the address of the RGBA pixels.
#[no_mangle]
pub extern "C" fn draw() -> *const u8 {
    with(|s| {
        if let Some(game) = &s.game {
            s.frame.draw(game);
        }
        s.frame.pixels.as_ptr()
    })
}
