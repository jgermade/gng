//! Saved games. The game always does the same with the same buttons, so what is kept is how the
//! current life began and all that was pressed since then: a few hundred bytes, instead of the
//! place of everything. To go on, that life is played again in an instant.

/// The rules with which a life can be played again.
const RULES: &str = env!("GNG_RULES");
/// Beginning of every saved game, with the version of the format.
const MARK: [u8; 4] = *b"GNG\x01";
/// Longest life that is played again, in frames: an hour.
const LONGEST: u32 = 216_000;
/// In place of the buttons, says that the picture has another width.
const WIDTH: u8 = 0x80;
/// The same for the faults of the original.
const FIX: u8 = 0x81;

fn rules() -> u32 {
    RULES.parse().unwrap_or(0)
}

/// What a life begins with, apart from what is always the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Start {
    pub phase: u8,
    pub level: u8,
    pub checkpoint: u8,
    pub weapon: u8,
    pub armor: u8,
    pub previous: u8,
    pub acted: u8,
    /// Without the faults of the original.
    pub fixed: u8,
    pub width: i32,
    pub walked: i32,
    pub score: u32,
    pub lives: u32,
    pub next_life: u32,
    pub rounds: u32,
    pub rng: u32,
    pub wind: u32,
    pub rank: [u32; 3],
    /// Counts of the pots. Games saved before they existed have a zero.
    pub pots: u32,
}

impl Start {
    fn to_words(self) -> [u32; 14] {
        let bytes = |a, b, c, d| u32::from_le_bytes([a, b, c, d]);
        let [rank, wait, began] = self.rank;
        [
            bytes(self.phase, self.level, self.checkpoint, self.weapon),
            bytes(self.armor, self.previous, self.acted, self.fixed),
            self.width as u32,
            self.walked as u32,
            self.score,
            self.lives,
            self.next_life,
            self.rounds,
            self.rng,
            self.wind,
            rank,
            wait,
            began,
            self.pots,
        ]
    }

    fn from_words(words: [u32; 14]) -> Self {
        let [phase, level, checkpoint, weapon] = words[0].to_le_bytes();
        let [armor, previous, acted, fixed] = words[1].to_le_bytes();
        Self {
            phase,
            level,
            checkpoint,
            weapon,
            armor,
            previous,
            acted,
            fixed,
            width: words[2] as i32,
            walked: words[3] as i32,
            score: words[4],
            lives: words[5],
            next_life: words[6],
            rounds: words[7],
            rng: words[8],
            wind: words[9],
            rank: [words[10], words[11], words[12]],
            pots: words[13],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Move {
    /// Buttons, and for how many frames.
    Hold(u8, u32),
    Width(i32),
    Fix(bool),
}

/// A life, from its beginning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tape {
    pub start: Start,
    pub moves: Vec<Move>,
}

impl Tape {
    pub fn new(start: Start) -> Self {
        let moves = Vec::new();
        Self { start, moves }
    }

    pub fn hold(&mut self, buttons: u8) {
        match self.moves.last_mut() {
            Some(Move::Hold(same, frames)) if *same == buttons => *frames += 1,
            _ => self.moves.push(Move::Hold(buttons, 1)),
        }
    }

    pub fn widen(&mut self, width: i32) {
        self.moves.push(Move::Width(width));
    }

    pub fn fix(&mut self, on: bool) {
        self.moves.push(Move::Fix(on));
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MARK.to_vec();
        out.extend(rules().to_le_bytes());
        out.extend(self.start.to_words().into_iter().flat_map(u32::to_le_bytes));
        for step in &self.moves {
            let (first, mut rest) = match *step {
                Move::Hold(buttons, frames) => (buttons, frames),
                Move::Width(width) => (WIDTH, width as u32),
                Move::Fix(on) => (FIX, on.into()),
            };
            out.push(first);
            while rest >= 0x80 {
                out.push(rest as u8 | 0x80);
                rest >>= 7;
            }
            out.push(rest as u8);
        }
        out.extend(checksum(&out).to_le_bytes());
        out
    }

    /// Nothing if the bytes are not a saved game. One of other rules only keeps its beginning.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (bytes, sum) = bytes.split_last_chunk::<4>()?;
        if checksum(bytes) != u32::from_le_bytes(*sum) {
            return None;
        }
        let bytes = bytes.strip_prefix(&MARK)?;
        let (made_with, bytes) = bytes.split_first_chunk::<4>()?;
        let (start, moves) = bytes.split_first_chunk::<56>()?;
        let mut words = [0; 14];
        for (word, bytes) in words.iter_mut().zip(start.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let mut tape = Self::new(Start::from_words(words));
        if u32::from_le_bytes(*made_with) == rules() {
            tape.moves = read_moves(moves)?;
        }
        Some(tape)
    }
}

fn read_moves(bytes: &[u8]) -> Option<Vec<Move>> {
    let (mut moves, mut frames) = (Vec::new(), 0u32);
    let mut bytes = bytes.iter().copied();
    while let Some(first) = bytes.next() {
        let mut value = 0;
        for shift in (0..).step_by(7) {
            let byte = bytes.next().filter(|_| shift < 28)?;
            value |= u32::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        moves.push(match first {
            WIDTH => Move::Width(value as i32),
            FIX => Move::Fix(value != 0),
            _ => {
                frames += value;
                Move::Hold(first, value)
            }
        });
        if frames > LONGEST {
            return None;
        }
    }
    Some(moves)
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |sum, byte| {
        (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tape() -> Tape {
        let mut tape = Tape::new(Start {
            phase: 2,
            level: 5,
            checkpoint: 1,
            weapon: 3,
            armor: 2,
            previous: 64,
            acted: 1,
            fixed: 1,
            width: 512,
            walked: -7,
            score: 12_300,
            lives: 2,
            next_life: 30_000,
            rounds: 1,
            rng: 0xDEAD_BEEF,
            wind: 9,
            rank: [0x28, 1000, 0],
            pots: 7,
        });
        (0..300).for_each(|_| tape.hold(1));
        tape.widen(640);
        tape.fix(false);
        (0..3).for_each(|_| tape.hold(17));
        tape
    }

    #[test]
    fn a_saved_game_comes_back_and_is_short() {
        let bytes = tape().to_bytes();
        assert_eq!(bytes.len(), 4 + 4 + 56 + 3 + 3 + 2 + 2 + 4);
        assert_eq!(Tape::from_bytes(&bytes), Some(tape()));
    }

    #[test]
    fn what_is_damaged_is_refused() {
        let bytes = tape().to_bytes();
        assert_eq!(Tape::from_bytes(&bytes[..bytes.len() - 1]), None);
        for at in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[at] ^= 4;
            assert_eq!(Tape::from_bytes(&bad), None, "byte {at}");
        }
    }

    #[test]
    fn with_other_rules_only_the_beginning_counts() {
        let mut bytes = tape().to_bytes();
        bytes.truncate(bytes.len() - 4);
        bytes[4] ^= 1;
        bytes.extend(checksum(&bytes).to_le_bytes());
        let old = Tape::from_bytes(&bytes).unwrap();
        assert_eq!((old.start, old.moves), (tape().start, Vec::new()));
    }
}
