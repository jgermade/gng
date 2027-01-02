//! Which sound of the original is heard when something happens in the game.

use gng_core::{Event, Game, Input, Phase, Weapon};

/// Sound numbers of the original game: below 32 are songs, from 32 on effects.
pub const FIRST_EFFECT: u8 = 32;
/// The one that stops the song.
pub const SILENCE: u8 = 0xF0;

/// The sound of an event, in a level and with a weapon.
pub fn sound(event: Event, level: usize, weapon: Option<Weapon>) -> u8 {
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

/// Advances the game one frame, and adds the sounds to play.
pub fn step(game: &mut Game, input: Input, sounds: &mut Vec<u8>) {
    let playing = game.phase() != Phase::Title;
    game.step(input);
    if playing && game.phase() == Phase::Title {
        sounds.push(SILENCE);
    }
    let (level, weapon) = (game.level_index(), game.hud().weapon);
    // The cannon is silent.
    let silent = |e: &&Event| **e == Event::Throw && weapon == Some(Weapon::Cannon);
    let events = game.events().iter().filter(|e| !silent(e));
    sounds.extend(events.map(|e| sound(*e, level, weapon)));
}

/// Goes on with a saved game, and returns the song that was heard. None if it is not one.
pub fn restore(game: &mut Game, saved: &[u8]) -> Option<u8> {
    let mut song = SILENCE;
    let restored = game.restore(saved, |game, event| {
        let sound = sound(event, game.level_index(), None);
        if sound < FIRST_EFFECT || sound == SILENCE {
            song = sound;
        }
    });
    restored.then_some(song)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stage_has_its_song_and_that_of_its_boss() {
        assert_eq!(sound(Event::Appear, 0, None), 0x0C);
        assert_eq!(sound(Event::BossWake, 9, None), 0x17);
        assert_eq!(sound(Event::Throw, 0, Some(Weapon::Disc)), 0x44);
    }
}
