//! Reads the original *Ghouls'n Ghosts* (CPS-1, set `ghouls`) ROM set and exposes its
//! assets: tiles, palettes, level maps, collision shapes and animation frames.
//!
//! No original code is executed; only data tables are read. Their formats and addresses
//! are documented in `RECORD/2026-12-24.rom-asset-formats`.

pub mod gfx;
pub mod level;
pub mod sprite;
pub mod text;
pub mod title;
mod zip;

pub use gfx::{Palette, Rgb, TRANSPARENT};
pub use level::Level;
pub use sprite::{AnimFrame, Part};
pub use text::Letter;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RomError {
    BadZip,
    Missing(&'static str),
    BadChecksum(&'static str),
}

impl fmt::Display for RomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadZip => write!(f, "the file is not a readable ZIP archive"),
            Self::Missing(n) => write!(f, "file {n} is missing: this is not the 'ghouls' ROM set"),
            Self::BadChecksum(n) => write!(f, "file {n} has the wrong checksum"),
        }
    }
}

impl std::error::Error for RomError {}

/// Where the bytes of a file go inside its region: `width` bytes, then skip to `stride`.
struct File {
    name: &'static str,
    crc: u32,
    region: Region,
    offset: usize,
    width: usize,
    stride: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Region {
    Program,
    Gfx,
    Sound,
}

const fn file(
    name: &'static str,
    crc: u32,
    region: Region,
    offset: usize,
    width: usize,
    stride: usize,
) -> File {
    File {
        name,
        crc,
        region,
        offset,
        width,
        stride,
    }
}

const PROGRAM_SIZE: usize = 0x10_0000;
const GFX_SIZE: usize = 0x30_0000;
const SOUND_SIZE: usize = 0x1_0000;

#[rustfmt::skip]
const FILES: [File; 26] = [
    file("dme_29.10h", 0x166a_58a2, Region::Program, 0x0_0000, 1, 2),
    file("dme_30.10j", 0x7ac8_407a, Region::Program, 0x0_0001, 1, 2),
    file("dme_27.9h",  0xf734_b2be, Region::Program, 0x4_0000, 1, 2),
    file("dme_28.9j",  0x03d3_e714, Region::Program, 0x4_0001, 1, 2),
    file("dm-17.7j",   0x3ea1_b0f2, Region::Program, 0x8_0000, 1, 1),
    file("dm-05.3a",   0x0ba9_c0b0, Region::Gfx, 0x00_0000, 2, 8),
    file("dm-07.3f",   0x5d76_0ab9, Region::Gfx, 0x00_0002, 2, 8),
    file("dm-06.3c",   0x4ba9_0b59, Region::Gfx, 0x00_0004, 2, 8),
    file("dm-08.3g",   0x4bde_e9de, Region::Gfx, 0x00_0006, 2, 8),
    file("09.4a",      0xae24_bb19, Region::Gfx, 0x20_0000, 1, 8),
    file("18.7a",      0xd34e_271a, Region::Gfx, 0x20_0001, 1, 8),
    file("13.4e",      0x3f70_dd37, Region::Gfx, 0x20_0002, 1, 8),
    file("22.7e",      0x7e69_e2e6, Region::Gfx, 0x20_0003, 1, 8),
    file("11.4c",      0x37c9_b6c6, Region::Gfx, 0x20_0004, 1, 8),
    file("20.7c",      0x2f13_45b4, Region::Gfx, 0x20_0005, 1, 8),
    file("15.4g",      0x3c2a_212a, Region::Gfx, 0x20_0006, 1, 8),
    file("24.7g",      0x889a_ac05, Region::Gfx, 0x20_0007, 1, 8),
    file("10.4b",      0xbcc0_f28c, Region::Gfx, 0x28_0000, 1, 8),
    file("19.7b",      0x2a40_166a, Region::Gfx, 0x28_0001, 1, 8),
    file("14.4f",      0x20f8_5c03, Region::Gfx, 0x28_0002, 1, 8),
    file("23.7f",      0x8426_144b, Region::Gfx, 0x28_0003, 1, 8),
    file("12.4d",      0xda08_8d61, Region::Gfx, 0x28_0004, 1, 8),
    file("21.7d",      0x17e1_1df0, Region::Gfx, 0x28_0005, 1, 8),
    file("16.4h",      0xf187_ba1c, Region::Gfx, 0x28_0006, 1, 8),
    file("25.7h",      0x29f7_9c78, Region::Gfx, 0x28_0007, 1, 8),
    file("26.10a",     0x3692_f6e5, Region::Sound, 0, 1, 1),
];

/// The decoded ROM set.
pub struct Rom {
    program: Vec<u8>,
    /// One byte per pixel, eight pixels per four ROM bytes.
    pixels: Vec<u8>,
}

/// Reads, checks and joins the files of one region.
fn region(entries: &[zip::Entry], region: Region, size: usize) -> Result<Vec<u8>, RomError> {
    let mut out = vec![0; size];
    for f in FILES.iter().filter(|f| f.region == region) {
        let entry = entries
            .iter()
            .find(|e| e.name == f.name)
            .ok_or(RomError::Missing(f.name))?;
        if zip::crc32(&entry.data) != f.crc {
            return Err(RomError::BadChecksum(f.name));
        }
        for (i, chunk) in entry.data.chunks(f.width).enumerate() {
            let at = f.offset + i * f.stride;
            out[at..at + chunk.len()].copy_from_slice(chunk);
        }
    }
    Ok(out)
}

/// Reads only the sound data (music, effects and instruments) of a ROM set.
pub fn sound_from_zip(bytes: &[u8]) -> Result<Vec<u8>, RomError> {
    let wanted = |n: &str| {
        FILES
            .iter()
            .any(|f| f.name == n && f.region == Region::Sound)
    };
    region(&zip::read(bytes, wanted)?, Region::Sound, SOUND_SIZE)
}

impl Rom {
    pub fn from_zip(bytes: &[u8]) -> Result<Self, RomError> {
        let entries = zip::read(bytes, |n| FILES.iter().any(|f| f.name == n))?;
        let gfx = region(&entries, Region::Gfx, GFX_SIZE);
        Ok(Self {
            program: region(&entries, Region::Program, PROGRAM_SIZE)?,
            pixels: gfx::decode(&gfx?),
        })
    }

