// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the original games somebody wants to play, and the start page as
//! that game has it: its entries in its order, and what it never had behind
//! one more button.

use super::named;
use crate::{menu::Menu, out::Out, world::*};
use wusel_catalog::campaigns::Kind;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

/// The entries of a game's main menu: what they open, and the word on them.
type Entries = &'static [(&'static str, &'static str)];

/// As the games had them. `each`: one for every campaign; `packs`: one for every add-on and mission
/// CD; `behind:single`: what one can play alone ([`alone`]).
fn of_the_original(g: GameId) -> Entries {
    match g {
        GameId::S4 => &[
            ("tutorial", "original-tutorial"),
            ("packs", ""),
            ("behind:single", "original-alone"),
            ("online", "original-multi"),
            ("manual", "manual"),
            ("options", "options"),
            ("saves", "original-load"),
            ("credits", "original-credits"),
        ],
        GameId::S3 => &[
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("packs", ""),
            ("free", "original-scenario"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S2 => &[
            ("each", ""),
            ("continue", "original-resume"),
            ("saves", "original-load"),
            ("free", "original-unlimited"),
            ("online", "original-multi"),
            ("options", "options"),
            ("editor", "editor"),
            ("credits", "original-credits"),
        ],
        GameId::Wl => &[
            ("tutorial", "original-tutorial"),
            ("behind:single", "original-alone"),
            ("online", "original-multi"),
            ("replays", "replays"),
            ("editor", "editor"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S1 => &[
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-free"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
    }
}

/// What is behind "Single player".
fn alone(g: GameId) -> Entries {
    match g {
        GameId::S4 => &[("each", ""), ("free", "original-map")],
        GameId::Wl => &[("continue", "continue"), ("free", "original-new"), ("campaigns", "campaigns"), ("saves", "original-load")],
        _ => &[],
    }
}

/// The same with one entry for all campaigns.
fn tidied(g: GameId) -> Entries {
    match g {
        GameId::S4 => &[
            ("continue", "continue"),
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-single"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S3 => &[
            ("continue", "continue"),
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-scenario"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S2 => &[
            ("continue", "original-resume"),
            ("campaigns", "campaigns"),
            ("free", "original-unlimited"),
            ("saves", "original-load"),
            ("online", "original-multi"),
            ("options", "options"),
            ("editor", "editor"),
            ("credits", "original-credits"),
        ],
        GameId::Wl => &[
            ("continue", "continue"),
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-single"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("editor", "editor"),
            ("replays", "replays"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S1 => &[
            ("continue", "continue"),
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-free"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
    }
}

impl Menu {
    pub(crate) fn games_page(&self) -> Page {
        let make = |g: &GameId| {
            let t = tag(*g);
            let there = self.world.installed(t);
            let item = Item {
                badge: badge(t).into(),
                // (made from its files)
                pic: self.pic(Picture::Game(t.into())).filter(|_| there),
                first: self.world.only == Some(*g),
                ..Item::new(self.id(&format!("look:{t}")), &self.t(&format!("game-{t}")))
            };
            match there {
                true => Item { note: self.world.games.iter().find(|x| x.tag == t).map_or("", |x| x.edition.as_str()).into(), ..item },
                false => Menu::lock(Item { note: self.t("files-lacking").into(), help: self.t("games-lacking").into(), ..item }),
            }
        };
        let items: Vec<Item> = self.world.originals.iter().map(make).collect();
        let chosen = self.world.only.and_then(|g| self.world.originals.iter().position(|x| *x == g));
        let mut p = Page::new("games", "games", &self.t("games"))
            .note(&self.t("games-text"))
            .with("main", Body::Items(Items { chosen, ..Items::new("game-list", items) }));
        if let Some(o) = self.guests() {
            p = p.with("guests", Body::Options(vec![self.option_entry(o, o.value)].into()));
        }
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The option that lets the other games in, if there is another one here.
    fn guests(&self) -> Option<&Opt> {
        self.world.options.iter().find(|o| o.key == "guests").filter(|_| self.world.have().len() > 1)
    }

    /// The guests come or go, or somebody is at home in another game now: what was arranged before
    /// may not be there any more.
    pub(crate) fn guests_changed(&mut self) {
        if !self.others() && !self.world.together() {
            self.world.setup = None;
            self.at.free.failed = None;
            self.at.pack = None;
            self.forget_land();
        }
    }

    pub(crate) fn on_games(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        let Some(t) = name.strip_prefix("look:").filter(|_| e.what == What::Press) else { return };
        let Some(g) = self.world.originals.iter().copied().find(|g| tag(*g) == t) else { return };
        if !self.world.installed(t) {
            // the way to its files, with this game chosen
            self.open(ui, "files");
            self.at.files = format!("folder:{t}");
            return self.refresh(ui);
        }
        if self.world.only != Some(g) {
            self.world.only = Some(g);
            self.guests_changed();
            // its lists begin where they begin, not at a row of the game before
            (self.at.campaigns, self.at.saves, self.at.replays, self.at.maps.list) = Default::default();
            self.at.pack = None;
        }
        self.out(Out::Original(g));
        self.open(ui, "start");
    }

    /// The lessons of a game, if it has any.
    fn lessons(&self, g: GameId) -> Option<&wusel_catalog::Campaign> {
        self.world.campaigns.iter().find(|c| c.source == tag(g) && c.kind == Kind::Tutorial)
    }

    /// In the menu of an original game: all campaigns behind one button and all maps in one list. If
    /// not, both are where that game had them.
    pub(crate) fn tidy(&self) -> bool {
        self.world.options.iter().find(|o| o.key == "menus_tidy").is_none_or(|o| o.value != 0)
    }

    /// The add-ons and mission CDs of a game that have campaigns here, in their order.
    fn packs(&self, g: GameId) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for c in self.world.campaigns.iter().filter(|c| c.source == tag(g) && c.installed) {
            if let Some(p) = &c.pack {
                let name = self.cat(p);
                if !all.contains(&name) {
                    all.push(name);
                }
            }
        }
        all
    }

    /// The campaigns of one add-on, or those of the game itself (`""`).
    pub(crate) fn in_pack<'a>(&'a self, g: GameId, pack: &'a str) -> impl Iterator<Item = &'a wusel_catalog::Campaign> {
        let of = move |c: &&wusel_catalog::Campaign| c.pack.as_ref().map_or(String::new(), |p| self.cat(p)) == pack;
        self.world.campaigns.iter().filter(move |c| c.source == tag(g) && c.kind != Kind::Tutorial).filter(of)
    }

    /// "Campaigns": all of them, or where the add-ons have their own entries those of the game.
    pub(crate) fn open_campaigns(&mut self, ui: &mut Ui) {
        let apart = self.world.alone().filter(|g| !self.tidy() && !self.packs(*g).is_empty() && of_the_original(*g).iter().any(|e| e.0 == "packs"));
        self.at.pack = apart.map(|_| String::new());
        self.open(ui, "campaigns");
    }

    /// An add-on: its campaigns, or the one it has.
    pub(crate) fn open_pack(&mut self, ui: &mut Ui, number: usize) {
        let Some(g) = self.world.only else { return };
        let Some(pack) = self.packs(g).get(number).cloned() else { return };
        let ids: Vec<String> = self.in_pack(g, &pack).filter(|c| c.ready()).map(|c| c.id.clone()).collect();
        if let [id] = &ids[..] {
            return self.open_campaign(ui, id);
        }
        self.at.pack = Some(pack);
        self.at.campaigns = Default::default();
        self.open(ui, "campaigns");
    }

    /// The start page of the menu of one game.
    pub(crate) fn start_of(&self, g: GameId) -> Page {
        let (w, can, tidy) = (&self.world, &self.world.can, self.tidy());
        let entry = |t: &str, word: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        let has_editor = can.editor && g != GameId::S1;
        let single: Vec<Item> = if tidy { Vec::new() } else { alone(g).iter().flat_map(|e| self.start_entry(g, *e)).collect() };
        let entries = if tidy { tidied(g) } else { of_the_original(g) };
        let mut main: Vec<Item> = entries.iter().flat_map(|e| self.start_entry(g, *e)).collect();
        let in_main = |name: &str| entries.iter().any(|e| e.0 == name);
        let mut more = Vec::new();
        let mut add = |on: bool, name: &str, sign: Option<Sign>| {
            if on {
                more.push(self.small(name, name, sign));
            }
        };
        add(!in_main("replays"), "replays", None);
        add(can.ranked, "ranked", Some(Sign::Star));
        add(has_editor && !in_main("editor"), "editor", Some(Sign::Plus));
        add(can.community, "library", None);
        add(can.minds, "minds", Some(Sign::Computer));
        add(!w.honours.is_empty(), "honours", Some(Sign::Star));
        // alone nobody needs to see who is here
        let alone = w.people.len() < 2 && !w.together();
        add(alone, "people", Some(Sign::Person));
        add(w.games.iter().any(|x| x.tag == tag(g) && x.intro), "intro", None);
        add(!in_main("manual") && w.games.iter().any(|x| x.tag == tag(g) && x.manual), "manual", None);
        if let Some(o) = self.guests() {
            let on = o.value != 0;
            let note = self.t(if on { "on" } else { "off" });
            more.push(Item { note: note.into(), ..self.small("guests", "guests", on.then_some(Sign::Check)) });
        }
        more.push(self.small("games", "games", None));
        if let Some((name, help)) = &w.extra {
            more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", None), name) });
        }
        // (the original had no such entry: where it is as it was, a look can put it aside)
        main.push(Item { rank: if tidy { Rank::Normal } else { Rank::Small }, ..entry("behind:more", "original-more") });
        if can.quit {
            main.push(entry("quit", "quit"));
        }
        // whoever has played goes on
        let first = main.iter().position(|i| i.id == self.id("continue")).unwrap_or(0);
        if let Some(i) = main.get_mut(first) {
            i.first = true;
        }
        let mut p = Page::new("start", "start", &self.t(&format!("game-{}", tag(g)))).with("main", Body::Items(Items::new("start-main", main)));
        if !alone {
            p = p.with("people", Body::Party(self.party()));
        }
        if let Some(n) = self.start_news() {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        if !single.is_empty() {
            p = p.with("single", self.small_items("start-single", single));
        }
        p.with("more", self.small_items("start-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// An entry of the main menu, or several, or none.
    fn start_entry(&self, g: GameId, (what, word): (&str, &str)) -> Vec<Item> {
        let (w, can) = (&self.world, &self.world.can);
        let entry = |t: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        let called = |t: String, name: &str| Item { rank: Rank::Normal, ..named(self.small(&t, "campaigns", None), name) };
        let more = || w.has_guests().then(|| Item { rank: Rank::Normal, ..self.small("campaigns", "campaigns", None) });
        match what {
            "each" => {
                // (those of an add-on have its button, if there is one)
                let packs = of_the_original(g).iter().any(|e| e.0 == "packs");
                let all = w.campaigns.iter().filter(|c| c.source == tag(g) && c.kind != Kind::Tutorial && !(packs && c.pack.is_some()));
                all.map(|c| called(format!("campaign:{}", c.id), &self.cat(&c.title))).chain(more()).collect()
            }
            "packs" => self.packs(g).iter().enumerate().map(|(n, name)| called(format!("pack:{n}"), name)).collect(),
            "continue" => {
                let Some(last) = &w.last else { return Vec::new() };
                let save = w.saves.iter().find(|s| last.save.as_ref() == Some(&s.id));
                // (the last game may have been another one)
                if save.is_some_and(|s| !s.games.iter().any(|g| self.shows(*g))) {
                    return Vec::new();
                }
                let all = Menu::line(&[&last.title, &last.note]);
                vec![Item { note: last.title.as_str().into(), help: all.into(), pic: save.and_then(|s| self.pic(s.picture.clone()?)), ..entry(what) }]
            }
            "tutorial" if self.lessons(g).is_none() => Vec::new(),
            "online" if !(can.lan || can.public || can.code) => Vec::new(),
            "editor" if !can.editor => Vec::new(),
            "manual" if !w.games.iter().any(|x| x.tag == tag(g) && x.manual) => Vec::new(),
            _ => vec![entry(what)],
        }
    }

    /// "Tutorial": straight to the lessons.
    pub(crate) fn open_lessons(&mut self, ui: &mut Ui) {
        let id = self.world.only.and_then(|g| self.lessons(g)).map(|c| c.id.clone());
        if let Some(id) = id {
            self.open_campaign(ui, &id);
        }
    }
}
