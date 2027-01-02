// SPDX-License-Identifier: GPL-3.0-or-later

//! The diary of a campaign's mission: the pages that open when something
//! happens, and what the note button in the post office shows. The state knows
//! which pages there are, so all of this can be read again from a savegame; the
//! words come from the game's text files.

use std::collections::HashMap;
use std::path::PathBuf;
use wusel_formats_s2::{resolve, text};
use wusel_s2::State;
use wusel_s2::campaign::{self, Campaign, Page, PageKind, Picture, TextId};
use wusel_s2::data::{BuildingType, FRAME_MS};
use wusel_ui_s2::game::Mission;
use wusel_ui_s2::words::Language;

use crate::words::Word;

/// Finds a text of the game. `None`: no edition here has it.
pub type Texts = Box<dyn FnMut(TextId) -> Option<String> + Send>;

/// Portraits in the interface's archive: the soldier who tells what happens,
/// and the old man who keeps the diary.
const SOLDIER: u16 = 234;
const MENTOR: u16 = 247;

pub struct Book {
    texts: Texts,
    language: Language,
    pages: Vec<Entry>,
    /// What to do at the moment.
    task: Option<String>,
    /// All of it in one text.
    diary: Option<Mission>,
    /// The chapter of the campaign, once it is won.
    won: Option<u8>,
}

struct Entry {
    frame: u32,
    id: Option<TextId>,
    allows: &'static [BuildingType],
    shown: Mission,
}

impl Entry {
    fn is(&self, page: &Page) -> bool {
        self.frame == page.frame && self.id == page.text && self.allows == page.allows
    }
}

impl Book {
    pub fn new(texts: Texts, language: Language) -> Self {
        Self { texts, language, pages: Vec::new(), task: None, diary: None, won: None }
    }

    /// Everything anew, for another state or other texts.
    pub fn read(&mut self, state: &State) {
        self.pages.clear();
        self.task = None;
        self.diary = None;
        self.won = None;
        for page in state.diary() {
            self.add(&page);
        }
    }

    pub fn replace_texts(&mut self, texts: Texts) {
        self.texts = texts;
    }

    /// This state goes on with the story that is written here.
    pub fn is_of(&self, state: &State) -> bool {
        let all = state.diary();
        self.pages.iter().all(|e| all.iter().any(|p| e.is(p)))
    }

    /// Where a page stands, if it is written down.
    pub fn number(&self, page: &Page) -> Option<usize> {
        self.pages.iter().position(|e| e.is(page))
    }

    /// Writes a page down and answers with its number. A page that is there
    /// already is not written twice.
    pub fn add(&mut self, page: &Page) -> usize {
        if let Some(n) = self.number(page) {
            return n;
        }
        let mut say = |id: Option<TextId>| id.and_then(&mut self.texts).filter(|t| !t.trim().is_empty());
        let hint = say(page.hint);
        let own = (page.kind == PageKind::Lost).then(|| Word::MissionLost.get(self.language).to_string());
        let portrait = match page.picture {
            Picture::Soldier => Some(SOLDIER),
            // The windows cannot show pictures from other files yet.
            Picture::Continent(_) => None,
        };
        let text = say(page.text).or(own).unwrap_or_default();
        self.task = match page.kind {
            PageKind::Won | PageKind::Lost => hint.clone(),
            _ => hint.clone().or(self.task.take()),
        };
        let gate = page.kind == PageKind::Won && page.mission.campaign == Campaign::Roman;
        if gate {
            self.won = Some(page.mission.number);
        }
        let shown = Mission { text, hint, portrait, diary: false, gate };
        self.pages.push(Entry { frame: page.frame, id: page.text, allows: page.allows, shown });
        self.bind();
        self.pages.len() - 1
    }

    /// What has happened, the latest first.
    fn bind(&mut self) {
        let mut text = String::new();
        for entry in self.pages.iter().rev() {
            let seconds = entry.frame / (1000 / FRAME_MS);
            let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
            let gap = if text.is_empty() { "" } else { "\n\n" };
            text += &format!("{gap}- {h}:{m:02}:{s:02} -\n{}", entry.shown.whole());
        }
        self.diary = Some(Mission { text, hint: self.task.clone(), portrait: Some(MENTOR), diary: true, gate: false });
    }