    /// Builds a ROM from raw regions, for tests with synthetic data.
    #[doc(hidden)]
    pub fn from_regions(mut program: Vec<u8>, gfx: &[u8]) -> Self {
        program.resize(PROGRAM_SIZE, 0);
        Self {
            program,
            pixels: gfx::decode(gfx),
        }
    }

    /// Reads a program byte; out-of-range addresses read as zero.
    pub fn u8(&self, at: u32) -> u8 {
        self.program.get(at as usize).copied().unwrap_or(0)
    }

    pub fn i8(&self, at: u32) -> i8 {
        self.u8(at) as i8
    }

    pub fn u16(&self, at: u32) -> u16 {
        u16::from_be_bytes([self.u8(at), self.u8(at + 1)])
    }

    pub fn i16(&self, at: u32) -> i16 {
        self.u16(at) as i16
    }

    pub fn palettes(&self, at: u32) -> [Palette; 32] {
        std::array::from_fn(|p| self.palette(at + p as u32 * 32))
    }

    /// A palette that is kept without light, with all of it.
    pub fn lit_palette(&self, at: u32) -> Palette {
        std::array::from_fn(|c| gfx::color(self.u16(at + c as u32 * 2) | 0xF000))
    }

    pub fn palette(&self, at: u32) -> Palette {
        std::array::from_fn(|c| gfx::color(self.u16(at + c as u32 * 2)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zip_without_the_game_files_is_rejected() {
        let zip = zip::tests::make_zip(&[("readme.txt", b"hi")]);
        assert_eq!(
            Rom::from_zip(&zip).err(),
            Some(RomError::Missing("dme_29.10h"))
        );
    }

    #[test]
    fn a_corrupt_file_is_rejected() {
        let zip = zip::tests::make_zip(&[("dme_29.10h", b"not the real data")]);
        assert_eq!(
            Rom::from_zip(&zip).err(),
            Some(RomError::BadChecksum("dme_29.10h"))
        );
    }

    #[test]
    fn files_exactly_cover_both_regions() {
        let size = |r| -> usize {
            FILES
                .iter()
                .filter(|f| f.region == r)
                .map(|f| match f.name {
                    n if n.starts_with("dm-") => 0x8_0000,
                    n if n.starts_with("dme_") => 0x2_0000,
                    _ => 0x1_0000,
                })
                .sum()
        };
        assert_eq!(size(Region::Program), PROGRAM_SIZE);
        assert_eq!(size(Region::Gfx), GFX_SIZE);
        assert_eq!(size(Region::Sound), SOUND_SIZE);
    }
}
