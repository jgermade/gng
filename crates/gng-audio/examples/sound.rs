//! Plays a song or effect into a WAV file, or lists its writes to the chip.
//!
//! `sound <rom.zip> <s|e><number> <ticks> [out.wav|out.raw]`

use gng_audio::{Chip, Opm, Player, Sequencer};
use std::io::Write;

struct Log(u32);

impl Chip for Log {
    fn write(&mut self, register: u8, value: u8) {
        println!("{} {register:02x} {value:02x}", self.0);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [rom, what, ticks, out @ ..] = &args[..] else {
        return Err("usage: sound <rom.zip> <s|e><number> <ticks> [out.wav]".into());
    };
    let data = gng_rom::sound_from_zip(&std::fs::read(rom)?)?;
    let song = what.starts_with('s');
    let number: u8 = what[1..].parse()?;
    let ticks: u32 = ticks.parse()?;
    let Some(out) = out.first() else {
        let (mut sequencer, mut log) = (Sequencer::new(data), Log(0));
        if song {
            sequencer.play_song(&mut log, number);
        } else {
            sequencer.play_effect(&mut log, number);
        }
        for _ in 0..ticks {
            log.0 += 1;
            sequencer.tick(&mut log);
        }
        return Ok(());
    };
    if out.ends_with(".raw") {
        // Stereo 32-bit integers at the rate of the chip, to compare synthesizers.
        let (mut sequencer, mut chip) = (Sequencer::new(data), Opm::new());
        if song {
            sequencer.play_song(&mut chip, number);
        } else {
            sequencer.play_effect(&mut chip, number);
        }
        let mut raw = Vec::new();
        for _ in 0..ticks {
            sequencer.tick(&mut chip);
            for _ in 0..224 {
                raw.extend(chip.sample().map(i32::to_le_bytes).as_flattened());
            }
        }
        std::fs::write(out, raw)?;
        return Ok(());
    }
    const RATE: u32 = 48_000;
    let mut player = Player::new(data, f64::from(RATE));
    if song {
        player.play_song(number);
    } else {
        player.play_effect(number);
    }
    let count = (f64::from(ticks) * 224.0 / gng_audio::SAMPLE_RATE * f64::from(RATE)) as usize;
    let (mut left, mut right) = (vec![0.0; count], vec![0.0; count]);
    player.render(&mut left, &mut right);
    let size = count as u32 * 4;
    let mut wav = b"RIFF".to_vec();
    wav.extend((size + 36).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 4).to_le_bytes());
    wav.extend(b"\x04\0\x10\0data");
    wav.extend(size.to_le_bytes());
    for (l, r) in left.iter().zip(&right) {
        for v in [l, r] {
            wav.extend(((v * 32767.0) as i16).to_le_bytes());
        }
    }
    std::fs::File::create(out)?.write_all(&wav)?;
    Ok(())
}
