// SPDX-License-Identifier: GPL-3.0-or-later

//! Choosing a map.

use super::{List, sources};
use crate::{menu::{Menu, Over, Then}, out::Out, words::plain, world::*};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};
use wusel_catalog::{Description, Filter, Land, MapEntry, SizeClass, SortBy, What as Map, find};
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Maps {
    pub list: List,
    pub described: HashMap<PathBuf, Description>,
    /// Opened from the editor.
    pub for_editor: bool,
    /// Which choice of each filter.
    pub filter: [usize; FILTERS.len()],
    /// The same of what only the page of Settlers IV has, [`OF_FOUR`].
    pub of_four: [usize; OF_FOUR.len()],
    /// Only those of this source (`World::sources`).
    pub origin: String,
    /// Somebody has handed over this one: it is shown as soon as it is among the others.
    pub added: Option<PathBuf>,
}

/// The filters, with the number of their choices, "all" included.
pub(crate) const FILTERS: [(&str, usize); 6] = [("players", 7), ("size", 5), ("kind", 3), ("origin", 3), ("land", 7), ("sort", 3)];

/// What the page of Settlers IV has besides: whose maps there are (all, the game's, the player's from the time before, those made here,
/// loaded ones, and those with a star), whether the list is sorted the other way round, and whether there is a sea (all, with, without). They have a place of their own: the other menus
/// have other choices there.
pub(crate) const OF_FOUR: [(&str, usize); 3] = [("whose", 6), ("falls", 2), ("sea", 3)];
const WHOSE: usize = 0;
const FALLS: usize = 1;
const SEA: usize = 2;
/// Of the choices of `whose`: those with a star.
const STARRED: usize = 5;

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
const SORT: usize = 5;

impl Menu {
    /// The choices of the filters `kind` and `origin`. In the menu of an original game there are its
    /// folders instead.
    fn map_kind(&self) -> (usize, usize) {
        let m = &self.at.maps;
        match self.world.only {
            Some(_) if self.one_page() => (FOLDERS[self.folder()].0, m.of_four[WHOSE]),
            Some(_) => FOLDERS[self.folder()],
            None => (m.filter[2], m.filter[3]),
        }
    }

    /// The folders of the game are tabs above the maps, with its random maps among them: where all is as it was, and where
    /// there is one page for all maps ([`Menu::one_page`]).
    pub(crate) fn has_folders(&self) -> bool {
        self.one_page() || self.world.only.is_some() && !self.tidy()
    }

    /// Settlers IV has a page of its own for them: single player and multiplayer beside each other, and whose they are is
    /// chosen above the list ([`OF_FOUR`]).
    pub(crate) fn is_page_of_four(&self) -> bool {
        self.world.only == Some(GameId::S4)
    }

    /// All maps of a game are on one page like that one: in Settlers IV, and in our own menus for every game.
    pub(crate) fn one_page(&self) -> bool {
        self.is_page_of_four() || self.is_ours()
    }

    /// The menu of one game, and it is our own for it.
    pub(crate) fn is_ours(&self) -> bool {
        self.world.only.is_some() && self.is_drawn()
    }

    /// Somebody else has made it, and it was loaded.
    fn is_loaded(&self, m: &MapEntry) -> bool {
        self.origin(m).is_some_and(|o| !self.world.sources.iter().any(|s| s.id == o.source && s.own))
    }

    /// Whose it is, as one of [`OF_FOUR`].
    fn whose(&self, m: &MapEntry) -> usize {
        let here = |p: &std::path::Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wuselmap"));
        match m.path() {
            _ if self.is_loaded(m) => 4,
            Some(p) if m.own && here(p) => 3,
            Some(p) if m.own && !super::shipped::is_shipped(p) => 2,
            _ => 1,
        }
    }

    /// The player has given it a star.
    fn is_starred(&self, m: &MapEntry) -> bool {
        m.path().and_then(|p| p.to_str()).is_some_and(|p| self.world.memory.stars.contains(p))
    }

