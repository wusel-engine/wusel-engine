// SPDX-License-Identifier: GPL-3.0-or-later

//! "Download maps" in our own menus for one game: where its maps and campaigns are from, with the people who made them, their
//! licence and their page. What has a free licence, or a yes of whoever published it, is loaded after a question; single maps
//! of a collection are chosen on the page after this one ([`library`](super::library)). Of the rest there is the way to its page.

use super::List;
use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct MapSources {
    pub list: List,
    /// All, maps, campaigns.
    pub what: usize,
}

const LIST: &str = "map-source-list";

/// How far the maps of a source that we may load are here.
struct Stock {
    all: usize,
    here: usize,
    loading: usize,
    /// What is not here yet, or there is a newer version of it.
    to_load: Vec<String>,
    bytes: u64,
    /// What we have loaded, to remove it again.
    ours: Vec<String>,
    /// Why one of them could not be loaded.
    failed: Option<String>,
}

impl Menu {
    fn stock(&self, s: &Source) -> Stock {
        let mut out = Stock { all: 0, here: 0, loading: 0, to_load: Vec::new(), bytes: 0, ours: Vec::new(), failed: None };
        for i in self.world.library.iter().filter(|i| i.press && i.from.as_ref() == Some(&s.id)) {
            out.all += 1;
            let load = match &i.state {
                OfferState::Here { newer, own, .. } => {
                    out.here += 1;
                    if !own {
                        out.ours.push(i.id.clone());
                    }
                    *newer
                }
                OfferState::Loading(_) => {
                    out.loading += 1;
                    false
                }
                OfferState::Failed(why) => {
                    out.failed.get_or_insert_with(|| why.clone());
                    true
                }
                _ => true,
            };
            if load {
                out.to_load.push(i.id.clone());
                out.bytes += i.bytes;
            }
        }
        out
    }

    /// Everything of it is here.
    fn is_all_here(&self, s: &Source) -> bool {
        let k = self.stock(s);
        if k.all > 0 { k.here == k.all } else { !s.here.is_empty() }
    }

    fn map_source_items(&self) -> Items {
        let at = &self.at.map_sources;
        let items = self.kept(LIST, &at.list, || {
            let fits = |s: &&Source| {
                let group = match at.what {
                    0 => matches!(s.group, Group::Maps | Group::Campaigns | Group::AddOns),
                    1 => s.group == Group::Maps,
                    _ => s.group == Group::Campaigns,
                };
                let mut words = vec![s.name.as_str()];
                words.extend(s.people.iter().map(String::as_str));
                // (what somebody has brought along is on no page)
                group && !s.own && !s.built_in && self.lists_source(s) && Menu::fits(&at.list.text, &words)
            };
            self.world.sources.iter().filter(fits).map(|s| self.map_source_row(s)).collect()
        });
        items.titled(["map-sources-name", "map-source-by", "map-source-load"].map(|name| Head { short: name == "map-source-by", ..self.titled(name) }))
    }

    /// The name over a column by which nothing is sorted.
    pub(crate) fn titled(&self, name: &str) -> Head {
        Head { id: self.id(&format!("head:{name}")), name: self.t(name).into(), wide: 0.0, short: false, sorts: false, falls: false }
    }

    fn lists_source(&self, s: &Source) -> bool {
        s.games.iter().any(|g| self.lists(&self.at.map_sources.list, g))
    }

    fn map_source_row(&self, s: &Source) -> Item {
        let k = self.stock(s);
        let part = s.busy.or((k.loading > 0).then(|| k.here as f32 / k.all as f32));
        let state = match part {
            Some(part) => self.tw("loading-part", &[("part", &format!("{:.0}", part * 100.0))]),
            None if self.is_all_here(s) => self.t("map-source-there"),
            None if k.here > 0 => self.tw("map-source-some", &[("n", &k.here.to_string()), ("all", &k.all.to_string())]),
            None if s.press && k.bytes > 0 => self.tw("map-source-here-size", &[("size", &self.megabytes(k.bytes))]),
            None if s.press => self.t("map-source-here"),
            None if s.waits.is_some() => self.t("waits-short"),
            None => self.t("map-source-page"),
        };
        let sign = part.is_none() && self.is_all_here(s);
        let state: std::rc::Rc<str> = state.into();
        Item { note: state.clone(), cells: vec![self.source_people(s).into(), state].into(), progress: part, sign: sign.then_some(Sign::Check), ..Item::new(self.id(&format!("source:{}", s.id)), &s.name) }
    }

