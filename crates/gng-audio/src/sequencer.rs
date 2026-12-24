//! Plays the music and effect sequences of the sound ROM by turning them into writes to the
//! sound chip, one [`Sequencer::tick`] every 224 chip samples (about 250 times per second).
//!
//! Formats are documented in `RECORD/2026-12-24.sound-formats`. "Address" always means a
//! position as stored in the ROM; effects live in a bank that is seen at 0x8000.

/// Receives writes of a value to a chip register.
pub trait Chip {
    fn write(&mut self, register: u8, value: u8);
}

const SONGS: usize = 0x0DF0;
const SONG_VOICES: usize = 0x0E33;
const VOICE_SIZE: usize = 0x28;
const EFFECTS: usize = 0x8000;
const EFFECT_VOICE_SIZE: usize = 0x1A;
/// Curves that shape loudness by pitch: 128 levels, and 16 x 16 products.
const PITCH_CURVES: usize = 0x06C3;
const PRODUCTS: usize = 0x074F;
/// Note number to chip key code.
const KEY_CODES: usize = 0x0AE4;

/// Chip register groups, one register per channel (and operator).
mod reg {
    pub const TEST: u8 = 0x01;
    pub const KEY_ON: u8 = 0x08;
    pub const NOISE: u8 = 0x0F;
    pub const LFO_FREQUENCY: u8 = 0x18;
    pub const LFO_DEPTH: u8 = 0x19;
    pub const LFO_WAVE: u8 = 0x1B;
    pub const CONNECTION: u8 = 0x20;
    pub const KEY_CODE: u8 = 0x28;
    pub const KEY_FRACTION: u8 = 0x30;
    pub const LFO_SENSITIVITY: u8 = 0x38;
    pub const DETUNE: u8 = 0x40;
    pub const LEVEL: u8 = 0x60;
    pub const RATE: u8 = 0x80;
    pub const RELEASE: u8 = 0xE0;
}

/// Lowest algorithm in which each operator, in register order, is audible by itself.
const AUDIBLE_FROM: [u8; 4] = [7, 5, 4, 0];

struct Data(Vec<u8>);

impl Data {
    fn u8(&self, at: usize) -> u8 {
        self.0.get(at).copied().unwrap_or(0)
    }
    fn song_u8(&self, address: u16) -> u8 {
        self.u8(usize::from(address))
    }
    /// Effect addresses start at 0x8000, where the second bank is mapped.
    fn effect_u8(&self, address: u16) -> u8 {
        self.u8(usize::from(address) + 0x4000)
    }
    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.u8(at), self.u8(at + 1)])
    }
}

/// The 8-bit additions of the original: the result saturates to silence.
fn attenuate(a: u8, b: u8) -> u8 {
    let (sum, carry) = a.overflowing_add(b);
    if carry || sum > 0x7F {
        0x7F
    } else {
        sum
    }
}

/// Fraction of a duration during which the key stays down.
fn gate_time(duration: u16, ratio: u8) -> u16 {
    let mut left = duration;
    let mut gate = 0u16;
    let mut ratio = ratio;
    for step in 0.. {
        if step >= 8 {
            if left == 0 {
                break;
            }
            ratio = 0xFF;
        }
        left >>= 1;
        if ratio & 0x80 != 0 {
            gate = gate.wrapping_add(left);
        }
        ratio = ratio.rotate_left(1);
    }
    gate.max(1)
}

#[derive(Clone, Default)]
struct Track {
    active: bool,
    at: u16,
    wait: u16,
    /// Accumulated fraction of a tick, so that rounding does not make channels drift.
    fraction: u8,
    gate: u16,
    gate_ratio: u8,
    dotted: bool,
    /// Notes left in the current slur, and whether the first one is still to be struck.
    slur: u8,
    strike: bool,
    /// Notes left that run at one and a half times the speed.
    triplet: u8,
    loops: [u8; 3],
    transpose: u8,
    /// Note number and fraction.
    pitch: u16,
    slide: u8,
    loudness: u8,
    attenuation: u8,
    voice: usize,
    connection: u8,
}

struct Song {
    tracks: [Track; 8],
    tempo: u16,
}

#[derive(Clone, Default)]
struct Effect {
    header: u8,
    at: u16,
    wait: u16,
    gate: u16,
    voice: Option<u8>,
    level: Option<u8>,
    noise: u8,
    noise_level: u8,
    noise_slide: u8,
    pitch: u16,
    slide: u8,
    repeat: u16,
}

#[derive(Default)]
struct EffectSlot {
    now: Option<Effect>,
    /// Continues after an effect that interrupted it.
    suspended: Option<Effect>,
}

