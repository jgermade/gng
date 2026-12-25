//! What comes after the last life: the player writes a name if the score is among the best, the
//! ranking is shown, and a book counts from 9 to 0 while the game can continue.

use crate::Input;
use gng_rom::{level::Tile, text::FONT, Letter, Rom};

/// Frames that the stage stays behind "GAME OVER".
pub(crate) const STAGE: u32 = 200;

/// The first ranking: five names of eight letters, and five scores with two digits in each byte.
const NAMES: u32 = 0x6_42C2;
const SCORES: u32 = NAMES + 5 * 8;
/// Names have no more letters.
const LONGEST: usize = 3;
/// The table without names nor scores, and the text under the alphabet.
const TABLE: u32 = 0x5954;
/// The same one for the title, two rows lower.
const TITLE_TABLE: u32 = 0x5C6C;
const LOWER: u8 = 2;
const NAME: u32 = 0x5A3E;

/// Palettes of the text.
const PLAIN: u16 = 1;
const CHOSEN: [u16; 2] = [2, 3];

/// The signs that a name can have, in rows of ten. The last three are a space, one that rubs out
/// a letter, and the end.
const SIGNS: &[u8; 50] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ.,'-0123456789!\x7E\x7F=>?>\x1D\x1E\x1F";
const SPACE: u8 = 0x1D;
const RUB: u8 = 0x1E;
const END: u8 = 0x1F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// Codes of the font.
    pub name: [u8; LONGEST],
    pub points: u32,
}

/// The five best scores, from the best one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranking([Row; 5]);

impl Ranking {
    /// Bytes of a ranking that is kept out of the game.
    pub const SIZE: usize = 5 * (LONGEST + 4);

    pub fn new(rom: &Rom) -> Self {
        Self(std::array::from_fn(|i| {
            let i = i as u32;
            let digits = |n: u32, at| {
                let two = u32::from(rom.u8(at));
                n * 100 + (two >> 4) * 10 + (two & 0xF)
            };
            Row {
                name: std::array::from_fn(|c| rom.u8(NAMES + i * 8 + c as u32)),
                points: (0..4).map(|b| SCORES + i * 4 + b).fold(0, digits),
            }
        }))
    }

    pub fn rows(&self) -> &[Row; 5] {
        &self.0
    }

    /// The row for a score. Between two that are the same, the last one goes first.
    pub(crate) fn place(&self, points: u32) -> Option<usize> {
        self.0.iter().position(|r| points >= r.points)
    }

    pub(crate) fn insert(&mut self, place: usize, row: Row) {
        self.0[place..].rotate_right(1);
        self.0[place] = row;
    }

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut bytes = [0; Self::SIZE];
        for (row, to) in self
            .0
            .iter()
            .zip(bytes.as_chunks_mut::<{ LONGEST + 4 }>().0)
        {
            to[..LONGEST].copy_from_slice(&row.name);
            to[LONGEST..].copy_from_slice(&row.points.to_le_bytes());
        }
        bytes
    }

    /// Nothing if these bytes cannot be a ranking.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; Self::SIZE] = bytes.try_into().ok()?;
        let ranking = Self(std::array::from_fn(|i| {
            let row = &bytes[i * (LONGEST + 4)..][..LONGEST + 4];
            Row {
                name: std::array::from_fn(|c| row[c]),
                points: u32::from_le_bytes(std::array::from_fn(|b| row[LONGEST + b])),
            }
        }));
        let valid = |c: &u8| *c == b' ' || SIGNS[..SIGNS.len() - 3].contains(c);
        (ranking.0.iter().all(|r| r.name.iter().all(valid))
            && ranking.0.is_sorted_by(|a, b| a.points >= b.points))
        .then_some(ranking)
    }
}

/// A tile of the font at a place of the screen.
fn sign(column: usize, row: usize, code: u8, palette: u16) -> Letter {
    Letter {
        column: column as u8,
        row: row as u8,
        tile: Tile {
            code: FONT + u16::from(code),
            attr: palette,
        },
    }
}

/// The screen where the name is written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Writing {
    at: usize,
    name: [u8; LONGEST],
    length: usize,
    /// When the cursor moved for the last time.
    moved: u32,
}

