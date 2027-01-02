// SPDX-License-Identifier: GPL-3.0-or-later

//! What is chosen on each page, and the pieces several pages use.

mod account;
mod book;
mod campaigns;
pub(crate) mod chance;
pub(crate) mod chains;
mod commands;
mod compare;
mod computers;
mod copies;
mod duel;
mod bought;
mod edition;
mod editor;
mod everybody;
mod files;
mod first_day;
mod places;
pub(crate) mod games;
pub(crate) mod which_ground;
pub(crate) mod free;
mod generator;
mod graphics;
mod go_online;
mod handicap;
mod help;
pub(crate) mod key;
pub(crate) mod library;
mod map_sources;
pub(crate) mod maps;
mod minds;
mod modes;
mod my_reports;
pub(crate) mod my_starts;
mod newest;
pub(crate) mod numbers;
pub(crate) mod offer;
mod online;
mod options;
mod people;
mod plans;
mod players;
pub use players::Solid;
mod presets;
mod profile;
mod release;
pub(crate) mod rest;
mod saves;
pub(crate) mod saving;
mod setup;
mod shipped;
mod sheets;
pub(crate) mod seen;
pub(crate) mod shelf;
mod sources;
mod vote;
mod start;
mod repeat;
pub(crate) mod report;
mod rules;
mod starts;
mod balance;
pub mod statistics;

use crate::{
    menu::Menu,
    world::{Net, badge, tag},
};
use std::rc::Rc;
use wusel_catalog::fold;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::{Body, Item, Items, Pick, Rank},
};

#[derive(Default)]
pub struct Pages {
    /// The question about leaving a room has been answered.
    pub leaving: bool,
    /// Machines whose people are not shown one by one.
    pub folded: std::collections::BTreeSet<u32>,
    /// This is the first time that the program runs.
    pub newcomer: bool,
    /// Nobody was asked for the game, because there is only one: its front page tells what the program
    /// does by itself.
    pub by_itself: bool,
    /// The menu of this game opens as soon as the pictures of its grounds are there.
    pub awaits: Option<GameId>,
    /// What was chosen while a game is set up.
    pub settling: which_ground::Settling,
    /// What somebody has said they have bought, and not sent yet.
    pub bought: bought::Bought,
    /// The first menu opens as soon as its look is there.
    pub dressing: Option<games::Dressing>,
    /// The start page of an original game shows what one can play alone.
    pub single: bool,
    pub campaigns: List,
    /// Only the campaigns of this add-on are shown; `""`: only those of the game itself.
    pub pack: Option<String>,
    /// Of the campaigns of a game with add-ons only those of one are shown at a time: its name.
    /// `None`: that of the campaign played last.
    pub shelf: Option<String>,
    /// Only the lessons are shown, of all games that have some.
    pub lessons: bool,
    pub campaign: campaigns::Open,
    /// How strong the computer players of the campaigns are, once somebody has chosen it over all of them (Settlers IV).
    pub level: Option<wusel_catalog::campaigns::Difficulty>,
    /// The tips of the mission that is open are shown.
    pub tips: bool,
    /// Nobody begins to read a briefing aloud by themselves.
    pub quiet: bool,
    pub free: free::Free,
    pub starts: starts::Starts,
    pub maps: maps::Maps,
    pub library: library::Library,
    pub map_sources: map_sources::MapSources,
    pub sources: sources::Sources,
    pub setup: setup::At,
    pub copies: copies::At,
    pub edition: edition::At,
    pub generator: generator::Workshop,
    pub keyed: key::Keyed,
    pub online: online::Online,
    pub saves: List,
    /// The map whose savegames are open in it.
    pub save_folder: Option<String>,
    /// Which kind of them is shown (Settlers IV), once somebody has chosen one.
    pub save_kind: Option<usize>,
    pub saving: saving::At,
    pub replays: List,
    pub options: options::Options,
    pub preset: shelf::Chooser,
    pub presets: presets::Shelf,
    pub plans: plans::Plans,
    /// Id of the one that is shown; gone: the first.
    pub my_start: String,
    pub numbers: numbers::Shown,
    pub chains: chains::Shown,
    pub balance: balance::Guide,
    pub help: help::Shown,
    pub book: book::Shown,
    pub controls: options::Controls,
    /// What goes when everything is to be as on the first day.
    pub first_day: std::collections::BTreeSet<String>,
    pub duel: duel::Armies,
    /// The game that is shown, `folder:s2`; empty: all of them.
    pub files: String,
    pub minds: List,
    pub modes: List,
    pub players: List,
    pub report: report::Writing,
    pub editor: editor::Editor,
    pub honours: List,
    pub credits: List,
    pub news: List,
    pub my_reports: List,
    /// The version that nobody has to be told about any more.
    pub put_off: Option<String>,
    pub statistics: statistics::Shown,
}

