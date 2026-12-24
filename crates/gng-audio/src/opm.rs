//! FM synthesizer with the behavior of the YM2151 (OPM): eight channels of four operators,
//! an LFO and a noise generator. Timers and interrupts are left out: nothing here needs them.

use crate::Chip;

/// Output samples per second with the clock of the original board.
pub const SAMPLE_RATE: f64 = 3_579_545.0 / 64.0;

const SILENT: u32 = 0x3FF;
const QUIET: u32 = 0x380;
/// Key fractions (1/64 of a semitone) in an octave.
const OCTAVE: i32 = 12 * 64;
/// Operators are written in the order 1, 3, 2, 4.
const OPERATOR_ORDER: [usize; 4] = [0, 2, 1, 3];

/// Phase added by the first detune, by key (one row per quarter octave) and amount.
#[rustfmt::skip]
const DETUNE: [[u8; 4]; 32] = [
    [0, 0, 1, 2], [0, 0, 1, 2], [0, 0, 1, 2], [0, 0, 1, 2],
    [0, 1, 2, 2], [0, 1, 2, 3], [0, 1, 2, 3], [0, 1, 2, 3],
    [0, 1, 2, 4], [0, 1, 3, 4], [0, 1, 3, 4], [0, 1, 3, 5],
    [0, 2, 4, 5], [0, 2, 4, 6], [0, 2, 4, 6], [0, 2, 5, 7],
    [0, 2, 5, 8], [0, 3, 6, 8], [0, 3, 6, 9], [0, 3, 7, 10],
    [0, 4, 8, 11], [0, 4, 8, 12], [0, 4, 9, 13], [0, 5, 10, 14],
    [0, 5, 11, 16], [0, 6, 12, 17], [0, 6, 13, 19], [0, 7, 14, 20],
    [0, 8, 16, 22], [0, 8, 16, 22], [0, 8, 16, 22], [0, 8, 16, 22],
];
/// Second detune, in key fractions.
const COARSE_DETUNE: [i32; 4] = [0, 384, 500, 608];

/// Phase steps of the highest octave, one per key fraction, in units of 32. The chip has them
/// in a table that is only roughly exponential, and small errors would add up audibly between
/// detuned operators. Stored as the first step and the increments, one digit each
/// and one row per semitone.
const FIRST_STEP: u32 = 1299;
const STEP_INCREMENTS: [&[u8; 64]; 12] = [
    b"1111111211121112111111121112111211111112111211121112111211121112",
    b"1112111211121112111211121112111211121112121112121112111211121113",
    b"1112111212111212111211121211121311121212111212121112121211121212",
    b"1112121211121212111212121112121311121212121211131112121212121114",
    b"1112121212121113121212121212121312121212121212121212121212121213",
    b"1212121221212122121212122121212312122122121221221212212212122122",
    b"1212212212122123121221222122121312122122212212131222122212221222",
    b"1222122212221223122212221222122212221222221222131222221312222213",
    b"1222221312222213122222131222221312222213221312231222221322131224",
    b"1222221322131223222131322221313322213132222131322221313222213134",
    b"2221313222213133222131322221313422213132222331332221313222233133",
    b"2221313222233134222131322223313422213132222331352221313222233130",
];

fn phase_steps() -> Vec<u32> {
    let mut step = FIRST_STEP;
    let digits = STEP_INCREMENTS.iter().flat_map(|row| row.iter());
    digits
        .map(|digit| {
            let current = step * 32;
            step += u32::from(digit - b'0');
            current
        })
        .collect()
}

struct Tables {
    /// Attenuation of a quarter of sine, in 1/256 of a halving.
    sine: [u16; 256],
    /// Amplitude for the fractional part of an attenuation.
    power: [u16; 256],
    /// Phase step of every key fraction in the highest octave.
    step: Vec<u32>,
}

