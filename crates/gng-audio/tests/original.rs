//! Checks the sequencer with the real ROM, given by the `GNG_ROM` environment variable.
//! Without it these tests are skipped.
//!
//! The checksums below were taken when every song and effect produced exactly the same chip
//! writes as the original sound program, tick by tick, during one minute.

use gng_audio::{Chip, Player, Sequencer};

fn sound_rom() -> Option<Vec<u8>> {
    let Some(path) = std::env::var_os("GNG_ROM") else {
        eprintln!("skipped: set GNG_ROM to the path of the ROM set");
        return None;
    };
    let zip = std::fs::read(path).expect("GNG_ROM must be readable");
    Some(gng_rom::sound_from_zip(&zip).expect("GNG_ROM must be a valid set"))
}

/// FNV-1a over all writes.
struct Hash(u64);

impl Chip for Hash {
    fn write(&mut self, register: u8, value: u8) {
        for byte in [register, value] {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3);
        }
    }
}

fn hash(rom: &[u8], numbers: std::ops::Range<u8>, song: bool) -> u64 {
    let mut hash = Hash(0xCBF2_9CE4_8422_2325);
    for number in numbers {
        let mut sequencer = Sequencer::new(rom.to_vec());
        if song {
            sequencer.play_song(&mut hash, number);
        } else {
            sequencer.play_effect(&mut hash, number);
        }
        for _ in 0..5000 {
            sequencer.tick(&mut hash);
            hash.write(0, 0);
        }
    }
    hash.0
}

#[test]
fn songs_write_the_same_as_the_original_program() {
    let Some(rom) = sound_rom() else { return };
    assert_eq!(Sequencer::new(rom.clone()).song_count(), 32);
    assert_eq!(
        format!("{:016x}", hash(&rom, 0..32, true)),
        "ffb66203c6a2edb4"
    );
}

#[test]
fn effects_write_the_same_as_the_original_program() {
    let Some(rom) = sound_rom() else { return };
    assert_eq!(Sequencer::new(rom.clone()).effect_count(), 96);
    assert_eq!(
        format!("{:016x}", hash(&rom, 0..96, false)),
        "da8fcef24d81a9e8"
    );
}

#[test]
fn songs_can_be_heard() {
    let Some(rom) = sound_rom() else { return };
    let mut player = Player::new(rom, 48_000.0);
    player.play_song(1);
    let (mut left, mut right) = (vec![0.0; 96_000], vec![0.0; 96_000]);
    player.render(&mut left, &mut right);
    let peak = |s: &[f32]| s.iter().fold(0f32, |m, v| m.max(v.abs()));
    assert!((0.1..1.0).contains(&peak(&left)) && (0.1..1.0).contains(&peak(&right)));
}
