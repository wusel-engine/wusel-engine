// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames and replays: two lists that work alike.

use super::List;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use std::{cmp::Reverse, collections::HashSet};
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

fn of_game(games: &[GameId], t: &str) -> bool {
    t.is_empty() || games.iter().any(|g| tag(*g) == t)
}

/// The savegames of one map. There is no such folder on the disk: everything stays where it was written.
pub(crate) struct Folder<'a> {
    /// Empty: they do not say of which map they are.
    pub map: &'a str,
    pub saves: Vec<&'a Save>,
}

impl Folder<'_> {
    /// The one that was written last.
    pub fn newest(&self) -> Option<&Save> {
        self.saves.iter().max_by_key(|s| s.written).copied()
    }

    pub fn picture(&self) -> Option<Picture> {
        self.saves.iter().find_map(|s| s.picture.clone())
    }
}

/// By map: first where somebody has saved last, and at the end those of no map.
pub(crate) fn folders<'a>(saves: impl IntoIterator<Item = &'a Save>) -> Vec<Folder<'a>> {
    let mut all: Vec<Folder> = Vec::new();
    for s in saves {
        match all.iter_mut().find(|f| f.map == s.map) {
            Some(f) => f.saves.push(s),
            None => all.push(Folder { map: &s.map, saves: vec![s] }),
        }
    }
    all.sort_by_key(|f| (f.map.is_empty(), Reverse(f.newest().map(|s| s.written))));
    all
}

/// What the page of Settlers IV shows, one at a time: of one player, of campaigns, of matches with others, and replays.
const KINDS_OF_SAVES: [&str; 4] = ["original-alone", "campaigns", "original-multi", "recordings"];

/// The name of its row.
pub(crate) fn folder_row(map: &str) -> String {
    format!("folder:{map}")
}

impl Menu {
    /// What can be watched of a match that is among the savegames.
    fn film_of(&self, s: &Save) -> Option<&Replay> {
        s.whole.then(|| self.world.replays.iter().find(|r| r.id == s.id))?
    }

    /// The replays that have a page of their own: each match is shown once, and those among the savegames can
    /// be watched there.
    pub(crate) fn films(&self) -> Vec<&Replay> {
        let matches: HashSet<&str> = self.world.saves.iter().filter(|s| s.whole).map(|s| &*s.id).collect();
        self.world.replays.iter().filter(|r| !matches.contains(&*r.id)).collect()
    }

    /// To a match that can be watched, wherever it is listed.
    pub(crate) fn to_film(&mut self, ui: &mut Ui, id: &str) {
        let Some(s) = self.world.saves.iter().find(|s| s.whole && s.id == id).cloned() else {
            self.at.replays.chosen = format!("replay:{id}");
            return self.open(ui, "replays");
        };
        self.at.saves = List { chosen: format!("save:{id}"), ..List::default() };
        (self.at.save_kind, self.at.save_folder) = (Some(Menu::kind_of_save(&s)), Some(s.map));
        self.open(ui, "saves");
    }

    /// As Settlers IV has them, with its kinds and its maps beside the list. In our own menus the page is the same for every game.
    fn saves_by_kind(&self) -> bool {
        self.is_page_of_four() && !self.is_drawn()
    }

    /// Savegames are shown map by map.
    pub(crate) fn by_map(&self) -> bool {
        self.switched("save_folders").unwrap_or(true)
    }

    /// The map whose savegames the page shows; `None`: all maps, or whatever somebody searches.
    fn save_folder(&self) -> Option<&str> {
        let map = self.at.save_folder.as_deref()?;
        let l = &self.at.saves;
        let there = |s: &Save| s.map == map && self.lists_any(l, &s.games);
        (self.by_map() && l.text.is_empty() && self.world.saves.iter().any(there)).then_some(map)
    }

    /// Out of a folder, if somebody is in one.
    pub(crate) fn leave_save_folder(&mut self) -> bool {
        // (in Settlers IV the folders stand beside what is in them)
        if self.saves_by_kind() {
            return false;
        }
        let Some(map) = self.save_folder().map(folder_row) else { return false };
        self.at.save_folder = None;
        (self.at.saves.chosen, self.at.saves.seen) = (map, String::new());
        true
    }

