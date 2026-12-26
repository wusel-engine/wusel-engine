// SPDX-License-Identifier: GPL-3.0-or-later

//! Choosing a map.

use super::{List, sources};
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
    /// Only those of this source (`World::sources`).
    pub origin: String,
}

/// The filters, with the number of their choices, "all" included.
pub(crate) const FILTERS: [(&str, usize); 6] = [("players", 7), ("size", 5), ("kind", 3), ("origin", 3), ("land", 7), ("sort", 3)];

/// Where the originals kept their maps, as choices of the filters `kind` and `origin`. The first:
/// all of them.
const FOLDERS: [(usize, usize); 4] = [(0, 0), (2, 1), (1, 1), (0, 2)];
const SINGLE: usize = 1;
const SEVERAL: usize = 2;
const OWN: usize = 3;

/// What a tab of the page leads to.
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Folder(usize),
    /// The page for random maps.
    Random,
    /// The page for more of them.
    More,
}

fn is_in(m: &MapEntry, (kind, origin): (usize, usize)) -> bool {
    (kind == 0 || (kind == 2) == m.single_player) && (origin == 0 || (origin == 2) == m.own)
}

fn key(m: &MapEntry) -> String {
    match m.path() {
        Some(p) => format!("map:{}", p.display()),
        None => format!("map:random-{}", m.source),
    }
}

/// Its place in [`FILTERS`]; the sources that have brought maps follow its own choices.
const ORIGIN: usize = 3;

impl Menu {
    /// The choices of the filters `kind` and `origin`. In the menu of an original game there are its
    /// folders instead.
    fn map_kind(&self) -> (usize, usize) {
        let m = &self.at.maps;
        if self.world.only.is_some() { FOLDERS[self.folder()] } else { (m.filter[2], m.filter[3]) }
    }

    /// The folders there is something in.
    fn folders(&self) -> Vec<usize> {
        let game = self.game_of(&self.at.maps.list);
        let maps: Vec<&MapEntry> = self.world.maps.iter().filter(|x| x.path().is_some() && (game.is_empty() || x.source == game)).collect();
        // (nobody plays those of one player with others)
        let here = |n: &usize| maps.iter().any(|x| is_in(x, FOLDERS[*n])) && !(*n == SINGLE && self.others() && !self.tidy());
        (SINGLE..=OWN).filter(here).collect()
    }

    /// The one that is shown. Those of an original menu have no list of everything.
    fn folder(&self) -> usize {
        let f = &self.at.maps.filter;
        let all = self.folders();
        let now = FOLDERS.iter().position(|x| *x == (f[2], f[3])).filter(|n| all.contains(n));
        now.or(all.first().copied().filter(|_| !self.tidy())).unwrap_or(0)
    }

    fn folder_name(&self, n: usize) -> String {
        match n {
            SINGLE => self.t("original-alone"),
            SEVERAL => self.t("original-multi"),
            OWN => self.t("maps-own"),
            _ => self.t("filter-kind-0"),
        }
    }

    fn map_tabs(&self) -> Vec<Tab> {
        if self.world.only.is_none() {
            return Vec::new();
        }
        let folders = self.folders();
        let mut tabs: Vec<Tab> = match self.tidy() || folders.len() < 2 {
            true => vec![Tab::Folder(0)],
            false => folders.into_iter().map(Tab::Folder).collect(),
        };
        if self.world.can.generator && !self.at.maps.for_editor && !self.games_with_maps().is_empty() {
            // before one's own, as there
            let at = tabs.iter().position(|t| *t == Tab::Folder(OWN)).unwrap_or(tabs.len());
            tabs.insert(at, Tab::Random);
        }
        tabs.push(Tab::More);
        tabs
    }

    /// The tabs of the maps, on their page and on that for random ones. None if there is only one.
    pub(crate) fn map_folders(&self, random: bool) -> Option<Body> {
        let tabs = self.map_tabs();
        let now = if random { Tab::Random } else { Tab::Folder(self.folder()) };
        let at = tabs.iter().position(|t| *t == now).unwrap_or(0);
        let names = tabs.iter().map(|t| match t {
            Tab::Random => self.t("generator"),
            Tab::More => self.t("library"),
            Tab::Folder(0) => self.t("filter-what-1"),
            Tab::Folder(n) => self.folder_name(*n),
        });
        (tabs.len() > 1).then(|| Body::Pick(Pick { tabs: true, ..self.pick("folders", "", names.collect(), at) }))
    }

    /// Another tab. `random`: the page for random maps is open.
    pub(crate) fn take_folder(&mut self, ui: &mut Ui, n: usize, random: bool) {
        match self.map_tabs().get(n) {
            Some(Tab::Random) if !random => self.open_random(ui),
            Some(Tab::More) => self.more_maps(ui),
            Some(Tab::Folder(n)) => {
                // (the tab of all maps leaves their kind as it is)
                if *n > 0 {
                    self.set_folder(*n);
                }
                if random {
                    self.open(ui, "maps");
                }
            }
            _ => {}
        }
    }

