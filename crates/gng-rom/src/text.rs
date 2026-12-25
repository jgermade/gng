//! Messages of the original. Each line has a header with its column, its row and its palette. A
//! slash comes before the next line, and a zero at the end.

use crate::{level::Tile, Rom};

/// The font follows the ASCII codes from this tile.
pub const FONT: u16 = 0x2400;
/// No message is longer than the screen.
const LONGEST: u32 = 48 * 32;

/// A letter, or a space, and its place in tiles of 8 pixels from the top left of the hardware
/// screen, whose first two rows are hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letter {
    pub column: u8,
    pub row: u8,
    pub tile: Tile,
}

impl Rom {
    /// Reads the message at an address, in the order it is written.
    pub fn message(&self, at: u32) -> Vec<Letter> {
        self.lines(at, |column, row| (column, row))
    }

    /// Reads the message at an address when its lines begin with a place in the memory of the
    /// screen: a column, and a row times four.
    pub fn label(&self, at: u32) -> Vec<Letter> {
        self.lines(at, |column, row| (column, row >> 2))
    }

    fn lines(&self, at: u32, place: impl Fn(u8, u8) -> (u8, u8)) -> Vec<Letter> {
        let mut letters = Vec::new();
        let header = |at| {
            let (column, row) = place(self.u8(at), self.u8(at + 1));
            (column, row, self.u8(at + 2))
        };
        let (mut column, mut row, mut palette) = header(at);
        let mut next = at + 3;
        while next < at + LONGEST {
            match self.u8(next) {
                0 => break,
                b'/' => {
                    (column, row, palette) = header(next + 1);
                    next += 3;
                }
                code => {
                    let tile = Tile {
                        code: FONT + u16::from(code),
                        attr: palette.into(),
                    };
                    letters.push(Letter { column, row, tile });
                    column = column.wrapping_add(1);
                }
            }
            next += 1;
        }
        letters
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_have_their_own_place() {
        let rom = Rom::from_regions(b"..\x08\x03\x02ab/\x07\x05\x01c\0d".to_vec(), &[]);
        let letters: Vec<_> = rom
            .message(2)
            .iter()
            .map(|l| (l.column, l.row, l.tile.code - FONT, l.tile.attr))
            .collect();
        let expected = [(8, 3, b'a', 2), (9, 3, b'b', 2), (7, 5, b'c', 1)];
        assert_eq!(letters, expected.map(|(x, y, c, p)| (x, y, c.into(), p)));
    }

    #[test]
    fn labels_are_placed_in_the_memory_of_the_screen() {
        let rom = Rom::from_regions(b"\x0D\x44\x021\0".to_vec(), &[]);
        let one = rom.label(0)[0];
        assert_eq!((one.column, one.row, one.tile.attr), (13, 17, 2));
        assert_eq!(one.tile.code, FONT + u16::from(b'1'));
    }
}