    fn save_items(&self) -> Items {
        let l = &self.at.saves;
        if self.saves_by_kind() {
            return self.saves_in_folder();
        }
        self.kept("save-list", l, || {
            let folder = self.save_folder();
            let inside = |s: &&Save| folder.is_none_or(|map| s.map == map);
            let shown = |s: &&Save| self.lists_any(l, &s.games) && Menu::fits(&l.text, &[&s.name, &s.map, &s.when]);
            let make = |s: &Save| {
                // (a card has no room for words: whose it is has to be seen there, too)
                let kept = self.film_of(s).is_some_and(|r| r.kept);
                let signs = [(s.elsewhere, Sign::Globe), (s.build.is_some(), Sign::Swap), (kept, Sign::Star), (s.network, Sign::Person)];
                let sign = signs.into_iter().find(|s| s.0).map(|s| s.1);
                let map = if s.map == s.name || folder.is_some() { "" } else { s.map.as_str() };
                let cheated = if s.cheated { self.t("cheated") } else { String::new() };
                let item = Item {
                    badge: self.badges_of(&s.games).into(),
                    note: Menu::line(&[map, s.build.as_deref().unwrap_or_default(), &s.when, &cheated]).into(),
                    pic: s.picture.clone().and_then(|p| self.pic(p)),
                    sign,
                    ..Item::new(self.id(&format!("save:{}", s.id)), &s.name)
                };
                match &s.broken {
                    Some(why) => Menu::lock(Item { help: why.as_str().into(), ..item }),
                    None => item,
                }
            };
            let all: Vec<&Save> = self.world.saves.iter().filter(shown).filter(inside).collect();
            // (whoever searches gets them all, and a single map is no reason for one more step)
            let maps = folders(all.iter().copied().filter(|s| !s.map.is_empty()));
            if folder.is_some() || !self.by_map() || !l.text.is_empty() || maps.len() < 2 {
                return all.into_iter().map(make).collect();
            }
            let dir = |f: &Folder| {
                let games: std::collections::BTreeSet<GameId> = f.saves.iter().flat_map(|s| s.games.iter().copied()).collect();
                let games: Vec<GameId> = games.into_iter().collect();
                Item {
                    // (the signs of several have no room on a card)
                    badge: if games.len() == 1 { self.badges_of(&games) } else { String::new() }.into(),
                    note: Menu::line(&[&self.save_count(f.saves.len()), f.newest().map_or("", |s| &s.when)]).into(),
                    pic: f.picture().and_then(|p| self.pic(p)),
                    sign: Some(Sign::Right),
                    ..Item::new(self.id(&folder_row(f.map)), f.map)
                }
            };
            // (what nobody has saved is found at once)
            let first = all.iter().filter(|s| s.unsaved).map(|s| make(s));
            let last = all.iter().filter(|s| s.map.is_empty() && !s.unsaved).map(|s| make(s));
            first.chain(maps.iter().map(dir)).chain(last).collect()
        })
    }

    // ---- Settlers IV: the maps at the left, and what was saved of each beside them ----

    /// Which of [`KINDS_OF_SAVES`] it is.
    fn kind_of_save(s: &Save) -> usize {
        match &s.picture {
            _ if s.network => 2,
            Some(Picture::Mission(..)) => 1,
            _ => 0,
        }
    }

    /// The kind that is shown: the one somebody chose, else that of what was saved last.
    fn save_kind(&self) -> usize {
        let last = || self.world.saves.iter().filter(|s| self.world.offers_any(&s.games)).max_by_key(|s| (s.unsaved, s.written)).map(Menu::kind_of_save);
        self.at.save_kind.or_else(last).unwrap_or(0)
    }

    fn saves_of_kind(&self) -> Vec<&Save> {
        let kind = self.save_kind();
        self.world.saves.iter().filter(|s| self.world.offers_any(&s.games) && Menu::kind_of_save(s) == kind).collect()
    }

    /// The map whose savegames are shown: the one somebody chose, else the one saved last.
    fn folder_of_four(&self) -> Option<String> {
        let all = folders(self.saves_of_kind());
        let chosen = self.at.save_folder.as_ref().filter(|m| all.iter().any(|f| f.map == **m));
        chosen.cloned().or_else(|| all.first().map(|f| f.map.to_string()))
    }