    /// What can be loaded and what is found elsewhere.
    fn more_maps(&mut self, ui: &mut Ui) {
        (self.at.sources.tab, self.at.sources.list) = (sources::Tab::Of(Group::Maps), List::default());
        self.open(ui, "sources");
    }

    fn set_folder(&mut self, n: usize) {
        let f = &mut self.at.maps.filter;
        (f[2], f[3]) = FOLDERS[n];
    }

    fn map_filter(&self) -> (Filter, SortBy) {
        let m = &self.at.maps;
        let [players, size, _, _, land, sort] = m.filter;
        let kind = self.map_kind().0;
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
        let game = self.game_of(&m.list);
        let mut items = self.kept("map-list", &m.list, || {
            let (filter, sort) = self.map_filter();
            let own = self.map_kind().1;
            // (random ones have their own tab)
            let apart = self.map_tabs().contains(&Tab::Random);
            // (a source may be gone, or switched off, since it was chosen)
            let origin = self.map_sources().into_iter().find(|s| s.id == m.origin);
            let from = |x: &MapEntry| origin.is_none_or(|s| self.origin(x).is_some_and(|o| o.source == s.id));
            // a random map is only something to play on
            let random = |x: &MapEntry| match &x.what {
                Map::File(_) => true,
                Map::Random(r) => !apart && !m.for_editor && self.world.can.generator && !r.sizes.is_empty(),
            };
            let shown = |x: &MapEntry| {
                (game.is_empty() || x.source == game) && (own == 0 || (own == 2) == x.own) && from(x) && random(x)
            };
            let found = find(&self.world.maps, &filter, sort, sort != SortBy::Name);
            found.into_iter().map(|n| &self.world.maps[n]).filter(|x| shown(x)).map(|x| self.map_row(x)).collect()
        });
        items.sorted = m.filter[5] == 0;
        // (as wide as their names and as "1024 × 1024")
        let wide = |s: &str| s.chars().map(|c| if c as u32 >= 0x2e80 { 27.0 } else { 15.0 }).sum::<f32>() + 6.0;
        let head = |(n, (key, least)): (usize, (&str, f32))| {
            let name = self.t(&format!("filter-sort-{n}"));
            Head { id: self.id(&format!("sort:{key}")), wide: wide(&name).max(least), name: name.into(), sorts: m.filter[5] == n }
        };
        items.titles = [("name", 0.0), ("players", 60.0), ("size", 160.0)].into_iter().enumerate().map(head).collect();
        items
    }

