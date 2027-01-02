// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the installed games in the player's language, with English and
//! German as the languages every edition has one of. A missing or damaged text
//! file is no error: the campaigns then show our own words.

use crate::{Language, files::Files};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wusel_formats_s2::text as s2;
use wusel_formats_s3::gfx::DatFile;

/// The player's language first, then the languages to fall back to.
fn order(language: Language) -> Vec<Language> {
    let mut out = vec![language];
    for l in [Language::English, Language::German] {
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

/// Line ends as `\n`, at most one empty line in a row, nothing at the ends.
pub fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut empty = 0;
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n').map(str::trim) {
        if line.is_empty() {
            empty += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if empty > 0 { "\n\n" } else { "\n" });
        }
        out.push_str(line);
        empty = 0;
    }
    out
}

/// The beginning of a long text: whole sentences up to about `limit`
/// characters, without headings such as "Situation:".
pub fn opening(text: &str, limit: usize) -> String {
    let lines = text.split('\n').map(str::trim).filter(|l| !l.is_empty() && !l.ends_with(':'));
    let text = lines.collect::<Vec<_>>().join(" ");
    let mut end = 0;
    let mut chars = text.char_indices().enumerate().peekable();
    while let Some((n, (i, c))) = chars.next() {
        let next = chars.peek().map(|&(_, (_, c))| c);
        let sentence = matches!(c, '.' | '!' | '?') && next.is_none_or(char::is_whitespace) || c == '。';
        // "Fourth day." alone says nothing, and "1." is no sentence
        if sentence && n >= 40 {
            end = i + c.len_utf8();
        }
        if n >= limit && end > 0 {
            break;
        }
        if n >= limit * 2 {
            // no end in sight: cut at a word
            let cut = text[..i].rfind(' ').unwrap_or(i);
            return format!("{}…", text[..cut].trim_end_matches([',', ';', ' ']));
        }
    }
    if end == 0 { text } else { text[..end].to_string() }
}

/// Settlers II: one file per topic and language, texts by number.
pub struct S2Texts {
    /// By the language as the files name it, and the file.
    files: HashMap<(String, String), Vec<Option<String>>>,
    order: Vec<Language>,
    /// The language of an edition that has none of ours, once it was asked for.
    own: Option<Option<String>>,
}

impl S2Texts {
    pub fn new(language: Language) -> Self {
        S2Texts { files: HashMap::new(), order: order(language), own: None }
    }

    /// Text `entry` of `file` (`ONGAME`, `MISS_001`).
    pub fn get(&mut self, at: &mut Files, file: &str, entry: usize) -> Option<String> {
        let found = self.order.clone().into_iter().find_map(|language| self.only_in(at, language, file, entry));
        found.or_else(|| self.in_own(at, file, entry))
    }

    /// In the language of an edition that has none of ours.
    fn in_own(&mut self, at: &mut Files, file: &str, entry: usize) -> Option<String> {
        let folder = self.own.get_or_insert_with(|| s2::own_language(at.root())).clone()?;
        written(self.in_folder(at, &folder, file).get(entry))
    }

    fn only_in(&mut self, at: &mut Files, language: Language, file: &str, entry: usize) -> Option<String> {
        written(self.in_language(at, language, file).get(entry))
    }

    fn in_language(&mut self, at: &mut Files, language: Language, file: &str) -> &[Option<String>] {
        match language.s2_folder() {
            Some(folder) => self.in_folder(at, folder, file),
            None => &[],
        }
    }

    fn in_folder(&mut self, at: &mut Files, folder: &str, file: &str) -> &[Option<String>] {
        self.files.entry((folder.to_string(), file.to_string())).or_insert_with(|| {
            // The History Edition has a folder per language and calls every
            // file ".ENG"; the older editions name the language in the ending.
            let names = [format!("LOCA/{folder}/{file}.ENG"), format!("DATA/TXT/{file}.{folder}")];
            let path = names.iter().find_map(|n| at.find(n));
            let Some(path) = path else { return Vec::new() };
            s2::open(&path).unwrap_or_else(|e| {
                log::warn!("{}: {e}", path.display());
                Vec::new()
            })
        })
    }

