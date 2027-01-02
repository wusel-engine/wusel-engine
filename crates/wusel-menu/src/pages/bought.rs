// SPDX-License-Identifier: GPL-3.0-or-later

//! Whoever plays says that they have bought the games that were found, before copies of them are made in our own folder: one
//! switch for all that have a tick. The page comes before the first menu, and once more with games found later or copied by an
//! earlier version. Whoever puts it off plays from the folder of the game and is asked again the next time, and so is whoever
//! takes the tick from a game.

use crate::{menu::Menu, out::Out, world::tag};
use std::collections::BTreeSet;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

/// The kind of the page.
pub const KIND: &str = "bought";

#[derive(Default)]
pub struct Bought {
    /// Not these.
    without: BTreeSet<GameId>,
    /// "I have bought these games."
    sure: bool,
    /// Not now: until the program ends.
    later: bool,
}

impl Menu {
    pub(crate) fn asks_bought(&self) -> bool {
        // (in the menu of a game that somebody has said it of nobody is asked about the others; and nobody is asked before all
        // that was said is forgotten)
        let w = &self.world;
        let about = w.only.or(w.home).map_or(!w.to_confirm.is_empty(), |g| w.to_confirm.contains(&g));
        about && !self.at.bought.later && w.over.is_none() && !w.starts_over
    }

    pub(crate) fn bought(&self) -> Page {
        // (nobody is asked: it is only looked at)
        let all = if self.world.to_confirm.is_empty() { self.world.have() } else { self.world.to_confirm.clone() };
        let line = |g: &GameId| {
            let t = tag(*g);
            Entry::new(self.id(&format!("bought:{t}")), &self.t(&format!("game-{t}")), &self.t("bought-one-help"), Value::Switch(!self.at.bought.without.contains(g)))
        };
        let sure = Entry::new(self.id("bought-all"), &self.t("bought-all"), &self.t("bought-help"), Value::Switch(self.at.bought.sure));
        let entries: Vec<Entry> = all.iter().map(line).chain([sure]).collect();
        let first = self.id("bought-all");
        let none = self.bought_ones().is_empty();
        let ok = Item { locked: none, help: self.t(if none { "bought-none" } else { "bought-text" }).into(), ..self.main("bought-ok", "bought-ok", Some(Sign::Check)) };
        let later = Item { help: self.t("bought-later").into(), ..self.small("bought-later", "later", None) };
        Page::new(KIND, KIND, &self.t("bought"))
            .note(&self.t("bought-text"))
            .with("main", Body::Options(entries.into()))
            .with("act", Body::Items(Items::new("bought-act", vec![ok, later])))
            .with("help", Body::Explain(2))
            .first(first)
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The games that are confirmed with the button.
    fn bought_ones(&self) -> Vec<GameId> {
        let b = &self.at.bought;
        self.world.to_confirm.iter().filter(|g| b.sure && !b.without.contains(g)).copied().collect()
    }

    pub(crate) fn on_bought(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Switch(on), "bought-all") => {
                self.at.bought.sure = *on;
                self.refresh(ui);
            }
            (What::Switch(on), _) => {
                let Some(g) = GameId::ALL.into_iter().find(|g| name.strip_prefix("bought:") == Some(tag(*g))) else { return };
                if *on { self.at.bought.without.remove(&g) } else { self.at.bought.without.insert(g) };
                self.refresh(ui);
            }
            (What::Press, "bought-ok") if !self.bought_ones().is_empty() => {
                let games = self.bought_ones();
                // (said of these, and not of those that are found later)
                self.at.bought.sure = false;
                self.world.to_confirm.retain(|g| !games.contains(g));
                self.out(Out::Confirmed(games));
                self.put_off(ui);
            }
            (What::Press, "bought-later") => self.put_off(ui),
            _ => {}
        }
    }

    /// On to what comes next; nobody is asked twice while the program runs.
    pub(crate) fn put_off(&mut self, ui: &mut Ui) {
        self.at.bought.later = true;
        self.open(ui, self.opening());
    }
}