impl Writing {
    /// Frames in black before it.
    pub const BEFORE: u32 = 40;
    /// The seconds of its clock are a bit longer than real ones.
    const SECOND: u32 = 64;
    const SECONDS: u32 = 20;
    /// Frames between two steps of the cursor while a direction is held.
    const REPEAT: u32 = 33;
    /// Frames of each color of the chosen sign.
    const BLINK: u32 = 17;
    /// Rows between the place of the text in the memory of this screen and where it is seen.
    const DOWN: u8 = 4;

    pub fn new() -> Self {
        Self {
            at: SIGNS.len() - 1,
            name: [b' '; LONGEST],
            length: 0,
            moved: Self::BEFORE,
        }
    }

    pub fn name(&self) -> [u8; LONGEST] {
        self.name
    }

    /// True when the name is finished.
    pub fn step(&mut self, time: u32, input: Input, pressed: Input) -> bool {
        if time <= Self::BEFORE {
            return false;
        }
        const WAYS: u8 = Input::RIGHT | Input::LEFT | Input::DOWN | Input::UP;
        if pressed.held(WAYS) || input.held(WAYS) && time - self.moved >= Self::REPEAT {
            let turn = |v: usize, by: i32, of: i32| (v as i32 + by).rem_euclid(of) as usize;
            let down = i32::from(input.held(Input::DOWN)) - i32::from(input.held(Input::UP));
            let (row, column) = (self.at / 10, self.at % 10);
            self.at = turn(row, down, 5) * 10 + turn(column, input.dir(), 10);
            self.moved = time;
        }
        if pressed.held(Input::FIRE | Input::JUMP) {
            match SIGNS[self.at] {
                END => return true,
                RUB => {
                    self.length = self.length.saturating_sub(1);
                    self.name[self.length] = b' ';
                }
                code => {
                    self.name[self.length] = if code == SPACE { b' ' } else { code };
                    self.length += 1;
                }
            }
        }
        self.length == LONGEST || time >= Self::BEFORE + Self::SECOND * (Self::SECONDS + 1)
    }

    fn letters(&self, rom: &Rom, time: u32) -> Vec<Letter> {
        let turns = |time: u32| (time + Self::BLINK - Self::BEFORE - 15) / Self::BLINK;
        // The colors do not wait for the cursor, which has none until they change.
        let color = match turns(time) {
            now if now == turns(self.moved) => PLAIN,
            now => CHOSEN[(now as usize + 1) % 2],
        };
        let seconds = Self::SECONDS - ((time - Self::BEFORE) / Self::SECOND).min(Self::SECONDS);
        let mut letters = rom.label(NAME);
        for letter in &mut letters {
            letter.row += Self::DOWN;
        }
        // The clock has its own digits, the first ones of the font.
        for (letter, digit) in letters
            .iter_mut()
            .filter(|l| l.row == 19 + Self::DOWN)
            .zip([seconds / 10, seconds % 10])
        {
            letter.tile.code = FONT + digit as u16;
        }
        letters.extend(SIGNS.iter().enumerate().map(|(i, &code)| {
            let palette = if i == self.at { color } else { PLAIN };
            sign(15 + i % 10 * 2, 11 + i / 10 * 2, code, palette)
        }));
        let written = self.name[..self.length].iter().enumerate();
        letters.extend(written.map(|(i, &code)| sign(22 + i, 27, code, PLAIN)));
        letters.push(sign(22 + self.length, 27, SIGNS[self.at], color));
        letters
    }
}

/// Frames in black before the ranking, and when it goes away.
pub(crate) const RANKING: std::ops::Range<u32> = 6..326;

/// The ranking, where the row of the player blinks after a while.
fn table(rom: &Rom, ranking: &Ranking, new: Option<usize>, time: u32) -> Vec<Letter> {
    fill(rom.label(TABLE), ranking, new, time)
}

/// The ranking under the title.
pub(crate) fn title_table(rom: &Rom, ranking: &Ranking) -> Vec<Letter> {
    let mut empty = rom.label(TITLE_TABLE);
    for letter in &mut empty {
        letter.row -= LOWER;
    }
    let mut letters = fill(empty, ranking, None, 0);
    for letter in &mut letters {
        letter.row += LOWER;
    }
    letters
}