    /// Names of maps in the player's language, by the folded title in the map
    /// file, which is German or English.
    pub fn map_names(&mut self, at: &mut Files) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for n in 360..380 {
            let Some(name) = self.get(at, "ONGAME", n).map(|t| unquote(&t).to_string()) else { continue };
            for language in [Language::German, Language::English] {
                if let Some(Some(title)) = self.in_language(at, language, "ONGAME").get(n) {
                    out.insert(crate::fold(unquote(&tidy(title))), name.clone());
                }
            }
        }
        out
    }
}

/// Coordinates of a window can stand in front of a text; menus do not have
/// them. A text of blanks is a gap.
fn written(text: Option<&Option<String>>) -> Option<String> {
    text?.as_deref().map(tidy).filter(|t| !t.is_empty())
}

/// The texts a mission of Settlers II shows during a match: the diary of the
/// Romans (`MISS_001` to `MISS_010`) and what is said in every match
/// (`ONGAME`). The rules name them by file and number, see
/// `wusel_s2::campaign::TextId`.
///
/// ```no_run
/// use wusel_catalog::{Language, MissionTexts};
/// use wusel_match::{GameId, files};
///
/// let mut texts = MissionTexts::new(files::folders(GameId::S2), Language::German);
/// let briefing = texts.get("MISS_001", 0);
/// ```
pub struct MissionTexts {
    editions: Vec<(Files, S2Texts)>,
    order: Vec<Language>,
}

impl MissionTexts {
    /// `folders`: all copies of the game, the one in use first. Some have no
    /// texts, others not in every language.
    pub fn new(folders: Vec<PathBuf>, language: Language) -> Self {
        let editions = folders.iter().map(|f| (Files::new(f), S2Texts::new(language))).collect();
        MissionTexts { editions, order: order(language) }
    }

    /// In the player's language if any edition has it, else in English or German,
    /// else in the one language that an edition has.
    pub fn get(&mut self, file: &str, number: u16) -> Option<String> {
        let editions = &mut self.editions;
        let found = self.order.iter().find_map(|&language| {
            editions.iter_mut().find_map(|(files, texts)| texts.only_in(files, language, file, number.into()))
        });
        found.or_else(|| editions.iter_mut().find_map(|(files, texts)| texts.in_own(files, file, number.into())))
    }
}

fn unquote(text: &str) -> &str {
    text.trim_matches(['"', ' '])
}

/// Settlers III: three of its graphics files hold the texts of all languages.
pub struct S3Texts {
    briefings: Option<DatFile>,
    /// What a match shows.
    names: Option<DatFile>,
    menu: Option<DatFile>,
    order: Vec<Language>,
}

/// What a briefing says, see [`S3Texts::briefing`].
pub struct Briefing {
    pub title: String,
    pub task: String,
    pub story: String,
}

impl S3Texts {
    pub fn open(at: &mut Files, language: Language) -> Self {
        let mut file = |number: u8| {
            let folder = at.find("GFX")?;
            let entries = std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path());
            let start = format!("siedler3_{number:02}");
            let named = |p: &PathBuf| {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                name.starts_with(&start) && name.ends_with(".dat")
            };
            let path = entries.filter(named).min()?;
            DatFile::open(&path).inspect_err(|e| log::warn!("{}: {e}", path.display())).ok()
        };
        S3Texts { briefings: file(7), names: file(8), menu: file(9), order: order(language) }
    }

    fn get(&self, file: &Option<DatFile>, entry: usize) -> Option<String> {
        let file = file.as_ref()?;
        self.order.iter().filter_map(|l| l.s3()).find_map(|l| {
            let encoding = match l.code_page() {
                1250 => encoding_rs::WINDOWS_1250,
                949 => encoding_rs::EUC_KR,
                932 => encoding_rs::SHIFT_JIS,
                _ => encoding_rs::WINDOWS_1252,
            };
            let text = tidy(&encoding.decode(file.text(l, entry).ok()?).0);
            (!text.is_empty()).then_some(text)
        })
    }

    pub fn menu(&self, entry: usize) -> Option<String> {
        self.get(&self.menu, entry)
    }

    /// Names of buildings and spells.
    pub fn names(&self, entry: usize) -> Option<String> {
        self.get(&self.names, entry)
    }

    pub fn tips(&self, entry: usize) -> Option<String> {
        self.get(&self.briefings, entry)
    }

    /// A briefing: a line with the mission's name (some languages write
    /// "mission name:" in front), how it is won, how it is lost, and then
    /// the story, all with empty lines between them.
    pub fn briefing(&self, entry: usize) -> Option<Briefing> {
        split_briefing(&self.get(&self.briefings, entry)?)
    }
}