pub struct Sequencer {
    data: Data,
    ticks: u8,
    song: Option<Song>,
    attenuation: u8,
    /// Effects have two channels of their own: 6, and 7, which can make noise.
    slots: [EffectSlot; 2],
}

impl Sequencer {
    pub fn new(sound_rom: Vec<u8>) -> Self {
        let data = Data(sound_rom);
        let attenuation = data.u8(SONGS + 1).wrapping_neg();
        Self {
            data,
            ticks: 0,
            song: None,
            attenuation,
            slots: Default::default(),
        }
    }

    pub fn song_count(&self) -> u8 {
        self.data.u8(SONGS).saturating_add(1)
    }
    pub fn effect_count(&self) -> u8 {
        self.data.u8(EFFECTS + 0x4000).saturating_add(1)
    }
    pub fn song_playing(&self) -> bool {
        self.song.is_some()
    }

    pub fn stop_song(&mut self, chip: &mut impl Chip) {
        if let Some(song) = self.song.take() {
            for (channel, _) in song.tracks.iter().enumerate().filter(|(_, t)| t.active) {
                silence(chip, channel as u8);
            }
        }
    }

    pub fn play_song(&mut self, chip: &mut impl Chip, number: u8) {
        self.stop_song(chip);
        if number >= self.song_count() {
            return;
        }
        let header = self.data.u16(SONGS + 3 + usize::from(number) * 2);
        let tracks: [Track; 8] = std::array::from_fn(|channel| {
            let at = self.data.u16(usize::from(header) + 1 + channel * 2);
            Track {
                active: at != 0,
                at,
                ..Track::default()
            }
        });
        if !tracks.iter().any(|t| t.active) {
            return;
        }
        for (channel, _) in tracks.iter().enumerate().filter(|(_, t)| t.active) {
            silence(chip, channel as u8);
        }
        self.song = Some(Song { tracks, tempo: 0 });
    }

    pub fn play_effect(&mut self, chip: &mut impl Chip, number: u8) {
        if number >= self.effect_count() {
            return;
        }
        let start = self
            .data
            .u16(EFFECTS + 0x4000 + 4 + usize::from(number) * 2);
        let header = self.data.effect_u8(start);
        // Only effects have this bit in their header.
        if header & 0x80 == 0 {
            return;
        }
        let noisy = header & 0x40 == 0;
        let slot = &mut self.slots[usize::from(noisy)];
        if let Some(now) = &slot.now {
            let (old, new) = (now.header & 0xF, header & 0xF);
            if new < old {
                return;
            }
            if new > old && now.header & 0x20 != 0 {
                slot.suspended = slot.now.take();
            }
        }
        let channel = 6 + u8::from(noisy);
        if noisy {
            chip.write(reg::NOISE, 0);
        }
        chip.write(reg::LFO_SENSITIVITY + channel, 0);
        silence(chip, channel);
        slot.now = Some(Effect {
            header,
            at: start.wrapping_add(1),
            ..Effect::default()
        });
    }

    pub fn tick(&mut self, chip: &mut impl Chip) {
        for i in [1, 0] {
            self.tick_effect(chip, i);
        }
        self.ticks = self.ticks.wrapping_add(1);
        let Some(mut song) = self.song.take() else {
            return;
        };
        let mut ended = false;
        for channel in 0..8 {
            if song.tracks[channel].active && !ended {
                ended = !self.tick_track(chip, &mut song, channel);
            }
        }
        if ended {
            for (channel, _) in song.tracks.iter().enumerate().filter(|(_, t)| t.active) {
                chip.write(reg::KEY_ON, channel as u8);
            }
        } else {
            self.song = Some(song);
        }
    }

    /// Returns false when the song is over.
    fn tick_track(&self, chip: &mut impl Chip, song: &mut Song, channel: usize) -> bool {
        let t = &mut song.tracks[channel];
        if t.slide != 0 {
            t.pitch = t.pitch.wrapping_add_signed(i16::from(t.slide as i8));
            self.write_pitch(chip, channel as u8, t.pitch);
        }
        let steps = if t.triplet != 0 && self.ticks & 1 != 0 {
            2
        } else {
            1
        };
        (0..steps).all(|_| self.step_track(chip, song, channel))
    }