/// Writes the names and the scores of a table.
fn fill(mut letters: Vec<Letter>, ranking: &Ranking, new: Option<usize>, time: u32) -> Vec<Letter> {
    let hidden = time >= 39 && (time + 9) % 48 < 16;
    for (i, row) in ranking.0.iter().enumerate() {
        let line = 17 + 2 * i;
        if hidden && new == Some(i) {
            letters.retain(|l| usize::from(l.row) != line || l.column < 18);
            continue;
        }
        let palette = letters.iter().find(|l| usize::from(l.row) == line);
        let palette = palette.map_or(PLAIN, |l| l.tile.attr);
        letters.extend(
            (0..)
                .zip(row.name)
                .map(|(c, code)| sign(18 + c, line, code, palette)),
        );
        let mut points = row.points;
        for column in (22..32).rev() {
            letters.push(sign(column, line, (points % 10) as u8, palette));
            points /= 10;
            if points == 0 {
                break;
            }
        }
    }
    letters
}

/// The book that counts while the game can continue.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Count {
    /// Frames of its animation, which can go faster than the clock.
    done: u32,
    hurry: bool,
    fast: bool,
}

impl Count {
    /// Frames in black before it.
    pub const BEFORE: u32 = 7;
    /// When the first number is seen, and how long each one takes.
    const FIRST: u32 = 33;
    const EACH: u32 = 64;
    const END: u32 = 663;
    /// How many frames go in one when the player is in a hurry.
    const FAST: u32 = 8;

    /// True when it is over. The fire button makes it go faster, from the next page.
    pub fn step(&mut self, time: u32, pressed: Input) -> bool {
        if time <= Self::BEFORE {
            return false;
        }
        self.hurry |= self.done >= Self::FIRST && pressed.held(Input::FIRE);
        if self.fast {
            self.done += Self::FAST;
        } else if self.hurry && self.done % 16 == 1 {
            self.fast = true;
        } else {
            self.done += 1;
        }
        self.done > Self::END
    }

    fn view(self, time: u32) -> Option<View> {
        let time = time.checked_sub(Self::BEFORE + 1)?;
        let done = self.done.checked_sub(1)?;
        let page = match done {
            ..16 => None,
            16..31 => Some(0),
            31..655 => Some((done as usize - 31) / 16 % 4 + 1),
            _ => None,
        };
        let number = done.checked_sub(Self::FIRST).and_then(|t| {
            let number = 9 - (t / Self::EACH).min(9) as u8;
            // The page takes the number away with it.
            match t % Self::EACH {
                _ if number == 0 => Some((number, false)),
                ..47 => Some((number, false)),
                47..63 => Some((number, true)),
                _ => None,
            }
        });
        Some(View::Book {
            text: time > 0 && (time + 1) % 24 < 16,
            page: page.map(|p| p % 4),
            number,
        })
    }
}

/// What these screens show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Text inside a golden frame.
    Framed(Vec<Letter>),
    Book {
        /// Whether the word that blinks is visible.
        text: bool,
        /// The page that turns, from 0 to 3.
        page: Option<usize>,
        /// The number, and whether the page is taking it away.
        number: Option<(u8, bool)>,
    },
}

pub(crate) fn writing_view(rom: &Rom, writing: &Writing, time: u32) -> Option<View> {
    (time >= Writing::BEFORE).then(|| View::Framed(writing.letters(rom, time)))
}

pub(crate) fn ranking_view(
    rom: &Rom,
    ranking: &Ranking,
    new: Option<usize>,
    time: u32,
) -> Option<View> {
    let shown = RANKING.contains(&time);
    shown.then(|| View::Framed(table(rom, ranking, new, time - RANKING.start)))
}

