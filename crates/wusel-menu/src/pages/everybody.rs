// SPDX-License-Identifier: GPL-3.0-or-later

//! All places of a match at once: fill them with computer players, make those equally strong,
//! put everybody into teams. With a hundred places nobody wants to do that one by one.

use crate::menu::Menu;
use wusel_match::{
    ai::{self, Computer},
    setup::Setup,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, What},
};

/// How many teams there are to choose from, as far as each has two players.
const TEAMS: [u8; 8] = [0, 2, 3, 4, 6, 8, 16, 32];

/// The teams of all places.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Teams {
    /// As somebody chose for each.
    Own,
    /// So many, about equally large; 0: none.
    Even(u8),
    /// One for each copy of a repeated map.
    Copies,
}

impl Menu {
    /// Whether the host can change all places at once: a mission has its own.
    pub(crate) fn all_open(&self) -> bool {
        self.world.host() && self.world.setup.as_ref().is_some_and(|s| !s.campaign && s.places.len() > 1)
    }

    /// The computer player that the sheet is about: the one somebody chose there, else the one most
    /// places have, else the usual one.
    fn computer_of_all(&self, s: &Setup) -> Option<Computer> {
        let offered = |c: &Computer| s.places.iter().any(|p| !p.fixed || p.tribe.is_some_and(|t| ai::find(c).is_some_and(|a| a.about().plays(t))));
        if let Some(c) = self.at.free.all.as_ref().filter(|c| ai::find(c).is_some() && offered(c)) {
            return Some(c.clone());
        }
        let there: Vec<&Computer> = s.places.iter().filter_map(|p| p.computer.as_ref()).collect();
        let most = there.iter().rev().max_by_key(|c| there.iter().filter(|o| (&o.ai, o.level) == (&c.ai, c.level)).count());
        most.map(|c| Computer::new(&c.ai, c.level)).or_else(|| (1..=s.places.len() as u8).find_map(|n| s.usual_computer(n)))
    }

    /// The computer players for the places of this map, each once.
    fn computers_of_all(s: &Setup) -> Vec<String> {
        // (places without a tribe of their own have the same ones: one of those will do)
        let open = s.places.iter().position(|p| !p.fixed);
        let fixed = s.places.iter().enumerate().filter(|(_, p)| p.fixed).map(|(n, _)| n);
        let mut all: Vec<String> = Vec::new();
        for n in open.into_iter().chain(fixed) {
            for c in s.computers(n as u8 + 1) {
                if !all.contains(&c.ai) {
                    all.push(c.ai);
                }
            }
        }
        all
    }

    /// What there is to choose from, and what they are now.
    fn teams_of_all(s: &Setup) -> (Vec<Teams>, usize) {
        let mut all: Vec<Teams> = TEAMS.into_iter().filter(|t| *t == 0 || usize::from(*t) * 2 <= s.places.len()).map(Teams::Even).collect();
        let copies = s.copies_teamed();
        if copies.is_some() {
            all.insert(1, Teams::Copies);
        }
        let now = if copies == Some(true) { Teams::Copies } else { s.teams_shared().map_or(Teams::Own, Teams::Even) };
        let at = all.iter().position(|t| *t == now).unwrap_or_else(|| {
            all.insert(0, Teams::Own);
            0
        });
        (all, at)
    }