    fn step_track(&self, chip: &mut impl Chip, song: &mut Song, channel: usize) -> bool {
        let t = &mut song.tracks[channel];
        if t.wait > 1 {
            t.wait -= 1;
            if t.gate > 0 {
                t.gate -= 1;
                if t.gate == 0 {
                    chip.write(reg::KEY_ON, channel as u8);
                }
            }
            return true;
        }
        t.triplet = t.triplet.saturating_sub(1);
        if t.slur > 0 {
            t.slur -= 1;
            if t.slur == 0 {
                chip.write(reg::KEY_ON, channel as u8);
            }
        }
        // A sequence without notes would never return; no real one gets near this limit.
        for _ in 0..1000 {
            let command = self.next(&mut song.tracks[channel]);
            match command {
                0x00..=0x1F => {
                    if !self.control(chip, song, channel, command) {
                        return false;
                    }
                }
                0x20..=0x2F => {
                    let t = &mut song.tracks[channel];
                    t.slur = (command & 0xF) + 1;
                    t.strike = true;
                }
                0x30..=0x3F => song.tracks[channel].triplet = command & 0xF,
                _ => {
                    let tempo = song.tempo;
                    self.note(
                        chip,
                        &mut song.tracks[channel],
                        tempo,
                        channel as u8,
                        command,
                    );
                    return true;
                }
            }
        }
        false
    }

    fn next(&self, t: &mut Track) -> u8 {
        let value = self.data.song_u8(t.at);
        t.at = t.at.wrapping_add(1);
        value
    }

    /// Commands that are not notes. Returns false at the end of the song.
    fn control(&self, chip: &mut impl Chip, song: &mut Song, channel: usize, command: u8) -> bool {
        let t = &mut song.tracks[channel];
        match command {
            0x00 => song.tempo = (u16::from(self.next(t).wrapping_add(0x80)) << 5) & 0xFF80,
            0x01 => t.gate_ratio = self.next(t),
            // Leaves a loop in its last round.
            0x02 => {
                let leave = t.loops[0] == 1;
                if leave {
                    t.loops[0] = 0;
                }
                self.jump(t, leave);
            }
            0x03..=0x05 => {
                let rounds = self.next(t);
                let left = &mut t.loops[usize::from(command) - 3];
                let again = if rounds == 0 {
                    true
                } else if *left == 0 {
                    *left = rounds;
                    true
                } else {
                    *left -= 1;
                    *left != 0
                };
                self.jump(t, again);
            }
            0x06 => t.dotted = true,
            0x07 => t.transpose = self.next(t),
            0x08 => t.slide = self.next(t),
            0x09 => t.loudness = self.next(t),
            0x0B => {
                self.next(t);
                self.next(t);
            }
            0x0C => {
                t.voice = SONG_VOICES + usize::from(self.next(t)) * VOICE_SIZE;
                self.load_voice(chip, t, channel as u8);
            }
            0x0D => t.attenuation = self.next(t).wrapping_neg(),
            0x0F => return false,
            _ => {
                self.next(t);
            }
        }
        true
    }

    fn jump(&self, t: &mut Track, taken: bool) {
        let target = u16::from_le_bytes([self.next(t), self.next(t)]);
        if taken {
            t.at = target;
        }
    }

    fn load_voice(&self, chip: &mut impl Chip, t: &mut Track, channel: u8) {
        let v = |i: usize| self.data.u8(t.voice + i);
        if v(1) & 0x80 != 0 {
            chip.write(reg::LFO_WAVE, v(1).rotate_left(3) & 3);
            chip.write(reg::LFO_FREQUENCY, v(2));
            chip.write(reg::LFO_DEPTH, v(3) | 0x80);
            chip.write(reg::LFO_DEPTH, v(4));
        }
        t.connection = v(5) | 0xC0;
        chip.write(reg::CONNECTION + channel, t.connection);
        chip.write(reg::LFO_SENSITIVITY + channel, v(6));
        self.load_operators(chip, t.voice + 0x14, channel);
    }

    /// Writes everything but levels: five groups of four operators.
    fn load_operators(&self, chip: &mut impl Chip, at: usize, channel: u8) {
        let groups = [
            reg::DETUNE,
            reg::RATE,
            reg::RATE + 0x20,
            reg::RATE + 0x40,
            reg::RELEASE,
        ];
        for (group, base) in groups.into_iter().enumerate() {
            for op in 0..4 {
                let value = self.data.u8(at + group * 4 + op);
                chip.write(base + channel + op as u8 * 8, value);
            }
        }
    }

