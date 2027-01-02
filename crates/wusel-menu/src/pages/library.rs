// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps and campaigns from the community. What has a free licence, or a yes of
//! whoever published it, is loaded from where that is; of the rest there is the
//! way to its page, and back with the file.

use super::List;
use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use std::{collections::BTreeMap, rc::Rc};
use wusel_catalog::SizeClass;
use wusel_input::{action::Action, seat::MAX_SEATS};
use wusel_ui::{
    node::{Sign, id},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Library {
    pub list: List,
    /// The group that is open; empty: none, the groups stand in the list like
    /// folders.
    pub group: String,
    /// Which choice of each of [`FILTERS`].
    pub filter: [usize; FILTERS.len()],
    /// Id of the only source whose maps are shown, on the page of our own menus. Empty: of all.
    pub from: String,
    /// By which column the page of our own menus is sorted, and from [`SORTS`] on the other way round.
    pub sort: usize,
}

/// The columns: name, who made it, players, size.
const SORTS: [&str; 4] = ["sort:name", "sort:by", "sort:players", "sort:size"];

/// The filters, with the number of their choices, "all" included.
pub(crate) const FILTERS: [(&str, usize); 5] = [("players", 7), ("size", 5), ("special", 5), ("state", 4), ("what", 4)];
/// Row of a group, and of the way back out of it.
const GROUP: &str = "folder:";
const LIST: &str = "library-list";

const KINDS: [OfferKind; 3] = [OfferKind::Map, OfferKind::Campaign, OfferKind::Data];
const PLAYERS: [Option<(u8, u8)>; 7] = [None, Some((1, 1)), Some((2, 2)), Some((3, 3)), Some((4, 4)), Some((5, 8)), Some((9, 255))];
const SIZES: [SizeClass; 4] = [SizeClass::Small, SizeClass::Medium, SizeClass::Large, SizeClass::Huge];

/// The name of a map without what its collector put around it for sorting: "B01-Kampf-der-Titanen-8er" is "Kampf der
/// Titanen", for the pack and the players stand beside it. Whatever is made in another way stays as it is ("RG8-014").
fn plain_name(title: &str) -> String {
    let Some((pack, name)) = title.split_once('-') else { return title.into() };
    let letters = pack.bytes().take_while(u8::is_ascii_uppercase).count();
    let is_pack = (1..=2).contains(&letters) && pack.len() == letters + 2 && pack.bytes().skip(letters).all(|b| b.is_ascii_digit());
    if !is_pack || !name.chars().any(char::is_alphabetic) {
        return title.into();
    }
    let players = |s: &str| s.strip_suffix("er").is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()));
    let name = name.rsplit_once('-').filter(|(_, end)| players(end)).map_or(name, |(name, _)| name);
    name.replace(['-', '_'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How many of them are on this computer.
fn here(maps: &[&Offer]) -> usize {
    maps.iter().filter(|i| matches!(i.state, OfferState::Here { .. })).count()
}

/// It is not here, and may be loaded by the game.
fn to_load(i: &Offer) -> bool {
    i.press && matches!(i.state, OfferState::Away | OfferState::Failed(_))
}

impl Menu {
    /// The groups stand in the list: nobody has opened one or looks for something.
    fn library_grouped(&self) -> bool {
        let l = &self.at.library;
        l.group.is_empty() && l.list.text.trim().is_empty() && l.filter == [0; FILTERS.len()]
    }

    pub(super) fn library_items(&self) -> Items {
        if self.one_page() {
            return self.library_columns();
        }
        let l = &self.at.library;
        let grouped = self.library_grouped();
        let mut items = self.kept(LIST, &l.list, || {
            let [players, size, special, state, what] = l.filter;
            let players = PLAYERS[players];
            let fits = |i: &&Offer| {
                let state = match (&i.state, state) {
                    (_, 0) => true,
                    (OfferState::Here { newer, .. }, n) => n == 1 || (n == 2 && *newer),
                    (_, n) => n == 3,
                };
                let kind = what == 0 || KINDS[what - 1] == i.kind;
                let special = match special {
                    1 => !i.scripted && !i.random && !i.single_player,
                    2 => i.scripted,
                    3 => i.random,
                    4 => i.single_player,
                    _ => true,
                };
                let room = players.is_none_or(|(from, to)| (from..=to).contains(&i.players)) && (size == 0 || i.class == Some(SIZES[size - 1]));
                let group = if grouped { i.group.is_empty() } else { l.group.is_empty() || i.group == l.group };
                let game = self.lists(&l.list, &i.tag);
                let mut words = vec![i.title.as_str(), i.site.as_str(), i.group.as_str(), i.collector.as_deref().unwrap_or_default()];
                words.extend(i.authors.iter().map(String::as_str));
                state && kind && special && room && group && game && Menu::fits(&l.list.text, &words)
            };
            let mut rows = Vec::new();
            if !l.group.is_empty() {
                rows.push(Item { sign: Some(Sign::Left), note: l.group.as_str().into(), ..Item::new(self.id(GROUP), &self.t("all-groups")) });
            }
            if grouped {
                rows.extend(self.library_groups().into_iter().map(|(name, all)| {
                    let note = self.tw("maps-count", &[("n", &all.len().to_string())]);
                    let pic = all.iter().find(|i| i.drawn).and_then(|i| self.pic(Picture::Offer(i.id.clone())));
                    let (badge, note) = (badge(&all[0].tag).into(), note.into());
                    let loading = all.iter().any(|i| matches!(i.state, OfferState::Loading(_)));
                    let progress = loading.then(|| here(&all) as f32 / all.len() as f32);
                    Item { badge, note, pic, progress, sign: Some(Sign::Layers), ..Item::new(self.id(&format!("{GROUP}{name}")), name) }
                }));
            }
            rows.extend(self.world.library.iter().filter(fits).map(|i| self.library_row(i)));
            rows
        });
        // (the groups stand before the maps)
        items.sorted = !grouped && l.group.is_empty();
        items
    }

    /// By which column, and whether the largest comes first (as on the page of the maps).
    fn library_order(&self) -> (usize, bool) {
        let n = self.at.library.sort;
        (n % SORTS.len(), (n % SORTS.len() > 1) != (n >= SORTS.len()))
    }

    /// The maps of the page of our own menus: a plain list with columns, of one source, one group or all.
    fn library_columns(&self) -> Items {
        let l = &self.at.library;
        let (by, falls) = self.library_order();
        let mut items = self.kept(LIST, &l.list, || {
            let fits = |i: &&Offer| {
                // (it is found by both of its names)
                let name = plain_name(&i.title);
                let mut words = vec![&*name, i.title.as_str(), i.site.as_str(), i.group.as_str(), i.collector.as_deref().unwrap_or_default()];
                words.extend(i.authors.iter().map(String::as_str));
                let from = if l.from.is_empty() { i.kind == OfferKind::Map } else { i.from.as_ref() == Some(&l.from) };
                let room = PLAYERS[l.filter[0]].is_none_or(|(from, to)| (from..=to).contains(&i.players));
                from && room && self.lists(&l.list, &i.tag) && (l.group.is_empty() || i.group == l.group) && Menu::fits(&l.list.text, &words)
            };
            let mut all: Vec<&Offer> = self.world.library.iter().filter(fits).collect();
            all.sort_by_cached_key(|i| plain_name(&i.title).to_lowercase());
            match by {
                // (those whose maker nobody knows at the end)
                1 => all.sort_by_cached_key(|i| (i.authors.is_empty(), i.authors.join(", ").to_lowercase())),
                2 => all.sort_by_key(|i| i.players),
                3 => all.sort_by_key(|i| i.bytes),
                _ => {}
            }
            if falls {
                all.reverse();
            }
            all.into_iter().map(|i| self.library_columns_of(i)).collect()
        });
        items.sorted = by == 0;
        let names = [("maps-name", 0.0), ("map-source-by", 150.0), ("filter-sort-1", 75.0), ("filter-sort-2", 90.0)];
        let head = |(n, (name, wide)): (usize, (&str, f32))| Head { id: self.id(SORTS[n]), name: self.t(name).into(), wide, sorts: by == n, falls: by == n && falls };
        items.titles = names.into_iter().enumerate().map(head).collect();
        items
    }

    fn library_columns_of(&self, i: &Offer) -> Item {
        let bytes = if i.bytes > 0 && i.press { self.megabytes(i.bytes) } else { String::new() };
        let players = if i.players > 0 { i.players.to_string() } else { String::new() };
        Item { name: plain_name(&i.title).into(), cells: vec![i.authors.join(", ").into(), players.into(), bytes.into()].into(), pic: None, ..self.library_row(i) }
    }

    /// The single maps in our own menus, each with a button of its own: most often those of one source of the page "Download maps".
    fn single_maps(&self) -> Page {
        let l = &self.at.library;
        let items = self.library_items();
        let source = self.world.sources.iter().find(|s| s.id == l.from);
        let count = items.items.len().to_string();
        let count = match source {
            Some(s) => self.tw("singles-of", &[("n", &count), ("name", &s.name)]),
            None => self.tw("maps-count", &[("n", &count)]),
        };
        let players = (0..PLAYERS.len()).map(|n| if n == 0 { self.t("singles-players") } else { self.t(&format!("singles-players-{n}")) }).collect();
        let mut p = Page::new("library", "library", &self.t("singles"))
            .note(&self.state(&self.world.library_state, "library-reading").unwrap_or(count))
            .with("filter", Body::Pick(self.pick("library-players", "", players, l.filter[0])));
        // (packs that somebody has put together, if there are several)
        let groups = self.library_groups();
        if groups.len() > 1 {
            let names = std::iter::once(self.t("maps-from-0")).chain(groups.keys().map(|g| g.to_string())).collect();
            let at = groups.keys().position(|g| **g == *l.group).map_or(0, |n| n + 1);
            p = p.with("group", Body::Pick(self.pick("library-group", "", names, at)));
        }
        p = p.with("search", self.search("search", &l.list.text, "singles-search"));
        let shown: Vec<&Offer> = items.items.iter().filter_map(|i| self.library_named(&self.name_of(i.id))).collect();
        // (all at once only of a pack: for all of them there is a button at their source)
        let bytes: u64 = shown.iter().filter(|i| to_load(i)).map(|i| i.bytes).sum();
        let all = match () {
            _ if !l.group.is_empty() && shown.iter().any(|i| matches!(i.state, OfferState::Loading(_))) => Some(self.small("stop-all", "stop-loading", None)),
            _ if !l.group.is_empty() && bytes > 0 => {
                Some(Item { name: self.tw("download-all", &[("size", &self.megabytes(bytes))]).into(), ..self.small("download-all", "download", None) })
            }
            _ if self.world.library.is_empty() || matches!(self.world.library_state, Net::Failed(_)) => Some(self.small("again", "look-again", None)),
            _ => None,
        };
        if let Some(all) = all {
            p = p.with("more", self.small_items("library-more", vec![all]));
        }
        let seen = self.seen_row(&items, &l.list).and_then(|n| self.library_named(&n));
        let chosen = self.chosen_row(&items, &l.list).and_then(|n| self.library_named(&n));
        let Some(i) = seen else {
            let (title, text) = match (&self.world.library_state, self.world.library.is_empty()) {
                (Net::Busy, true) => ("library-reading", "library-reading-text"),
                (_, true) => ("library-none", "library-none-text"),
                _ => ("no-hits", "singles-no-hits-text"),
            };
            return p.with("story", self.empty(title, text)).first("search");
        };
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        p = p.with("list", Body::Items(items)).with("story", self.library_told(i)).first(first);
        if !i.text.trim().is_empty() {
            p.aside.push(self.small("behind:story", "maps-text", None));
        }
        if i.drawn {
            p.aside.push(self.small("behind:land", "maps-large", None));
        }
        if let Some(c) = chosen {
            let titled = |item: Item| Item { help: c.title.as_str().into(), ..item };
            let mut act = vec![titled(match &c.state {
                OfferState::Away | OfferState::Failed(_) => self.main("download", if c.kind == OfferKind::Map { "single-load" } else { "download" }, Some(Sign::Down)),
                OfferState::Loading(_) => self.main("cancel", "stop-loading", Some(Sign::Cross)),
                OfferState::Linked => self.main("page", "open-page", Some(Sign::Globe)),
                OfferState::Here { .. } => self.main("play", if c.kind == OfferKind::Map { "single-show" } else { "source-play" }, None),
            })];
            if matches!(c.state, OfferState::Here { own: false, .. }) {
                act.push(self.small("remove", "remove-again", Some(Sign::Cross)));
            }
            if !self.library_rest(c).is_empty() {
                act.push(self.small("behind:library-rest", "presets-other", None));
            }
            p = p.with("act", Body::Items(Items::new("library-act", act)));
        }
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// First the facts, then what its maker tells.
    fn library_told(&self, i: &Offer) -> Body {
        let by = if i.authors.is_empty() { self.t("author-unknown") } else { self.tw("by", &[("name", &i.authors.join(", "))]) };
        let licence = i.licence.as_ref().map_or_else(|| self.t("licence-none"), |l| self.tw("licence", &[("name", l)]));
        let bytes = if i.bytes > 0 { self.megabytes(i.bytes) } else { String::new() };
        let mut facts = vec![Menu::line(&[&self.library_size(i), &bytes]), Menu::line(&[&by, &self.tw("from-site", &[("site", &i.site)])]), licence];
        match &i.state {
            OfferState::Failed(why) => facts.insert(0, self.tw("download-failed", &[("why", why)])),
            OfferState::Linked => facts.push(self.tw("only-linked", &[("button", &self.t(self.hand_way().1))])),
            _ => {}
        }
        facts.extend(i.source.as_ref().map(|s| self.tw("source-code", &[("page", s)])));
        let text = format!("{}\n\n{}", plain(&facts.join("\n")), plain(&i.text));
        let pic = if i.drawn { self.pic(Picture::Offer(i.id.clone())) } else { None };
        Body::Story { title: plain_name(&i.title).into(), text: text.trim().into(), pic }
    }

    /// What is seldom done with one of them.
    fn library_rest(&self, i: &Offer) -> Vec<Item> {
        let mut rest = Vec::new();
        match &i.state {
            OfferState::Linked => {
                let (name, key, sign) = self.hand_way();
                rest.push(self.small(name, key, Some(sign)));
                rest.extend(self.collection_acts(i));
                rest.dedup_by_key(|i| i.id);
                return rest;
            }
            OfferState::Here { newer: true, .. } if i.press => rest.push(self.small("download", "update-it", Some(Sign::Up))),
            _ => {}
        }
        rest.push(self.small("page", "open-page", Some(Sign::Globe)));
        rest
    }

    /// The same as a sheet, for the one that is chosen.
    pub(crate) fn library_rest_sheet(&self) -> Option<Page> {
        let chosen = self.chosen_row(&self.library_items(), &self.at.library.list);
        let i = self.library_named(&chosen?)?;
        let rest = self.library_rest(i);
        let first = rest.first()?.id;
        Some(Page::new("behind", "behind", &i.title).with("act", self.small_items("library-rest", rest)).first(first))
    }

    /// The groups of the chosen game with their maps, by name.
    fn library_groups(&self) -> BTreeMap<&str, Vec<&Offer>> {
        let mut out: BTreeMap<&str, Vec<&Offer>> = BTreeMap::new();
        let from = |i: &&Offer| self.at.library.from.is_empty() || i.from.as_ref() == Some(&self.at.library.from);
        for i in self.world.library.iter().filter(from).filter(|i| !i.group.is_empty() && self.lists(&self.at.library.list, &i.tag)) {
            out.entry(&i.group).or_default().push(i);
        }
        out
    }

    fn library_size(&self, i: &Offer) -> String {
        match i.kind {
            OfferKind::Campaign => return self.tw("missions-count", &[("n", &i.missions.to_string())]),
            OfferKind::Data => return self.t("free-game"),
            OfferKind::Pictures => return self.t("sources-pictures"),
            OfferKind::Map => {}
        }
        let players = self.tw("map-players", &[("n", &i.players.to_string())]);
        let size = if i.size.0 > 0 { self.size(i.size.0, i.size.1) } else { String::new() };
        Menu::line(&[&players, &size])
    }

    fn library_row(&self, i: &Offer) -> Item {
        let row = Item {
            badge: self.badge_of(&i.tag).into(),
            map: i.kind == OfferKind::Map,
            pic: if i.drawn { self.pic(Picture::Offer(i.id.clone())) } else { None },
            ..Item::new(self.id(&format!("item:{}", i.id)), &i.title)
        };
        let note = self.library_size(i);
        match &i.state {
            OfferState::Away => Item { note: note.into(), ..row },
            OfferState::Linked => Item { note: note.into(), sign: Some(Sign::Globe), ..row },
            OfferState::Loading(part) => {
                let note = self.tw("loading-part", &[("part", &format!("{:.0}", part * 100.0))]);
                Item { note: note.into(), progress: Some(*part), ..row }
            }
            OfferState::Here { newer, .. } => {
                let note = if *newer { self.t("newer") } else { note };
                Item { note: note.into(), sign: Some(if *newer { Sign::Up } else { Sign::Check }), ..row }
            }
            OfferState::Failed(_) => Item { note: self.t("failed").into(), sign: Some(Sign::Cross), ..row },
        }
    }

    fn library_named(&self, name: &str) -> Option<&Offer> {
        let id = name.strip_prefix("item:")?;
        self.world.library.iter().find(|i| i.id == id)
    }

    pub fn megabytes(&self, bytes: u64) -> String {
        match bytes {
            0..0x1_9000 => format!("{} KB", bytes.div_ceil(1 << 10)),
            0x1_9000..0x4000_0000 => self.decimal(&format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)),
            _ => self.decimal(&format!("{:.1} GB", bytes as f64 / (1 << 30) as f64)),
        }
    }

    pub(crate) fn library(&self) -> Page {
        if self.one_page() {
            return self.single_maps();
        }
        let l = &self.at.library;
        let items = self.library_items();
        let (game, _) = self.game_tabs(&l.list.game, |t| self.world.library.iter().any(|i| i.tag == t));
        // (a filter that finds nothing anyway is in the way)
        let special = l.filter[2] > 0 || self.world.library.iter().any(|i| i.scripted || i.random || i.single_player);
        let filters = FILTERS.iter().enumerate().filter(|(_, f)| f.0 != "special" || special).map(|(n, (name, count))| {
            let names = (0..*count).map(|c| self.t(&format!("filter-{name}-{c}")).into()).collect();
            let value = Value::Choice { names, at: l.filter[n] };
            Entry { changed: l.filter[n] > 0, ..Entry::new(self.id(&format!("filter:{name}")), &self.t(&format!("filter-{name}")), "", value) }
        });
        let mut p = Page::new("library", "library", &self.t("library"))
            .with("game", Body::Pick(game))
            .with("search", self.search("search", &l.list.text, "search"))
            .with("filter", Body::Options(filters.collect::<Vec<_>>().into()));
        let note = self.state(&self.world.library_state, "library-reading");
        let count = if self.library_grouped() {
            self.world.library.iter().filter(|i| self.lists(&l.list, &i.tag)).count()
        } else {
            // (without the way back out of a group)
            items.items.len() - usize::from(!l.group.is_empty())
        };
        p = p.note(&note.unwrap_or_else(|| self.tw("maps-count", &[("n", &count.to_string())])));
        if self.world.library.iter().any(|i| !i.group.is_empty()) || matches!(self.world.library_state, Net::Failed(_)) {
            p = p.with("more", self.small_items("library-more", vec![self.small("again", "look-again", None)]));
        }
        let (row, row_chosen) = (self.seen_row(&items, &l.list), self.chosen_row(&items, &l.list));
        let of = |row: &Option<Rc<str>>| row.as_deref().and_then(|n| self.library_named(n));
        let (seen, chosen) = (of(&row), of(&row_chosen));
        let Some(i) = seen else {
            if let Some(name) = row.as_deref().and_then(|n| n.strip_prefix(GROUP)) {
                return self.library_group(p, items, name, row_chosen.as_deref().unwrap_or_default());
            }
            let (title, text) = match (&self.world.library_state, self.world.library.is_empty()) {
                (Net::Busy, true) => ("library-reading", "library-reading-text"),
                (_, true) => ("library-none", "library-none-text"),
                _ => ("no-hits", "no-hits-text"),
            };
            return p.with("story", self.empty(title, text)).first("search");
        };
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        p = p.with("list", Body::Items(items)).first(first);
        let by = if i.authors.is_empty() { self.t("author-unknown") } else { self.tw("by", &[("name", &i.authors.join(", "))]) };
        let licence = i.licence.as_ref().map_or_else(|| self.t("licence-none"), |l| self.tw("licence", &[("name", l)]));
        let size = if i.bytes > 0 { self.megabytes(i.bytes) } else { String::new() };
        let date = i.date.clone().unwrap_or_default();
        let mut lines = vec![by, Menu::line(&[&self.library_size(i), &size, &date]), self.tw("from-site", &[("site", &i.site)]), self.library_collected(&i.group, i), licence];
        lines.extend(i.source.as_ref().map(|s| self.tw("source-code", &[("page", s)])));
        match &i.state {
            OfferState::Failed(why) => lines.insert(0, self.tw("download-failed", &[("why", why)])),
            OfferState::Linked => lines.push(self.tw("only-linked", &[("button", &self.t(self.hand_way().1))])),
            // the file on the disk may have another name
            OfferState::Here { map: Some(path), own: true, .. } => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                lines.insert(0, self.tw("there-as", &[("name", &name)]));
            }
            _ => {}
        }
        lines.retain(|l| !l.is_empty());
        let text = format!("{}\n\n{}", plain(&lines.join("\n")), plain(&i.text));
        let pic = if i.drawn { self.pic(Picture::Offer(i.id.clone())) } else { None };
        p = p.with("story", Body::Story { title: i.title.as_str().into(), text: text.trim().into(), pic });
        if let Some(c) = chosen {
            let titled = |item: Item| if item.help.is_empty() { Item { help: c.title.as_str().into(), ..item } } else { item };
            let mut act = Vec::new();
            match &c.state {
                OfferState::Away | OfferState::Failed(_) => act.push(titled(self.main("download", "download", Some(Sign::Down)))),
                OfferState::Loading(_) => act.push(titled(self.main("cancel", "stop-loading", Some(Sign::Cross)))),
                OfferState::Linked => {
                    let mut ways = self.there_and_back(true, &c.id).into_iter();
                    act.extend(ways.next().map(titled));
                    act.extend(ways);
                    act.extend(self.collection_acts(c));
                }
                OfferState::Here { newer, own, .. } => {
                    if !matches!(c.kind, OfferKind::Data | OfferKind::Pictures) {
                        act.push(titled(self.main("play", "play", Some(Sign::Flag))));
                    }
                    if *newer && c.press {
                        act.push(self.small("download", "update-it", Some(Sign::Up)));
                    }
                    if !own {
                        act.push(self.small("remove", "remove", Some(Sign::Cross)));
                    }
                }
            }
            if c.state != OfferState::Linked {
                act.push(self.small("page", "open-page", Some(Sign::Globe)));
            }
            p = p.with("act", Body::Items(Items::new("library-act", act)));
        }
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// The source it is from, if it is one we know.
    fn offer_source(&self, i: &Offer) -> Option<&Source> {
        self.world.sources.iter().find(|s| i.from.as_ref() == Some(&s.id))
    }

    /// Id of the source of what is chosen, for a file that is handed over now.
    pub(super) fn offer_from(&self) -> Option<String> {
        let chosen = self.chosen_row(&self.library_items(), &self.at.library.list)?;
        let group = chosen.strip_prefix(GROUP).map(|g| if g.is_empty() { self.at.library.group.as_str() } else { g });
        let offer = match group {
            Some(g) => self.world.library.iter().find(|i| i.group == g),
            None => self.library_named(&chosen),
        };
        offer.filter(|i| !i.press)?.from.clone()
    }

    /// What else there is to do with what is only on its page: another way to
    /// hand it over, and all maps of its collection at once.
    fn collection_acts(&self, i: &Offer) -> Vec<Item> {
        let mut act = Vec::new();
        if self.can_look() && self.world.can.files {
            act.push(self.small("file", "hand-file", Some(Sign::Plus)));
        }
        if self.offer_source(i).is_some_and(|s| s.listed && s.page.is_some()) {
            act.push(self.small("collection", "whole-collection", Some(Sign::Layers)));
        }
        act
    }

    /// Other maps are there, or the same ones in another state. Whoever is at the top of the list, as
    /// everybody who has just come here, stays at its top: the maps from the web arrive a little later.
    pub fn set_library(&mut self, ui: &mut Ui, offers: Vec<Offer>) {
        let l = &self.at.library;
        let top = self.page() == "library" && l.group.is_empty() && {
            let items = self.library_items();
            let first = items.items.first().map(|i| self.name_of(i.id));
            [&l.list.chosen, &l.list.seen].iter().all(|n| n.is_empty() || first.as_ref().is_some_and(|f| **f == **n))
        };
        let new = offers.len() != self.world.library.len();
        self.world.library = offers;
        if !top || !new {
            return;
        }
        self.at.library.list.chosen.clear();
        self.at.library.list.seen.clear();
        self.refresh(ui);
        for seat in 0..MAX_SEATS {
            if ui.focused(seat).is_some_and(|s| s.id == id(LIST)) {
                ui.focus(seat, LIST, 0);
            }
        }
    }

    /// The group a map is in, and who put it together.
    fn library_collected(&self, group: &str, i: &Offer) -> String {
        let by = i.collector.as_ref().map_or_else(String::new, |c| self.tw("collected-by", &[("name", c)]));
        Menu::line(&[group, &by])
    }

    /// The page while somebody is at a group, or at the way out of it (no name).
    /// `chosen`: the row the button is for.
    fn library_group(&self, p: Page, items: Items, name: &str, chosen: &str) -> Page {
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        let open = if name.is_empty() { self.at.library.group.as_str() } else { name };
        let groups = self.library_groups();
        let maps = groups.get(open).map_or(&[][..], Vec::as_slice);
        let here = here(maps);
        let mut lines = vec![self.tw("maps-count", &[("n", &maps.len().to_string())])];
        if let Some(i) = maps.first() {
            lines.extend([self.library_collected("", i), self.tw("from-site", &[("site", &i.site)])]);
        }
        lines.push(if here > 0 { self.tw("group-here", &[("n", &here.to_string())]) } else { String::new() });
        lines.retain(|l| !l.is_empty());
        let pic = maps.iter().find(|i| i.drawn).and_then(|i| self.pic(Picture::Offer(i.id.clone())));
        let mut act = match chosen.strip_prefix(GROUP) {
            Some("") => vec![self.main("all-groups", "all-groups", Some(Sign::Left))],
            Some(name) => vec![Item { note: name.into(), ..self.main("open-group", "open-group", Some(Sign::Layers)) }],
            None => Vec::new(),
        };
        let before = act.len();
        if maps.iter().any(|i| matches!(i.state, OfferState::Loading(_))) {
            act.push(self.small("stop-all", "stop-loading", Some(Sign::Cross)));
        } else {
            let bytes: u64 = maps.iter().filter(|i| to_load(i)).map(|i| i.bytes).sum();
            if bytes > 0 {
                let name = self.tw("download-all", &[("size", &self.megabytes(bytes))]);
                act.push(Item { name: name.into(), ..self.small("download-all", "download", Some(Sign::Down)) });
            }
        }
        if let Some(i) = maps.iter().find(|i| i.state == OfferState::Linked) {
            let (name, key, sign) = self.hand_way();
            let loads = act.len() > before;
            act.push(self.small(name, key, Some(sign)));
            // (a phone has no room for all of them; those stand at each map, too)
            if !loads {
                act.extend(self.collection_acts(i));
            }
        }
        p.with("list", Body::Items(items))
            .first(first)
            .with("story", Body::Story { title: open.into(), text: plain(&lines.join("\n")).into(), pic })
            .with("act", Body::Items(Items::new("library-act", act)))
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Search, &self.t("search"))
    }

    /// All of a pack that the list shows, as its button says how much that is: not before somebody has said yes.
    fn ask_for_group(&mut self, ui: &mut Ui) {
        let items = self.library_items();
        let shown = items.items.iter().filter_map(|i| self.library_named(&self.name_of(i.id))).filter(|i| to_load(i));
        let (mut bytes, mut all) = (0, Vec::new());
        for i in shown {
            bytes += i.bytes;
            all.push(Out::Download(i.id.clone()));
        }
        if all.is_empty() {
            return;
        }
        let l = &self.at.library;
        let mut lines = Vec::new();
        if let Some(s) = self.world.sources.iter().find(|s| s.id == l.from) {
            let who = if s.people.is_empty() { self.t("map-source-many") } else { s.people.join(", ") };
            lines.push(self.tw("map-source-made", &[("name", &who)]));
            lines.extend(s.page.as_ref().map(|p| self.tw("map-source-from", &[("site", p)])));
        }
        lines.extend([self.tw("maps-count", &[("n", &all.len().to_string())]), self.tw("map-source-bytes", &[("size", &self.megabytes(bytes))]), self.t("map-source-any-time")]);
        let mut q = self.question("", "", &["download-not", "download"]);
        (q.title, q.text) = (self.tw("download-ask", &[("name", &l.group)]), lines.join("\n"));
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(all)));
    }

    /// Loads all maps of the group that is chosen or open, or stops that.
    fn load_group(&mut self, start: bool) {
        let row = self.chosen_row(&self.library_items(), &self.at.library.list).unwrap_or_default();
        let name = row.strip_prefix(GROUP).filter(|n| !n.is_empty()).unwrap_or(&self.at.library.group).to_string();
        let game = self.game_of(&self.at.library.list).to_string();
        let mut ids = Vec::new();
        for i in self.world.library.iter_mut().filter(|i| !name.is_empty() && i.group == name && (game.is_empty() || i.tag == game)) {
            if start && to_load(i) {
                // the page shows it at once
                i.state = OfferState::Loading(0.0);
                ids.push(i.id.clone());
            } else if !start && matches!(i.state, OfferState::Loading(_)) {
                ids.push(i.id.clone());
            }
        }
        for id in ids {
            self.out(if start { Out::Download(id) } else { Out::StopDownload(id) });
        }
    }

    pub(super) fn load_offer(&mut self, id: String) {
        // the page shows it at once
        if let Some(x) = self.world.library.iter_mut().find(|x| x.id == id) {
            x.state = OfferState::Loading(0.0);
        }
        self.out(Out::Download(id));
    }

    /// No name: back to all of them.
    pub(crate) fn open_group(&mut self, ui: &mut Ui, name: &str) {
        let first = self.library_groups().get(name).and_then(|maps| maps.first()).map(|i| format!("item:{}", i.id));
        let l = &mut self.at.library;
        // at its first map, or back at the group somebody comes from
        l.list.chosen = first.unwrap_or_else(|| format!("{GROUP}{}", l.group));
        l.list.seen.clear();
        l.group = name.into();
        self.refresh(ui);
        // (whoever goes from row to row goes on from there)
        let at = self.library_items().chosen.unwrap_or(0);
        for seat in 0..MAX_SEATS {
            if ui.steps(seat) {
                ui.focus(seat, LIST, at);
            }
        }
    }

    pub(crate) fn on_library(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let (_, tags) = self.game_tabs("", |t| self.world.library.iter().any(|i| i.tag == t));
                self.at.library.list.game = tags.get(*n).copied().unwrap_or("").into();
                self.at.library.group.clear();
            }
            (What::Text(t), "search") => self.at.library.list.text = t.clone(),
            (What::Choose(n), _) if name.starts_with("filter:") => {
                if let Some(f) = FILTERS.iter().position(|f| f.0 == &name[7..]) {
                    self.at.library.filter[f] = (*n).min(FILTERS[f].1 - 1);
                }
            }
            (What::Press, "downloads") => {
                self.look_in_downloads();
                self.open(ui, "sources");
            }
            (What::Press, "file") => {
                let source = self.offer_from();
                self.out(Out::ChooseFile(source));
            }
            (What::Press, "collection") => {
                let from = self.offer_from();
                let page = self.world.sources.iter().find(|s| from.as_ref() == Some(&s.id)).and_then(|s| s.page.clone());
                if let Some(page) = page {
                    self.at.sources.visited = from.unwrap_or_default();
                    self.out(Out::Web(page));
                }
            }
            (What::Press, "again") => self.out(Out::Offers(true)),
            // (only in our own menus)
            (What::Choose(n), "library-players") => self.at.library.filter[0] = (*n).min(PLAYERS.len() - 1),
            (What::Press, "library-group" | "library-players") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "library-group") => {
                self.at.library.group = n.checked_sub(1).and_then(|n| self.library_groups().keys().nth(n).map(|g| g.to_string())).unwrap_or_default();
                self.at.library.list.chosen.clear();
                self.at.library.list.seen.clear();
            }
            (What::Press, _) if SORTS.contains(&name) => {
                let by = SORTS.iter().position(|s| *s == name).unwrap_or(0);
                let now = &mut self.at.library.sort;
                *now = if *now % SORTS.len() == by { (*now + SORTS.len()) % (2 * SORTS.len()) } else { by };
            }
            (What::Press, "download-all") if self.one_page() => self.ask_for_group(ui),
            (What::Press, "download-all") => self.load_group(true),
            (What::Press, "stop-all") => self.load_group(false),
            (What::Press, "all-groups") => self.open_group(ui, ""),
            (What::Press, "open-group") => {
                let row = self.chosen_row(&self.library_items(), &self.at.library.list);
                if let Some(group) = row.as_deref().and_then(|n| n.strip_prefix(GROUP)) {
                    self.open_group(ui, group);
                }
            }
            (What::Press, _) if name.starts_with(GROUP) => self.open_group(ui, &name[GROUP.len()..]),
            (What::Press, _) => {
                let items = self.library_items();
                let mut name = name;
                if name.starts_with("item:") {
                    if !self.choose_row("library", &items, name) {
                        return;
                    }
                    // the same as the button
                    name = "";
                }
                let Some(i) = self.chosen_row(&items, &self.at.library.list).and_then(|n| self.library_named(&n)).cloned() else {
                    return;
                };
                match (name, &i.state) {
                    // (its page is open already)
                    ("", OfferState::Linked) if self.at.sources.visited == i.id => {
                        let way = self.hand_way().0;
                        self.on_library(ui, e, way);
                    }
                    ("page", _) | ("", OfferState::Linked) => {
                        if i.state == OfferState::Linked {
                            self.at.sources.visited = i.id;
                        }
                        self.out(Out::Web(i.page));
                    }
                    ("remove", _) => {
                        let mut q = self.question("ask-remove", "", &["no", "remove"]);
                        q.text = self.tw("ask-remove-text", &[("name", &i.title)]);
                        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Remove(i.id)])));
                    }
                    ("" | "download", OfferState::Away | OfferState::Failed(_)) | ("download", OfferState::Here { .. }) => {
                        self.load_offer(i.id);
                    }
                    ("cancel", OfferState::Loading(_)) => self.out(Out::StopDownload(i.id)),
                    ("" | "play", OfferState::Here { .. }) if matches!(i.kind, OfferKind::Data | OfferKind::Pictures) => {}
                    ("" | "play", OfferState::Here { map: Some(path), .. }) if self.one_page() && self.world.maps.iter().any(|m| m.path() == Some(path)) => {
                        // (among all maps, whatever was looked for there)
                        self.at.maps.list = List { chosen: format!("map:{}", path.display()), ..List::default() };
                        (self.at.maps.filter, self.at.maps.of_four, self.at.maps.origin) = Default::default();
                        self.open(ui, "maps");
                    }
                    ("" | "play", OfferState::Here { map, .. }) => match map {
                        Some(path) => {
                            let game = wusel_match::GameId::ALL.into_iter().find(|g| tag(*g) == i.tag);
                            self.play_on(ui, game, path.clone(), &i.title);
                        }
                        None => {
                            self.at.campaigns.game = i.tag.clone();
                            (self.at.pack, self.at.lessons) = (None, false);
                            self.open(ui, "campaigns");
                        }
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[test]
fn names_without_the_collectors_marks() {
    let all = [
        ("B01-Kampf-der-Titanen-8er", "Kampf der Titanen"),
        ("M03-SF_Welteroberungsmetzel-Remaster-2er", "SF Welteroberungsmetzel Remaster"),
        ("BM01-Q-Wegelagerer-4er", "Q Wegelagerer"),
        ("SZ02-WM2006-Metzelchen", "WM2006 Metzelchen"),
        ("RG8-014", "RG8-014"),
        ("TM2022-045", "TM2022-045"),
        ("Aeneas", "Aeneas"),
    ];
    all.iter().for_each(|(title, name)| assert_eq!(plain_name(title), *name));
}
