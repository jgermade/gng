//! Sound of the original game: a player for the sequences in the sound ROM and a synthesizer
//! for the instruments. No original code is executed.

pub mod cues;
mod opm;
mod sequencer;

pub use opm::{Opm, SAMPLE_RATE};
pub use sequencer::{Chip, Sequencer};

/// Chip samples between two steps of the sequencer.
const TICK: u32 = 224;
/// The chip adds up channels of 14 bits; leave headroom for a few loud ones.
const GAIN: f32 = 1.0 / 32768.0;

/// Produces audio at any sample rate.
pub struct Player {
    sequencer: Sequencer,
    chip: Opm,
    until_tick: u32,
    /// Chip samples per output sample, and position between the last two chip samples.
    ratio: f64,
    position: f64,
    last: [f32; 2],
    current: [f32; 2],
}

impl Player {
    pub fn new(sound_rom: Vec<u8>, sample_rate: f64) -> Self {
        Self {
            sequencer: Sequencer::new(sound_rom),
            chip: Opm::new(),
            until_tick: 0,
            ratio: SAMPLE_RATE / sample_rate.max(8000.0),
            position: 0.0,
            last: [0.0; 2],
            current: [0.0; 2],
        }
    }

    /// Plays one of the sounds of [`cues`]: a song, an effect or silence.
    pub fn play(&mut self, sound: u8) {
        match sound {
            cues::SILENCE => self.stop_song(),
            song @ ..cues::FIRST_EFFECT => self.play_song(song),
            effect => self.play_effect(effect - cues::FIRST_EFFECT),
        }
    }

    pub fn play_song(&mut self, number: u8) {
        self.sequencer.play_song(&mut self.chip, number);
    }
    pub fn stop_song(&mut self) {
        self.sequencer.stop_song(&mut self.chip);
    }
    pub fn play_effect(&mut self, number: u8) {
        self.sequencer.play_effect(&mut self.chip, number);
    }
    pub fn song_playing(&self) -> bool {
        self.sequencer.song_playing()
    }

    fn chip_sample(&mut self) -> [f32; 2] {
        if self.until_tick == 0 {
            self.until_tick = TICK;
            self.sequencer.tick(&mut self.chip);
        }
        self.until_tick -= 1;
        self.chip.sample().map(|s| s as f32 * GAIN)
    }

    /// Fills both channels with samples between -1 and 1.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            self.position += self.ratio;
            while self.position >= 1.0 {
                self.position -= 1.0;
                self.last = self.current;
                self.current = self.chip_sample();
            }
            let mix = |c: usize| {
                let t = self.position as f32;
                (self.last[c] + (self.current[c] - self.last[c]) * t).clamp(-1.0, 1.0)
            };
            (*l, *r) = (mix(0), mix(1));
        }
    }
}