    fn note(&self, chip: &mut impl Chip, t: &mut Track, tempo: u16, channel: u8, command: u8) {
        self.set_duration(t, tempo, command);
        if command & 0x1F == 0 {
            return;
        }
        let transposed = (command & 0x1F)
            .wrapping_add(t.transpose)
            .wrapping_add(self.data.u8(t.voice));
        let mut note = i16::from(transposed as i8);
        while note < 0 {
            note += 12;
        }
        while note > 0x60 {
            note -= 12;
        }
        // Inside a slur, a slide goes on from the pitch it has reached.
        if t.slur == 0 || t.strike || t.slide == 0 {
            t.pitch = (note as u16) << 8;
        }
        self.write_levels(chip, t, channel);
        self.write_pitch(chip, channel, t.pitch);
        if t.slur != 0 && !std::mem::take(&mut t.strike) {
            return;
        }
        chip.write(reg::KEY_ON, channel | self.data.u8(t.voice + 7));
        if self.data.u8(t.voice + 1) & 2 != 0 {
            // Restart the LFO.
            chip.write(reg::TEST, 2);
            chip.write(reg::TEST, 0);
        }
    }

    fn set_duration(&self, t: &mut Track, tempo: u16, command: u8) {
        // Length as whole ticks and 8 bits of fraction, doubled per step of the note value.
        let mut length = u32::from(tempo) << ((command >> 5) - 2);
        if std::mem::take(&mut t.dotted) {
            // The original halves the fraction instead of adding to it.
            let half = length >> 1;
            length = (((length >> 8) + (half >> 8)) << 8) | (half & 0xFF);
        }
        let total = (length & 0xFF) + u32::from(t.fraction);
        t.fraction = total as u8;
        t.wait = ((length >> 8) + (total >> 8)) as u16;
        let held = t.slur != 0 || command & 0x1F == 0;
        t.gate = if held {
            0
        } else {
            gate_time(t.wait, t.gate_ratio)
        };
    }

    fn write_pitch(&self, chip: &mut impl Chip, channel: u8, pitch: u16) {
        let [note, fraction] = pitch.to_be_bytes();
        chip.write(
            reg::KEY_CODE + channel,
            self.data.u8(KEY_CODES + usize::from(note)),
        );
        chip.write(reg::KEY_FRACTION + channel, fraction);
    }

    /// Operator levels depend on the pitch, the loudness of the note and the volume.
    fn write_levels(&self, chip: &mut impl Chip, t: &Track, channel: u8) {
        let v = |i: usize| self.data.u8(t.voice + i);
        let key = self.data.u8(KEY_CODES + usize::from(t.pitch >> 8)) >> 1 & 0x3F;
        // Registers are in the order 1, 3, 2, 4 of the operators, and so are the voices,
        // except that the third entry borrows the shape of the first.
        for (op, (base, curve, shape)) in [(8, 9, 10), (11, 12, 13), (14, 15, 16), (17, 18, 19)]
            .into_iter()
            .enumerate()
        {
            let mut level = self.shape(key, v(curve), v(shape), t.loudness);
            if t.connection & 7 >= AUDIBLE_FROM[op] {
                level = attenuate(attenuate(self.attenuation, level), t.attenuation);
            }
            let level = attenuate(level, v(base));
            chip.write(reg::LEVEL + channel + op as u8 * 8, level);
        }
    }

    fn shape(&self, key: u8, curve: u8, shape: u8, loudness: u8) -> u8 {
        let product = |a: u8, b: u8| self.data.u8(PRODUCTS + usize::from(a & 0xF0 | b & 0xF));
        let position = key + if curve & 0x80 != 0 { 0x40 } else { 0 };
        let by_pitch = self.data.u8(PITCH_CURVES + usize::from(position));
        let fine = product(by_pitch.rotate_left(4), curve) >> 4;
        let pitched = (product(by_pitch, curve).wrapping_add(fine) >> 3 & 0x1F) + (shape & 0xF);
        let depth = (shape >> 4 & 7) << 1;
        let up = loudness & 0x80 != 0;
        let (amount, depth) = if up {
            (loudness, depth)
        } else {
            (!loudness, 0xF - depth)
        };
        let change = product(amount.rotate_left(1), depth) >> 4;
        let change = if up { 0x10 - change } else { 0x10 + change };
        attenuate(change, pitched)
    }

