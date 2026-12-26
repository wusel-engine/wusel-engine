// SPDX-License-Identifier: GPL-3.0-or-later

//! How each game works, chapter by chapter ([`crate::book`]), with the numbers of the rules that
//! count now and ways to the chains of goods and to other chapters.

use super::{List, chains::plain};
use crate::{
    book::{self, CHAPTERS, Chapter, Part, Words},
    chain::{Bit, Line, Mini, TALE, Tale, tale},
    menu::{Menu, Over},
    out::Out,
    world::*,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_match::{GameId, setup::Tribe};
use wusel_stats::{Changes, Stat, Unit};
use wusel_ui::{
    node::id,
    page::*,
    screen::Room,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Shown {
    /// Its rows are `book:s4.mines`.
    pub list: List,
}

/// A chapter in the list, and the way to it in the text of another one.
pub(super) const ROW: &str = "book:";

impl Menu {
    /// The games there are chapters about: in a match those that are played.
    fn book_games(&self) -> Vec<GameId> {
        let told = |g: &GameId| CHAPTERS.iter().any(|c| c.tag() == tag(*g));
        let played = |g: &GameId| match &self.world.lookup {
            Some(l) => l.game == tag(*g) || l.numbers.iter().any(|n| n.0.tag == tag(*g)),
            None => true,
        };
        self.own_first(self.world.have()).into_iter().filter(told).filter(played).collect()
    }

    pub(super) fn has_book(&self) -> bool {
        !self.book_games().is_empty()
    }

    /// The one that is shown: what somebody chose, what they play, or the newest.
    pub(super) fn book_game(&self) -> Option<GameId> {
        let all = self.book_games();
        let of = |t: &str| all.iter().copied().find(|g| tag(*g) == t);
        let played = self.world.lookup.as_deref().map(|l| &*l.game);
        let newest = || [GameId::S4, GameId::S3, GameId::S2, GameId::S1, GameId::Wl].into_iter().find(|g| all.contains(g));
        of(&self.at.book.list.game).or_else(|| of(played?)).or_else(|| self.world.only.filter(|g| all.contains(g))).or_else(newest)
    }

    /// Whose buildings the chapters show: the player's own, else the first of the game.
    fn book_tribe(&self, game: GameId) -> Tribe {
        let own = self.world.chains.tribes.iter().copied().find(|t| t.game == game);
        own.unwrap_or(Tribe { game, number: game.all_tribes().next().unwrap_or(0) })
    }

    fn chapters(&self, game: &str) -> impl Iterator<Item = (&'static Chapter, &'static Words)> {
        // (the texts of the page and the book are to be in the same language)
        let words = book::words(&self.t("book-language"));
        let game = game.to_owned();
        CHAPTERS.iter().filter(move |c| c.tag() == game).filter_map(move |c| Some((c, words.iter().find(|w| w.id == c.id)?)))
    }

    /// A number of the rules that count now: of the match, else of the preset. Where the tribes
    /// differ the player's own counts, or it says from where to where.
    fn number_now(&self, game: &str, name: &str) -> Option<String> {
        let of_match = self.world.lookup.as_deref().and_then(|l| l.numbers.iter().find(|n| n.0.tag == game));
        let none = Changes::default();
        let of_preset = || {
            let changes = self.world.presets.get(self.world.preset).and_then(|p| p.numbers.get(game));
            Some((self.world.numbers.iter().find(|n| n.tag == game)?, changes.unwrap_or(&none)))
        };
        let (n, changes) = of_match.map(|(n, c)| (n, c)).or_else(of_preset)?;
        // (in a sentence a long time needs no fractions of a second)
        let text = |s: &Stat| {
            let v = changes.value(s);
            self.number_text(s, if s.unit == Unit::Milliseconds && v >= 10_000 { (v + 500) / 1000 * 1000 } else { v })
        };
        let all: Vec<&Stat> = n.stats.iter().filter(|s| s.name == name && s.tribe.is_none_or(|t| n.tribes.contains(&t))).collect();
        let own = self.world.chains.tribes.iter().find(|t| tag(t.game) == game).map(|t| t.number);
        if let Some(s) = all.iter().find(|s| s.tribe.is_some() && s.tribe == own) {
            return Some(text(s));
        }
        let least = all.iter().min_by_key(|s| changes.value(s))?;
        let most = all.iter().max_by_key(|s| changes.value(s))?;
        let [from, to] = [least, most].map(|s| text(s));
        Some(if from == to { from } else { format!("{from}–{to}") })
    }

    pub(super) fn book_row(&self, c: &Chapter, w: &Words) -> Item {
        let of = c.tag().to_owned();
        let tribe = GameId::ALL.into_iter().find(|g| tag(*g) == of).map(|g| self.book_tribe(g).number);
        Item { pic: self.pic(Picture::Subject(of, tribe, c.pic.0, c.pic.1.into())), ..Item::new(self.id(&format!("{ROW}{}", c.id)), w.title) }
    }

    /// A chapter, ready to read; what names a number nobody knows is left out.
    fn book_tale(&self, c: &Chapter, w: &Words) -> Tale {
        let fill = |t: &str| book::filled(t, |name| self.number_now(c.tag(), name)).map(Rc::<str>::from);
        // (sentences have no room beside a name)
        let long = w.parts.iter().any(|p| matches!(p, Part::Pair(_, v) if v.chars().count() > 40));
        let part = |p: &Part| {
            Some(match *p {
                Part::Text(t) => Bit::Text(fill(t)?),
                Part::Head(t) => Bit::Head(t.into()),
                Part::Point(t) => Bit::Point(fill(t)?),
                Part::Pair(name, value) if long => Bit::About(name.into(), fill(value)?),
                Part::Pair(name, value) => Bit::Pair(name.into(), fill(value)?),
            })
        };
        let mut bits: Vec<Bit> = w.parts.iter().filter_map(part).collect();
        let game = GameId::ALL.into_iter().find(|g| tag(*g) == c.tag());
        let houses = game.map(|g| self.lines_of_houses(self.book_tribe(g), c.houses)).unwrap_or_default();
        if !houses.is_empty() {
            bits.extend([Bit::Head(self.t("chain-houses").into()), Bit::Lines(houses)]);
        }
        let see = |id: &&str| {
            let (c, w) = self.chapters(c.tag()).find(|c| c.0.id == *id)?;
            let i = self.book_row(c, w);
            let what = Mini { pic: i.pic, sign: None, name: i.name, count: 1, tall: false };
            Some(Line { id: self.id(&format!("go:{ROW}{}", c.id)), what, ..Line::default() })
        };
        let see: Vec<Line> = c.see.iter().filter_map(see).collect();
        if !see.is_empty() {
            bits.extend([Bit::Head(self.t("book-see").into()), Bit::Ways(see)]);
        }
        Tale { pic: self.book_row(c, w).pic, name: w.title.into(), bits, ..Tale::default() }
    }

    /// All of the chapter `s4.mines`.
    pub(super) fn chapter_tale(&self, id: &str) -> Option<Tale> {
        let c = book::find(id)?;
        let (c, w) = self.chapters(c.tag()).find(|x| x.0.id == c.id)?;
        Some(self.book_tale(c, w))
    }

    /// The chapters of a game these words are about; no words: all of them.
    pub(super) fn chapter_hits(&self, game: &str, text: &str) -> Vec<(&'static Chapter, &'static Words)> {
        let fits = |w: &Words| {
            let mut all = vec![w.title];
            for p in &w.parts {
                match *p {
                    Part::Text(t) | Part::Head(t) | Part::Point(t) => all.push(t),
                    Part::Pair(a, b) => all.extend([a, b]),
                }
            }
            Menu::fits(text, &all)
        };
        // what is called that comes before what tells of it
        let (called, told): (Vec<_>, Vec<_>) = self.chapters(game).filter(|(_, w)| text.is_empty() || fits(w)).partition(|(_, w)| text.is_empty() || Menu::fits(text, &[w.title]));
        called.into_iter().chain(told).collect()
    }

    /// Go to the page, to the chapter of this name if there is one.
    pub fn open_book(&mut self, ui: &mut Ui, chapter: Option<&str>) {
        let list = match chapter.and_then(book::find) {
            Some(c) => List { game: c.tag().into(), chosen: format!("{ROW}{}", c.id), ..List::default() },
            None => List { game: self.at.book.list.game.clone(), ..List::default() },
        };
        self.at.book = Shown { list };
        self.open(ui, "book");
    }

    /// Before the page is made: the names and pictures of the buildings in it come from their chains.
    pub(crate) fn ask_houses(&mut self) {
        if let Some(game) = self.book_game() {
            let tribe = self.book_tribe(game);
            self.out(Out::Economy(tribe));
        }
    }

    pub(crate) fn book_page(&self) -> Page {
        let shown = &self.at.book;
        let mut p = Page::new("book", "book", &self.t("book"));
        let Some(game) = self.book_game() else { return p.with("story", self.empty("chains-none", "chains-none-text")) };
        let rows = || self.chapter_hits(tag(game), shown.list.text.trim()).into_iter().map(|(c, w)| self.book_row(c, w)).collect();
        let items = self.kept("book-list", &shown.list, rows);
        let row = self.seen_row(&items, &shown.list);
        match row.and_then(|r| self.chapter_tale(r.strip_prefix(ROW)?)) {
            None => p = p.with("story", self.empty("no-hits", "no-hits-text")),
            Some(told) => {
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p = p.with("list", Body::Items(items)).with("story", Body::Own(Rc::new(move |room: &Room| tale(&told, room)))).first(first);
            }
        }
        let games = self.book_games();
        if games.len() > 1 {
            let names = games.iter().map(|g| badge(tag(*g)).to_string()).collect();
            let at = games.iter().position(|g| *g == game).unwrap_or(0);
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        p.with("search", self.search("search", &shown.list.text, "search")).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// Where a line in the text of a chapter leads to: another chapter, or a building's chains.
    pub(super) fn follow_book(&mut self, ui: &mut Ui, e: &Event, to: &str) {
        if let Some(chapter) = to.strip_prefix(ROW) {
            if self.page() != "book" {
                return self.open_book(ui, Some(chapter));
            }
            self.at.book.list = List { game: self.at.book.list.game.clone(), chosen: to.into(), ..List::default() };
            self.refresh(ui);
            if e.page == id("book") {
                ui.focus(e.seat, id(to), 0);
            }
        } else if let (Some(house), Some(game)) = (plain(to).strip_prefix("house:"), self.book_game()) {
            let tribe = self.book_tribe(game);
            self.open_chains(ui, Some(tribe), Some(house));
        }
    }

    pub(crate) fn on_book(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let game = self.book_games().get(*n).map_or("", |g| tag(*g)).into();
                let text = std::mem::take(&mut self.at.book.list.text);
                self.at.book.list = List { game, text, ..List::default() };
                self.ask_houses();
            }
            (What::Text(t), "search") => {
                let l = &mut self.at.book.list;
                (l.text, l.chosen, l.seen) = (t.clone(), String::new(), String::new());
            }
            (What::Press, _) if name.starts_with("go:") => self.follow_book(ui, e, &name[3..]),
            (What::Press, _) if name.starts_with(ROW) => {
                let l = &mut self.at.book.list;
                (l.chosen, l.seen) = (name.into(), String::new());
                if ui.rect(TALE).is_none() {
                    self.over(ui, None, Place::Center, Over::Behind("story".into()));
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }
}