fn split_briefing(text: &str) -> Option<Briefing> {
    let mut parts = text.split("\n\n");
    let first = parts.next()?;
    let title = first.split_once([':', '：']).map_or(first, |(_, t)| t).trim();
    let task: Vec<&str> = parts.by_ref().take(2).collect();
    Some(Briefing {
        title: title.to_string(),
        task: task.join("\n\n"),
        story: parts.collect::<Vec<_>>().join("\n\n"),
    })
}

/// Settlers IV: texts by number, their names from the program.
#[derive(Clone)]
pub struct S4Texts {
    texts: Arc<HashMap<String, String>>,
}

/// The texts read last: finding the names in the program takes 40 ms, too long
/// for every map a player looks at.
static LAST: Mutex<Option<(PathBuf, Language, S4Texts)>> = Mutex::new(None);

impl S4Texts {
    pub fn open(at: &mut Files, language: Language) -> Self {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((root, l, texts)) = &*last
            && (root.as_path(), *l) == (at.root(), language)
        {
            return texts.clone();
        }
        // not remembered if there are none: the player may add the files
        let Some(texts) = Self::read(at.root(), language) else { return S4Texts { texts: Arc::default() } };
        let texts = S4Texts { texts: Arc::new(texts) };
        *last = Some((at.root().to_path_buf(), language, texts.clone()));
        texts
    }

    fn read(root: &Path, language: Language) -> Option<HashMap<String, String>> {
        let (texts, names) = wusel_match::lends::texts(root, wusel_formats::text::Language(language.number()));
        let texts = texts.filter(|_| !names.is_empty())?;
        let named = names.into_iter().enumerate();
        Some(named.map(|(i, name)| (name, texts.get(i).to_string())).collect())
    }

    /// `None` also for the placeholders of texts nobody wrote.
    pub fn get(&self, name: &str) -> Option<String> {
        let text = tidy(self.texts.get(name)?);
        let written = !text.is_empty() && !text.starts_with("???") && text != format!("<{name}>");
        written.then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_texts() {
        assert_eq!(tidy(" a \r\n\r\n\n\nb\nc\n\n"), "a\n\nb\nc");
        assert_eq!(tidy("\n \n"), "");
    }

    /// An edition in a language that we do not ask for.
    #[test]
    fn texts_of_another_edition() {
        let dir = std::env::temp_dir().join(format!("wusel-own-texts-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [("pol/DATA/TXT/ONGAME.POL", "Tak"), ("pol/DATA/TXT/MISS_001.POL", "Dzien"), ("ger/DATA/TXT/ONGAME.GER", "Ja")] {
            let p = dir.join(file);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let mut files = Files::new(&dir.join("pol"));
        let mut texts = S2Texts::new(Language::English);
        assert_eq!(texts.get(&mut files, "ONGAME", 0).as_deref(), Some("Tak"));
        assert_eq!(texts.get(&mut files, "ONGAME", 1), None);
        let mut both = MissionTexts::new(vec![dir.join("pol"), dir.join("ger")], Language::English);
        assert_eq!(both.get("ONGAME", 0).as_deref(), Some("Ja"), "a language we know first");
        assert_eq!(both.get("MISS_001", 0).as_deref(), Some("Dzien"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn beginning_of_a_story() {
        let day = "Diary:\n\nFourth day after the shipwreck. Yesterday all survivors met. We have wood. And stones.";
        assert_eq!(opening(day, 60), "Fourth day after the shipwreck. Yesterday all survivors met.");
        assert_eq!(opening("Short", 60), "Short");
        assert_eq!(opening("", 60), "");
        let long = "word ".repeat(100);
        assert_eq!(opening(&long, 20), format!("{}…", "word ".repeat(8).trim_end()));
    }

    #[test]
    fn briefings_with_and_without_heading() {
        for title in ["MISSION NAME:  THE GATE", "     THE GATE"] {
            let text = tidy(&format!("{title}\n\n\nTO WIN: \nTake it!\n\nTO LOSE:\nLose.\n\n SITUATION:\n Bad.\n\nSTORY:\nOnce."));
            let b = split_briefing(&text).unwrap();
            assert_eq!(b.title, "THE GATE");
            assert_eq!(b.task, "TO WIN:\nTake it!\n\nTO LOSE:\nLose.");
            assert_eq!(b.story, "SITUATION:\nBad.\n\nSTORY:\nOnce.");
        }
    }
}