    /// Who made what is there; of many only that they are many.
    fn source_people(&self, s: &Source) -> String {
        if (1..=2).contains(&s.people.len()) { s.people.join(", ") } else { self.t("map-source-many") }
    }

    fn map_source_named(&self, name: &str) -> Option<&Source> {
        let id = name.strip_prefix("source:")?;
        self.world.sources.iter().find(|s| s.id == id)
    }

    /// The source that somebody is at on this page.
    pub(super) fn map_source_chosen(&self) -> Option<&Source> {
        self.map_source_named(&self.chosen_row(&self.map_source_items(), &self.at.map_sources.list)?)
    }

    pub(crate) fn map_sources_page(&self) -> Page {
        let at = &self.at.map_sources;
        let items = self.map_source_items();
        let count = || self.tw("map-sources-count", &[("n", &items.items.len().to_string())]);
        let whats = (0..3).map(|n| self.t(&format!("filter-what-{n}"))).collect();
        let p = Page::new("map-sources", "map-sources", &self.t("maps-load"))
            .note(&self.state(&self.world.library_state, "library-reading").unwrap_or_else(count))
            .with("filter", Body::Pick(self.pick("source-what", "", whats, at.what)))
            .with("search", self.search("search", &at.list.text, "search"));
        let named = |n: Option<std::rc::Rc<str>>| n.and_then(|n| self.map_source_named(&n));
        let Some(s) = named(self.seen_row(&items, &at.list)) else {
            let none = !self.world.sources.iter().any(|s| matches!(s.group, Group::Maps | Group::Campaigns) && !s.own && self.lists_source(s));
            let (title, text) = if none { ("map-sources-none", "map-sources-none-text") } else { ("no-hits", "map-sources-no-hits-text") };
            return p.with("story", self.empty(title, text)).first("search");
        };
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        let pic = self.world.library.iter().find(|i| i.drawn && i.from.as_ref() == Some(&s.id)).and_then(|i| self.pic(Picture::Offer(i.id.clone())));
        let story = Body::Story { title: s.name.as_str().into(), text: self.map_source_told(s).into(), pic };
        let mut p = p.with("list", Body::Items(items.clone())).with("story", story).first(first);
        if let Some(c) = named(self.chosen_row(&items, &at.list)) {
            p = p.with("act", Body::Items(Items::new("map-source-act", self.map_source_acts(c))));
        }
        p.hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    fn map_source_told(&self, s: &Source) -> String {
        let people = if s.people.is_empty() { self.t("map-source-many") } else { s.people.join(", ") };
        let made = match &s.licence {
            Some(l) => self.tw("map-source-made-licence", &[("name", &people), ("licence", l)]),
            None => self.tw("map-source-made", &[("name", &people)]),
        };
        let site = s.page.as_deref().map_or("", |p| p.trim_start_matches("https://").trim_end_matches('/'));
        let mut parts = vec![s.about.clone(), made, site.into(), s.note.clone()];
        if let Some(why) = &self.world.handing_failed {
            parts.insert(0, why.clone());
        }
        if let Some(why) = self.stock(s).failed {
            parts.insert(0, self.tw("download-failed", &[("why", &why)]));
        }
        match s.waits.filter(|_| s.busy.is_none()) {
            Some(Waits::ForFile) => parts.push(self.t("waits")),
            Some(Waits::ForRoom { needs, free }) => parts.push(self.no_room_text(needs, free)),
            None if !s.press && !self.is_all_here(s) => parts.push(self.t(if self.can_look() { "map-source-not-by-us" } else { "map-source-by-hand" })),
            None => {}
        }
        if s.newer > 0 {
            parts.push(self.tw("source-newer", &[("n", &s.newer.to_string())]));
        }
        parts.retain(|p| !p.trim().is_empty());
        plain(&parts.join("\n\n"))
    }

    /// What can be done with a source: first what its button is for.
    fn map_source_acts(&self, s: &Source) -> Vec<Item> {
        let k = self.stock(s);
        if s.busy.is_some() {
            return vec![self.main("stop-handing", "stop-loading", Some(Sign::Cross))];
        }
        if k.loading > 0 {
            return vec![self.main("stop-all", "stop-loading", Some(Sign::Cross))];
        }
        let show = if s.group == Group::Campaigns || s.here.iter().any(|h| h.campaign) { "source-play" } else { "map-source-show" };
        let removes = || self.small("remove", "remove-again", Some(Sign::Cross));
        let mut act = Vec::new();
        if s.press {
            let all = |name: String, main: bool| {
                let i = if main { self.main("load", "download", Some(Sign::Down)) } else { self.small("load", "download", Some(Sign::Down)) };
                if name.is_empty() { i } else { Item { name: name.into(), ..i } }
            };
            match () {
                _ if k.all > 0 && k.here == k.all => {
                    act.push(self.main("show", show, None));
                    if !k.to_load.is_empty() {
                        act.push(self.small("load", "update-it", Some(Sign::Up)));
                    }
                }
                _ if k.all == 1 => act.push(all(String::new(), true)),
                _ => {
                    act.push(self.main("list", "map-source-single", Some(Sign::Search)));
                    if !k.to_load.is_empty() {
                        let name = if k.bytes > 0 { self.tw("download-all", &[("size", &self.megabytes(k.bytes))]) } else { String::new() };
                        act.push(all(name, false));
                    }
                }
            }
            if !k.ours.is_empty() {
                act.push(removes());
            }
            return act;
        }
        if !s.here.is_empty() {
            act.push(if s.on { self.main("show", show, None) } else { self.main("switch", "source-on", Some(Sign::Check)) });
            // (what came with a game is the game's)
            if s.here.iter().all(|h| !h.id.is_empty() && !h.watched) {
                act.push(removes());
            }
        } else {
            act.extend(match s.browser {
                Some(bytes) => self.browser_and_back(s, bytes),
                None => self.there_and_back(s.page.is_some(), &s.id),
            });
        }
        if s.listed {
            act.push(self.small("list", "map-source-single", Some(Sign::Search)));
        }
        act
    }

    /// Nothing is loaded before somebody knows what it is, whose, from where and how much.
    fn ask_to_load(&mut self, ui: &mut Ui, s: &Source) {
        let k = self.stock(s);
        if k.to_load.is_empty() {
            return;
        }
        let who = if s.people.is_empty() { self.t("map-source-many") } else { s.people.join(", ") };
        let site = s.page.as_deref().unwrap_or_default();
        let mut lines = vec![s.about.clone(), self.tw("map-source-made", &[("name", &who)]), self.tw("map-source-from", &[("site", site)])];
        if k.bytes > 0 {
            lines.push(self.tw("map-source-bytes", &[("size", &self.megabytes(k.bytes))]));
        }
        lines.push(self.t("map-source-any-time"));
        let mut q = self.question("", "", &["download-not", "download"]);
        (q.title, q.text) = (self.tw("download-ask", &[("name", &s.name)]), lines.join("\n"));
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(k.to_load.into_iter().map(Out::Download).collect())));
    }

    /// The single maps of this source. Empty: of all.
    pub(super) fn open_singles(&mut self, ui: &mut Ui, source: &str) {
        let l = &mut self.at.library;
        (l.list, l.group, l.filter, l.from) = (List::default(), String::new(), Default::default(), source.into());
        self.open(ui, "library");
    }

    pub(crate) fn on_map_sources(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Press, "source-what") => return self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "source-what") => return self.at.map_sources.what = (*n).min(2),
            (What::Text(t), "search") => return self.at.map_sources.list.text = t.clone(),
            (What::Press, _) => {}
            _ => return,
        }
        let mut name = name.to_string();
        if self.at.is_row(&name) {
            let items = self.map_source_items();
            if !self.choose_row("map-sources", &items, &name) {
                return;
            }
            // pressed again: the same as the button
            let Some(first) = self.map_source_chosen().and_then(|s| self.map_source_acts(s).first().map(|i| i.id)) else { return };
            name = self.name_of(first).to_string();
        }
        let Some(s) = self.map_source_chosen().cloned() else { return };
        match &*name {
            "load" => self.ask_to_load(ui, &s),
            "list" => self.open_singles(ui, &s.id),
            "stop-all" => {
                let of = self.world.library.iter().filter(|i| i.from.as_ref() == Some(&s.id) && matches!(i.state, OfferState::Loading(_)));
                let ids: Vec<String> = of.map(|i| i.id.clone()).collect();
                ids.into_iter().for_each(|id| self.out(Out::StopDownload(id)));
            }
            "stop-handing" => self.out(Out::StopHanding),
            "downloads" => {
                self.look_in_downloads();
                self.open(ui, "sources");
            }
            "file" => self.out(Out::ChooseFile(Some(s.id.clone()))),
            "remove" if s.press => {
                let mut q = self.question("ask-remove", "", &["no", "remove"]);
                q.text = self.tw("ask-remove-text", &[("name", &s.name)]);
                let all = self.stock(&s).ours.into_iter().map(Out::Remove).collect();
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(all)));
            }
            _ => self.source_done(ui, &name, &s, &s.here),
        }
    }
}
