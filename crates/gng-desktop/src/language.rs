//! The two languages of the menu.

use gng_rom::RomError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    /// From a name as `es` or `es_ES`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.get(..2)?.to_ascii_lowercase().as_str() {
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            _ => None,
        }
    }

    pub fn pick(self, english: &'static str, spanish: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Spanish => spanish,
        }
    }

    /// What is wrong with a file.
    pub fn error(self, error: &RomError) -> String {
        if self == Self::English {
            return error.to_string();
        }
        match error {
            RomError::BadZip => "el archivo no es un ZIP que se pueda leer".into(),
            RomError::Missing(name) => {
                format!("falta el archivo {name}: este no es el set de ROMs «ghouls»")
            }
            RomError::BadChecksum(name) => format!("el archivo {name} no es el correcto"),
        }
    }

    /// A number with its thousands apart.
    pub fn number(self, number: u32) -> String {
        let digits = number.to_string();
        let mut text = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                text.push_str(self.pick(",", "."));
            }
            text.push(digit);
        }
        text
    }

    /// How long ago something was, in seconds.
    pub fn ago(self, seconds: u64) -> String {
        let minutes = seconds / 60;
        let (count, one, many) = match minutes {
            0 => return self.pick("just now", "ahora mismo").into(),
            1..60 => (minutes, ("minute", "minuto"), ("minutes", "minutos")),
            60..1440 => (minutes / 60, ("hour", "hora"), ("hours", "horas")),
            _ => (minutes / 1440, ("day", "día"), ("days", "días")),
        };
        let (english, spanish) = if count == 1 { one } else { many };
        match self {
            Self::English => format!("{count} {english} ago"),
            Self::Spanish => format!("hace {count} {spanish}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_systems_are_understood() {
        let read = ["es", "es_ES", "en-GB", "fr", ""].map(Language::from_name);
        let (es, en) = (Some(Language::Spanish), Some(Language::English));
        assert_eq!(read, [es, es, en, None, None]);
    }

    #[test]
    fn numbers_and_times_are_written_as_each_language_does() {
        assert_eq!(Language::English.number(1_234_500), "1,234,500");
        assert_eq!(Language::Spanish.number(900), "900");
        assert_eq!(Language::English.ago(60), "1 minute ago");
        assert_eq!(Language::Spanish.ago(3 * 86_400), "hace 3 días");
        assert_eq!(Language::Spanish.ago(5), "ahora mismo");
    }
}