/// A list with a search: what is chosen, and what somebody looks at.
#[derive(Clone, Default)]
pub struct List {
    /// `s2`; empty: all games.
    pub game: String,
    pub text: String,
    /// Name of a row, such as `save:12`. Empty or gone: `at_first`.
    pub chosen: String,
    /// What is chosen until somebody chooses. Empty or gone: the first.
    pub at_first: String,
    /// The row somebody is at now; empty: they are somewhere else.
    pub seen: String,
}

const ROWS: [&str; 29] = [
    "campaign:", "mission:", "map:", "item:", "room:", "friend:", "request:", "save:", "replay:", "preset:", "credit:",
    "honour:", "recent:", "subject:", "folder:", "mind:", "mode:", "news:", "source:", "copy:", "part:", "found:", "house:", "thing:", "look:", "plan:", "player:", "book:", "mine:",
];

pub const TAGS: [&str; 5] = ["s1", "s2", "s3", "s4", "wl"];

impl Pages {
    pub fn is_row(&self, name: &str) -> bool {
        ROWS.iter().any(|r| name.starts_with(r))
    }

    pub fn list(&mut self, kind: &str) -> Option<&mut List> {
        Some(match kind {
            "campaigns" => &mut self.campaigns,
            "campaign" => &mut self.campaign.list,
            "maps" => &mut self.maps.list,
            "library" => &mut self.library.list,
            "map-sources" => &mut self.map_sources.list,
            "sources" => &mut self.sources.list,
            "online" if self.online.tab == 1 => &mut self.online.friends,
            "online" => &mut self.online.rooms,
            "profile" => &mut self.online.friends,
            "saves" => &mut self.saves,
            "saving" => &mut self.saving.list,
            "replays" => &mut self.replays,
            "preset" => &mut self.preset.list,
            "presets" => &mut self.presets.list,
            "minds" => &mut self.minds,
            "modes" => &mut self.modes,
            "plans" => &mut self.plans.list,
            "players" => &mut self.players,
            "numbers" | "compare" => &mut self.numbers.list,
            "chains" => &mut self.chains.list,
            "help" => &mut self.help.list,
            "book" => &mut self.book.list,
            "editor" => &mut self.editor.recent,
            "honours" => &mut self.honours,
            "credits" => &mut self.credits,
            "news" => &mut self.news,
            "my-reports" => &mut self.my_reports,
            _ => return None,
        })
    }
}

impl Menu {
    /// Somebody went to `name` on this page. True if the story changes.
    pub(crate) fn look(&mut self, kind: &str, name: &str) -> bool {
        let row = if self.at.is_row(name) { name } else { "" };
        let Some(l) = self.at.list(kind) else { return false };
        if l.seen == row {
            return false;
        }
        l.seen = row.into();
        true
    }

    /// With a controller what somebody is at is what they mean. Whoever points is only on their way:
    /// nothing changes before they choose something. `rows`: how the names of the rows begin.
    pub(crate) fn look_by_steps(&mut self, kind: &str, points: bool, rows: &[&str], name: &str) -> bool {
        if points {
            return false;
        }
        let Some(l) = self.at.list(kind) else { return false };
        if !rows.iter().any(|r| name.starts_with(r)) && !l.seen.is_empty() {
            l.chosen = std::mem::take(&mut l.seen);
            return false;
        }
        self.look(kind, name)
    }