    fn saves_in_folder(&self) -> Items {
        let l = &self.at.saves;
        let folder = self.folder_of_four();
        self.kept("save-list", l, || {
            // (whoever searches finds them in all folders)
            let shown = |s: &&Save| if l.text.is_empty() { Some(&s.map) == folder.as_ref() } else { Menu::fits(&l.text, &[&s.name, &s.map, &s.when]) };
            let make = |s: &Save| {
                let kept = self.film_of(s).is_some_and(|r| r.kept);
                let sign = [(s.elsewhere, Sign::Globe), (s.build.is_some(), Sign::Swap), (kept, Sign::Star)].into_iter().find(|s| s.0).map(|s| s.1);
                let time = if s.seconds > 0 { clock(s.seconds) } else { String::new() };
                let cells = [time, s.when.clone()];
                let item = Item { note: cells.join(" · ").into(), cells: cells.map(Into::into).into(), sign, ..Item::new(self.id(&format!("save:{}", s.id)), &s.name) };
                match &s.broken {
                    Some(why) => Menu::lock(Item { help: why.as_str().into(), ..item }),
                    None => item,
                }
            };
            self.saves_of_kind().into_iter().filter(shown).map(make).collect()
        })
    }

    fn kinds_of_saves(&self, at: usize) -> Body {
        let names = KINDS_OF_SAVES.map(|k| self.t(k)).to_vec();
        Body::Pick(Pick { tabs: true, ..self.pick("save-kind", "", names, at) })
    }

    /// The parts that the savegames of Settlers IV have before the others: the kinds, and the maps.
    fn with_folders(&self, p: Page) -> Page {
        let p = p.with("tabs", self.kinds_of_saves(self.save_kind()));
        let all = folders(self.saves_of_kind());
        let now = self.folder_of_four();
        let none = self.t("no-map");
        let one = |f: &Folder| Item { note: f.newest().map_or("", |s| &s.when).into(), ..Item::new(self.id(&folder_row(f.map)), if f.map.is_empty() { &none } else { f.map }) };
        let chosen = all.iter().position(|f| Some(f.map) == now.as_deref());
        let items = Items { chosen, ..Items::new("save-folders", all.iter().map(one).collect()) };
        if items.items.is_empty() { p } else { p.with("folders", Body::Items(items)) }
    }

    pub(crate) fn save_count(&self, n: usize) -> String {
        self.tw("folder-saves", &[("n", &n.to_string())])
    }

    /// Of the row that somebody is at, if it is one of a map.
    fn seen_folder(&self, row: &str) -> Option<Body> {
        let map = row.strip_prefix("folder:")?;
        let of_it = self.world.saves.iter().filter(|s| s.map == map && self.lists_any(&self.at.saves, &s.games));
        let all = folders(of_it);
        let f = all.first()?;
        let last = f.newest().map_or(String::new(), |s| self.tw("folder-last", &[("when", &s.when)]));
        let text = [self.save_count(f.saves.len()), last].join("\n");
        Some(Body::Story { title: map.into(), text: plain(&text).into(), pic: f.picture().and_then(|p| self.pic(p)) })
    }

    fn replay_items(&self) -> Items {
        let l = &self.at.replays;
        self.kept("replay-list", l, || {
            let shown = |r: &&Replay| {
                let mut words = vec![r.name.as_str(), &r.map, &r.when];
                words.extend(r.players.iter().map(String::as_str));
                self.lists_any(l, &r.games) && Menu::fits(&l.text, &words)
            };
            let make = |r: &Replay| {
                let map = if r.map == r.name { "" } else { r.map.as_str() };
                let cheated = if r.cheated { self.t("cheated") } else { String::new() };
                let item = Item {
                    badge: self.badges_of(&r.games).into(),
                    note: Menu::line(&[&self.needs_note(r.needs.as_ref()), map, &r.when, &cheated]).into(),
                    pic: r.picture.clone().and_then(|p| self.pic(p)),
                    sign: r.kept.then_some(Sign::Star),
                    ..Item::new(self.id(&format!("replay:{}", r.id)), &r.name)
                };
                self.needy(item, r.needs.as_ref(), true)
            };
            self.films().into_iter().filter(shown).map(make).collect()
        })
    }

