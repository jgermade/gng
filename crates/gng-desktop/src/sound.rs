//! Plays the sound of the game, which is made frame by frame.

use gng_audio::Player;
use sdl3::{
    AudioSubsystem,
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
};

/// Samples in a second.
const RATE: usize = 48_000;
/// Those of a frame of the game.
const FRAME: usize = RATE / 60;
/// Parts of a second that should wait to be played, and those that are a delay that is heard.
const WAITING: usize = 20;
const TOO_MANY: usize = 5;
/// How much faster or slower the game goes to keep to [`WAITING`]: 1/200.
const LARGEST_CHANGE: f64 = 0.005;
/// Bytes of a sample, for both speakers.
const SAMPLE: usize = 8;

pub struct Speaker {
    stream: AudioStreamOwner,
    player: Player,
    sides: [Vec<f32>; 2],
}

impl Speaker {
    /// `sound` is that part of the ROM set.
    pub fn new(audio: &AudioSubsystem, sound: Vec<u8>) -> Result<Self, String> {
        let spec = AudioSpec {
            freq: Some(RATE as i32),
            channels: Some(2),
            format: Some(AudioFormat::f32_sys()),
        };
        let device = audio.default_playback_device();
        let stream = device
            .open_device_stream(Some(&spec))
            .map_err(|e| e.to_string())?;
        stream.resume().map_err(|e| e.to_string())?;
        let player = Player::new(sound, RATE as f64);
        Ok(Self {
            stream,
            player,
            sides: [vec![0.0; FRAME], vec![0.0; FRAME]],
        })
    }

    fn waiting(&self) -> usize {
        // On an error there is nothing better to do than going at the normal speed.
        let bytes = self.stream.queued_bytes();
        bytes.map_or(RATE / WAITING, |bytes| bytes.max(0) as usize / SAMPLE)
    }

    /// How much longer a frame should last now.
    pub fn pace(&self) -> f64 {
        pace(self.waiting() as f64 / (RATE / WAITING) as f64)
    }

    /// Plays a frame, with the sounds that begin in it. The volume goes from 0 to 100.
    pub fn play(&mut self, sounds: &[u8], volume: u32) {
        sounds.iter().for_each(|sound| self.player.play(*sound));
        let [left, right] = &mut self.sides;
        self.player.render(left, right);
        let samples: Vec<f32> = left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect();
        let waiting = self.waiting();
        let result = (|| {
            self.stream.set_gain(volume as f32 / 100.0)?;
            if waiting > RATE / TOO_MANY {
                self.stream.clear()?;
            }
            if waiting == 0 {
                // It stopped: some silence first, so that it does not stop again at once.
                self.stream
                    .put_data_f32(&vec![0.0; (RATE / WAITING - FRAME) * 2])?;
            }
            self.stream.put_data_f32(&samples)
        })();
        if let Err(error) = result {
            eprintln!("sound: {error}");
        }
    }

    /// Something that happens while no frame is played.
    pub fn change(&mut self, sound: u8) {
        self.player.play(sound);
    }
}

/// The more that waits, as a part of what should, the longer the frames.
fn pace(waiting: f64) -> f64 {
    1.0 + (waiting - 1.0).clamp(-1.0, 1.0) * LARGEST_CHANGE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_follows_the_sound() {
        assert_eq!(pace(1.0), 1.0);
        assert_eq!((pace(0.0), pace(10.0)), (0.995, 1.005));
    }
}