    /// What deletes it, if that is for the player to do: one of their own that lies in our folder, or one that was loaded and
    /// came alone. Those of a game stay, and so does what would take other maps with it.
    fn deletes(&self, m: &MapEntry) -> Option<Out> {
        let path = m.path()?;
        if m.own && self.world.maps_folder.as_ref().is_some_and(|f| path.starts_with(f)) {
            return Some(Out::DeleteMap(path.into()));
        }
        Some(Out::Forget(self.origin(m)?.alone.clone()?))
    }

    /// In our own menus the maps can be told apart by whether there is a sea. (Nobody has ships in Settlers I.)
    fn asks_for_sea(&self) -> bool {
        self.is_ours() && self.world.only != Some(GameId::S1)
    }

    /// The folders there is something in.
    fn folders(&self) -> Vec<usize> {
        let maps: Vec<&MapEntry> = self.world.maps.iter().filter(|x| x.path().is_some() && self.lists(&self.at.maps.list, &x.source)).collect();
        // (nobody plays those of one player with others)
        let four = self.one_page();
        let of = |n: usize| if four { (FOLDERS[n].0, 0) } else { FOLDERS[n] };
        let here = |n: &usize| !(four && *n == OWN) && maps.iter().any(|x| is_in(x, of(*n))) && !(*n == SINGLE && self.others() && self.has_folders());
        (SINGLE..=OWN).filter(here).collect()
    }

    /// The one that is shown. Those of an original menu have no list of everything.
    fn folder(&self) -> usize {
        let f = &self.at.maps.filter;
        let all = self.folders();
        let now = FOLDERS.iter().position(|x| x.0 == f[2] && (x.1 == f[3] || self.one_page())).filter(|n| all.contains(n));
        now.or(all.first().copied().filter(|_| self.has_folders())).unwrap_or(0)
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
        // (elsewhere whoever comes here has pressed "maps" or "random map" before)
        if !self.has_folders() {
            return Vec::new();
        }
        let folders = self.folders();
        let mut tabs: Vec<Tab> = match folders.len() < 2 {
            true => vec![Tab::Folder(0)],
            false => folders.into_iter().map(Tab::Folder).collect(),
        };
        if self.random_apart() {
            // before one's own, as there
            let at = tabs.iter().position(|t| *t == Tab::Folder(OWN)).unwrap_or(tabs.len());
            tabs.insert(at, Tab::Random);
        }
        tabs
    }

    /// In the menu of one game random maps are never among the others.
    fn random_apart(&self) -> bool {
        self.world.only.is_some() && self.world.can.generator && !self.at.maps.for_editor && !self.games_with_maps().is_empty()
    }

    /// The tabs of the maps, on their page and on that for random ones. None if there is only one.
    pub(crate) fn map_folders(&self, random: bool) -> Option<Body> {
        let tabs = self.map_tabs();
        let now = if random { Tab::Random } else { Tab::Folder(self.folder()) };
        let at = tabs.iter().position(|t| *t == now).unwrap_or(0);
        let names = tabs.iter().map(|t| match t {
            Tab::Random => self.t("generator"),
            Tab::Folder(0) => self.t("filter-what-1"),
            Tab::Folder(n) => self.folder_name(*n),
        });
        (tabs.len() > 1).then(|| Body::Pick(Pick { tabs: true, ..self.pick("folders", "", names.collect(), at) }))
    }