    fn map_row(&self, m: &MapEntry) -> Item {
        let players = self.tw("map-players", &[("n", &m.players.to_string())]);
        let size = if m.width > 0 { self.size(m.width, m.height) } else { String::new() };
        let item = Item {
            badge: self.badge_of(&m.source).into(),
            note: Menu::line(&[&players, &size]).into(),
            cells: vec![std::rc::Rc::<str>::from(m.players.to_string()), size.as_str().into()].into(),
            map: true,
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

    /// Where a map is from that somebody handed over or loaded.
    fn origin(&self, m: &MapEntry) -> Option<&Origin> {
        self.world.origins.get(m.path()?).map(|o| &**o)
    }

    /// The sources that have brought maps.
    fn map_sources(&self) -> Vec<&Source> {
        self.world.sources.iter().filter(|s| s.on && s.here.iter().any(|h| h.maps > 0 && !h.gone)).collect()
    }

    pub(crate) fn map_filters(&self) -> Vec<Entry> {
        let entry = |(n, (name, count)): (usize, &(&str, usize))| {
            let mut names: Vec<std::rc::Rc<str>> = (0..*count).map(|c| self.t(&format!("filter-{name}-{c}")).into()).collect();
            let mut at = self.at.maps.filter[n];
            if n == ORIGIN {
                let all = self.map_sources();
                at = all.iter().position(|s| s.id == self.at.maps.origin).map_or(at, |n| count + n);
                names.extend(all.iter().map(|s| s.name.as_str().into()));
            }
            let value = Value::Choice { names, at };
            Entry { changed: at > 0, ..Entry::new(self.id(&format!("filter:{name}")), &self.t(&format!("filter-{name}")), "", value) }
        };
        let here = |f: &(usize, &(&str, usize))| self.world.only.is_none() || !["kind", "origin"].contains(&f.1.0);
        FILTERS.iter().enumerate().filter(here).map(entry).collect()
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
        if let Some(tabs) = self.map_folders(false) {
            p = p.with("tabs", tabs);
        }
        p = p.with("game", Body::Pick(game)).with("search", self.search("search", &m.list.text, "search"));
        let folders = if self.world.only.is_some() && self.tidy() { self.folders() } else { Vec::new() };
        if folders.len() > 1 {
            let all: Vec<usize> = std::iter::once(0).chain(folders).collect();
            let at = all.iter().position(|n| *n == self.folder()).unwrap_or(0);
            let names = all.iter().map(|n| self.folder_name(*n)).collect();
            p = p.with("kind", Body::Pick(self.pick("map-kind", "filter-kind", names, at)));
        }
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
            let mut act = vec![self.main_for("take", take, Some(Sign::Check), &self.cat(&x.name))];
            // (it stays in its place for those there is nothing more to do with)
            if self.world.maps.iter().any(|m| !self.map_rest(m).is_empty()) {
                let rest = self.map_rest(x);
                let help: Vec<&str> = rest.iter().map(|i| &*i.name).collect();
                let more = self.small_if(!rest.is_empty(), "behind:map-rest", "presets-other", None);
                act.push(Item { help: help.join(" · ").into(), ..more });
            }
            p = p.with("act", Body::Items(Items::new("map-act", act)));
        }
        let mut more = Vec::new();
        if self.world.can.generator && !self.games_with_maps().is_empty() && !self.map_tabs().contains(&Tab::Random) {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
            if self.can_key() && !m.for_editor {
                more.push(self.small("map-key", "map-key", Some(Sign::Dice)));
            }
        }
        // (in the menu of one game it is the last of the tabs)
        if self.world.only.is_none() {
            more.push(self.small("sources", "library", None));
        }
        if !more.is_empty() {
            p = p.with("more", self.small_items("map-more", more));
        }
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// What is seldom done with a map.
    fn map_rest(&self, x: &MapEntry) -> Vec<Item> {
        let mut rest = Vec::new();
        if self.world.can.editor && !self.at.maps.for_editor && x.path().is_some() {
            rest.push(self.small("edit", "maps-to-editor", None));
        }
        if self.origin(x).is_some_and(|o| self.world.sources.iter().any(|s| s.id == o.source)) {
            rest.push(self.small("source", "map-source", None));
        }
        if self.world.can.folders && !self.world.can.phone && x.own {
            rest.push(self.small("folder", "show-folder", None));
        }
        rest
    }

    /// The same as a sheet, for the map that is chosen.
    pub(crate) fn map_rest_sheet(&self) -> Option<Page> {
        let chosen = self.chosen_row(&self.map_items(), &self.at.maps.list);
        let x = self.map_named(&chosen?)?;
        let rest = self.map_rest(x);
        let first = rest.first()?.id;
        Some(Page::new("behind", "behind", &self.cat(&x.name)).with("act", self.small_items("map-rest", rest)).first(first))
    }

    fn map_story(&self, m: &MapEntry) -> Body {
        let described = m.path().and_then(|p| self.at.maps.described.get(p));
        let mut lines = vec![self.t(&format!("game-{}", m.source))];
        let origin = self.origin(m);
        let people = origin.map(|o| o.people.join(", ")).filter(|p| !p.is_empty());
        if let Some(a) = m.author.as_ref().or(people.as_ref()) {
            lines.push(self.tw("by", &[("name", a)]));
        }
        // whose it is belongs to everything that others have made
        if let Some(s) = origin.and_then(|o| self.world.sources.iter().find(|s| s.id == o.source)).filter(|s| !s.own) {
            let licence = origin.and_then(|o| o.licence.as_ref()).or(s.licence.as_ref());
            let licence = licence.map_or_else(|| self.t("licence-none"), |l| self.tw("licence", &[("name", l)]));
            lines.push(Menu::line(&[&self.tw("from-source", &[("name", &s.name)]), &licence]));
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
        // (not what others have made)
        if m.own && origin.is_none_or(|o| self.world.sources.iter().any(|s| s.id == o.source && s.own)) {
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
            (What::Choose(n), "folders") => self.take_folder(ui, *n, false),
            (What::Choose(n), "map-kind") => {
                let folder = n.checked_sub(1).and_then(|n| self.folders().get(n).copied()).unwrap_or(0);
                self.set_folder(folder);
            }
            (What::Text(t), "search") => self.at.maps.list.text = t.clone(),
            (What::Press, "sort:name" | "sort:players" | "sort:size") => {
                let by = ["sort:name", "sort:players", "sort:size"].iter().position(|s| *s == name).unwrap_or(0);
                // (once more: by name again)
                let now = &mut self.at.maps.filter[5];
                *now = if *now == by { 0 } else { by };
            }
            (What::Choose(n), _) if name.starts_with("filter:") => {
                if let Some(f) = FILTERS.iter().position(|f| f.0 == &name[7..]) {
                    if f == ORIGIN {
                        let more = n.checked_sub(FILTERS[f].1).and_then(|n| Some(self.map_sources().get(n)?.id.clone()));
                        self.at.maps.origin = more.unwrap_or_default();
                    }
                    self.at.maps.filter[f] = if *n < FILTERS[f].1 { *n } else { 0 };
                }
            }
            (What::Press, "take") => self.take_chosen(ui),
            (What::Press, "source") => {
                let items = self.map_items();
                let chosen = self.chosen_row(&items, &self.at.maps.list);
                let from = chosen.and_then(|n| Some(self.origin(self.map_named(&n)?)?.source.clone()));
                return from.into_iter().for_each(|id| self.show_source(ui, &id));
            }
            (What::Press, "sources") => self.more_maps(ui),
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
            return self.no_files(ui, &title, text, &source);
        }
        self.take_map(path);
        self.open(ui, "free");
    }
}
