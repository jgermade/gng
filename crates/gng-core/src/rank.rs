//! How hard the game is now. It grows with time and goes down when Arthur loses a life or gets
//! to another stage. The ROM has a table for each thing that depends on it.

use gng_rom::Rom;

/// The rank of a new game. The constants of the enemies were measured with it.
const FIRST: u32 = 0x20;
/// The one after the first round.
const LATER: u32 = 0x38;
const MOST: u32 = 0x78;
const STEP: u32 = 8;
/// Frames until it grows for the first time, and after that.
const FIRST_WAIT: u32 = 3600;
const WAIT: u32 = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    value: u32,
    /// Frames until it grows.
    wait: u32,
    /// The rank with which the current life began. Not known after going to another stage.
    began: Option<u32>,
}

impl Rank {
    pub fn new() -> Self {
        Self {
            value: FIRST,
            wait: FIRST_WAIT,
            began: Some(FIRST),
        }
    }

    /// All of it, to save the game.
    pub fn to_words(self) -> [u32; 3] {
        [self.value, self.wait, self.began.map_or(0, |b| b + 1)]
    }

    pub fn from_words([value, wait, began]: [u32; 3]) -> Self {
        Self {
            value: value.min(MOST),
            wait: wait.max(1),
            began: began.checked_sub(1).map(|b| b.min(MOST)),
        }
    }

    pub fn value(self) -> u32 {
        self.value
    }

    /// Another frame of play.
    pub fn step(&mut self) {
        if self.value == MOST {
            return;
        }
        self.wait -= 1;
        if self.wait == 0 {
            self.value = (self.value + STEP).min(MOST);
            self.wait = WAIT;
        }
    }

    pub fn lose_life(&mut self, rounds: u32) {
        let began = match self.began {
            Some(began) => began.saturating_sub(STEP),
            None if rounds > 0 => LATER,
            None => FIRST,
        };
        *self = Self {
            value: began,
            wait: FIRST_WAIT,
            began: Some(began),
        };
    }

    pub fn change_stage(&mut self) {
        self.value = self.value.saturating_sub(STEP);
        self.began = None;
    }

    #[cfg(test)]
    pub fn of(value: u32) -> Self {
        Self {
            value,
            ..Self::new()
        }
    }
}

/// The tables of the ROM as seen from a rank. Every function gives the difference with the first
/// rank, to add it to what was measured with that one.
#[derive(Clone, Copy)]
pub struct Grade<'a> {
    rom: &'a Rom,
    value: u32,
}

impl<'a> Grade<'a> {
    pub fn new(rom: &'a Rom, rank: Rank) -> Self {
        Self {
            rom,
            value: rank.value,
        }
    }

    fn change(self, read: impl Fn(u32) -> i32) -> i32 {
        read(self.value / STEP) - read(FIRST / STEP)
    }

    /// A table with a signed byte for each rank.
    pub fn byte(self, table: u32) -> i32 {
        self.change(|i| self.rom.i8(table + i).into())
    }

    /// The same for the tables that the original reads without the sign, by mistake: what should
    /// be a bit shorter lasts 256 frames more.
    pub fn unsigned(self, table: u32) -> i32 {
        self.change(|i| self.rom.u8(table + i).into())
    }

    /// A table with a signed byte for each two ranks.
    pub fn half(self, table: u32) -> i32 {
        self.change(|i| self.rom.i8(table + i / 2).into())
    }

    /// A table of words, with the ones of each rank `stride` bytes after those of the previous.
    pub fn word(self, table: u32, stride: u32) -> i32 {
        self.change(|i| self.rom.i16(table + i * stride).into())
    }

    /// Words found through a table of bytes with their distance from `base`.
    pub fn word_by_byte(self, table: u32, base: u32) -> i32 {
        self.change(|i| {
            let at = u32::from(self.rom.u8(table + i));
            self.rom.i16(base + at).into()
        })
    }

    /// Words found through a table of words with their distance from it, and `skip` more.
    pub fn word_by_word(self, table: u32, skip: u32) -> i32 {
        self.change(|i| {
            let at = u32::from(self.rom.u16(table + 2 * i));
            self.rom.i16(table + at + skip).into()
        })
    }

    /// Words found through a table of addresses.
    pub fn word_by_address(self, table: u32) -> i32 {
        self.change(|i| self.rom.i16(self.address(table + 4 * i)).into())
    }

