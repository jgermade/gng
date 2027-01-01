//! Saved games: the last one, which is kept by itself, and the slots of the player. Each one is a
//! file with a line of text, which says what the menu shows, and the game after it.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// The last game, apart from the slots, which go from 1.
pub const LAST: usize = 0;
/// All of them.
pub const PLACES: usize = 6;
const MARK: &str = "gng-save";

/// What the menu says of a saved game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    pub stage: usize,
    pub score: u32,
    pub lives: u32,
    /// Seconds since 1970.
    pub when: u64,
}

pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |time| time.as_secs())
}

/// Writes a file whole or not at all: the computer can be turned off in the middle.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let half = path.with_extension("half");
    fs::write(&half, data)?;
    fs::rename(half, path)
}

pub struct Saves(pub PathBuf);

impl Saves {
    fn path(&self, place: usize) -> PathBuf {
        let name = if place == LAST {
            "last".into()
        } else {
            format!("slot{place}")
        };
        self.0.join(name).with_extension("save")
    }

    pub fn save(&self, place: usize, kept: Kept, game: &[u8]) -> io::Result<()> {
        let Kept {
            stage,
            score,
            lives,
            when,
        } = kept;
        let mut data = format!("{MARK} {stage} {score} {lives} {when}\n").into_bytes();
        data.extend(game);
        write(&self.path(place), &data)
    }

    /// What there is, and the game. None if there is nothing that can be understood.
    pub fn load(&self, place: usize) -> Option<(Kept, Vec<u8>)> {
        let data = fs::read(self.path(place)).ok()?;
        let end = data.iter().position(|byte| *byte == b'\n')?;
        let words: Vec<_> = str::from_utf8(&data[..end]).ok()?.split(' ').collect();
        let [MARK, stage, score, lives, when] = words[..] else {
            return None;
        };
        let kept = Kept {
            stage: stage.parse().ok()?,
            score: score.parse().ok()?,
            lives: lives.parse().ok()?,
            when: when.parse().ok()?,
        };
        Some((kept, data[end + 1..].to_vec()))
    }

    pub fn remove(&self, place: usize) -> io::Result<()> {
        fs::remove_file(self.path(place))
    }

    pub fn all(&self) -> [Option<Kept>; PLACES] {
        std::array::from_fn(|place| self.load(place).map(|(kept, _)| kept))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_kept_in_their_places() {
        let folder = std::env::temp_dir().join(format!("gng-saves-{}", std::process::id()));
        let saves = Saves(folder.join("saves"));
        assert_eq!(saves.all(), [None; PLACES]);
        let kept = Kept {
            stage: 3,
            score: 12_400,
            lives: 2,
            when: 1_800_000_000,
        };
        // The game can have any byte.
        saves.save(2, kept, b"GNG\n\0\xFF").unwrap();
        saves.save(LAST, Kept { stage: 1, ..kept }, b"").unwrap();
        assert_eq!(saves.load(2), Some((kept, b"GNG\n\0\xFF".to_vec())));
        assert_eq!(
            saves.all().map(|one| one.map_or(0, |kept| kept.stage)),
            [1, 0, 3, 0, 0, 0]
        );
        saves.remove(2).unwrap();
        fs::write(saves.path(4), "something else\n").unwrap();
        assert_eq!(saves.all()[1..], [None; 5]);
        fs::remove_dir_all(folder).unwrap();
    }
}