    pub fn page(&self, n: usize) -> Option<&Mission> {
        self.pages.get(n).map(|e| &e.shown)
    }

    /// The picture behind the gate of a chapter that is won, and the entry of the game's texts
    /// that belongs below it.
    pub fn behind_the_gate(&self) -> Option<(&'static str, Option<usize>, u8)> {
        let chapter = self.won?;
        // After the last one the ship is under way to Rome.
        let last = campaign::find("s2:roman", &(chapter + 1).to_string()).is_none();
        Some(if last { ("GFX/PICS/SETUP895.LBM", None, chapter) } else { ("GFX/PICS/SETUP896.LBM", Some(422), chapter) })
    }

    /// Nothing without a mission, and before its first page.
    pub fn diary(&self) -> Option<&Mission> {
        self.diary.as_ref()
    }
}

/// The texts in one folder of the game; in another language if it does not have
/// this one.
pub fn texts_in(root: PathBuf, language: Language) -> Texts {
    let mut files: HashMap<String, Vec<Option<String>>> = HashMap::new();
    // An edition that has none of our languages shows its own.
    let own = text::own_language(&root);
    let read = move |name: &str| {
        let order = [language, Language::English, Language::German, Language::French].map(|l| l.folder());
        let mut places = order.into_iter().chain(own.as_deref()).flat_map(|code| {
            // The editions keep them in different folders.
            [format!("LOCA/{code}/{name}.ENG"), format!("DATA/TXT/{name}.{code}")]
        });
        places.find_map(|place| text::open(&resolve(&root, &place)).ok()).unwrap_or_default()
    };
    Box::new(move |id| {
        let name = id.file();
        let all = files.entry(name).or_insert_with_key(|name| read(name));
        // The game's sign for a new line.
        all.get(id.number as usize)?.as_ref().map(|t| t.replace('@', "\n"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::campaign::{MissionId, TextFile};

    fn page(kind: PageKind, frame: u32, text: Option<u16>, hint: Option<u16>) -> Page {
        let id = |number| TextId { file: TextFile::Chapter(1), number };
        Page {
            mission: MissionId { campaign: Campaign::Roman, number: 1 },
            kind,
            frame,
            text: text.map(id),
            hint: hint.map(id),
            picture: Picture::Soldier,
            at: None,
            allows: &[],
        }
    }

    #[test]
    fn pages_and_diary() {
        let words = |id: TextId| Some(if id.number == 9 { " ".into() } else { format!("text {}", id.number) });
        let mut book = Book::new(Box::new(words), Language::English);
        assert_eq!(book.diary(), None);
        let first = page(PageKind::Briefing, 0, Some(1), Some(2));
        assert_eq!((book.add(&first), book.add(&first)), (0, 0), "written once");
        assert_eq!(book.page(0).unwrap().whole(), "text 1\n\ntext 2");
        // An empty hint leaves the old task.
        assert_eq!(book.add(&page(PageKind::Event, 20 * 65, Some(3), Some(9))), 1);
        assert_eq!(book.page(1).unwrap().whole(), "text 3");
        assert_eq!(book.diary().unwrap().whole(), "text 2\n\n- 0:01:05 -\ntext 3\n\n- 0:00:00 -\ntext 1\n\ntext 2");
        // Lost: the game has no words for it, and there is nothing left to do.
        let lost = book.add(&page(PageKind::Lost, 20 * 70, None, None));
        assert_eq!(book.page(lost).unwrap().whole(), Word::MissionLost.get(Language::English));
        assert!(book.diary().unwrap().text.starts_with("- 0:01:10 -"));
        assert_eq!(book.behind_the_gate(), None);
        // Won: the page has the button to the gate.
        let won = book.add(&page(PageKind::Won, 20 * 80, Some(5), Some(6)));
        assert!(book.page(won).unwrap().gate && !book.diary().unwrap().gate);
        assert_eq!(book.behind_the_gate(), Some(("GFX/PICS/SETUP896.LBM", Some(422), 1)));
    }
}