    pub(crate) fn save_named(&self, name: &str) -> Option<&Save> {
        let id = name.strip_prefix("save:")?;
        self.world.saves.iter().find(|s| s.id == id)
    }

    fn replay_named(&self, name: &str) -> Option<&Replay> {
        let id = name.strip_prefix("replay:")?;
        self.world.replays.iter().find(|r| r.id == id)
    }

    /// What both pages have in common: all but story and buttons.
    fn list_page(&self, kind: &str, l: &List, items: &Items, there: impl Fn(&str) -> bool, all: usize) -> Page {
        let (game, tags) = self.game_tabs(&l.game, there);
        let mut p = Page::new(kind, kind, &self.t(kind));
        if all == 0 {
            return p.with("story", self.empty(&format!("{kind}-none"), &format!("{kind}-none-text")));
        }
        if tags.len() > 2 {
            p = p.with("game", Body::Pick(game));
        }
        p = p.with("search", self.search("search", &l.text, "search"));
        if items.items.is_empty() {
            return p.with("story", self.empty("no-hits", "no-hits-text")).first("search");
        }
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        p.with("list", Body::Items(items.clone())).first(first).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    fn games_line(&self, games: &[GameId]) -> String {
        games.iter().map(|g| self.t(&format!("game-{}", tag(*g)))).collect::<Vec<_>>().join(", ")
    }

    pub(crate) fn saves(&self) -> Page {
        let (l, items) = (&self.at.saves, self.save_items());
        let many = self.world.saves.iter().filter(|s| self.world.offers_any(&s.games)).count();
        let mut p = self.list_page("saves", l, &items, |t| self.world.saves.iter().any(|s| of_game(&s.games, t)), many);
        if self.saves_by_kind() {
            p.title = self.t("original-load").into();
            p = self.with_folders(p);
        } else if let Some(map) = self.save_folder() {
            p.title = map.into();
            p.parts.retain(|x| x.slot != "game");
        }
        if let Some(story) = self.seen_row(&items, l).and_then(|n| self.seen_folder(&n)) {
            p = p.with("story", story);
        }
        if let Some(s) = self.seen_row(&items, l).and_then(|n| self.save_named(&n)) {
            // (those of Settlers IV made by 0.5.0 and older do not say how long)
            let time = if s.seconds > 0 { self.tw("played", &[("time", &clock(s.seconds))]) } else { String::new() };
            let rules = s.rules.as_ref().and_then(|c| self.rules_name(c)).map_or(String::new(), |n| format!("{}: {n}", self.t("rules-word")));
            let mut lines = vec![s.map.clone(), self.games_line(&s.games), s.when.clone(), time, rules];
            let film = self.film_of(s);
            lines.extend(film.into_iter().flat_map(|r| self.who_and_where_from(r)));
            let (kept, left) = (film.is_some_and(|r| r.kept), film.is_some_and(|r| r.still == Still::Left));
            for (on, key) in [(s.auto, "save-auto"), (s.network, "save-network"), (s.elsewhere, "save-elsewhere"), (kept, "match-kept"), (left, "replay-left"), (s.cheated, "cheated")] {
                if on {
                    lines.push(self.t(key));
                }
            }
            if let Some(b) = &s.build {
                lines.extend([b.clone(), self.t("save-build-text")]);
            }
            lines.retain(|l| !l.is_empty());
            let broken = s.broken.as_ref().map_or(String::new(), |b| format!("*{}*\n\n", plain(b)));
            let pic = s.picture.clone().and_then(|p| self.pic(p));
            let text = format!("{broken}{}", plain(&lines.join("\n")));
            p = p.with("story", Body::Story { title: s.name.as_str().into(), text: text.into(), pic });
        }
        if let Some(s) = self.chosen_row(&items, l).and_then(|n| self.save_named(&n)) {
            let mut act = Vec::new();
            if s.elsewhere {
                act.push(self.main_for("download", "save-fetch", Some(Sign::Down), &s.name));
            } else {
                let load = self.main_for("load", "replay-go-on", Some(Sign::Flag), &s.name);
                act.push(match &s.broken {
                    Some(why) => Item { locked: true, help: why.as_str().into(), ..load },
                    None => load,
                });
            }
            // (what only some of them have stays in its place beside the others)
            let some = |f: &dyn Fn(&Save) -> bool| self.world.saves.iter().any(f);
            if some(&|s| s.whole) {
                act.extend(self.with_film(self.film_of(s)));
            }
            if some(&|s| s.build.is_none() && !s.elsewhere) {
                act.push(self.small_if(s.build.is_none() && !s.elsewhere, "rename", "rename", None));
            }
            // (a match that goes on with others is hosted in any case)
            if some(&|s| s.network && !s.elsewhere && !s.whole) {
                act.push(self.small_if(s.network && s.broken.is_none() && !s.elsewhere && !s.whole, "host", "save-host", Some(Sign::Person)));
            }
            act.push(self.small("delete", "delete", Some(Sign::Cross)));
            p = p.with("act", Body::Items(Items::new("save-act", act)));
        }
        // (the start page of one game has no other way to them)
        if self.world.only.is_some() && self.tidy() && !self.saves_by_kind() {
            p = p.with("more", self.small_items("saves-more", vec![self.small("replays", "replays", Some(Sign::Play))]));
        }
        p
    }

    /// What one can do with a match besides playing on from its end. Each button keeps its place, whether or not
    /// there is something to watch.
    fn with_film(&self, film: Option<&Replay>) -> Vec<Item> {
        let needs = film.and_then(|r| r.needs.as_ref());
        // (the whole match lasts longer than the rules by which it can be watched)
        let why = |ways: bool, item: Item| match needs {
            Some(n) => Item { locked: !ways || matches!(n.way, Way::Instead(_)), help: self.needs_words(n, true).into(), ..item },
            None => item,
        };
        let (goes_on, over) = (film.is_some_and(Replay::goes_on), film.is_some_and(|r| r.still != Still::Here));
        let earlier = self.small_if(goes_on, "earlier", "start-earlier", Some(Sign::Left));
        let mut all = vec![
            if goes_on { why(false, earlier) } else { earlier },
            why(true, self.small_if(over, "watch", "match-replay", Some(Sign::Right))),
        ];
        if self.door_names().len() > 1 {
            all.push(self.small_if(over && needs.is_none(), "together", "watch-together", Some(Sign::Person)));
        }
        all.push(self.small_if(film.is_some(), "keep", if film.is_some_and(|r| r.kept) { "match-let-go" } else { "match-keep" }, Some(Sign::Star)));
        all
    }

    /// Lines of the story: who played, and from which match it goes on.
    fn who_and_where_from(&self, r: &Replay) -> Vec<String> {
        let mut lines = Vec::new();
        if !r.players.is_empty() {
            lines.push(self.tw("played-by", &[("names", &r.players.join(", "))]));
        }
        if let Some((when, at)) = &r.parent {
            let key = if when.is_empty() { "replay-parent-lost" } else { "replay-parent" };
            lines.push(self.tw(key, &[("when", when), ("time", &clock(*at))]));
        }
        lines
    }

    pub(crate) fn replays(&self) -> Page {
        let (l, items, films) = (&self.at.replays, self.replay_items(), self.films());
        let there = |t: &str| films.iter().any(|r| of_game(&r.games, t));
        let mut p = self.list_page("replays", l, &items, there, films.iter().filter(|r| self.world.offers_any(&r.games)).count());
        if self.saves_by_kind() {
            p.title = self.t("original-load").into();
            p = p.with("tabs", self.kinds_of_saves(KINDS_OF_SAVES.len() - 1));
        }
        if let Some(r) = self.seen_row(&items, l).and_then(|n| self.replay_named(&n)) {
            let mut lines = vec![r.map.clone(), self.games_line(&r.games), r.when.clone(), self.tw("played", &[("time", &clock(r.seconds))])];
            lines.extend(self.who_and_where_from(r));
            for (on, key) in [(r.network, "replay-network"), (r.kept, "replay-kept"), (r.still == Still::Left, "replay-left"), (r.cheated, "cheated")] {
                if on {
                    lines.push(self.t(key));
                }
            }
            lines.retain(|l| !l.is_empty());
            let pic = r.picture.clone().and_then(|p| self.pic(p));
            let needs = r.needs.as_ref().map_or(String::new(), |n| format!("*{}*\n\n", plain(&self.needs_words(n, true))));
            let text = format!("{needs}{}", plain(&lines.join("\n")));
            p = p.with("story", Body::Story { title: r.name.as_str().into(), text: text.into(), pic });
        }
        if let Some(r) = self.chosen_row(&items, l).and_then(|n| self.replay_named(&n)) {
            let mut act = vec![match &r.needs {
                // (as high as for the others: which version it needs stands beside the list)
                Some(n) => {
                    let way = self.release_button("watch", n, "watch");
                    Item { help: if way.help.is_empty() { way.name.clone() } else { way.help.clone() }, name: self.t("watch-replay").into(), ..way }
                }
                None => {
                    let watch = self.main("watch", "watch-replay", Some(Sign::Right));
                    let help = if r.still == Still::Here { self.t("replay-here") } else { r.name.clone() };
                    Item { locked: r.still == Still::Here, help: help.into(), ..watch }
                }
            }];
            if films.iter().any(|r| r.goes_on()) {
                act.push(self.small_if(r.goes_on(), "go-on", "replay-go-on", Some(Sign::Flag)));
            }
            if self.door_names().len() > 1 {
                act.push(self.small_if(r.needs.is_none() && r.still != Still::Here, "together", "watch-together", Some(Sign::Person)));
            }
            act.extend([
                self.small("keep", if r.kept { "replay-let-go" } else { "replay-keep" }, Some(Sign::Star)),
                self.small("rename", "rename", None),
                self.small("delete", "delete", Some(Sign::Cross)),
            ]);
            p = p.with("act", Body::Items(Items::new("replay-act", act)));
        }
        p
    }

    pub(crate) fn on_saves(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let kind = self.page();
        let saves = kind == "saves";
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let (all, films) = (&self.world.saves, self.films());
                let there = |t: &str| if saves { all.iter().any(|s| of_game(&s.games, t)) } else { films.iter().any(|r| of_game(&r.games, t)) };
                let (_, tags) = self.game_tabs("", there);
                let tag = tags.get(*n).copied().unwrap_or("").to_string();
                if let Some(l) = self.at.list(kind) {
                    l.game = tag;
                }
            }
            (What::Choose(n), "save-kind") => {
                (self.at.save_folder, self.at.saves.chosen, self.at.saves.seen) = Default::default();
                if *n + 1 == KINDS_OF_SAVES.len() {
                    if saves {
                        self.open(ui, "replays");
                    }
                    return;
                }
                self.at.save_kind = Some(*n);
                match saves {
                    true => ui.to_top(),
                    false if self.comes_from("replays", "saves") => self.back(ui),
                    false => self.open(ui, "saves"),
                }
            }
            (What::Press, "replays") if saves => self.open(ui, "replays"),
            (What::Text(t), "search") => {
                if let Some(l) = self.at.list(kind) {
                    l.text = t.clone();
                }
            }
            (What::Press, _) if saves && name.starts_with("folder:") => {
                self.at.save_folder = name.strip_prefix("folder:").map(String::from);
                (self.at.saves.chosen, self.at.saves.seen) = Default::default();
                self.refresh(ui);
                if let Some(first) = self.save_items().items.first() {
                    ui.focus(e.seat, first.id, 0);
                }
            }
            (What::Press, "together") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("show-door".into(), e.seat)),
            (What::Press, _) => {
                let items = if saves { self.save_items() } else { self.replay_items() };
                let mut what = name;
                if self.at.is_row(name) {
                    if !self.choose_row(kind, &items, name) {
                        return;
                    }
                    what = "";
                }
                if saves { self.with_save(ui, &items, what) } else { self.with_replay(ui, &items, what) }
            }
            _ => {}
        }
    }

    fn with_save(&mut self, ui: &mut Ui, items: &Items, what: &str) {
        let Some(s) = self.chosen_row(items, &self.at.saves).and_then(|n| self.save_named(&n)).cloned() else { return };
        match what {
            "" | "load" if !s.elsewhere => match s.broken {
                Some(why) => self.error(ui, &why),
                None => self.out_alone(ui, Out::Load(s.id)),
            },
            "" | "download" if s.elsewhere => self.out(Out::FetchSave(s.id)),
            "host" => self.out_alone(ui, Out::HostSave(s.id)),
            "rename" if s.build.is_none() => self.rename(ui, "save", &s.id, &s.name),
            "delete" => self.delete_save(ui, &s),
            "earlier" if self.film_of(&s).is_some_and(|r| r.goes_on() && r.needs.is_none()) => self.out_alone(ui, Out::StartEarlier(s.id)),
            "watch" | "keep" => {
                if let Some(r) = self.film_of(&s).cloned() {
                    self.with_film_of(ui, r, what);
                }
            }
            _ => {}
        }
    }

    fn with_replay(&mut self, ui: &mut Ui, items: &Items, what: &str) {
        let Some(r) = self.chosen_row(items, &self.at.replays).and_then(|n| self.replay_named(&n)).cloned() else { return };
        self.with_film_of(ui, r, what);
    }

    fn with_film_of(&mut self, ui: &mut Ui, r: Replay, what: &str) {
        match what {
            "" | "watch" => match &r.needs {
                Some(n) => self.to_release(ui, n, Errand::Replay(r.id)),
                None => self.out_alone(ui, Out::WatchReplay(r.id)),
            },
            "keep" => {
                if let Some(x) = self.world.replays.iter_mut().find(|x| x.id == r.id) {
                    x.kept = !r.kept;
                }
                self.out(Out::KeepReplay { id: r.id, keep: !r.kept });
            }
            "go-on" if r.goes_on() => self.out_alone(ui, Out::Load(r.id)),
            "rename" => self.rename(ui, "replay", &r.id, &r.name),
            "delete" => self.ask_delete(ui, &r.name, Then::Do(vec![Out::DeleteReplay(r.id)])),
            _ => {}
        }
    }

    /// Who may come to watch a replay together.
    pub(crate) fn show_doors(&self) -> Items {
        let all = self.door_names().into_iter().filter(|d| d.0 != Door::Here).enumerate();
        let items = all.map(|(n, d)| Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{n}")), &d.1) }).collect();
        Items::new("choice", items)
    }

    pub(crate) fn show_door_chosen(&mut self, ui: &mut Ui, choice: usize) {
        let id = match self.page() {
            "saves" => self.chosen_row(&self.save_items(), &self.at.saves).and_then(|n| Some(self.film_of(self.save_named(&n)?)?.id.clone())),
            _ => self.chosen_row(&self.replay_items(), &self.at.replays).and_then(|n| Some(self.replay_named(&n)?.id.clone())),
        };
        let Some(id) = id else { return };
        let Some((door, _)) = self.door_names().into_iter().filter(|d| d.0 != Door::Here).nth(choice) else { return };
        self.out_alone(ui, Out::ShowReplay { id, door });
    }

    /// Ask for another name.
    pub(crate) fn rename(&mut self, ui: &mut Ui, kind: &'static str, id: &str, now: &str) {
        let most = match kind {
            "preset" => 32,
            "start" => super::my_starts::NAME,
            _ => 60,
        };
        let q = Question { input: Some((now.into(), self.t("new-name"), most)), ..self.question("rename", "", &["cancel", "rename"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Rename(kind, id.into())));
    }

    /// That of another build is gone there, too, and a match goes with all that was played of it: the question says so.
    pub(crate) fn delete_save(&mut self, ui: &mut Ui, s: &Save) {
        let then = Then::Do(vec![Out::DeleteSave(s.id.clone())]);
        let mut text = match &s.build {
            Some(build) => self.tw("ask-delete-build", &[("name", &s.name), ("build", build)]),
            None => self.tw("ask-delete", &[("name", &s.name)]),
        };
        if s.courses > 0 {
            text = format!("{text} {}", self.t("ask-delete-courses"));
        }
        let q = Question { text, ..self.question("delete", "", &["no", "delete"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    pub(crate) fn ask_delete(&mut self, ui: &mut Ui, name: &str, then: Then) {
        let q = Question { text: self.tw("ask-delete", &[("name", name)]), ..self.question("delete", "", &["no", "delete"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }
}
