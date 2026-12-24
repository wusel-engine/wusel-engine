// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the original games' menus somebody wants, and the start page as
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

/// The entries of a game's main menu: what they open, and the word on them. `each`: one for every
/// campaign.
fn entries(g: GameId) -> &'static [(&'static str, &'static str)] {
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
            ("each", ""),
            ("continue", "original-resume"),
            ("saves", "original-load"),
            ("free", "original-unlimited"),
            ("online", "original-multi"),
            ("options", "options"),
            ("editor", "editor"),
            ("credits", "original-credits"),
        ],
        _ => &[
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
            let item = Item {
                badge: badge(t).into(),
                pic: self.pic(Picture::Game(t.into())),
                first: self.world.only == Some(*g),
                ..Item::new(self.id(&format!("look:{t}")), &self.t(&format!("game-{t}")))
            };
            match self.world.installed(t) {
                true => Item { note: self.world.games.iter().find(|x| x.tag == t).map_or("", |x| x.edition.as_str()).into(), ..item },
                false => Menu::lock(Item { note: self.t("files-lacking").into(), help: self.t("games-lacking").into(), ..item }),
            }
        };
        let items: Vec<Item> = self.world.originals.iter().map(make).collect();
        let chosen = self.world.only.and_then(|g| self.world.originals.iter().position(|x| *x == g));
        Page::new("games", "games", &self.t("games"))
            .note(&self.t("games-text"))
            .with("main", Body::Items(Items { chosen, ..Items::new("game-list", items) }))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_games(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(t) = name.strip_prefix("look:").filter(|_| e.what == What::Press) else { return };
        let Some(g) = self.world.originals.iter().copied().find(|g| tag(*g) == t) else { return };
        if !self.world.installed(t) {
            // the way to its files, with this game chosen
            self.open(ui, "files");
            self.at.files = format!("folder:{t}");
            return self.refresh(ui);
        }
        self.world.only = Some(g);
        self.out(Out::Original(g));
        self.open(ui, "start");
    }

    /// The lessons of a game, if it has any.
    fn lessons(&self, g: GameId) -> Option<&wusel_catalog::Campaign> {
        self.world.campaigns.iter().find(|c| c.source == tag(g) && c.kind == Kind::Tutorial)
    }

    /// The start page of the menu of one game.
    pub(crate) fn start_of(&self, g: GameId) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        let entry = |t: &str, word: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        let has_editor = can.editor && g != GameId::S1;
        let mut main = Vec::new();
        for (what, word) in entries(g) {
            match *what {
                "each" => {
                    let all = w.campaigns.iter().filter(|c| c.source == tag(g) && c.kind != Kind::Tutorial);
                    main.extend(all.map(|c| named(entry(&format!("campaign:{}", c.id), "campaigns"), &self.cat(&c.title))));
                }
                "continue" => {
                    let Some(last) = &w.last else { continue };
                    let save = w.saves.iter().find(|s| last.save.as_ref() == Some(&s.id));
                    // (the last game may have been another one)
                    if save.is_none_or(|s| s.games.contains(&g)) {
                        let note = Menu::line(&[&last.title, &last.note]);
                        main.push(Item { note: note.into(), pic: save.and_then(|s| self.pic(s.picture.clone()?)), ..entry(what, word) });
                    }
                }
                "tutorial" if self.lessons(g).is_none() => {}
                "online" if !(can.lan || can.public || can.code) => {}
                "editor" if !has_editor => {}
                _ => main.push(entry(what, word)),
            }
        }
        let in_main = |name: &str| entries(g).iter().any(|e| e.0 == name);
        let mut more = vec![self.small("replays", "replays", None)];
        let mut add = |on: bool, name: &str, sign: Option<Sign>| {
            if on {
                more.push(self.small(name, name, sign));
            }
        };
        add(can.ranked, "ranked", Some(Sign::Star));
        add(has_editor && !in_main("editor"), "editor", Some(Sign::Plus));
        add(can.community, "library", None);
        add(can.minds, "minds", Some(Sign::Computer));
        add(!w.honours.is_empty(), "honours", Some(Sign::Star));
        // alone nobody needs to see who is here
        let alone = w.people.len() < 2 && !w.together();
        add(alone, "people", Some(Sign::Person));
        add(true, "games", None);
        if let Some((name, help)) = &w.extra {
            more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", None), name) });
        }
        main.push(entry("behind:more", "original-more"));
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
        p.with("more", self.small_items("start-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// "Tutorial": straight to the lessons.
    pub(crate) fn open_lessons(&mut self, ui: &mut Ui) {
        let id = self.world.only.and_then(|g| self.lessons(g)).map(|c| c.id.clone());
        if let Some(id) = id {
            self.open_campaign(ui, &id);
        }
    }
}
