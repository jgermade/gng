//! What the player chooses in the menu, kept as lines of `name=value`.

use crate::controls::Keys;
use gng_render::Edges;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub keys: Keys,
    pub volume: u32,
    pub fullscreen: bool,
    /// More of the stage at the sides.
    pub wide: bool,
    /// The shape of the original monitor, 4:3, instead of square pixels.
    pub stretched: bool,
    /// Without soft edges, with them, or bright: 0, 1 and 2.
    pub edges: usize,
    /// The pixels are blurred when they grow.
    pub soft_pixels: bool,
    /// Without the faults of the original.
    pub fixes: bool,
    /// The last ROM set.
    pub rom: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: Keys::default(),
            volume: 100,
            fullscreen: false,
            wide: true,
            stretched: true,
            edges: 0,
            soft_pixels: false,
            fixes: false,
            rom: None,
        }
    }
}

impl Settings {
    pub fn edges(&self) -> Edges {
        [Edges::Hard, Edges::Soft, Edges::Bright][self.edges.min(2)]
    }

    /// What is wrong, or of another version, changes nothing.
    pub fn read(text: &str) -> Self {
        let mut settings = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let on = value == "1";
            match name {
                "keys" => settings.keys = Keys::read(value).unwrap_or(settings.keys),
                "volume" => settings.volume = value.parse().unwrap_or(100).min(100),
                "fullscreen" => settings.fullscreen = on,
                "wide" => settings.wide = on,
                "stretched" => settings.stretched = on,
                "edges" => settings.edges = value.parse().unwrap_or(0).min(2),
                "soft pixels" => settings.soft_pixels = on,
                "fixes" => settings.fixes = on,
                "rom" => settings.rom = Some(value.into()),
                _ => {}
            }
        }
        settings
    }

    pub fn write(&self) -> String {
        let on = |on| u32::from(on).to_string();
        let mut lines = vec![
            ("keys", self.keys.write()),
            ("volume", self.volume.to_string()),
            ("fullscreen", on(self.fullscreen)),
            ("wide", on(self.wide)),
            ("stretched", on(self.stretched)),
            ("edges", self.edges.to_string()),
            ("soft pixels", on(self.soft_pixels)),
            ("fixes", on(self.fixes)),
        ];
        if let Some(rom) = self.rom.as_ref().and_then(|path| path.to_str()) {
            lines.push(("rom", rom.into()));
        }
        let line = |(name, value)| format!("{name}={value}\n");
        lines.into_iter().map(line).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept() {
        let settings = Settings {
            volume: 30,
            fullscreen: true,
            wide: false,
            stretched: false,
            edges: 2,
            soft_pixels: true,
            fixes: true,
            rom: Some("/a=b/ghouls.zip".into()),
            ..Settings::default()
        };
        assert_eq!(Settings::read(&settings.write()), settings);
    }

    #[test]
    fn wrong_settings_change_nothing() {
        let read = Settings::read("volume=loud\nkeys=1 2\nedges=x\nother=1\nnothing");
        assert_eq!(read, Settings::default());
        // Those that are missing stay as they were: a launcher can write only one.
        assert!(Settings::read("fullscreen=1\n").wide);
    }
}
