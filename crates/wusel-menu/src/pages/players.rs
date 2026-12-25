// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody in the match below the pages, for whoever may cheat there: play on as one of them,
//! look at what they have and plan, and the cheats of the originals and of the engine, each with
//! the word the original wants for it. What they do is the client's ([`Out::Trick`]).

use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_ui::{
    node::{Sign, id},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The two that have a button of their own beside the list.
const FIRST: [&str; 2] = ["play", "look"];

impl Menu {
    fn player_items(&self) -> Items {
        self.kept("player-list", &self.at.players, || {
            let make = |p: &Somebody| Item {
                pic: Some(id(&format!("color:{}", p.color))),
                sign: Some(if p.computer { Sign::Computer } else { Sign::Person }),
                badge: p.tribe.map_or("", |t| badge(tag(t.game))).into(),
                note: self.kind_of(p).into(),
                ..Item::new(self.id(&format!("player:{}", p.player)), &self.numbered(p))
            };
            self.world.players.iter().map(make).collect()
        })
    }

    /// `3 · Ann`
    fn numbered(&self, p: &Somebody) -> String {
        Menu::line(&[&p.player.to_string(), &p.name])
    }

    /// The tribe, and whether it is a person.
    fn kind_of(&self, p: &Somebody) -> String {
        let tribe = p.tribe.map_or(String::new(), |t| self.tribe_name(t));
        let who = if p.own { "player-you" } else if p.computer { "player-computer" } else { "player-person" };
        Menu::line(&[&tribe, &self.t(who)])
    }

    fn player_named(&self, name: &str) -> Option<&Somebody> {
        let n: u8 = name.strip_prefix("player:")?.parse().ok()?;
        self.player(n)
    }

    fn player(&self, n: u8) -> Option<&Somebody> {
        self.world.players.iter().find(|p| p.player == n)
    }

    fn trick(&self, (name, word): &(&'static str, String), rank: Rank) -> Item {
        let key = format!("trick-{name}");
        let i = if rank == Rank::Main { self.main(name, &key, None) } else { self.small(name, &key, None) };
        Item { note: word.as_str().into(), ..i }
    }

    pub(crate) fn players(&self) -> Page {
        let (l, items) = (&self.at.players, self.player_items());
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        if items.items.is_empty() {
            return Page::new("players", "players", &self.t("players")).with("story", self.empty("players", "players-help"));
        }
        let mut p = Page::new("players", "players", &self.t("players")).with("list", Body::Items(items.clone())).first(first);
        // (what is told is of the one whom the buttons mean, not of the one somebody points at)
        if let Some(who) = self.chosen_row(&items, l).and_then(|n| self.player_named(&n)) {
            let lines: Vec<String> = std::iter::once(self.kind_of(who)).chain(who.about.iter().cloned()).map(|l| plain(&l)).collect();
            p = p.with("story", Body::Story { title: self.numbered(who).into(), text: lines.join("\n").into(), pic: None });
            let of = |name: &str| who.tricks.iter().find(|t| t.0 == name);
            let mut act: Vec<Item> = Vec::new();
            for t in FIRST.into_iter().filter_map(of) {
                act.push(self.trick(t, if act.is_empty() { Rank::Main } else { Rank::Small }));
            }
            if who.tricks.iter().any(|t| !FIRST.contains(&t.0)) {
                act.push(match act.is_empty() {
                    true => self.main("tricks", "tricks", Some(Sign::Star)),
                    false => self.small("tricks", "tricks", Some(Sign::Star)),
                });
            }
            p = p.with("act", Body::Items(Items::new("player-act", act)));
        }
        let more = vec![self.small("debug", "trick-debug", Some(Sign::Search))];
        p.with("more", self.small_items("player-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// What can be done for one of them, with what the original wants to be typed.
    pub(crate) fn trick_sheet(&self, n: u8) -> Option<Page> {
        let p = self.player(n)?;
        let items: Vec<Item> = p.tricks.iter().filter(|t| !FIRST.contains(&t.0)).map(|t| self.trick(t, Rank::Small)).collect();
        Some(Page::new("seat", "seat", &self.numbered(p)).with("main", Body::Items(Items::new("tricks", items))).with("help", Body::Explain(2)))
    }

    pub(crate) fn on_players(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        let items = self.player_items();
        if name.starts_with("player:") && !self.choose_row("players", &items, name) {
            return;
        }
        if name == "debug" {
            return self.out(Out::Trick { player: 0, trick: name.into() });
        }
        let Some(who) = self.chosen_row(&items, &self.at.players).and_then(|n| self.player_named(&n)) else { return };
        let player = who.player;
        match name {
            "tricks" => self.over(ui, None, Place::At(e.id), Over::Tricks(player)),
            // (a second press on somebody)
            n if n.starts_with("player:") => {
                if who.tricks.iter().any(|t| t.0 == FIRST[0]) {
                    self.out(Out::Trick { player, trick: FIRST[0].into() });
                }
            }
            n => self.on_trick(player, n),
        }
    }

    /// Only what this player has.
    pub(crate) fn on_trick(&mut self, player: u8, name: &str) {
        if self.player(player).is_some_and(|p| p.tricks.iter().any(|t| t.0 == name)) {
            self.out(Out::Trick { player, trick: name.into() });
        }
    }

    /// Nobody cheats by mistake: the first time in a match they are asked.
    pub fn ask_cheats(&mut self, ui: &mut Ui) {
        let q = self.question("ask-cheats", "ask-cheats-text", &["no", "ask-cheats-yes"]);
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Cheats));
    }
}
