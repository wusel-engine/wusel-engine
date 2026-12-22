// SPDX-License-Identifier: GPL-3.0-or-later

//! The installed game: which file is where.

use crate::{
    Archive, Error, Result, invalid, read_file,
    save::{self, Save},
    sound::{Music, Sound, check_midi},
    text::Texts,
};
use std::path::{Path, PathBuf};

/// Languages of the texts and of the pictures with writing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
    French,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::German, Self::English, Self::French];

    /// For a code like `de` or `fr_FR`; English for all that the game lacks.
    pub fn from_code(code: &str) -> Self {
        let code = code.to_ascii_lowercase();
        match code.split(['-', '_', '.']).next() {
            Some("de") => Self::German,
            Some("fr") => Self::French,
            _ => Self::English,
        }
    }

    fn archive(self) -> &'static str {
        match self {
            Self::German => "loca/SPAD.PA",
            Self::English => "loca/SPAE.PA",
            Self::French => "loca/SPAF.PA",
        }
    }

    fn texts(self) -> &'static str {
        match self {
            Self::German => "loca/ger.txt",
            Self::English => "loca/eng.txt",
            Self::French => "loca/fre.txt",
        }
    }
}

/// Numbers of all sound effects.
pub const SOUNDS: [usize; 39] = [
    1, 2, 4, 6, 8, 10, 14, 18, 22, 26, 28, 30, 32, 34, 36, 38, 40, 42, 43, 44, 46, 48, 50, 52, 54,
    58, 60, 62, 64, 66, 69, 70, 74, 76, 78, 82, 84, 86, 88,
];

#[derive(Debug, Clone)]
pub struct Game {
    root: PathBuf,
}

impl Game {
    /// The game in a folder. The error names the first file that is missing.
    pub fn open(root: &Path) -> Result<Self> {
        let game = Self { root: root.to_owned() };
        let sounds = SOUNDS.map(sound_file);
        let files = Language::ALL
            .iter()
            .flat_map(|l| [l.archive(), l.texts()])
            .chain(Music::ALL.map(Music::file))
            .chain(sounds.iter().map(String::as_str));
        for file in files {
            game.path(file)?;
        }
        Ok(game)
    }

    fn path(&self, file: &str) -> Result<PathBuf> {
        let path = crate::resolve(&self.root, file);
        if !path.is_file() {
            return invalid(format!("{file} is missing in {}", self.root.display()));
        }
        Ok(path)
    }

    fn read(&self, file: &str) -> Result<Vec<u8>> {
        read_file(&self.path(file)?)
    }

    pub fn archive(&self, language: Language) -> Result<Archive> {
        Archive::parse(self.read(language.archive())?).map_err(|e| in_file(language.archive(), e))
    }

    pub fn texts(&self, language: Language) -> Result<Texts> {
        Texts::parse(&self.read(language.texts())?).map_err(|e| in_file(language.texts(), e))
    }

    /// One of [`SOUNDS`].
    pub fn sound(&self, number: usize) -> Result<Sound> {
        Ok(Sound::from_file(number, &self.read(&sound_file(number))?))
    }

    /// A standard MIDI file.
    pub fn music(&self, music: Music) -> Result<Vec<u8>> {
        let data = self.read(music.file())?;
        check_midi(&data).map_err(|e| in_file(music.file(), e))?;
        Ok(data)
    }

    /// Names of the saved games 0 to 9; all free if nothing was ever saved.
    pub fn saves(&self) -> Result<[Option<String>; 10]> {
        match self.path(SAVE_LIST) {
            Ok(path) => save::slots(&read_file(&path)?).map_err(|e| in_file(SAVE_LIST, e)),
            Err(_) => Ok([const { None }; 10]),
        }
    }

    pub fn save(&self, slot: usize) -> Result<Save> {
        let file = format!("save/SAVE{slot}.DS");
        Save::parse(&self.read(&file)?).map_err(|e| in_file(&file, e))
    }
}

const SAVE_LIST: &str = "save/ARCHIV.DS";

fn sound_file(number: usize) -> String {
    format!("snd/{number:02}.SND")
}

fn in_file(file: &str, e: Error) -> Error {
    Error::Invalid(format!("{file}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        assert_eq!(Language::from_code("de_AT.UTF-8"), Language::German);
        assert_eq!(Language::from_code("FR"), Language::French);
        assert_eq!(Language::from_code("ru"), Language::English);
    }

    #[test]
    fn names_the_missing_file() {
        let e = Game::open(Path::new("/no such folder")).unwrap_err();
        assert!(e.to_string().contains("loca/SPAD.PA is missing"), "{e}");
    }
}