    /// Speed of what plants throw. It is in four lists, one after the code that reads each.
    pub fn eye(self) -> i32 {
        const LISTS: [u32; 4] = [0x3_D734, 0x3_D7C6, 0x3_D858, 0x3_D8EA];
        self.change(|i| {
            let list = usize::from(self.rom.u8(0x3_D70A + i)) / 2;
            self.rom.i16(LISTS[list % LISTS.len()] + 2).into()
        })
    }

    /// Speed of the coins, through a table of addresses.
    pub fn coin(self) -> i32 {
        self.change(|i| {
            let list = self.address(0x4_0260 + 4 * i);
            self.rom.i16(list + 2).into()
        })
    }

    /// How fast clams drift, from longs with 16 fractional bits.
    pub fn clam(self) -> i32 {
        self.change(|i| (self.address(0x2_EB4A + 4 * (i / 2)) >> 8) as i32)
    }

    pub fn maggot(self) -> i32 {
        self.change(|i| self.rom.i16(0x4_D46C + 128 * (i / 2) + 2).into())
    }

    fn address(self, at: u32) -> u32 {
        u32::from(self.rom.u16(at)) << 16 | u32::from(self.rom.u16(at + 2))
    }

    /// Which part of 256 a speed becomes, from a table of words.
    pub fn scale(self, table: u32) -> i32 {
        let read = |i| i32::from(self.rom.i16(table + 2 * i));
        match read(FIRST / STEP) {
            0 => 256,
            first => read(self.value / STEP) * 256 / first,
        }
    }
}

/// `length` with a change of [`Grade`].
pub fn changed(length: u32, change: i32) -> u32 {
    length.saturating_add_signed(change).max(1)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::LazyLock;

    /// A grade that changes nothing, for the tests of the enemies.
    pub fn grade() -> Grade<'static> {
        static ROM: LazyLock<Rom> = LazyLock::new(|| Rom::from_regions(Vec::new(), &[]));
        Grade::new(&ROM, Rank::new())
    }

    fn wait(rank: &mut Rank, frames: u32) -> u32 {
        for _ in 0..frames {
            rank.step();
        }
        rank.value()
    }

    #[test]
    fn it_grows_with_time_up_to_a_limit() {
        let mut rank = Rank::new();
        assert_eq!(wait(&mut rank, 3599), 32);
        assert_eq!(wait(&mut rank, 1), 40);
        assert_eq!(wait(&mut rank, 1199), 40);
        assert_eq!(wait(&mut rank, 1), 48);
        assert_eq!(wait(&mut rank, 60_000), 120);
    }

    #[test]
    fn each_life_begins_easier_than_the_last_one() {
        let mut rank = Rank::new();
        for value in [24, 16, 8, 0, 0] {
            wait(&mut rank, 5000);
            rank.lose_life(0);
            assert_eq!(rank.value(), value);
        }
        // And the time starts again.
        assert_eq!(wait(&mut rank, 3599), 0);
    }

    #[test]
    fn another_stage_forgets_the_lives_but_not_the_time() {
        let mut rank = Rank::new();
        rank.lose_life(0);
        assert_eq!(wait(&mut rank, 3000), 24);
        rank.change_stage();
        assert_eq!(rank.value(), 16);
        assert_eq!(wait(&mut rank, 600), 24);
        let mut later = rank;
        rank.lose_life(0);
        assert_eq!(rank.value(), 32);
        later.lose_life(1);
        assert_eq!(later.value(), 56);
    }

    #[test]
    fn tables_are_read_from_the_first_rank() {
        let mut program = vec![0; 64];
        program[..16].copy_from_slice(&[0, 0, 0, 0, 5, 3, 0xFE, 0, 0, 0, 0, 0, 0, 0, 0, 9]);
        program[32..48].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 3, 0, 1, 0, 0, 0]);
        let rom = Rom::from_regions(program, &[]);
        let at = |rank| Grade::new(&rom, Rank::of(rank));
        assert_eq!(at(32).byte(0), 0);
        assert_eq!(at(40).byte(0), -2);
        assert_eq!(at(48).byte(0), -7);
        assert_eq!(at(48).unsigned(0), 249);
        assert_eq!(at(40).half(2), 0);
        assert_eq!(at(120).half(8), 9);
        assert_eq!(at(40).word(32, 2), 256);
        assert_eq!(at(40).scale(32), 384);
        assert_eq!(at(40).scale(60), 256);
        assert_eq!(changed(100, -2), 98);
        assert_eq!(changed(2, -9), 1);
    }
}