    pub(crate) fn all_sheet(&self) -> Option<Page> {
        let s = self.world.setup.as_ref().filter(|_| self.all_open())?;
        let now = self.computer_of_all(s);
        let who = Menu::computers_of_all(s);
        let item = |id: &String| {
            let ai = ai::get(id)?;
            let about = ai.about();
            let by = if about.author.is_empty() { String::new() } else { self.tw("by", &[("name", &about.author)]) };
            let help = Some(self.ai_text(about)).filter(|t| !t.is_empty()).unwrap_or_else(|| self.t("all-who-help"));
            Some(Item { sign: Some(Sign::Computer), note: by.into(), help: help.into(), rank: Rank::Small, ..Item::new(self.id(&format!("all-ai:{id}")), &self.ai_title(about)) })
        };
        let items: Vec<Item> = who.iter().filter_map(item).collect();
        let chosen = now.as_ref().and_then(|c| who.iter().position(|id| *id == c.ai));
        let computers = s.computer_places().len();
        let people = s.players().len() - computers;
        let free = s.places.iter().filter(|p| !p.closed).count() - s.players().len();
        let count = [("places", s.places.len()), ("people", people), ("computers", computers), ("free", free)].map(|(k, n)| (k, n.to_string()));
        let count: Vec<(&str, &str)> = count.iter().map(|(k, n)| (*k, n.as_str())).collect();
        let count = self.tw("all-count", &count);
        let count = self.too_large(s).map_or(count.clone(), |hint| format!("{count}. {hint}"));
        let mut page = Page::new("seat", "seat", &self.t("all-places")).note(&count);
        page = page.with("main", Body::Items(Items { chosen, ..Items::new("all-who", items) }));
        if let Some(c) = &now
            && let Some(ai) = ai::find(c)
            && ai.about().levels.len() > 1
        {
            let names = ai.about().levels.iter().map(|l| self.level_name(l)).collect();
            page = page.with("level", Body::Pick(self.pick("all-level", "all-level", names, usize::from(c.level).saturating_sub(1))));
        }
        let (teams, at) = Menu::teams_of_all(s);
        let name = |t: &Teams| match t {
            Teams::Own => self.t("all-teams-own"),
            Teams::Copies => self.t("all-teams-copies"),
            Teams::Even(0) => self.t("team-none"),
            Teams::Even(n) => self.tw("all-teams-n", &[("n", &n.to_string())]),
        };
        page = page.with("team", Body::Pick(self.pick("all-teams", "col-team", teams.iter().map(name).collect(), at)));
        if let Some(pick) = self.handicap_of_all(s) {
            page = page.with("handicap", Body::Pick(pick));
        }
        let mut more = Vec::new();
        if free > 0 && now.is_some() {
            more.push(self.small("all-fill", "all-fill", Some(Sign::Plus)));
        }
        if computers > 0 {
            more.push(self.small("all-empty", "all-empty", Some(Sign::Cross)));
        }
        if !more.is_empty() {
            page = page.with("more", self.small_items("all-more", more));
        }
        let first = if free > 0 { self.id("all-fill") } else { self.id("all-teams") };
        Some(page.with("help", Body::Explain(2)).first(first))
    }

    pub(crate) fn on_all(&mut self, e: &Event, name: &str) {
        let Some(s) = self.world.setup.as_ref().filter(|_| self.all_open()) else { return };
        let now = self.computer_of_all(s);
        match (&e.what, name) {
            (What::Press, "all-fill") => {
                if let Some(c) = now {
                    self.change(|s| _ = s.fill(&c));
                }
            }
            (What::Press, "all-empty") => self.change(|s| {
                for n in s.computer_places() {
                    s.set_computer(n, None);
                }
            }),
            (What::Press, _) => {
                let Some(ai) = name.strip_prefix("all-ai:") else { return };
                // as strong as those that were there
                let Some(new) = now.map(|c| Computer::like(ai, &c)).or_else(|| ai::get(ai).map(|_| Computer::new(ai, 1))) else { return };
                self.at.free.all = Some(new.clone());
                self.change(|s| s.set_computers(&new));
            }
            (What::Choose(l), "all-level") => {
                let Some(new) = now.map(|c| Computer::new(&c.ai, *l as u8 + 1)) else { return };
                self.at.free.all = Some(new.clone());
                self.change(|s| s.set_strength(&new));
            }
            (What::Choose(at), "all-handicap") => self.set_handicap_of_all(*at),
            (What::Choose(t), "all-teams") => {
                let teams = Menu::teams_of_all(s).0.get(*t).copied();
                self.change(|s| match teams {
                    Some(Teams::Even(n)) => s.share_teams(n),
                    Some(Teams::Copies) => s.team_copies(),
                    Some(Teams::Own) | None => {}
                });
            }
            _ => {}
        }
    }
}
