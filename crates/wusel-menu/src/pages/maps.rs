// SPDX-License-Identifier: GPL-3.0-or-later

//! Choosing a map.

use super::List;
use crate::{menu::Menu, out::Out, words::plain, world::*};
use std::{collections::HashMap, path::PathBuf};
use wusel_catalog::{Description, Filter, Land, MapEntry, SizeClass, SortBy, What as Map, find};
use wusel_input::action::Action;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

#[derive(Default)]
pub struct Maps {
    pub list: List,
    pub described: HashMap<PathBuf, Description>,
    /// Opened from the editor.
    pub for_editor: bool,
    /// Which choice of each filter.
    pub filter: [usize; 6],
}

/// The filters, with the number of their choices, "all" included.
pub(crate) const FILTERS: [(&str, usize); 6] = [("players", 7), ("size", 5), ("kind", 3), ("origin", 3), ("land", 7), ("sort", 3)];

fn key(m: &MapEntry) -> String {
    match m.path() {
        Some(p) => format!("map:{}", p.display()),
        None => format!("map:random-{}", m.source),
    }
}

/// Not yet: maps of Widelands are folders of many files.
fn editable(m: &MapEntry) -> bool {
    !matches!(m.game, wusel_match::GameId::Wl | wusel_match::GameId::S1)
}

impl Menu {
    fn map_filter(&self) -> (Filter, SortBy) {
        let m = &self.at.maps;
        let [players, size, kind, _, land, sort] = m.filter;
        let players = [None, Some(1..=1), Some(2..=2), Some(3..=3), Some(4..=4), Some(5..=8), Some(9..=255)][players].clone();
        let sizes = [SizeClass::Small, SizeClass::Medium, SizeClass::Large, SizeClass::Huge];
        let filter = Filter {
            text: m.list.text.clone(),
            players,
            sizes: size.checked_sub(1).map(|n| sizes[n]).into_iter().collect(),
            lands: land.checked_sub(1).map(|n| Land::ALL[n]).into_iter().collect(),
            single_player: [None, Some(false), Some(true)][kind],
            language: self.world.language,
            ..Filter::default()
        };
        (filter, [SortBy::Name, SortBy::Players, SortBy::Size][sort])
    }

    fn map_items(&self) -> Items {
        let m = &self.at.maps;
        let mut items = self.kept("map-list", &m.list, || {
            let (filter, sort) = self.map_filter();
            let own = m.filter[3];
            // a random map is only something to play on
            let random = |x: &MapEntry| match &x.what {
                Map::File(_) => true,
                Map::Random(r) => !m.for_editor && self.world.can.generator && !r.sizes.is_empty(),
            };
            let shown = |x: &MapEntry| {
                (m.list.game.is_empty() || x.source == m.list.game) && (own == 0 || (own == 2) == x.own) && random(x) && (!m.for_editor || editable(x))
            };
            let found = find(&self.world.maps, &filter, sort, sort != SortBy::Name);
            found.into_iter().map(|n| &self.world.maps[n]).filter(|x| shown(x)).map(|x| self.map_row(x)).collect()
        });
        items.sorted = m.filter[5] == 0;
        items
    }

    fn map_row(&self, m: &MapEntry) -> Item {
        let players = self.tw("map-players", &[("n", &m.players.to_string())]);
        let size = if m.width > 0 { self.size(m.width, m.height) } else { String::new() };
        let item = Item {
            badge: badge(&m.source).into(),
            note: Menu::line(&[&players, &size]).into(),
            pic: m.path().and_then(|p| self.pic(Picture::Map(p.into()))),
            sign: matches!(m.what, Map::Random(_)).then_some(Sign::Dice),
            ..Item::new(self.id(&key(m)), &self.cat(&m.name))
        };
        match &m.needs {
            Some(what) => Menu::lock(Item { help: self.tw("map-needs", &[("what", what)]).into(), ..item }),
            None => item,
        }
    }

    fn map_named(&self, name: &str) -> Option<&MapEntry> {
        self.world.maps.iter().find(|m| key(m) == name)
    }

    pub(crate) fn map_filters(&self) -> Vec<Entry> {
        let entry = |(n, (name, count)): (usize, &(&str, usize))| {
            let names = (0..*count).map(|c| self.t(&format!("filter-{name}-{c}")).into()).collect();
            let at = self.at.maps.filter[n];
            let value = Value::Choice { names, at };
            Entry { changed: at > 0, ..Entry::new(self.id(&format!("filter:{name}")), &self.t(&format!("filter-{name}")), "", value) }
        };
        FILTERS.iter().enumerate().map(entry).collect()
    }