    fn tick_effect(&mut self, chip: &mut impl Chip, slot: usize) {
        let Some(mut e) = self.slots[slot].now.take() else {
            return;
        };
        let channel = 6 + slot as u8;
        if e.wait > 0 {
            e.wait -= 1;
            if e.gate > 0 {
                e.gate -= 1;
                if e.gate == 0 {
                    chip.write(reg::KEY_ON, channel);
                }
            }
            if channel == 7 && e.noise_slide != 0 {
                e.noise_level = e.noise_level.wrapping_add(e.noise_slide);
                chip.write(reg::NOISE, e.noise_level >> 3 | e.noise);
            }
            if e.slide != 0 {
                e.pitch = e.pitch.wrapping_add_signed(i16::from(e.slide as i8));
                self.write_pitch(chip, channel, e.pitch);
            }
            self.slots[slot].now = Some(e);
        } else if self.effect_command(chip, &mut e, channel) {
            self.slots[slot].now = Some(e);
        } else {
            let mut resumed = self.slots[slot].suspended.take();
            if let Some(r) = &mut resumed {
                (r.voice, r.level) = (None, None);
            }
            self.slots[slot].now = resumed;
        }
    }

    /// Returns false at the end of the effect.
    fn effect_command(&self, chip: &mut impl Chip, e: &mut Effect, channel: u8) -> bool {
        let mut next = || {
            let value = self.data.effect_u8(e.at);
            e.at = e.at.wrapping_add(1);
            value
        };
        match next() {
            0 => {}
            1 => e.repeat = e.at,
            2 => e.at = e.repeat,
            _ => return false,
        }
        let mut next = || {
            let value = self.data.effect_u8(e.at);
            e.at = e.at.wrapping_add(1);
            value
        };
        e.wait = u16::from_be_bytes([next(), next()]);
        e.gate = gate_time(e.wait, next());
        let (voice, level) = (next(), next());
        let at = EFFECTS + usize::from(self.data.u16(EFFECTS + 0x4002)) - 0x4000
            + usize::from(voice) * EFFECT_VOICE_SIZE;
        let connection = self.data.u8(at + 1) | 0xC0;
        if e.voice != Some(voice) {
            (e.voice, e.level) = (Some(voice), None);
            chip.write(reg::CONNECTION + channel, connection);
            // Levels sit between the first group and the rest.
            for (group, base, skip) in [
                (0, reg::DETUNE, 2),
                (1, 0x80, 6),
                (2, 0xA0, 6),
                (3, 0xC0, 6),
                (4, 0xE0, 6),
            ] {
                for op in 0..4 {
                    let value = self.data.u8(at + skip + group * 4 + op);
                    chip.write(base + channel + op as u8 * 8, value);
                }
            }
        }
        if e.level != Some(level) {
            e.level = Some(level);
            for op in [0, 2, 1, 3] {
                let mut value = self.data.u8(at + 6 + op);
                if connection & 7 >= AUDIBLE_FROM[op] {
                    let volume = self.data.u8(EFFECTS + 0x4001).wrapping_neg();
                    value = attenuate(attenuate(volume, value), level);
                }
                chip.write(reg::LEVEL + channel + op as u8 * 8, value);
            }
        }
        let noise = [next(), next(), next()];
        if channel == 7 {
            [e.noise, e.noise_slide, _] = noise;
            e.noise_level = noise[2] << 3;
            chip.write(reg::NOISE, noise[2] | e.noise);
        }
        e.slide = next();
        e.pitch = u16::from(next()) << 8;
        self.write_pitch(chip, channel, e.pitch);
        chip.write(reg::KEY_ON, channel | self.data.u8(at));
        true
    }
}

/// Mutes a channel at once and forces its operators into a fast release.
fn silence(chip: &mut impl Chip, channel: u8) {
    for op in 0..4 {
        chip.write(reg::LEVEL + channel + op * 8, 0x7F);
        chip.write(reg::RELEASE + channel + op * 8, 0xFF);
    }
    chip.write(reg::KEY_ON, channel | 0x78);
    chip.write(reg::KEY_ON, channel);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_time_is_a_fraction_of_the_duration() {
        assert_eq!(gate_time(100, 0), 1);
        assert_eq!(gate_time(100, 0x80), 50);
        assert_eq!(gate_time(128, 0xC0), 96);
        assert_eq!(gate_time(256, 0xFF), 255);
    }

    #[test]
    fn attenuation_saturates() {
        assert_eq!(attenuate(10, 20), 30);
        assert_eq!(attenuate(100, 100), 0x7F);
        assert_eq!(attenuate(0xFF, 0xFF), 0x7F);
        assert_eq!(attenuate(0xFF, 5), 0x7F);
    }

    #[test]
    fn unknown_numbers_and_empty_data_are_silent() {
        struct Nothing;
        impl Chip for Nothing {
            fn write(&mut self, _: u8, _: u8) {}
        }
        let mut s = Sequencer::new(Vec::new());
        s.play_song(&mut Nothing, 200);
        s.play_effect(&mut Nothing, 0);
        s.tick(&mut Nothing);
        assert!(!s.song_playing());
    }
}
