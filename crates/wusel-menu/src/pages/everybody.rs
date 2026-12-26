// SPDX-License-Identifier: GPL-3.0-or-later

//! All places of a match at once: fill them with computer players, make those equally strong,
//! put everybody into teams. With a hundred places nobody wants to do that one by one.

use crate::menu::Menu;
use wusel_match::{
    ai::{self, Cheat, Computer, Temper},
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
    pub(crate) fn computer_of_all(&self, s: &Setup) -> Option<Computer> {
        let plays = |c: &Computer, t| ai::find(c).is_some_and(|a| a.about().plays(t));
        let offered = |c: &Computer| (1..).zip(&s.places).any(|(n, p)| p.tribe.filter(|_| p.fixed).map_or_else(|| s.computers(n).iter().any(|o| o.ai == c.ai), |t| plays(c, t)));
        let usual = || (1..=s.places.len() as u8).find_map(|n| s.usual_computer(n));
        if let Some(c) = self.at.free.all.as_ref().filter(|c| ai::find(c).is_some()) {
            // (one of another game is as strong here as it was there)
            return if offered(c) { Some(c.clone()) } else { usual().map(|u| Computer::like(&u.ai, c)) };
        }
        let there: Vec<&Computer> = s.places.iter().filter_map(|p| p.computer.as_ref()).filter(|c| c.ai != ai::SCRIPT).collect();
        let most = there.iter().rev().max_by_key(|c| there.iter().filter(|o| (&o.ai, o.level) == (&c.ai, c.level)).count());
        most.map(|c| Computer::new(&c.ai, c.level)).or_else(usual)
    }

    /// One choice for the whole match: how strong the computer players are. Whoever was arranged
    /// one by one stays as he is.
    pub(crate) fn strength_pick(&self) -> Option<Pick> {
        let s = self.world.setup.as_ref().filter(|_| self.all_open())?;
        let c = self.computer_of_all(s)?;
        let ai = ai::find(&c)?;
        let levels = &ai.about().levels;
        let cheats = |level: u8| ai.about().cheats_at(level).iter().any(|x| x.is_cheating());
        // (in words here: the places below have only the star)
        let marked = || format!("{}, {}", super::free::CHEATS, self.t("cheats"));
        let name = |(n, l): (u8, &String)| self.level_name(l) + &if cheats(n) { marked() } else { String::new() };
        let names = (1..).zip(levels).map(name).collect();
        (levels.len() > 1).then(|| self.pick("computers", "computers", names, usize::from(c.level).saturating_sub(1)))
    }

    /// That choice is there and says already what the star means.
    pub(crate) fn strength_says(&self) -> bool {
        let of_all = || self.computer_of_all(self.world.setup.as_ref()?);
        self.strength_pick().is_some()
            && of_all().is_some_and(|c| ai::find(&c).is_some_and(|a| a.about().cheats_at(c.level).iter().any(|x| x.is_cheating())))
    }

    /// A match that is arranged once more has computer players already: the choice for all is what they are.
    pub(crate) fn strength_as_there(&mut self) {
        let Some(s) = &self.world.setup else { return };
        let there = s.computer_places().into_iter().find(|n| !self.at.free.by_hand.contains(n));
        let Some(c) = there.and_then(|n| s.place(n)?.computer.clone()) else { return };
        if self.at.free.all.as_ref().is_some_and(|a| (&a.ai, a.level) != (&c.ai, c.level)) {
            self.at.free.all = Some(Computer::new(&c.ai, c.level));
        }
    }

    pub(crate) fn choose_strength(&mut self, level: usize) {
        let Some(s) = self.world.setup.as_ref().filter(|_| self.all_open()) else { return };
        let Some(new) = self.computer_of_all(s).map(|c| Computer::new(&c.ai, level as u8 + 1)) else { return };
        let there = s.computer_places();
        // (with nobody else left it is about them)
        if there.iter().all(|n| self.at.free.by_hand.contains(n)) {
            self.at.free.by_hand.retain(|n| !there.contains(n));
        }
        let places: Vec<u8> = there.into_iter().filter(|n| !self.at.free.by_hand.contains(n)).collect();
        self.at.free.all = Some(new.clone());
        self.change(|s| s.set_strength_at(&places, &new));
    }

    /// The host has chosen a computer player for this place, or that nobody plays here.
    pub(crate) fn set_by_hand(&mut self, n: u8, computer: Option<Computer>) {
        let before = self.world.setup.as_ref().and_then(|s| self.computer_of_all(s));
        self.at.free.by_hand.insert(n);
        self.change(|s| _ = s.set_computer(n, computer));
        let Some(s) = &self.world.setup else { return };
        let there = s.computer_places();
        let who = |n: &u8| s.place(*n).and_then(|p| p.computer.as_ref()).map(|c| (&c.ai, c.level));
        match there.first().and_then(who) {
            // (all alike: that is the choice for the match)
            Some((ai, level)) if there.iter().all(|n| who(n) == Some((ai, level))) => {
                self.at.free.all = Some(Computer::new(ai, level));
                self.at.free.by_hand.retain(|n| !there.contains(n));
            }
            _ if self.at.free.all.is_none() => self.at.free.all = before,
            _ => {}
        }
    }

    /// Alone at this machine nobody has to give every place a computer player: they are there,
    /// except where somebody wanted it otherwise. With an open door the places are for people.
    pub(crate) fn places_to_fill(&self) -> Vec<u8> {
        let f = &self.at.free;
        let ours = |s: &&Setup| f.filled && !s.campaign && s.show.is_none() && s.starts.now.is_none();
        let Some(s) = self.world.setup.as_ref().filter(ours).filter(|_| !self.world.together() && !self.others()) else { return Vec::new() };
        // (of a map that is there several times: one of them)
        let of_map = if s.repeat.is_once() { s.places.len() } else { s.repeat.places.len().max(1) };
        s.free_places().into_iter().filter(|n| usize::from(*n) <= of_map && !f.by_hand.contains(n)).collect()
    }

    pub(crate) fn fill_places(&mut self) {
        let free = self.places_to_fill();
        let who = self.world.setup.as_ref().filter(|_| !free.is_empty()).and_then(|s| self.computer_of_all(s));
        if let (Some(c), Some(s)) = (who, &mut self.world.setup) {
            s.fill_places(&free, &c);
        }
    }

    /// Others may come now: whoever only filled a place makes room.
    pub(crate) fn empty_places(&mut self) {
        let f = &self.at.free;
        let Some(s) = self.world.setup.as_ref().filter(|s| f.filled && !s.campaign && s.show.is_none()) else { return };
        let mut places = s.computer_places();
        places.retain(|n| !f.by_hand.contains(n));
        self.change(|s| places.iter().for_each(|n| _ = s.set_computer(*n, None)));
    }

    /// Every place that is still open gets one.
    pub(crate) fn fill_all(&mut self) {
        let Some(s) = self.world.setup.as_ref().filter(|_| self.all_open()) else { return };
        let Some(c) = self.computer_of_all(s) else { return };
        // (whom somebody has chosen stays as he is)
        let chosen = s.computer_places();
        self.at.free.by_hand.retain(|n| chosen.contains(n));
        self.change(|s| _ = s.fill(&c));
    }

    /// The computer players for the places of this map, each at all its levels, once.
    fn computers_of_all(s: &Setup) -> Vec<Computer> {
        // (places without a tribe of their own have the same ones: one of those will do)
        let open = s.places.iter().position(|p| !p.fixed);
        let fixed = s.places.iter().enumerate().filter(|(_, p)| p.fixed).map(|(n, _)| n);
        let mut all: Vec<Computer> = Vec::new();
        for n in open.into_iter().chain(fixed) {
            for c in s.computers(n as u8 + 1) {
                if !all.iter().any(|a| (&a.ai, a.level) == (&c.ai, c.level)) {
                    all.push(c);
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

    /// Whether all computer players start with more. `None`: nobody can.
    fn start_of_all(s: &Setup, now: &Computer) -> Option<bool> {
        let can = |c: &Computer| ai::find(c).is_some_and(|a| a.about().choices.contains(&Cheat::Start));
        let all: Vec<Computer> = s.computer_places().into_iter().filter_map(|n| s.place(n)?.computer.clone()).filter(can).collect();
        let all = if all.is_empty() { vec![now.clone()] } else { all };
        all.iter().any(can).then(|| all.iter().all(|c| c.cheats.contains(&Cheat::Start)))
    }

    pub(crate) fn all_sheet(&self) -> Option<Page> {
        let s = self.world.setup.as_ref().filter(|_| self.all_open())?;
        let now = self.computer_of_all(s);
        let who = Menu::computers_of_all(s);
        let (items, chosen) = self.computer_lines("all-ai", &who, now.as_ref());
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
        if now.as_ref().and_then(ai::find).is_some_and(|a| a.has_tempers()) {
            let mut names = self.temper_names();
            let at = s.temper_of_all().and_then(|now| Temper::ALL.iter().position(|t| *t == now));
            if at.is_none() {
                names.push(self.t("all-teams-own"));
            }
            page = page.with("temper", Body::Pick(self.pick("all-temper", "all-temper", names, at.unwrap_or(Temper::ALL.len()))));
        }
        if let Some(on) = now.as_ref().and_then(|c| Menu::start_of_all(s, c)) {
            let more = Entry::new(self.id("all-start"), &self.t("cheat-start"), &self.t("cheat-help"), Value::Switch(on));
            page = page.with("cheats", Body::Options(vec![more].into()));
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
            (What::Press, "all-fill") => self.fill_all(),
            (What::Press, "all-empty") => {
                self.at.free.filled = false;
                self.at.free.by_hand.clear();
                self.change(|s| {
                    for n in s.computer_places() {
                        s.set_computer(n, None);
                    }
                });
            }
            (What::Press, "others") => self.at.free.others ^= true,
            (What::Press, _) => {
                let Some(line) = name.strip_prefix("all-ai:") else { return };
                let (ai, level) = super::computers::behind(line);
                // (without a level as strong as those that were there)
                let like = now.map(|c| Computer::like(ai, &c)).filter(|_| level.is_none());
                let Some(new) = like.or_else(|| ai::get(ai).map(|_| Computer::new(ai, level.unwrap_or(1)))) else { return };
                self.at.free.all = Some(new.clone());
                self.at.free.by_hand.clear();
                self.change(|s| s.set_computers(&new));
            }
            (What::Choose(l), "all-level") => {
                let Some(new) = now.map(|c| Computer::new(&c.ai, *l as u8 + 1)) else { return };
                self.at.free.all = Some(new.clone());
                self.at.free.by_hand.clear();
                self.change(|s| s.set_strength(&new));
            }
            (What::Choose(at), "all-handicap") => self.set_handicap_of_all(*at),
            (What::Choose(t), "all-temper") => {
                let Some(temper) = Temper::ALL.get(*t).copied() else { return };
                self.change(|s| s.set_temper_of_all(temper));
            }
            (What::Switch(on), "all-start") => {
                let on = *on;
                if let Some(mut c) = now {
                    c.set_cheat(Cheat::Start, on);
                    self.at.free.all = Some(c);
                }
                self.change(|s| {
                    for n in s.computer_places() {
                        let Some(mut c) = s.place(n).and_then(|p| p.computer.clone()) else { continue };
                        if c.set_cheat(Cheat::Start, on) {
                            s.set_computer(n, Some(c));
                        }
                    }
                });
            }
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