    pub(crate) fn maps(&self) -> Page {
        let m = &self.at.maps;
        let (game, _) = self.game_tabs(&m.list.game, |t| self.world.maps.iter().any(|x| x.source == t));
        let items = self.map_items();
        let seen = self.seen_row(&items, &m.list).and_then(|n| self.map_named(&n));
        let chosen = self.chosen_row(&items, &m.list).and_then(|n| self.map_named(&n));
        let mut p = Page::new("maps", "maps", &self.t(if m.for_editor { "maps-edit" } else { "maps" }));
        let count = self.tw("maps-count", &[("n", &items.items.len().to_string())]);
        p = p.note(&if self.world.maps_done { count } else { format!("{count} · {}", self.t("maps-reading")) });
        p = p.with("game", Body::Pick(game)).with("search", self.search("search", &m.list.text, "search"));
        p = p.with("filter", Body::Options(self.map_filters().into()));
        match seen {
            Some(x) => {
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p = p.with("list", Body::Items(items)).with("story", self.map_story(x)).first(first);
            }
            None if !self.world.maps_done => p = p.with("story", self.empty("maps-reading", "maps-reading-text")),
            None if self.world.maps.is_empty() => p = p.with("story", self.empty("maps-none", "maps-none-text")),
            None => p = p.with("story", self.empty("no-hits", "no-hits-text")).first("search"),
        }
        if let Some(x) = chosen {
            let take = if m.for_editor { "maps-open" } else { "maps-take" };
            let mut act = vec![Item { note: self.cat(&x.name).into(), ..self.main("take", take, Some(Sign::Check)) }];
            if x.path().is_some() && self.world.can.editor && !m.for_editor && editable(x) {
                act.push(self.small("edit", "maps-to-editor", None));
            }
            if x.own && self.world.can.folders && !self.world.can.phone {
                act.push(self.small("folder", "show-folder", None));
            }
            p = p.with("act", Body::Items(Items::new("map-act", act)));
        }
        let mut more = Vec::new();
        if self.world.can.generator {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
            if self.can_key() && !m.for_editor {
                more.push(self.small("map-key", "map-key", Some(Sign::Dice)));
            }
        }
        if self.world.can.community {
            more.push(self.small("library", "library", None));
        }
        if !more.is_empty() {
            p = p.with("more", self.small_items("map-more", more));
        }
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    fn map_story(&self, m: &MapEntry) -> Body {
        let described = m.path().and_then(|p| self.at.maps.described.get(p));
        let mut lines = vec![self.t(&format!("game-{}", m.source))];
        if let Some(a) = &m.author {
            lines.push(self.tw("by", &[("name", a)]));
        }
        let size = if m.width > 0 { self.size(m.width, m.height) } else { String::new() };
        let land = m.land.map_or(String::new(), |l| self.cat(&l.text()));
        lines.push(Menu::line(&[&self.tw("map-players", &[("n", &m.players.to_string())]), &size, &land]));
        let mut kind = Vec::new();
        if m.single_player {
            kind.push(self.t("map-single"));
        }
        if m.coop {
            kind.push(self.t("map-coop"));
        }
        if m.own {
            kind.push(self.t("map-own"));
        }
        lines.push(kind.join(" · "));
        if let Some(n) = &m.needs {
            lines.push(self.tw("map-needs", &[("what", n)]));
        }
        lines.retain(|l| !l.is_empty());
        let mut text = plain(&lines.join("\n"));
        if let Some(d) = described {
            for t in [&d.text, &d.tips].into_iter().filter(|t| !t.is_empty()) {
                text = format!("{text}\n\n{}", plain(t));
            }
        }
        let title = described.map(|d| d.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| self.cat(&m.name));
        let pic = m.path().and_then(|p| self.pic(Picture::Map(p.into())));
        Body::Story { title: title.into(), text: text.into(), pic }
    }

    /// Ask for the text of the map somebody looks at, once.
    pub(crate) fn describe(&mut self) {
        let items = self.map_items();
        let seen = self.seen_row(&items, &self.at.maps.list).and_then(|n| Some(self.map_named(&n)?.path()?.to_path_buf()));
        if let Some(p) = seen.filter(|p| !self.at.maps.described.contains_key(p)) {
            self.at.maps.described.insert(p.clone(), Description::default());
            self.out(Out::Describe(p));
        }
    }

    pub(crate) fn on_maps(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let (_, tags) = self.game_tabs("", |t| self.world.maps.iter().any(|x| x.source == t));
                self.at.maps.list.game = tags.get(*n).copied().unwrap_or("").into();
            }
            (What::Text(t), "search") => self.at.maps.list.text = t.clone(),
            (What::Choose(n), _) if name.starts_with("filter:") => {
                if let Some(f) = FILTERS.iter().position(|f| f.0 == &name[7..]) {
                    self.at.maps.filter[f] = (*n).min(FILTERS[f].1 - 1);
                }
            }
            (What::Press, "take") => self.take_chosen(ui),
            (What::Press, "edit" | "folder") => {
                let items = self.map_items();
                let chosen = self.chosen_row(&items, &self.at.maps.list);
                let Some(path) = chosen.and_then(|n| Some(self.map_named(&n)?.path()?.to_path_buf())) else { return };
                self.out(if name == "edit" { Out::EditMap(path) } else { Out::ShowFolder(path) });
            }
            (What::Press, _) if name.starts_with("map:") => {
                let items = self.map_items();
                if self.choose_row("maps", &items, name) {
                    self.take_chosen(ui);
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
        self.describe();
    }

    fn take_chosen(&mut self, ui: &mut Ui) {
        let items = self.map_items();
        let Some(m) = self.chosen_row(&items, &self.at.maps.list).and_then(|n| self.map_named(&n)) else { return };
        if let Some(what) = &m.needs {
            let text = self.tw("map-needs", &[("what", what)]);
            return self.error(ui, &text);
        }
        let Some(path) = m.path().map(PathBuf::from) else {
            let game = m.game;
            self.at.generator.for_editor = false;
            self.open(ui, "generator");
            return self.generator_for(game);
        };
        if self.at.maps.for_editor {
            return self.out(Out::EditMap(path));
        }
        let source = m.source.clone();
        if !m.game.rules().iter().any(|g| self.world.installed(tag(*g))) {
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{source}")))]), self.t("files-how"));
            let title = self.cat(&m.name);
            return self.no_files(ui, &title, text);
        }
        self.take_map(path);
        self.open(ui, "free");
    }
}
