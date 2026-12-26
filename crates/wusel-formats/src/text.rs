//! Game texts (`Txt/s4_texts.dat<N>`): positional strings per language with
//! fallback to English and German.

use crate::{Error, Result};
use std::path::{Path, PathBuf};

/// Number of string ids the game expects in the files.
pub const COUNT: usize = 3837;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language(pub u32);

impl Language {
    pub const ENGLISH: Language = Language(0);
    pub const GERMAN: Language = Language(1);

    fn encoding(self) -> &'static encoding_rs::Encoding {
        match self.0 {
            5 | 11 | 13 => encoding_rs::WINDOWS_1250,
            6 => encoding_rs::EUC_KR,
            7 => encoding_rs::GBK,
            12 => encoding_rs::WINDOWS_1255,
            16 => encoding_rs::WINDOWS_1251,
            17 => encoding_rs::WINDOWS_874,
            18 => encoding_rs::SHIFT_JIS,
            _ => encoding_rs::WINDOWS_1252,
        }
    }
}

/// Parse one text file into its raw (still encoded) records.
pub fn parse(data: &[u8]) -> Result<Vec<Vec<u8>>> {
    if data.len() < 4 {
        return Err(Error::Invalid("text file too small".into()));
    }
    let version = u32::from_le_bytes(data[0..4].try_into().unwrap());
    if version != 21 {
        log::warn!("text file version {version}, expected 21");
    }
    let mut out = Vec::new();
    let mut p = 4;
    while p + 4 <= data.len() {
        let len = i32::from_le_bytes(data[p..p + 4].try_into().unwrap()).max(0) as usize;
        p += 4;
        let end = (p + len).min(data.len());
        out.push(data[p..end].to_vec());
        p = end;
    }
    Ok(out)
}

/// Case-insensitive lookup of `dir/name` (the HE ships lower-case names).
pub fn find_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    let found = std::fs::read_dir(dir).ok().and_then(|rd| {
        rd.flatten().map(|e| e.path()).find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
    });
    // Gold Edition: the file may live in the install's .lib archives
    found.or_else(|| Some(crate::install::resolve(&exact)).filter(|p| p.exists()))
}

pub struct Texts {
    strings: Vec<String>,
    names: Vec<String>,
}

impl Texts {
    /// Load texts for `lang` from the game's `Txt` directory. `names` maps
    /// ids to symbolic names (for `<NAME>` placeholders and name lookup);
    /// pass an empty vector if unknown.
    pub fn load(txt_dir: &Path, lang: Language, names: Vec<String>) -> Result<Self> {
        let order: Vec<Language> = if lang == Language::GERMAN {
            vec![Language::GERMAN]
        } else {
            vec![lang, Language::ENGLISH, Language::GERMAN]
        };
        let mut slots: Vec<Option<String>> = vec![None; COUNT];
        for l in order {
            let Some(path) = find_ci(txt_dir, &format!("s4_texts.dat{}", l.0)) else {
                log::warn!("no text file for language {}", l.0);
                continue;
            };
            let records = parse(&crate::read_file(&path)?)?;
            for (id, raw) in records.iter().enumerate().take(COUNT) {
                if slots[id].is_none() && !raw.is_empty() {
                    let (s, _, _) = l.encoding().decode(raw);
                    slots[id] = Some(s.into_owned());
                }
            }
        }
        let strings = slots
            .into_iter()
            .enumerate()
            .map(|(id, s)| {
                s.unwrap_or_else(|| format!("<{}>", names.get(id).map_or("?", |n| n.as_str())))
            })
            .collect();
        Ok(Self { strings, names })
    }

    /// Puts the texts of another edition in place of ours, by their names: `names` are those of
    /// that edition, whose numbers may be others. How many there were.
    pub fn overlay(&mut self, file: &Path, lang: Language, names: &[String]) -> Result<usize> {
        let records = parse(&crate::read_file(file)?)?;
        let ours: std::collections::HashMap<&str, usize> =
            self.names.iter().enumerate().filter(|(_, n)| !n.is_empty()).map(|(id, n)| (n.as_str(), id)).collect();
        let mut count = 0;
        for (raw, name) in records.iter().zip(names).filter(|(raw, _)| !raw.is_empty()) {
            if let Some(slot) = ours.get(name.as_str()).and_then(|&id| self.strings.get_mut(id)) {
                *slot = lang.encoding().decode(raw).0.into_owned();
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn get(&self, id: usize) -> &str {
        self.strings.get(id).map_or("", |s| s.as_str())
    }

    pub fn by_name(&self, name: &str) -> Option<&str> {
        self.names
            .iter()
            .position(|n| n == name)
            .map(|id| self.get(id))
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}