    /// Another tab. `random`: the page for random maps is open.
    pub(crate) fn take_folder(&mut self, ui: &mut Ui, n: usize, random: bool) {
        match self.map_tabs().get(n) {
            Some(Tab::Random) if !random => self.open_random(ui),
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

    fn set_folder(&mut self, n: usize) {
        let four = self.one_page();
        let f = &mut self.at.maps.filter;
        if four {
            f[2] = FOLDERS[n].0;
            return;
        }
        (f[2], f[3]) = FOLDERS[n];
    }

    /// By what the list is sorted, and whether it begins at the other end: the most players and the largest maps come first.
    fn map_order(&self) -> (usize, bool) {
        let n = self.at.maps.filter[SORT];
        (n, (n != 0) != (self.at.maps.of_four[FALLS] != 0 && self.one_page()))
    }

    fn map_filter(&self) -> (Filter, SortBy) {
        let m = &self.at.maps;
        let [mut players, mut size, _, _, mut land, _] = m.filter;
        if self.one_page() {
            // (chosen on another page: nobody would see here why maps are missing)
            (players, size, land) = (0, 0, 0);
        }
        let kind = self.map_kind().0;
        let players = [None, Some(1..=1), Some(2..=2), Some(3..=3), Some(4..=4), Some(5..=8), Some(9..=255)][players].clone();
        let sizes = [SizeClass::Small, SizeClass::Medium, SizeClass::Large, SizeClass::Huge];
        let filter = Filter {
            text: m.list.text.clone(),
            players,
            sizes: size.checked_sub(1).map(|n| sizes[n]).into_iter().collect(),
            lands: land.checked_sub(1).map(|n| Land::ALL[n]).into_iter().collect(),
            single_player: [None, Some(false), Some(true)][kind],
            sea: [None, Some(true), Some(false)][if self.asks_for_sea() { m.of_four[SEA] } else { 0 }],
            language: self.world.language,
            ..Filter::default()
        };
        (filter, [SortBy::Name, SortBy::Players, SortBy::Size][self.map_order().0])
    }

    fn map_items(&self) -> Items {
        let m = &self.at.maps;
        let mut items = self.kept("map-list", &m.list, || {
            let (filter, sort) = self.map_filter();
            let own = self.map_kind().1;
            // (random ones have their own page)
            let apart = self.random_apart();
            // (a source may be gone, or switched off, since it was chosen)
            let origin = self.map_sources().into_iter().find(|s| s.id == m.origin && !self.one_page());
            let from = |x: &MapEntry| origin.is_none_or(|s| self.origin(x).is_some_and(|o| o.source == s.id));
            // a random map is only something to play on
            let random = |x: &MapEntry| match &x.what {
                Map::File(_) => true,
                Map::Random(r) => !apart && !m.for_editor && self.world.can.generator && !r.sizes.is_empty(),
            };
            let shown = |x: &MapEntry| {
                let whose = match own {
                    0 => true,
                    STARRED if self.one_page() => self.is_starred(x),
                    n if self.one_page() => self.whose(x) == n,
                    n => (n == 2) == x.own,
                };
                self.lists(&m.list, &x.source) && whose && from(x) && random(x)
            };
            let found = find(&self.world.maps, &filter, sort, self.map_order().1);
            found.into_iter().map(|n| &self.world.maps[n]).filter(|x| shown(x)).map(|x| self.map_row(x)).collect()
        });
        let (by, falls) = self.map_order();
        items.sorted = by == 0;
        // (as wide as their names in the widest letters of a look, and as "1024 × 1024")
        let wide = |s: &str| s.chars().map(|c| if c as u32 >= 0x2e80 { 32.0 } else { 20.0 }).sum::<f32>() + 6.0;
        let head = |(n, (key, least)): (usize, (&str, f32))| {
            let name = if n == 0 && self.one_page() { self.t("maps-name") } else { self.t(&format!("filter-sort-{n}")) };
            Head { id: self.id(&format!("sort:{key}")), wide: wide(&name).max(least), name: name.into(), sorts: by == n, falls: by == n && falls }
        };
        items.titles = [("name", 0.0), ("players", 60.0), ("size", 190.0)].into_iter().enumerate().map(head).collect();
        items
    }

    fn map_row(&self, m: &MapEntry) -> Item {
        let players = self.tw("map-players", &[("n", &m.players.to_string())]);
        let size = if m.width > 0 { self.size(m.width, m.height) } else { String::new() };
        let mut cells: Vec<std::rc::Rc<str>> = vec![m.players.to_string().into(), size.as_str().into()];
        if self.one_page() {
            // (behind the columns, for a look that has signs for it: which choice of `map-from`)
            cells.push(self.whose(m).to_string().into());
        }
        let item = Item {
            badge: self.badge_of(&m.source).into(),
            note: Menu::line(&[&players, &size]).into(),
            cells: cells.into(),
            map: true,
            pic: m.path().and_then(|p| self.pic(Picture::Map(p.into()))),
            sign: match m.what {
                Map::Random(_) => Some(Sign::Dice),
                _ => (self.one_page() && self.is_starred(m)).then_some(Sign::Star),
            },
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
            let mut at = self.at.maps.filter[n] % count;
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
        let folders = if self.world.only.is_some() && !self.has_folders() { self.folders() } else { Vec::new() };
        if folders.len() > 1 {
            let all: Vec<usize> = std::iter::once(0).chain(folders).collect();
            let at = all.iter().position(|n| *n == self.folder()).unwrap_or(0);
            let names = all.iter().map(|n| self.folder_name(*n)).collect();
            p = p.with("kind", Body::Pick(self.pick("map-kind", "filter-kind", names, at)));
        }
        p = match self.one_page() {
            true => {
                let names = (0..OF_FOUR[WHOSE].1).map(|n| self.t(&format!("maps-from-{n}"))).collect();
                p.with("filter", Body::Pick(self.pick("map-from", "", names, m.of_four[WHOSE])))
            }
            false => p.with("filter", Body::Options(self.map_filters().into())),
        };
        if self.asks_for_sea() {
            let names = (0..OF_FOUR[SEA].1).map(|n| self.t(&format!("maps-sea-{n}"))).collect();
            p = p.with("kind", Body::Pick(self.pick("map-sea", "", names, m.of_four[SEA])));
        }
        match seen {
            Some(x) => {
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p = p.with("list", Body::Items(items)).with("story", self.map_story(x)).first(first);
            }
            None if !self.world.maps_done => p = p.with("story", self.empty("maps-reading", "maps-reading-text")),
            None if self.world.maps.is_empty() => p = p.with("story", self.empty("maps-none", "maps-none-text")),
            None => p = p.with("story", self.empty("no-hits", "no-hits-text")).first("search"),
        }
        let told = seen.and_then(|x| x.path()).and_then(|p| self.at.maps.described.get(p));
        if self.one_page() && told.is_some_and(|d| !d.text.is_empty() || !d.tips.is_empty()) {
            // (for a look that shows only its beginning: all of it in a window)
            p.aside.push(self.small("behind:story", "maps-text", None));
        }
        if self.one_page() && seen.is_some_and(|x| x.path().is_some()) {
            // (a press or the right button on the picture)
            p.aside.push(self.small("behind:land", "maps-large", None));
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
        if self.world.can.generator && !self.games_with_maps().is_empty() && !self.random_apart() {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
            if self.can_key() && !m.for_editor {
                more.push(self.small("map-key", "map-key", Some(Sign::Dice)));
            }
        }
        // what can be loaded and what is found elsewhere
        more.push(self.small("sources", if self.one_page() { "maps-load" } else { "library" }, None));
        p = p.with("more", self.small_items("map-more", more));
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// What is seldom done with a map.
    fn map_rest(&self, x: &MapEntry) -> Vec<Item> {
        let mut rest = Vec::new();
        if self.one_page() && x.path().is_some_and(|p| p.to_str().is_some()) {
            rest.push(self.small("star", if self.is_starred(x) { "map-unstar" } else { "map-star" }, Some(Sign::Star)));
        }
        if self.world.can.editor && !self.at.maps.for_editor && x.path().is_some() {
            rest.push(self.small("edit", "maps-to-editor", None));
        }
        if self.origin(x).is_some_and(|o| self.world.sources.iter().any(|s| s.id == o.source)) {
            rest.push(self.small("source", "map-source", None));
        }
        if self.world.can.folders && !self.world.can.phone && x.own {
            rest.push(self.small("folder", "show-folder", None));
        }
        if self.deletes(x).is_some() {
            rest.push(self.small("delete", "delete", None));
        }
        rest
    }

    /// The land of what the page shows, as large as the screen allows.
    pub(crate) fn land_sheet(&self) -> Option<Page> {
        if self.page() == "free" {
            let (title, pic) = self.free_land()?;
            return Some(Page::new("behind", "behind", &title).with("land", Body::Story { title: "".into(), text: "".into(), pic: Some(pic) }));
        }
        let all = self.build(self.page());
        let Some(Body::Story { title, .. }) = all.part("story") else { return None };
        let pic = match self.page() {
            "library" => {
                let n = self.seen_row(&self.library_items(), &self.at.library.list)?;
                self.pic(Picture::Offer(n.strip_prefix("item:")?.into()))
            }
            _ => {
                let n = self.seen_row(&self.map_items(), &self.at.maps.list)?;
                self.pic(Picture::MapLarge(self.map_named(&n)?.path()?.into()))
            }
        };
        Some(Page::new("behind", "behind", &title).with("land", Body::Story { title: "".into(), text: "".into(), pic: Some(pic?) }))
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
        let mut lines = if self.one_page() { Vec::new() } else { vec![self.t(&format!("game-{}", m.source))] };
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
        // (with only one game most are green: there it says no more than whether it is one of the add-on's)
        let land = match m.land {
            _ if self.is_page_of_four() => if m.new_world { self.t("maps-new-world") } else { String::new() },
            l => l.map_or(String::new(), |l| self.cat(&l.text())),
        };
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
        // (there the tabs and the list say so already)
        if !self.one_page() {
            lines.push(kind.join(" · "));
        }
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

    /// The map that is chosen until somebody chooses: the one played last, else a small one for two
    /// that is won as usual. (Whoever searches means the first that is found.)
    fn map_at_first(&self) -> String {
        if !self.at.maps.list.text.is_empty() {
            return String::new();
        }
        let items = self.map_items();
        let there: HashSet<_> = items.items.iter().map(|i| i.id).collect();
        let shown = |m: &&MapEntry| there.contains(&wusel_ui::node::id(&key(m)));
        let last = self.world.last_map.as_deref();
        let last = last.and_then(|l| self.world.maps.iter().find(|m| m.path() == Some(l))).filter(shown);
        last.or_else(|| self.usual_map(self.world.maps.iter().filter(shown), 2..=2)).map_or(String::new(), key)
    }

    /// … and its picture.
    pub(crate) fn picture_at_first(&self) -> Option<wusel_ui::draw::Pic> {
        self.map_named(&self.map_at_first()).and_then(|m| m.path()).and_then(|p| self.pic(Picture::Map(p.into())))
    }

    /// Somebody has just handed over this map. In the menu of one game the maps for several have a tab of their own, so
    /// whoever looks for it finds it chosen, wherever they were before.
    pub fn map_added(&mut self, path: PathBuf) {
        self.at.maps.added = Some(path);
        self.show_added();
    }

    fn show_added(&mut self) {
        let is_it = |m: &&MapEntry| m.path().is_some() && m.path() == self.at.maps.added.as_deref();
        let Some(m) = self.world.maps.iter().find(is_it) else { return };
        let (name, single, whose) = (key(m), m.single_player, self.whose(m));
        self.at.maps.added = None;
        if !self.has_folders() {
            return;
        }
        let now = self.at.maps.of_four[WHOSE];
        if self.one_page() && now != 0 && now != whose {
            self.at.maps.of_four[WHOSE] = 0;
        }
        // (nobody knows yet whether it has one)
        self.at.maps.of_four[SEA] = 0;
        let of = if single { SINGLE } else { SEVERAL };
        let folder = if self.one_page() || !self.folders().contains(&OWN) { of } else { OWN };
        self.set_folder(folder);
        let list = &mut self.at.maps.list;
        (list.text, list.chosen, list.seen) = (String::new(), name, String::new());
        self.lists.borrow_mut().remove("map-list");
    }

    /// There may be more maps than before. (Nobody asks for the text of each that comes first for a
    /// moment.)
    pub(crate) fn maps_came(&mut self) {
        self.show_added();
        match self.world.maps_done {
            true => self.describe(),
            false => self.at.maps.list.at_first = self.map_at_first(),
        }
    }

    /// Ask for the text of the map somebody looks at, once.
    pub(crate) fn describe(&mut self) {
        self.at.maps.list.at_first = self.map_at_first();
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
            (What::Choose(n), "map-from") => {
                let now = &mut self.at.maps.of_four[WHOSE];
                *now = if n == now { 0 } else { (*n).min(OF_FOUR[WHOSE].1 - 1) };
            }
            (What::Choose(n), "map-sea") => self.at.maps.of_four[SEA] = (*n).min(OF_FOUR[SEA].1 - 1),
            (What::Press, "map-from" | "map-sea") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Text(t), "search") => self.at.maps.list.text = t.clone(),
            (What::Press, "sort:name" | "sort:players" | "sort:size") => {
                let by = ["sort:name", "sort:players", "sort:size"].iter().position(|s| *s == name).unwrap_or(0);
                // (once more: by name again)
                let (four, m) = (self.one_page(), &mut self.at.maps);
                (m.filter[SORT], m.of_four[FALLS]) = match m.filter[SORT] == by {
                    false => (by, 0),
                    // (there the other way round)
                    true if four => (by, 1 - m.of_four[FALLS]),
                    true => (0, 0),
                };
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
            (What::Press, "sources") if self.one_page() => self.open(ui, "map-sources"),
            (What::Press, "sources") => {
                (self.at.sources.tab, self.at.sources.list) = (sources::Tab::Of(Group::Maps), List::default());
                self.open(ui, "sources");
            }
            (What::Press, "edit" | "folder") => {
                let items = self.map_items();
                let chosen = self.chosen_row(&items, &self.at.maps.list);
                let Some(path) = chosen.and_then(|n| Some(self.map_named(&n)?.path()?.to_path_buf())) else { return };
                self.out(if name == "edit" { Out::EditMap(path) } else { Out::ShowFolder(path) });
            }
            (What::Press, "star" | "delete") => {
                let chosen = self.chosen_row(&self.map_items(), &self.at.maps.list);
                let Some(m) = chosen.and_then(|n| self.map_named(&n)) else { return };
                if name == "delete" {
                    let (title, then) = (self.cat(&m.name), self.deletes(m));
                    return then.into_iter().for_each(|out| self.ask_delete(ui, &title, Then::Do(vec![out])));
                }
                let Some(path) = m.path().and_then(|p| p.to_str()).map(String::from) else { return };
                let stars = &mut self.world.memory.stars;
                if !stars.remove(&path) {
                    stars.insert(path);
                }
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
            // (nothing to try once more or to report: the files are what is missing)
            let (title, source) = (self.cat(&m.name), tag(m.game));
            let text = self.tw("map-needs", &[("what", what)]);
            return self.no_files(ui, &title, text, source);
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
        // (whoever plays with another game's rules on it needs the files of the map's own game, too)
        if !self.world.installed(tag(m.game)) {
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{source}")))]), self.t("files-how"));
            let title = self.cat(&m.name);
            return self.no_files(ui, &title, text, &source);
        }
        self.take_map(path);
        self.open(ui, "free");
    }
}
