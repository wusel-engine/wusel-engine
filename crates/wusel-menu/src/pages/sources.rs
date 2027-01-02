// SPDX-License-Identifier: GPL-3.0-or-later

//! Games and add-ons: everything the program can use, whose it is, where it
//! is found and what of it is here. What people have loaded themselves they
//! hand over here, too.

use super::{List, TAGS};
use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_catalog::Campaign;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Sources {
    pub list: List,
    pub tab: Tab,
    /// Id of a source or a map whose page is open in the browser: next they
    /// have the file.
    pub visited: String,
}

/// Parts of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Games,
    Of(Group),
    /// What we found among the player's downloads.
    Downloads,
}

/// What a row of the list is about.
enum Row<'a> {
    Game(GameFiles),
    Copy(&'a GameCopy),
    Source(&'a Source),
    /// One of several things of a source.
    Part(&'a Source, &'a Here),
    Found(usize, &'a Found),
}

impl Menu {
    fn source_tabs(&self) -> Vec<(Tab, &'static str)> {
        let all = [
            (Tab::Games, "sources-games"),
            (Tab::Of(Group::Pictures), "sources-pictures"),
            (Tab::Of(Group::Sounds), "sources-sounds"),
            (Tab::Of(Group::Maps), "sources-maps"),
            (Tab::Of(Group::Campaigns), "sources-campaigns"),
            (Tab::Of(Group::AddOns), "sources-add-ons"),
            (Tab::Downloads, "sources-found"),
        ];
        let shown = |t: Tab| match t {
            Tab::Games => true,
            Tab::Of(g) => self.of_tab(g).next().is_some(),
            Tab::Downloads => self.world.downloads.looked,
        };
        all.into_iter().filter(|t| shown(t.0)).collect()
    }

    /// The part that is open, as far as it is there.
    fn source_tab(&self) -> Tab {
        let at = self.at.sources.tab;
        if self.source_tabs().iter().any(|t| t.0 == at) { at } else { Tab::Games }
    }

    fn of_tab(&self, group: Group) -> impl Iterator<Item = &Source> {
        self.world.sources.iter().filter(move |s| s.group == group && (s.games.is_empty() || s.games.iter().any(|t| self.world.offers(t))))
    }

    fn copies_of<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = (usize, &'a GameCopy)> {
        self.world.copies.iter().enumerate().filter(move |(_, c)| c.tag == tag)
    }

    fn source_items(&self) -> Items {
        let l = &self.at.sources.list;
        self.kept("source-list", l, || match self.source_tab() {
            Tab::Games => self.tags().flat_map(|t| {
                let copies = self.copies_of(t).map(|(n, c)| self.copy_row(n, c));
                // (one copy says everything about itself in the game's row)
                let copies: Vec<_> = copies.collect();
                std::iter::once(self.game_row(t)).chain(if copies.len() > 1 { copies } else { Vec::new() })
            }).collect(),
            Tab::Of(group) => {
                let game = self.game_of(l);
                let fits = |s: &&Source| game.is_empty() || s.games.is_empty() || s.games.iter().any(|t| t == game);
                let mut all: Vec<&Source> = self.of_tab(group).filter(fits).collect();
                // what is here comes first
                all.sort_by_key(|s| s.here.is_empty() && !s.built_in);
                all.into_iter().flat_map(|s| {
                    let parts = s.here.iter().filter(|_| s.here.len() > 1).map(|h| self.part_row(h));
                    std::iter::once(self.source_row(s)).chain(parts.collect::<Vec<_>>())
                }).collect()
            }
            Tab::Downloads => self.world.downloads.files.iter().enumerate().map(|(n, f)| self.found_row(n, f)).collect(),
        })
    }

    /// "312 maps", or nothing.
    fn maps_of(&self, n: usize) -> String {
        if n == 0 { String::new() } else { self.tw("maps-count", &[("n", &n.to_string())]) }
    }

    fn copy_row(&self, n: usize, c: &GameCopy) -> Item {
        let (note, sign) = match () {
            _ if c.lacks.is_some() => (self.t("files-problem"), Some(Sign::Cross)),
            _ if c.used => (self.t("copy-used"), Some(Sign::Check)),
            _ => (self.t("copy-other"), None),
        };
        let folder = c.folder.file_name().unwrap_or(c.folder.as_os_str()).to_string_lossy();
        // two of one edition are told apart by their folders
        let alone = self.world.copies.iter().filter(|x| (&x.tag, &x.edition) == (&c.tag, &c.edition)).count() < 2;
        let name = match () {
            _ if c.edition.is_empty() => folder.into_owned(),
            _ if alone => c.edition.clone(),
            _ => format!("{} ({folder})", c.edition),
        };
        Item { note: note.into(), badge: badge(&c.tag).into(), sign, rank: Rank::Small, ..Item::new(self.id(&format!("copy:{n}")), &name) }
    }

    fn source_row(&self, s: &Source) -> Item {
        let maps = s.here.iter().map(|h| h.maps).sum();
        let mut progress = None;
        let (note, sign) = match () {
            _ if s.built_in => (self.t("built-in"), Sign::Check),
            _ if s.busy.is_some() => {
                progress = s.busy;
                (self.t("handing"), Sign::Down)
            }
            _ if s.waits.is_some() => (self.t(if s.waits == Some(Waits::ForFile) { "waits-short" } else { "no-room-short" }), Sign::Down),
            _ if s.here.is_empty() => (self.t("source-away"), if s.press { Sign::Down } else { Sign::Globe }),
            _ if s.here.iter().all(|h| h.gone) => (self.t("source-gone"), Sign::Cross),
            _ if !s.on => (self.t("source-off"), Sign::Lock),
            _ if s.newer > 0 => (self.t("newer"), Sign::Up),
            _ if maps > 0 => (self.maps_of(maps), Sign::Check),
            _ => (self.t("source-here"), Sign::Check),
        };
        let games: Vec<&str> = s.games.iter().map(|t| badge(t)).collect();
        let badge = if games.len() == 1 { games[0] } else { "" };
        Item { note: note.into(), badge: badge.into(), progress, sign: Some(sign), ..Item::new(self.id(&format!("source:{}", s.id)), &s.name) }
    }

    fn part_row(&self, h: &Here) -> Item {
        let note = if h.gone { self.t("source-gone") } else { self.maps_of(h.maps) };
        let sign = h.gone.then_some(Sign::Cross);
        Item { note: note.into(), badge: badge(&h.tag).into(), sign, rank: Rank::Small, ..Item::new(self.id(&format!("part:{}", h.id)), &h.title) }
    }

    fn found_row(&self, n: usize, f: &Found) -> Item {
        let note = if f.here { self.t("source-here") } else { f.what.clone() };
        let sign = f.here.then_some(Sign::Check);
        Item { note: note.into(), badge: badge(&f.tag).into(), sign, ..Item::new(self.id(&format!("found:{n}")), &f.name) }
    }

    fn source_named(&self, name: &str) -> Option<Row<'_>> {
        let (kind, id) = name.split_once(':')?;
        match kind {
            "folder" => Some(Row::Game(self.game_files(id))),
            "copy" => self.world.copies.get(id.parse::<usize>().ok()?).map(Row::Copy),
            "source" => self.world.sources.iter().find(|s| s.id == id).map(Row::Source),
            "part" => self.world.sources.iter().find_map(|s| Some(Row::Part(s, s.here.iter().find(|h| h.id == id)?))),
            "found" => {
                let n = id.parse().ok()?;
                Some(Row::Found(n, self.world.downloads.files.get(n)?))
            }
            _ => None,
        }
    }

    // ---- what is said about it ----

    fn copy_lines(&self, c: &GameCopy) -> Vec<String> {
        let mut lines = vec![Menu::line(&[&c.edition, &c.languages]), c.folder.display().to_string()];
        lines.extend(c.lacks.iter().map(|l| self.tw("copy-lacks", &[("files", l)])));
        lines
    }

    /// Whether this edition of Settlers IV is enough, and what another one would add.
    fn enough(&self, c: &GameCopy) -> Option<String> {
        let has = |edition: &str| self.copies_of("s4").any(|(_, o)| o.lacks.is_none() && o.edition == edition);
        let key = match &*c.edition {
            _ if c.tag != "s4" || c.lacks.is_some() => return None,
            // (GOG sells the English one, which has the only voices that the other lacks)
            "History Edition" | "GOG" if has("History Edition") && has("GOG") => "copy-s4-all",
            "History Edition" => "copy-s4-enough",
            "GOG" | "Gold Edition" if !has("History Edition") => "copy-s4-more",
            _ => return None,
        };
        Some(self.t(key))
    }

    /// "music, 2 maps"
    fn lent_by(&self, c: &GameCopy) -> String {
        let l = c.lends;
        let parts = [(l.music, "lends-music"), (l.films, "lends-films"), (l.texts, "lends-texts")];
        let mut parts: Vec<String> = parts.into_iter().filter(|p| p.0).map(|p| self.t(p.1)).collect();
        parts.extend((l.maps > 0).then(|| self.maps_of(l.maps)));
        parts.join(", ")
    }

    fn here_lines(&self, h: &Here, name: bool) -> Vec<String> {
        let size = if h.bytes > 0 { self.megabytes(h.bytes) } else { String::new() };
        let mut lines = vec![Menu::line(&[if name { &h.title } else { "" }, &self.maps_of(h.maps), &size, &h.when])];
        if h.gone {
            lines.push(self.t("source-gone-text"));
        }
        if h.watched {
            lines.push(self.tw("source-watched", &[("folder", &h.folder.display().to_string())]));
        }
        lines
    }

    fn source_story(&self, row: &Row) -> Body {
        let (title, mut text) = match row {
            Row::Game(g) => {
                let (title, mut text) = self.file_story(Some(g));
                if let [(_, only)] = &self.copies_of(&g.tag).collect::<Vec<_>>()[..] {
                    let lacks = only.lacks.iter().map(|l| self.tw("copy-lacks", &[("files", l)]));
                    let langs = Some(only.languages.clone()).filter(|l| !l.is_empty()).map(|l| self.tw("copy-languages", &[("names", &l)]));
                    langs.into_iter().chain(lacks).chain(self.enough(only)).for_each(|l| text = format!("{text}\n{}", plain(&l)));
                } else if self.copies_of(&g.tag).count() > 1 {
                    text = format!("{text}\n\n{}", plain(&self.t("copies-text")));
                    let enough = self.copies_of(&g.tag).filter(|(_, c)| c.used).find_map(|(_, c)| self.enough(c));
                    enough.into_iter().for_each(|l| text = format!("{text}\n\n{}", plain(&l)));
                }
                (title, text)
            }
            Row::Copy(c) => {
                let more = match self.lent_by(c) {
                    _ if c.used => self.t("copy-used-text"),
                    what if what.is_empty() => self.t("copy-other-text"),
                    what => self.tw("copy-lends", &[("what", &what)]),
                };
                let enough = self.enough(c).map(|t| format!("\n\n{t}")).unwrap_or_default();
                (self.t(&format!("game-{}", c.tag)), plain(&format!("{}\n\n{more}{enough}", self.copy_lines(c).join("\n"))))
            }
            Row::Part(s, h) => (h.title.clone(), plain(&format!("{}\n\n{}", self.here_lines(h, false).join("\n"), self.tw("part-of", &[("name", &s.name)])))),
            Row::Found(_, f) => {
                let from = f.source.as_ref().and_then(|id| self.world.sources.iter().find(|s| s.id == *id));
                let from = from.map(|s| self.tw("found-from", &[("name", &s.name)]));
                let lines = [Some(Menu::line(&[&f.what, &self.megabytes(f.bytes)])), from, Some(self.t(if f.here { "found-here" } else { "found-text" }))];
                (f.name.clone(), plain(&lines.into_iter().flatten().collect::<Vec<_>>().join("\n")))
            }
            Row::Source(s) => (s.name.clone(), self.source_text(s)),
        };
        if let Some(why) = &self.world.handing_failed {
            text = format!("*{}*\n\n{text}", plain(why));
        }
        Body::Story { title: title.into(), text: text.trim().into(), pic: None }
    }

    fn source_text(&self, s: &Source) -> String {
        let mut parts = Vec::new();
        let mut here: Vec<String> = s.here.iter().flat_map(|h| self.here_lines(h, s.here.len() > 1 && h.title != s.name)).collect();
        if !s.on && !s.here.is_empty() {
            here.insert(0, self.t("source-off-text"));
        }
        if s.newer > 0 {
            here.push(self.tw("source-newer", &[("n", &s.newer.to_string())]));
        }
        parts.push(here.join("\n"));
        match s.waits.filter(|_| s.busy.is_none()) {
            Some(Waits::ForFile) => parts.push(format!("{}\n{}", self.t("waits"), self.t("waits-text"))),
            Some(Waits::ForRoom { needs, free }) => {
                parts.push(self.no_room_text(needs, free));
            }
            None => {}
        }
        parts.push(s.about.clone());
        if s.here.is_empty() && s.waits.is_none() && s.busy.is_none() && !s.steps.is_empty() {
            let number = |(n, t): (usize, &String)| if s.steps.len() > 1 { format!("{}. {t}", n + 1) } else { t.clone() };
            let steps: Vec<String> = s.steps.iter().enumerate().map(number).collect();
            parts.push(format!("{}\n{}", self.t("source-how"), steps.join("\n")));
        }
        let mut who = Vec::new();
        if !s.people.is_empty() {
            who.push(self.tw("by", &[("name", &s.people.join(", "))]));
        } else if !s.own {
            who.push(self.t("author-unknown"));
        }
        if !s.games.is_empty() && self.tags().any(|t| !s.games.iter().any(|g| g == t)) {
            let names: Vec<String> = s.games.iter().filter(|t| self.world.offers(t)).map(|t| self.t(&format!("game-{t}"))).collect();
            who.push(self.tw("source-for", &[("games", &names.join(", "))]));
        }
        if !s.own {
            who.push(s.licence.as_ref().map_or_else(|| self.t("licence-none"), |l| self.tw("licence", &[("name", l)])));
        }
        parts.push(who.join("\n"));
        parts.push(s.note.clone());
        if !s.built_in && !s.own {
            parts.push(self.t("source-thanks"));
        }
        parts.retain(|p| !p.trim().is_empty());
        plain(&parts.join("\n\n"))
    }

    // ---- what can be done ----

    fn source_acts(&self, row: &Row) -> Vec<Item> {
        let mut act = Vec::new();
        match row {
            Row::Game(g) => {
                act = self.file_acts(Some(g), false, true);
                // (among the games to choose from there are only the Settlers)
                if g.tag == tag(GameId::Wl) && self.world.installed(&g.tag) && self.world.over.is_none() {
                    act.insert(0, self.main("own-menu", "source-menu", Some(Sign::House)));
                }
            }
            Row::Copy(c) => {
                if !c.used && c.lacks.is_none() {
                    act.push(self.main("use-copy", "copy-use", Some(Sign::Check)));
                }
                if self.world.can.folders && !self.world.can.phone {
                    act.push(self.small("folder", "show-folder", None));
                }
                if c.ours.is_some() {
                    act.push(self.small("remove", "remove", Some(Sign::Cross)));
                } else if c.added {
                    act.push(self.small("forget-copy", "source-forget", Some(Sign::Cross)));
                }
            }
            Row::Found(_, f) => {
                if !f.here {
                    act.push(self.main("take", "found-take", Some(Sign::Plus)));
                }
                if self.world.downloads.files.iter().filter(|f| !f.here).count() > 1 {
                    act.push(self.small("take-all", "found-all", Some(Sign::Plus)));
                }
            }
            Row::Part(_, h) => act.extend(self.here_acts(&[h])),
            Row::Source(s) if s.built_in && s.group == Group::Sounds => act.push(self.main("look", "source-sound", Some(Sign::Gear))),
            Row::Source(s) if s.built_in => act.push(self.main("look", "source-look", Some(Sign::Gear))),
            Row::Source(s) if s.busy.is_some() => act.push(self.main("stop-handing", "stop-loading", Some(Sign::Cross))),
            Row::Source(s) if s.here.is_empty() => {
                if s.press {
                    act.push(self.main("load", "source-load", Some(Sign::Down)));
                    if s.page.is_some() {
                        act.push(self.small("page", "open-page", Some(Sign::Globe)));
                    }
                } else {
                    act.extend(match s.browser {
                        Some(bytes) => self.browser_and_back(s, bytes),
                        None => self.there_and_back(s.page.is_some(), &s.id),
                    });
                    act.extend(self.listed(s));
                }
            }
            Row::Source(s) => {
                if !s.on {
                    act.push(self.main("switch", "source-on", Some(Sign::Check)));
                } else {
                    act.push(match s.group {
                        Group::Pictures => self.main("look", "source-look", Some(Sign::Gear)),
                        Group::Sounds => self.main("look", "source-sound", Some(Sign::Gear)),
                        Group::Campaigns => self.main("show", "source-play", Some(Sign::Flag)),
                        _ if s.here.iter().any(|h| h.campaign) => self.main("show", "source-play", Some(Sign::Flag)),
                        _ if s.press && s.here.iter().all(|h| h.maps == 0) => self.main("load", "source-load", Some(Sign::Down)),
                        _ => self.main("show", "source-maps", Some(Sign::Flag)),
                    });
                    if s.press && s.newer > 0 {
                        act.push(self.small("load", "update-it", Some(Sign::Up)));
                    }
                    act.push(self.small("switch", "source-off-it", None));
                }
                act.extend(self.listed(s));
                act.extend(self.here_acts(&s.here.iter().collect::<Vec<_>>()));
                if s.page.is_some() {
                    act.push(self.small("page", "open-page", Some(Sign::Globe)));
                }
            }
        }
        act
    }

    /// How somebody gets what they load in the browser: first there, then back
    /// here with the file. `visited`: what [`Sources::visited`] says then.
    pub(super) fn there_and_back(&self, page: bool, visited: &str) -> Vec<Item> {
        let page = page.then_some(("page", "open-page", Sign::Globe));
        let mut two: Vec<_> = page.into_iter().chain([self.hand_way()]).collect();
        if self.at.sources.visited == visited {
            two.reverse();
        }
        let main = two.first().map(|w| w.0);
        two.into_iter().map(|(name, key, sign)| if main == Some(name) { self.main(name, key, Some(sign)) } else { self.small(name, key, Some(sign)) }).collect()
    }

    /// The same with a button that leads straight to the file; the page is the
    /// second way then.
    pub(super) fn browser_and_back(&self, s: &Source, bytes: u64) -> Vec<Item> {
        if s.waits.is_some() {
            let label = self.tw("in-browser", &[("size", &self.gigabytes(bytes))]);
            let mut all = vec![self.main("file", "waits-file", Some(Sign::Search))];
            all.push(Item { rank: Rank::Small, sign: Some(Sign::Down), help: self.t("in-browser-waits").into(), ..Item::new(self.id("browser"), &label) });
            all.extend(s.page.as_ref().map(|_| self.small("page", "open-page", Some(Sign::Globe))));
            all.push(self.small("stop-waiting", "stop-waiting", Some(Sign::Cross)));
            return all;
        }
        let there = self.at.sources.visited == s.id;
        let button = |main: bool, name, key, sign| if main { self.main(name, key, Some(sign)) } else { self.small(name, key, Some(sign)) };
        let label = self.tw("in-browser", &[("size", &self.gigabytes(bytes))]);
        let (key, rank) = if there { (None, Rank::Small) } else { (Some(Action::Extra), Rank::Main) };
        let load = Item { key, rank, sign: Some(Sign::Down), help: self.t(if self.can_look() { "in-browser-waits" } else { "in-browser-help" }).into(), ..Item::new(self.id("browser"), &label) };
        let (name, key, sign) = self.hand_way();
        let mut two = [load, button(there, name, key, sign)];
        if there {
            two.reverse();
        }
        let page = s.page.as_ref().map(|_| self.small("page", "open-page", Some(Sign::Globe)));
        two.into_iter().chain(page).collect()
    }

    /// The size of a large download, in the thousands that browsers count in.
    pub(super) fn gigabytes(&self, bytes: u64) -> String {
        self.decimal(&format!("{:.1}", bytes as f64 / 1e9))
    }

    pub(super) fn no_room_text(&self, needs: u64, free: u64) -> String {
        let (needs, free) = (self.gigabytes_up(needs), self.gigabytes(free));
        format!("{}\n{}", self.t("no-room"), self.tw("no-room-text", &[("needs", &needs), ("free", &free)]))
    }

    /// (so much has to be there: never less than it says)
    fn gigabytes_up(&self, bytes: u64) -> String {
        self.gigabytes(bytes.div_ceil(100_000_000) * 100_000_000)
    }

    /// The shorter way to hand over a file: name, words, sign of the button.
    pub(super) fn hand_way(&self) -> (&'static str, &'static str, Sign) {
        if self.can_look() { ("downloads", "downloads", Sign::Search) } else { ("file", "hand-file", Sign::Plus) }
    }

    /// The way to the list of its maps.
    fn listed(&self, s: &Source) -> Option<Item> {
        s.listed.then(|| self.small("list", "source-list", Some(Sign::Search)))
    }

    /// Of one thing that is here, or of all of a source at once.
    fn here_acts(&self, all: &[&Here]) -> Vec<Item> {
        let mut act = Vec::new();
        if let [h] = all {
            if h.watched && !h.gone && !h.id.is_empty() {
                act.push(self.small("copy", "source-copy", None));
            }
            // (a collection of hundreds is none)
            if (2..=40).contains(&h.maps) && h.group == Group::Maps {
                act.push(if h.campaign { self.small("campaign", "not-campaign", None) } else { self.small("campaign", "is-campaign", Some(Sign::Flag)) });
            }
            if self.world.can.folders && !self.world.can.phone && !h.gone {
                act.push(self.small("folder", "show-folder", None));
            }
        }
        // (what came with a game is the game's)
        if all.iter().any(|h| h.id.is_empty()) {
            return act;
        }
        if all.iter().all(|h| h.watched) {
            act.push(self.small("remove", "source-forget", Some(Sign::Cross)));
        } else {
            act.push(self.small("remove", "remove", Some(Sign::Cross)));
        }
        act
    }

    pub(super) fn can_look(&self) -> bool {
        self.world.can.downloads && !self.world.no_access
    }

    pub(crate) fn sources(&self) -> Page {
        let tab = self.source_tab();
        let tabs = self.source_tabs();
        let names = tabs.iter().map(|t| self.t(t.1)).collect();
        let at = tabs.iter().position(|t| t.0 == tab).unwrap_or(0);
        let mut p = Page::new("sources", "sources", &self.t("sources"))
            .with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("tab", "", names, at) }));
        let l = &self.at.sources.list;
        if let Tab::Of(g) = tab {
            let (game, tags) = self.game_tabs(&l.game, |t| self.of_tab(g).any(|s| s.games.iter().any(|x| x == t)));
            if tags.len() > 2 {
                p = p.with("game", Body::Pick(game));
            }
        }
        if let Some((name, part)) = &self.world.handing {
            p = p.note(&self.tw("handing-now", &[("name", name), ("part", &format!("{:.0}", part * 100.0))]));
        } else if tab == Tab::Downloads && self.world.downloads.state == Net::Busy {
            p = p.note(&self.t("downloads-busy"));
        }
        let items = self.source_items();
        let seen = self.seen_row(&items, l).and_then(|n| self.source_named(&n));
        let chosen = self.chosen_row(&items, l).and_then(|n| self.source_named(&n));
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        match seen {
            Some(row) => p = p.with("list", Body::Items(items)).with("story", self.source_story(&row)).first(first),
            None => {
                let (title, text) = match &self.world.downloads.state {
                    Net::Busy => ("downloads-busy", "downloads-busy-text"),
                    _ => ("found-none", "found-none-text"),
                };
                p = p.with("story", self.empty(title, text)).first("downloads");
            }
        }
        if let Some(row) = &chosen {
            let act = self.source_acts(row);
            if !act.is_empty() {
                p = p.with("act", Body::Items(Items::new("source-act", act)));
            }
        }
        let there: Vec<_> = p.part("act").into_iter().filter_map(|b| if let Body::Items(i) = b { Some(i) } else { None }).flat_map(|i| i.items.iter().map(|i| i.id)).collect();
        let mut more = Vec::new();
        if self.world.handing.is_some() {
            more.push(self.small("stop-handing", "stop-loading", Some(Sign::Cross)));
        }
        if self.can_look() {
            more.push(self.small("downloads", "downloads", Some(Sign::Search)));
        }
        if self.world.can.files {
            more.push(self.small("file", "hand-file", Some(Sign::Plus)));
        }
        if self.world.can.folders && tab != Tab::Games {
            more.push(self.small("hand-folder", "hand-folder", Some(Sign::Plus)));
        }
        if self.world.can.community && matches!(tab, Tab::Of(Group::Maps | Group::AddOns)) {
            more.push(self.small("library", "library", Some(Sign::Down)));
        }
        if tab == Tab::Games {
            more.push(self.small("rescan", "rescan", Some(Sign::Search)));
            more.push(self.small("how", "files-way", None));
            // (one button for all of that: the way to the copies is there, too)
            if self.world.places.is_some() {
                more.push(self.small("places", "places", None));
            } else if self.can_copy() {
                more.push(self.small("own-copies", "own-copies-do", None));
            }
        }
        // (a button is on a page once)
        more.retain(|i| !there.contains(&i.id));
        p.with("more", self.small_items("source-more", more)).with("help", Body::Explain(2))
    }

    /// Go to the page and what it says about this: `s1` … `wl` for a game,
    /// else the id of a source. As long as no game is here: the first page.
    pub fn show_source(&mut self, ui: &mut Ui, id: &str) {
        // (whoever wants its files wants to see it)
        if !self.world.offers(id) {
            self.set_option(ui, WIDELANDS, 1);
        }
        if self.world.have().is_empty() && TAGS.contains(&id) {
            self.open(ui, "files");
            self.at.files = format!("folder:{id}");
            return self.refresh(ui);
        }
        let of = self.world.sources.iter().find(|s| s.id == id).map(|s| s.group);
        let (tab, row) = match of {
            Some(g) => (Tab::Of(g), format!("source:{id}")),
            None if TAGS.contains(&id) => (Tab::Games, format!("folder:{id}")),
            None => (self.at.sources.tab, String::new()),
        };
        self.at.sources.tab = tab;
        self.at.sources.list = List { chosen: row, ..List::default() };
        self.open(ui, "sources");
    }

    /// Something was handed over, or could not be: say so, wherever people
    /// are. `source`: what it belongs to.
    pub fn handed(&mut self, ui: &mut Ui, title: &str, text: &str, source: Option<&str>) {
        // (from the list of downloads people often take one after the other)
        let here = self.page() == "sources" && self.source_tab() != Tab::Downloads;
        if let Some(id) = source.filter(|_| here) {
            self.show_source(ui, id);
        }
        let (answers, then) = match source {
            Some(id) if !here => (&["ok", "handed-show"][..], Then::Source(id.into())),
            _ => (&["ok"][..], Then::Nothing),
        };
        let q = crate::menu::Question { title: title.into(), text: text.into(), ..self.question("", "", answers) };
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    /// The source that what is handed over now belongs to, if somebody is at one.
    pub fn hand_for(&self) -> Option<String> {
        match self.page() {
            "sources" => {}
            "library" => return self.offer_from(),
            "map-sources" => return self.map_source_chosen().map(|s| s.id.clone()),
            _ => return None,
        }
        let items = self.source_items();
        match self.chosen_row(&items, &self.at.sources.list).and_then(|n| self.source_named(&n))? {
            Row::Source(s) | Row::Part(s, _) if !s.own && !s.built_in => Some(s.id.clone()),
            _ => None,
        }
    }

    /// Its tab shows what is found.
    pub(super) fn look_in_downloads(&mut self) {
        self.at.sources.tab = Tab::Downloads;
        self.at.sources.list = List::default();
        (self.world.downloads.looked, self.world.downloads.state) = (true, Net::Busy);
        self.world.downloads.files.clear();
        self.out(Out::LookInDownloads);
    }

    pub(crate) fn on_sources(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "tab") => {
                self.at.sources.tab = self.source_tabs().get(*n).map_or(Tab::Games, |t| t.0);
                self.at.sources.list = List::default();
                return;
            }
            (What::Choose(n), "game") => {
                if let Tab::Of(g) = self.source_tab() {
                    let (_, tags) = self.game_tabs("", |t| self.of_tab(g).any(|s| s.games.iter().any(|x| x == t)));
                    self.at.sources.list.game = tags.get(*n).copied().unwrap_or("").into();
                }
                return;
            }
            (What::Press, _) => {}
            _ => return,
        }
        let mut name = name.to_string();
        if self.at.is_row(&name) {
            let items = self.source_items();
            if !self.choose_row("sources", &items, &name) {
                return;
            }
            // pressed again: the first thing that can be done with it
            let Some(row) = self.source_named(&name) else { return };
            let Some(first) = self.source_acts(&row).first().map(|i| i.id) else { return };
            name = self.name_of(first).to_string();
        }
        let for_source = self.hand_for();
        match &*name {
            "downloads" => return self.look_in_downloads(),
            "file" => return self.out(Out::ChooseFile(for_source)),
            "hand-folder" => return self.out(Out::ChooseShelf(for_source)),
            "stop-handing" => return self.out(Out::StopHanding),
            "look" => {
                // (of the game that these graphics or sounds are for)
                let source = self.chosen_row(&self.source_items(), &self.at.sources.list).and_then(|n| self.source_named(&n));
                let game = source.and_then(|r| if let Row::Source(s) | Row::Part(s, _) = r { s.games.first().cloned() } else { None });
                return self.open_options_of(ui, &game.unwrap_or_default());
            }
            // (not those of the source somebody was at before)
            "library" if self.one_page() => return self.open_singles(ui, ""),
            "library" | "own-copies" | "places" => return self.open(ui, &name),
            "own-menu" => return self.choose_game(ui, GameId::Wl),
            _ => {}
        }
        let items = self.source_items();
        let Some(chosen) = self.chosen_row(&items, &self.at.sources.list) else { return };
        let Some(row) = self.source_named(&chosen) else { return };
        match row {
            Row::Game(g) => {
                self.at.files = format!("folder:{}", g.tag);
                self.on_files(ui, e, &name);
            }
            Row::Copy(c) => {
                let (tag, folder, ours) = (c.tag.clone(), c.folder.clone(), c.ours.clone());
                match &*name {
                    "remove" => {
                        let mut q = self.question("ask-remove", "", &["no", "remove"]);
                        q.text = self.tw("ask-remove-source", &[("name", &self.t(&format!("game-{tag}")))]);
                        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(ours.into_iter().map(Out::Forget).collect())));
                    }
                    "use-copy" => self.out(Out::UseCopy { tag, folder }),
                    "forget-copy" => self.out(Out::ForgetCopy(folder)),
                    "folder" => self.out(Out::ShowFolder(folder)),
                    _ => {}
                }
            }
            Row::Found(n, f) => {
                let take: Vec<_> = match &*name {
                    "take" => vec![f.path.clone()],
                    "take-all" => self.world.downloads.files.iter().filter(|f| !f.here).map(|f| f.path.clone()).collect(),
                    _ => return,
                };
                let source = self.world.downloads.files.get(n).and_then(|f| f.source.clone()).filter(|_| take.len() == 1);
                self.out(Out::HandOver { files: take, source, copy: false });
            }
            Row::Source(s) => {
                let (s, here) = (s.clone(), s.here.clone());
                self.source_done(ui, &name, &s, &here);
            }
            Row::Part(s, h) => {
                let (s, here) = (s.clone(), vec![h.clone()]);
                self.source_done(ui, &name, &s, &here);
            }
        }
    }

    pub(super) fn source_done(&mut self, ui: &mut Ui, name: &str, s: &Source, here: &[Here]) {
        match name {
            "page" => {
                self.at.sources.visited = s.id.clone();
                self.out(Out::Web(s.page.clone().unwrap_or_default()));
            }
            "browser" => {
                self.at.sources.visited = s.id.clone();
                self.out(Out::Browser(s.id.clone()));
            }
            "stop-waiting" => {
                self.at.sources.visited.clear();
                self.out(Out::StopWaiting(s.id.clone()));
            }
            "load" | "list" => {
                self.at.library.from = if self.one_page() { s.id.clone() } else { String::new() };
                self.at.library.group.clear();
                self.at.library.filter = Default::default();
                let list = &mut self.at.library.list;
                (list.game, list.text) = (s.games.first().cloned().unwrap_or_default(), String::new());
                // one thing alone is loaded at once: among hundreds of maps nobody would find it
                let mut of = self.world.library.iter().filter(|i| i.press && i.from.as_ref() == Some(&s.id));
                let only = of.next().filter(|_| name == "load" && of.next().is_none()).cloned();
                if let Some(i) = &only {
                    self.at.library.group.clone_from(&i.group);
                    self.at.library.list.game.clone_from(&i.tag);
                }
                self.open(ui, "library");
                if let Some(i) = only {
                    self.at.library.list.chosen = format!("item:{}", i.id);
                    self.at.library.list.seen.clear();
                    if !matches!(i.state, OfferState::Loading(_) | OfferState::Here { newer: false, .. }) {
                        self.load_offer(i.id);
                    }
                    self.refresh(ui);
                }
            }
            "switch" => {
                // the page shows it at once
                if let Some(x) = self.world.sources.iter_mut().find(|x| x.id == s.id) {
                    x.on = !s.on;
                }
                self.out(Out::Switch { source: s.id.clone(), on: !s.on });
            }
            "show" if s.group == Group::Campaigns || here.iter().any(|h| h.campaign) => {
                self.at.campaigns.game = s.games.first().cloned().unwrap_or_default();
                // (its own, if there is one)
                let own = |c: &&Campaign| self.at.campaigns.game.is_empty() || c.source == self.at.campaigns.game;
                let of = |c: &Campaign| {
                    let entry = c.id.strip_prefix("library:");
                    entry.is_some_and(|e| here.iter().any(|h| h.id == e)) || entry.is_some() && self.cat(&c.title) == s.name
                };
                let chosen = self.world.campaigns.iter().filter(own).find(|c| of(c)).map(|c| format!("campaign:{}", c.id));
                self.at.campaigns.chosen = chosen.unwrap_or_default();
                self.at.lessons = false;
                self.open(ui, "campaigns");
            }
            "show" => {
                self.at.maps.list = List::default();
                (self.at.maps.filter, self.at.maps.of_four) = Default::default();
                self.at.maps.origin = s.id.clone();
                self.open(ui, "maps");
            }
            "folder" => _ = here.first().map(|h| self.out(Out::ShowFolder(h.folder.clone()))),
            "copy" => {
                let files = here.iter().map(|h| h.folder.clone()).collect();
                self.out(Out::HandOver { files, source: Some(s.id.clone()).filter(|_| !s.own), copy: true });
            }
            "campaign" => {
                for h in here {
                    self.out(Out::IsCampaign { id: h.id.clone(), yes: !h.campaign });
                }
            }
            "remove" => {
                let all: Vec<Out> = here.iter().map(|h| Out::Forget(h.id.clone())).collect();
                let ours = here.iter().any(|h| !h.watched);
                let name = if let [h] = here { &h.title } else { &s.name };
                let mut q = self.question(if ours { "ask-remove" } else { "ask-forget" }, "", &["no", if ours { "remove" } else { "source-forget" }]);
                q.text = self.tw(if ours { "ask-remove-source" } else { "ask-forget-text" }, &[("name", name)]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(all)));
            }
            _ => {}
        }
    }
}
