// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps and campaigns from the community, loaded from where their authors put
//! them.

use super::{List, TAGS};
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
pub struct Library {
    pub list: List,
    /// Kind (all, maps, campaigns), state (all, here, newer, not here).
    pub filter: [usize; 2],
}

pub(crate) const FILTERS: [(&str, usize); 2] = [("what", 4), ("state", 4)];

const KINDS: [OfferKind; 3] = [OfferKind::Map, OfferKind::Campaign, OfferKind::Data];

impl Menu {
    fn library_items(&self) -> Items {
        let l = &self.at.library;
        self.kept("library-list", &l.list, || {
            let fits = |i: &&Offer| {
                let state = match (&i.state, l.filter[1]) {
                    (_, 0) => true,
                    (OfferState::Here { newer, .. }, n) => n == 1 || (n == 2 && *newer),
                    (_, n) => n == 3,
                };
                let kind = l.filter[0] == 0 || KINDS[l.filter[0] - 1] == i.kind;
                let game = self.game_of(&l.list);
                let game = game.is_empty() || i.tag == game;
                let mut words = vec![i.title.as_str(), i.site.as_str()];
                words.extend(i.authors.iter().map(String::as_str));
                state && kind && game && Menu::fits(&l.list.text, &words)
            };
            self.world.library.iter().filter(fits).map(|i| self.library_row(i)).collect()
        })
    }

    fn library_size(&self, i: &Offer) -> String {
        match i.kind {
            OfferKind::Campaign => return self.tw("missions-count", &[("n", &i.missions.to_string())]),
            OfferKind::Data => return self.t("free-game"),
            OfferKind::Map => {}
        }
        let players = self.tw("map-players", &[("n", &i.players.to_string())]);
        let size = if i.size.0 > 0 { self.size(i.size.0, i.size.1) } else { String::new() };
        Menu::line(&[&players, &size])
    }

    fn library_row(&self, i: &Offer) -> Item {
        let row = Item {
            badge: self.badge_of(&i.tag).into(),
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

    pub(super) fn megabytes(&self, bytes: u64) -> String {
        match bytes {
            0..0x1_9000 => format!("{} KB", bytes.div_ceil(1 << 10)),
            0x1_9000..0x4000_0000 => self.decimal(&format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)),
            _ => self.decimal(&format!("{:.1} GB", bytes as f64 / (1 << 30) as f64)),
        }
    }

    pub(crate) fn library(&self) -> Page {
        let l = &self.at.library;
        let items = self.library_items();
        let (game, _) = self.game_tabs(&l.list.game, |t| self.world.library.iter().any(|i| i.tag == t));
        let filters = FILTERS.iter().enumerate().map(|(n, (name, count))| {
            let names = (0..*count).map(|c| self.t(&format!("filter-{name}-{c}")).into()).collect();
            let value = Value::Choice { names, at: l.filter[n] };
            Entry { changed: l.filter[n] > 0, ..Entry::new(self.id(&format!("filter:{name}")), &self.t(&format!("filter-{name}")), "", value) }
        });
        let mut p = Page::new("library", "library", &self.t("library"))
            .with("game", Body::Pick(game))
            .with("search", self.search("search", &l.list.text, "search"))
            .with("filter", Body::Options(filters.collect::<Vec<_>>().into()));
        let note = self.state(&self.world.library_state, "library-reading");
        p = p.note(&note.unwrap_or_else(|| self.tw("maps-count", &[("n", &items.items.len().to_string())])));
        let seen = self.seen_row(&items, &l.list).and_then(|n| self.library_named(&n));
        let chosen = self.chosen_row(&items, &l.list).and_then(|n| self.library_named(&n));
        let Some(i) = seen else {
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
        let mut lines = vec![by, Menu::line(&[&self.library_size(i), &size]), self.tw("from-site", &[("site", &i.site)]), licence];
        lines.extend(i.source.as_ref().map(|s| self.tw("source-code", &[("page", s)])));
        match &i.state {
            OfferState::Failed(why) => lines.insert(0, self.tw("download-failed", &[("why", why)])),
            OfferState::Linked => lines.push(self.t("only-linked")),
            _ => {}
        }
        lines.retain(|l| !l.is_empty());
        let text = format!("{}\n\n{}", plain(&lines.join("\n")), plain(&i.text));
        let pic = if i.drawn { self.pic(Picture::Offer(i.id.clone())) } else { None };
        p = p.with("story", Body::Story { title: i.title.as_str().into(), text: text.trim().into(), pic });
        if let Some(c) = chosen {
            let titled = |item: Item| Item { note: c.title.as_str().into(), ..item };
            let mut act = Vec::new();
            match &c.state {
                OfferState::Away | OfferState::Failed(_) => act.push(titled(self.main("download", "download", Some(Sign::Down)))),
                OfferState::Loading(_) => act.push(titled(self.main("cancel", "stop-loading", Some(Sign::Cross)))),
                OfferState::Linked => act.push(titled(self.main("page", "open-page", Some(Sign::Globe)))),
                OfferState::Here { newer, own, .. } => {
                    if c.kind != OfferKind::Data {
                        act.push(titled(self.main("play", "play", Some(Sign::Flag))));
                    }
                    if *newer {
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

    pub(crate) fn on_library(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let tags: Vec<&str> = TAGS.into_iter().filter(|t| self.world.library.iter().any(|i| i.tag == *t)).collect();
                self.at.library.list.game = n.checked_sub(1).and_then(|n| tags.get(n)).copied().unwrap_or("").into();
            }
            (What::Text(t), "search") => self.at.library.list.text = t.clone(),
            (What::Choose(n), _) if name.starts_with("filter:") => {
                if let Some(f) = FILTERS.iter().position(|f| f.0 == &name[7..]) {
                    self.at.library.filter[f] = (*n).min(FILTERS[f].1 - 1);
                }
            }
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
                    ("page", _) | ("", OfferState::Linked) => self.out(Out::Web(i.page)),
                    ("remove", _) => {
                        let mut q = self.question("ask-remove", "", &["no", "remove"]);
                        q.text = self.tw("ask-remove-text", &[("name", &i.title)]);
                        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Remove(i.id)])));
                    }
                    ("" | "download", OfferState::Away | OfferState::Failed(_)) | ("download", OfferState::Here { .. }) => {
                        // the page shows it at once
                        if let Some(x) = self.world.library.iter_mut().find(|x| x.id == i.id) {
                            x.state = OfferState::Loading(0.0);
                        }
                        self.out(Out::Download(i.id));
                    }
                    ("cancel", OfferState::Loading(_)) => self.out(Out::StopDownload(i.id)),
                    ("" | "play", OfferState::Here { .. }) if i.kind == OfferKind::Data => {}
                    ("" | "play", OfferState::Here { map, .. }) => match map {
                        Some(path) if self.world.maps.iter().any(|m| m.path() == Some(path.as_path())) => {
                            self.take_map(path.clone());
                            self.open(ui, "free");
                        }
                        Some(path) => {
                            // the catalogue has not read it yet
                            let game = wusel_match::GameId::ALL.into_iter().find(|g| tag(*g) == i.tag).unwrap_or(wusel_match::GameId::S2);
                            self.wait_for_map(&i.title);
                            self.at.free.shown = Some(Picture::Map(path.clone()));
                            self.out(Out::OpenMap { game, path: path.clone(), name: i.title });
                            self.open(ui, "free");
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