pub(crate) fn count_view(count: Count, time: u32) -> Option<View> {
    count.view(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranking() -> Ranking {
        Ranking([500, 400, 300, 200, 100].map(|points| Row {
            name: *b"A.B",
            points,
        }))
    }

    #[test]
    fn scores_push_the_others_down() {
        let mut ranking = ranking();
        assert_eq!((ranking.place(99), ranking.place(100)), (None, Some(4)));
        let place = ranking.place(400).unwrap();
        let new = Row {
            name: *b"NEW",
            points: 400,
        };
        ranking.insert(place, new);
        assert_eq!(ranking.0.map(|r| r.points), [500, 400, 400, 300, 200]);
        assert_eq!(ranking.0[1], new);
    }

    #[test]
    fn a_ranking_can_be_kept() {
        let bytes = ranking().to_bytes();
        assert_eq!(Ranking::from_bytes(&bytes), Some(ranking()));
        assert_eq!(Ranking::from_bytes(&bytes[1..]), None);
        let mut strange = bytes;
        strange[0] = 200;
        assert_eq!(Ranking::from_bytes(&strange), None);
        let mut unsorted = bytes;
        unsorted[LONGEST] = 0;
        unsorted[LONGEST + 1] = 0;
        assert_eq!(Ranking::from_bytes(&unsorted), None);
    }

    /// Presses buttons one after another, and returns whether the name is finished.
    fn write(writing: &mut Writing, buttons: &[u8]) -> bool {
        let mut time = writing.moved;
        buttons.iter().any(|b| {
            time += 1;
            writing.step(time, Input(*b), Input(*b))
        })
    }

    #[test]
    fn a_name_is_written_with_the_cursor() {
        const FIRE: u8 = Input::FIRE;
        let mut writing = Writing::new();
        // The cursor goes around the edges: from the end to the first sign, to J and to A.
        let ways = [Input::RIGHT, Input::DOWN, FIRE, Input::LEFT, Input::JUMP];
        assert!(!write(&mut writing, &ways));
        assert_eq!(writing.name(), *b"AJ ");
        // The last row has a space, one to rub out, and the end.
        assert!(!write(&mut writing, &[Input::UP, Input::LEFT, FIRE]));
        assert_eq!((writing.name(), writing.length), (*b"A  ", 1));
        assert!(write(&mut writing, &[Input::LEFT, FIRE, FIRE]));
        assert_eq!(writing.name(), *b"A  ");
    }

    #[test]
    fn a_held_direction_moves_slowly_and_the_time_ends() {
        let mut writing = Writing::new();
        let right = Input(Input::RIGHT);
        assert!(!writing.step(41, right, right));
        for time in 42..41 + 33 * 3 {
            assert!(!writing.step(time, right, Input(0)));
        }
        assert_eq!(writing.at, 42);
        let end = (200..).find(|t| writing.step(*t, Input(0), Input(0)));
        assert_eq!(end, Some(40 + 21 * 64));
    }

    /// First frame of each number, counted from the first one of the book.
    fn numbers(hurry: Option<u32>) -> (Vec<u32>, u32) {
        let (mut count, mut seen) = (Count::default(), Vec::new());
        let mut last = None;
        for time in 0.. {
            let frame = time.max(Count::BEFORE + 1) - Count::BEFORE - 1;
            let fire = Input(if Some(frame) == hurry { Input::FIRE } else { 0 });
            if count.step(time, fire) {
                return (seen, frame);
            }
            let Some(View::Book { number, .. }) = count.view(time) else {
                continue;
            };
            if let Some((n, false)) = number.filter(|n| Some(n.0) != last) {
                seen.push(frame);
                last = Some(n);
            }
        }
        unreachable!()
    }

    #[test]
    fn the_book_counts_from_nine_to_zero() {
        let (seen, end) = numbers(None);
        assert_eq!(seen, (0..10).map(|n| 33 + 64 * n).collect::<Vec<_>>());
        assert_eq!(end, 663);
        // It does not go faster before the first number.
        assert_eq!(numbers(Some(5)), (seen, end));
    }

    #[test]
    fn fire_makes_it_go_faster() {
        let (seen, _) = numbers(Some(34));
        assert_eq!(seen, [33, 56, 64, 72, 80, 88, 96, 104, 112, 120]);
        let (seen, _) = numbers(Some(100));
        assert_eq!(seen[..3], [33, 97, 120]);
    }
}