    /// Choose a row by going there. True if another one was chosen before.
    pub(crate) fn pick_row(&mut self, kind: &str, name: &str) -> bool {
        if !self.at.is_row(name) {
            return false;
        }
        if let ("saving", Some(map)) = (kind, name.strip_prefix("folder:")) {
            return self.show_map(map);
        }
        let Some(l) = self.at.list(kind) else { return false };
        let new = l.chosen != name;
        l.chosen = name.into();
        new
    }

    /// Choose a row. True if it was chosen already: do what the page is for.
    pub(crate) fn choose_row(&mut self, kind: &str, items: &Items, name: &str) -> bool {
        let Some(l) = self.at.list(kind).cloned() else { return false };
        let again = self.chosen_row(items, &l).is_some_and(|c| *c == *name);
        if let Some(l) = self.at.list(kind) {
            l.chosen = name.into();
        }
        again
    }

    fn position(&self, items: &Items, name: &str) -> Option<usize> {
        let id = wusel_ui::node::id(name);
        items.items.iter().position(|i| i.id == id)
    }

    /// Number of what is chosen.
    pub(crate) fn chosen_at(&self, items: &Items, l: &List) -> Option<usize> {
        self.position(items, &l.chosen).or_else(|| self.position(items, &l.at_first)).or((!items.items.is_empty()).then_some(0))
    }

    /// Name of what is chosen.
    pub(crate) fn chosen_row(&self, items: &Items, l: &List) -> Option<Rc<str>> {
        self.row_name(items, self.chosen_at(items, l)?)
    }

    /// Name of what the story is about.
    pub(crate) fn seen_row(&self, items: &Items, l: &List) -> Option<Rc<str>> {
        self.row_name(items, self.position(items, &l.seen).or_else(|| self.chosen_at(items, l))?)
    }

    fn row_name(&self, items: &Items, n: usize) -> Option<Rc<str>> {
        Some(self.name_of(items.items.get(n)?.id))
    }

    /// A list that is kept until something other than the focus changes.
    pub(crate) fn kept(&self, name: &'static str, l: &List, make: impl FnOnce() -> Vec<Item>) -> Items {
        let kept = self.lists.borrow().get(name).cloned();
        let mut items = kept.unwrap_or_else(|| {
            let items = Items::new(name, make());
            self.lists.borrow_mut().insert(name, items.clone());
            items
        });
        items.chosen = self.chosen_at(&items, l);
        items
    }