impl Tables {
    fn new() -> Self {
        let sine = |i: usize| {
            let angle = (2 * i + 1) as f64 * std::f64::consts::PI / 1024.0;
            (-angle.sin().log2() * 256.0).round() as u16
        };
        let power =
            |i: usize| ((2f64.powf(-((i + 1) as f64) / 256.0) * 2048.0).round() as u16) << 2;
        Self {
            sine: std::array::from_fn(sine),
            power: std::array::from_fn(power),
            step: phase_steps(),
        }
    }

    /// Sine of a 10-bit phase, attenuated by a 10-bit envelope. The result has 14 bits.
    fn wave(&self, phase: u32, attenuation: u32) -> i32 {
        let quarter = if phase & 0x100 != 0 { !phase } else { phase } & 0xFF;
        let total = u32::from(self.sine[quarter as usize]) + (attenuation << 2);
        let amplitude = (u32::from(self.power[(total & 0xFF) as usize]) >> (total >> 8)) as i32;
        if phase & 0x200 != 0 {
            -amplitude
        } else {
            amplitude
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
struct Operator {
    /// Raw register values, by group: 0x40, 0x60, 0x80, 0xA0, 0xC0, 0xE0.
    regs: [u8; 6],
    key: bool,
    stage: Stage,
    envelope: u32,
    phase: u32,
}

impl Operator {
    /// Envelope speed (0..=63) of the current stage.
    fn rate(&self, stage: Stage, key: u32) -> u32 {
        let raw = match stage {
            Stage::Attack => u32::from(self.regs[2] & 0x1F) * 2,
            Stage::Decay => u32::from(self.regs[3] & 0x1F) * 2,
            Stage::Sustain => u32::from(self.regs[4] & 0x1F) * 2,
            Stage::Release => u32::from(self.regs[5] & 0xF) * 4 + 2,
        };
        if raw == 0 {
            return 0;
        }
        (raw + (key >> (3 - (self.regs[2] >> 6)))).min(63)
    }

    fn sustain_level(&self) -> u32 {
        let level = u32::from(self.regs[5] >> 4);
        (if level == 15 { 31 } else { level }) << 5
    }

    fn set_key(&mut self, on: bool, key: u32) {
        if on && !self.key {
            self.stage = Stage::Attack;
            self.phase = 0;
            if self.rate(Stage::Attack, key) >= 62 {
                self.envelope = 0;
            }
        } else if !on && self.key {
            self.stage = Stage::Release;
        }
        self.key = on;
    }

    fn step_envelope(&mut self, counter: u32, key: u32) {
        if self.stage == Stage::Attack && self.envelope == 0 {
            self.stage = Stage::Decay;
        }
        if self.stage == Stage::Decay && self.envelope >= self.sustain_level() {
            self.stage = Stage::Sustain;
        }
        let rate = self.rate(self.stage, key);
        let counter = counter << (rate >> 2);
        if counter & 0x7FF != 0 {
            return;
        }
        let turn = counter >> (rate >> 2).max(11) & 7;
        let amount = envelope_step(rate, turn);
        if self.stage == Stage::Attack {
            if rate < 62 {
                let left = !(self.envelope as i32);
                self.envelope =
                    (self.envelope as i32 + ((left * amount as i32) >> 4)).max(0) as u32;
            }
        } else {
            self.envelope = (self.envelope + amount).min(SILENT);
        }
    }

    fn attenuation(&self, tremolo: u32) -> u32 {
        let tremolo = if self.regs[3] & 0x80 != 0 { tremolo } else { 0 };
        (self.envelope + (u32::from(self.regs[1] & 0x7F) << 3) + tremolo).min(SILENT)
    }
}

/// Envelope increment for a rate in each of the 8 turns of its cycle.
fn envelope_step(rate: u32, turn: u32) -> u32 {
    // One hexadecimal digit per turn, the first one at the right.
    let digits: u32 = match rate {
        0 | 1 => 0,
        2..=5 => 0x1010_1010,
        6 | 7 => 0x1110_1110,
        8..=47 => [0x1010_1010, 0x1011_1010, 0x1110_1110, 0x1111_1110][(rate & 3) as usize],
        48..=59 => {
            let digits: u32 =
                [0x1111_1111, 0x2111_2111, 0x2121_2121, 0x2221_2221][(rate & 3) as usize];
            digits << ((rate - 48) / 4)
        }
        _ => 0x8888_8888,
    };
    digits >> (turn * 4) & 0xF
}

#[derive(Clone)]
struct Channel {
    operators: [Operator; 4],
    connection: u8,
    key_code: u8,
    key_fraction: u8,
    sensitivity: u8,
    /// Last two outputs of the first operator.
    feedback: [i32; 2],
}

pub struct Opm {
    tables: Tables,
    channels: [Channel; 8],
    samples: u32,
    envelope_counter: u32,
    lfo: Lfo,
    noise: Noise,
}

#[derive(Default)]
struct Lfo {
    frequency: u8,
    wave: u8,
    tremolo_depth: u8,
    vibrato_depth: u8,
    counter: u32,
    hold: bool,
    /// Random value of the noise wave, renewed at every step of the LFO.
    random: u32,
}

impl Lfo {
    /// Advances and returns the tremolo (0..=255) and vibrato (signed) of this sample.
    fn step(&mut self, noise: u32) -> (u32, i32) {
        let before = self.counter >> 22;
        if self.hold {
            self.counter = 0;
        } else {
            let mantissa = 0x10 | u32::from(self.frequency & 0xF);
            self.counter = self.counter.wrapping_add(mantissa << (self.frequency >> 4));
        }
        if self.counter >> 22 != before {
            self.random = noise & 0xFF;
        }
        let index = self.counter >> 22 & 0xFF;
        let (tremolo, vibrato) = match self.wave {
            0 => (index ^ 0xFF, index),
            1 => {
                let high = if index & 0x80 != 0 { 0 } else { 0xFF };
                (high, high ^ 0x80)
            }
            2 => {
                let ramp = if index & 0x80 != 0 {
                    index << 1
                } else {
                    (index ^ 0xFF) << 1
                } & 0xFF;
                (
                    ramp,
                    if index & 0x40 != 0 {
                        ramp
                    } else {
                        !ramp & 0xFF
                    },
                )
            }
            _ => (self.random, self.random),
        };
        let vibrato = i32::from(vibrato as u8 as i8);
        (
            (tremolo * u32::from(self.tremolo_depth)) >> 7,
            (vibrato * i32::from(self.vibrato_depth)) >> 7,
        )
    }
}

struct Noise {
    control: u8,
    register: u32,
    counter: u8,
    high: bool,
}

impl Noise {
    fn step(&mut self) {
        let period = (self.control & 0x1F) ^ 0x1F;
        for _ in 0..2 {
            let bit = (self.register >> 17 ^ self.register >> 14 ^ 1) & 1;
            self.register = self.register << 1 | bit;
            if self.counter >= period {
                self.counter = 0;
                self.high = self.register >> 17 & 1 != 0;
            } else {
                self.counter += 1;
            }
        }
    }
}

impl Default for Opm {
    fn default() -> Self {
        Self::new()
    }
}

impl Opm {
    pub fn new() -> Self {
        let operator = Operator {
            regs: [0; 6],
            key: false,
            stage: Stage::Release,
            envelope: SILENT,
            phase: 0,
        };
        let channel = Channel {
            operators: std::array::from_fn(|_| operator.clone()),
            connection: 0,
            key_code: 0,
            key_fraction: 0,
            sensitivity: 0,
            feedback: [0; 2],
        };
        Self {
            tables: Tables::new(),
            channels: std::array::from_fn(|_| channel.clone()),
            samples: 0,
            envelope_counter: 0,
            lfo: Lfo::default(),
            noise: Noise {
                control: 0,
                register: 0,
                counter: 0,
                high: false,
            },
        }
    }

    /// Next stereo sample, left then right.
    pub fn sample(&mut self) -> [i32; 2] {
        self.noise.step();
        let (tremolo, vibrato) = self.lfo.step(self.noise.register);
        self.samples += 1;
        let envelopes = self.samples.is_multiple_of(3);
        if envelopes {
            self.envelope_counter = self.envelope_counter.wrapping_add(1);
        }
        let mut out = [0; 2];
        for (index, channel) in self.channels.iter_mut().enumerate() {
            if envelopes {
                let key = u32::from(channel.key_code >> 2 & 0x1F);
                for op in &mut channel.operators {
                    op.step_envelope(self.envelope_counter, key);
                }
            }
            channel.advance(&self.tables, vibrato);
            let noise = (index == 7 && self.noise.control & 0x80 != 0).then_some(self.noise.high);
            let value = channel.output(&self.tables, tremolo, noise);
            for (side, sum) in out.iter_mut().enumerate() {
                if channel.connection >> (6 + side) & 1 != 0 {
                    *sum += value;
                }
            }
        }
        out
    }
}

impl Channel {
    /// Nothing can be heard until the next key. The start of a slow attack is silent too, but
    /// its phase is already running.
    fn idle(&self) -> bool {
        self.operators
            .iter()
            .all(|op| op.envelope == SILENT && op.stage == Stage::Release)
    }

    fn advance(&mut self, tables: &Tables, vibrato: i32) {
        if self.idle() {
            return;
        }
        let pitch_depth = self.sensitivity >> 4 & 7;
        let bend = match pitch_depth {
            0 => 0,
            1..=5 => vibrato >> (6 - pitch_depth),
            _ => vibrato << (pitch_depth - 5),
        };
        let code = i32::from(self.key_code);
        // Every fourth note number is unused.
        let note = (code & 15) - (code >> 2 & 3);
        let pitch = (code >> 4 & 7) * OCTAVE + note * 64 + i32::from(self.key_fraction >> 2) + bend;
        for op in &mut self.operators {
            let coarse = COARSE_DETUNE[usize::from(op.regs[4] >> 6)];
            let pitch = (pitch + coarse).clamp(0, 8 * OCTAVE - 1);
            let mut step = tables.step[(pitch % OCTAVE) as usize] >> (7 - pitch / OCTAVE);
            let fine = u32::from(
                DETUNE[usize::from(self.key_code >> 2 & 0x1F)][usize::from(op.regs[0] >> 4 & 3)],
            );
            step = if op.regs[0] & 0x40 != 0 {
                step.wrapping_sub(fine)
            } else {
                step + fine
            };
            let multiple = u32::from(op.regs[0] & 0xF);
            step = if multiple == 0 {
                step >> 1
            } else {
                step.wrapping_mul(multiple)
            };
            op.phase = op.phase.wrapping_add(step);
        }
    }

    fn output(&mut self, tables: &Tables, tremolo: u32, noise: Option<bool>) -> i32 {
        if self.idle() {
            self.feedback = [0; 2];
            return 0;
        }
        let tremolo = match self.sensitivity & 3 {
            0 => 0,
            s => tremolo << (s - 1),
        };
        let run = |op: &Operator, modulation: i32| {
            // Mostly an optimization; what is left at this level is a couple of bits.
            if op.envelope > QUIET {
                return 0;
            }
            let phase = (op.phase >> 10).wrapping_add_signed(modulation);
            tables.wave(phase & 0x3FF, op.attenuation(tremolo))
        };
        let [one, two, three, four] = &self.operators;
        let feedback = match self.connection >> 3 & 7 {
            0 => 0,
            f => (self.feedback[0] + self.feedback[1]) >> (10 - f),
        };
        let a = run(one, feedback);
        self.feedback = [self.feedback[1], a];
        let last = |modulation: i32| match noise {
            Some(high) => {
                let volume = ((four.attenuation(tremolo) ^ SILENT) << 1) as i32;
                if high {
                    -volume
                } else {
                    volume
                }
            }
            None => run(four, modulation >> 1),
        };
        let (a2, limit) = (a >> 1, 0x7FFF);
        let sum = match self.connection & 7 {
            0 => last(run(three, run(two, a2) >> 1)),
            1 => last(run(three, (a + run(two, 0)) >> 1)),
            2 => last(a + run(three, run(two, 0) >> 1)),
            3 => last(run(two, a2) + run(three, 0)),
            4 => run(two, a2) + last(run(three, 0)),
            5 => run(two, a2) + run(three, a2) + last(a),
            6 => run(two, a2) + run(three, 0) + last(0),
            _ => a + run(two, 0) + run(three, 0) + last(0),
        };
        sum.clamp(-limit - 1, limit)
    }
}

impl Chip for Opm {
    fn write(&mut self, register: u8, value: u8) {
        let channel = &mut self.channels[usize::from(register & 7)];
        match register {
            0x01 => self.lfo.hold = value & 2 != 0,
            0x08 => {
                let channel = &mut self.channels[usize::from(value & 7)];
                let key = u32::from(channel.key_code >> 2 & 0x1F);
                for (i, op) in channel.operators.iter_mut().enumerate() {
                    op.set_key(value >> (3 + i) & 1 != 0, key);
                }
            }
            0x0F => self.noise.control = value,
            0x18 => self.lfo.frequency = value,
            0x19 if value & 0x80 != 0 => self.lfo.vibrato_depth = value & 0x7F,
            0x19 => self.lfo.tremolo_depth = value,
            0x1B => self.lfo.wave = value & 3,
            0x20..=0x27 => channel.connection = value,
            0x28..=0x2F => channel.key_code = value & 0x7F,
            0x30..=0x37 => channel.key_fraction = value,
            0x38..=0x3F => channel.sensitivity = value,
            0x40..=0xFF => {
                let operator = OPERATOR_ORDER[usize::from(register >> 3 & 3)];
                let group = usize::from(register >> 5) - 2;
                channel.operators[operator].regs[group] = value;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain sine on channel 0.
    fn sine(key_code: u8) -> Opm {
        let mut chip = Opm::new();
        for (register, value) in [
            (0x20, 0xC7),
            (0x28, key_code),
            (0x40, 1),
            (0x60, 0),
            (0x80, 31),
            (0xE0, 0x0F),
        ] {
            chip.write(register, value);
        }
        for op in 1..4 {
            chip.write(0x60 + op * 8, 0x7F);
        }
        chip.write(0x08, 0x08);
        chip
    }

    #[test]
    fn concert_pitch() {
        let mut chip = sine(0x4A);
        let samples: Vec<i32> = (0..SAMPLE_RATE as usize)
            .map(|_| chip.sample()[0])
            .collect();
        let cycles = samples.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        assert!((439..=441).contains(&cycles), "{cycles}");
        assert!((8000..8192).contains(samples.iter().max().unwrap()));
    }

    #[test]
    fn an_octave_doubles_the_phase_step() {
        let steps = phase_steps();
        let next = f64::from(steps[767]) * 2f64.powf(1.0 / 768.0);
        assert!((next / f64::from(steps[0]) - 2.0).abs() < 0.01);
        assert!(steps.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn releasing_the_key_fades_to_silence() {
        let mut chip = sine(0x4A);
        (0..500).for_each(|_| _ = chip.sample());
        chip.write(0x08, 0);
        (0..3000).for_each(|_| _ = chip.sample());
        assert!((0..200).all(|_| chip.sample() == [0, 0]));
    }

    #[test]
    fn channels_can_go_to_one_side() {
        let mut chip = sine(0x4A);
        chip.write(0x20, 0x47);
        assert!((0..200).any(|_| chip.sample()[0] != 0));
        assert!((0..200).all(|_| chip.sample()[1] == 0));
    }

    #[test]
    fn faster_rates_step_more() {
        let total = |rate| (0..8).map(|t| envelope_step(rate, t)).sum::<u32>();
        assert_eq!([0, 8, 9, 10, 11].map(total), [0, 4, 5, 6, 7]);
        assert_eq!(
            [48, 49, 50, 51, 52, 59, 60, 63].map(total),
            [8, 10, 12, 14, 16, 56, 64, 64]
        );
    }
}