    /// The game whose things a list shows; empty: all of them.
    pub(crate) fn game_of<'a>(&self, l: &'a List) -> &'a str {
        let chosen = if self.world.offers(&l.game) { &*l.game } else { "" };
        self.world.alone().map_or(chosen, |g| tag(g))
    }

    /// Whether this list shows what belongs to this game.
    pub(crate) fn lists(&self, l: &List, of: &str) -> bool {
        match self.game_of(l) {
            "" => self.world.offers(of),
            game => game == of,
        }
    }

    /// The same for what belongs to several games, or to none.
    pub(crate) fn lists_any(&self, l: &List, of: &[GameId]) -> bool {
        match self.game_of(l) {
            "" => self.world.offers_any(of),
            game => of.iter().any(|g| tag(*g) == game),
        }
    }

    /// In the menu of one game there is no other, unless as a guest.
    pub(crate) fn shows(&self, g: GameId) -> bool {
        self.world.offers(tag(g)) && self.world.alone().is_none_or(|only| only == g)
    }

    /// The games there are, by their tags.
    pub(crate) fn tags(&self) -> impl Iterator<Item = &'static str> + '_ {
        TAGS.into_iter().filter(move |t| self.world.offers(t))
    }

    /// The last match, unless it was of a game that is not offered.
    pub(crate) fn last(&self) -> Option<&crate::world::Last> {
        let last = self.world.last.as_ref()?;
        let save = self.world.saves.iter().find(|s| last.save.as_ref() == Some(&s.id));
        save.is_none_or(|s| self.world.offers_any(&s.games)).then_some(last)
    }

    /// The game whose things come first: the one whose menu it is, else the one chosen last.
    pub(crate) fn own_game(&self) -> Option<GameId> {
        self.world.only.or(self.world.home)
    }

    /// These games, the one whose menu it is before its guests.
    pub(crate) fn own_first(&self, games: impl IntoIterator<Item = GameId>) -> Vec<GameId> {
        let mut all: Vec<GameId> = games.into_iter().filter(|g| self.shows(*g)).collect();
        all.sort_by_key(|g| self.world.only != Some(*g));
        all
    }

    /// The games there is something of. Empty tag: all. (The page leaves them out if only one
    /// game is shown: `Menu::build`.)
    pub(crate) fn game_tabs(&self, at: &str, there: impl Fn(&str) -> bool) -> (Pick, Vec<&'static str>) {
        let tags: Vec<&str> = std::iter::once("").chain(self.tags().filter(|t| there(t))).collect();
        let names = tags.iter().map(|t| if t.is_empty() { self.t("all-games") } else { badge(t).to_string() }).collect();
        let n = tags.iter().position(|t| *t == at).unwrap_or(0);
        (Pick { tabs: true, ..self.pick("game", "", names, n) }, tags)
    }

    /// Texts with all these words, however they are written.
    pub(crate) fn fits(find: &str, texts: &[&str]) -> bool {
        let find = fold(find);
        let mut texts = texts.iter().map(|t| fold(t)).collect::<Vec<_>>();
        texts.retain(|t| !t.is_empty());
        find.split_whitespace().all(|w| texts.iter().any(|t| t.contains(w)))
    }

    pub(crate) fn search(&self, name: &str, text: &str, hint: &str) -> Body {
        Body::Search { id: self.id(name), text: text.into(), hint: self.t(hint).into() }
    }

    /// Instead of rows that are not there: why, as a story.
    pub(crate) fn empty(&self, title: &str, text: &str) -> Body {
        Body::Story { title: self.t(title).into(), text: crate::words::plain(&self.t(text)).into(), pic: None }
    }

    /// Words for a state that is not "ready".
    pub(crate) fn state(&self, n: &Net, busy: &str) -> Option<String> {
        match n {
            Net::Ready => None,
            Net::Busy => Some(self.t(busy)),
            Net::Failed(why) => Some(why.clone()),
        }
    }

    pub(crate) fn small_items(&self, id: &str, items: Vec<Item>) -> Body {
        Body::Items(Items::new(id, items))
    }

    /// The file is not there: what everything of a missing game looks like.
    pub(crate) fn lock(mut item: Item) -> Item {
        item.sign = Some(Sign::Lock);
        item
    }

    pub(crate) fn tribe_name(&self, t: wusel_match::setup::Tribe) -> String {
        self.t(&format!("tribe-{}", crate::world::tribe_tag(t)))
    }

    pub(crate) fn badges(games: &[GameId]) -> String {
        games.iter().map(|g| badge(crate::world::tag(*g))).collect::<Vec<_>>().join(" ")
    }

    /// The game's sign in a list, or nothing in the menu of that game alone, where it would stand on
    /// every line.
    pub(crate) fn badge_of(&self, name: &str) -> &'static str {
        let sign = badge(name);
        if self.world.alone().is_some_and(|g| badge(tag(g)) == sign) { "" } else { sign }
    }

    /// The same for something with parts of several games.
    pub(crate) fn badges_of(&self, games: &[GameId]) -> String {
        match games {
            [one] => self.badge_of(tag(*one)).into(),
            _ => Menu::badges(games),
        }
    }

    pub(crate) fn size(&self, w: u32, h: u32) -> String {
        format!("{w} × {h}")
    }

    /// Parts of a line, without the empty ones.
    pub(crate) fn line(parts: &[&str]) -> String {
        parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
    }
}

/// A small button whose name is not a text of ours.
pub(crate) fn named(item: Item, name: &str) -> Item {
    Item { name: name.into(), ..item }
}

pub(crate) fn ranked(mut item: Item, rank: Rank) -> Item {
    item.rank = rank;
    item
}
