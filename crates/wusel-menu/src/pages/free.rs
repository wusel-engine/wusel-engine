// SPDX-License-Identifier: GPL-3.0-or-later

//! Free play: a match being arranged, alone or as a room for others.

use super::start::device;
use crate::{
    menu::{Menu, Over, color},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use std::path::PathBuf;
use wusel_catalog::What as Map;
use wusel_input::{action::Action, device::{KEYBOARD, MOUSE, TOUCH}, seat::SeatEvent};
use wusel_match::{
    GameId,
    ai::{self, Computer},
    setup::{Device, Place as Start, Problem, Setup, Tribe, WL_GOALS, WL_STARTS, Wish, WlGame},
};
use wusel_ui::{
    node::{Column, Len, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Free {
    /// The line somebody writes.
    pub say: String,
    /// Name of the map that is being read.
    pub waiting: Option<String>,
    /// Why there is no map.
    pub failed: Option<String>,
    /// What the picture of the map shows.
    pub shown: Option<Picture>,
    /// Nobody chose the map: it may change when more people come.
    pub auto: bool,
    /// What was chosen for a map of Widelands.
    pub wl: Option<WlGame>,
    /// The computer player that somebody chose for all places.
    pub all: Option<Computer>,
    pub peace: Peace,
}

/// Where the peace time of the match comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Peace {
    /// From the preset.
    #[default]
    Usual,
    /// Proposed for a random map: this value of the option.
    Proposed(i32),
    /// Somebody chose it, and it stays.
    Chosen,
}

/// Minutes of peace that a match on a random map proposes, by the strongest computer player: easy,
/// normal, hard.
const PEACE: [u16; 3] = [90, 60, 45];

/// Somebody took a seat at this screen or left it.
pub enum Seated {
    Joined(Device),
    Left,
    Other,
}

impl From<SeatEvent> for Seated {
    fn from(e: SeatEvent) -> Seated {
        match e {
            SeatEvent::Joined(d) if d == MOUSE || d == KEYBOARD => Seated::Joined(Device::Mouse),
            SeatEvent::Joined(d) if d == TOUCH => Seated::Joined(Device::Touch),
            SeatEvent::Joined(_) => Seated::Joined(Device::Controller),
            SeatEvent::Left => Seated::Left,
            _ => Seated::Other,
        }
    }
}

const DOORS: [(Door, &str); 5] =
    [(Door::Here, "door-here"), (Door::Lan, "door-lan"), (Door::Friends, "door-friends"), (Door::Public, "door-public"), (Door::Code, "door-code")];

impl Menu {
    // ---- people at this screen ----

    pub(crate) fn seated(&mut self, seat: usize, what: Seated) {
        match what {
            Seated::Joined(device) => {
                // somebody was made up before anybody touched anything
                if let Some(p) = self.world.people.iter_mut().find(|p| p.seat == seat) {
                    p.device = device;
                    return self.change(|s| {
                        if let Some(p) = s.people.iter_mut().find(|p| p.machine == 0 && p.local == seat as u8) {
                            p.device = device;
                        }
                    });
                }
                let name = self.tw("player-number", &[("n", &(seat + 1).to_string())]);
                self.world.people.push(Local { seat, name: name.clone(), device });
                self.world.people.sort_by_key(|p| p.seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Join { local: seat as u8, name, device });
                    self.make_room(seat as u8);
                }
            }
            Seated::Left => {
                self.world.people.retain(|p| p.seat != seat);
                if self.world.setup.is_some() {
                    self.wish(Wish::Leave { local: seat as u8 });
                }
            }
            _ => {}
        }
    }

    /// Whoever found no place gets that of a computer player. If there is none
    /// left and nobody chose the map, a larger one comes.
    fn make_room(&mut self, local: u8) {
        let Some(s) = self.world.setup.as_ref().filter(|s| !s.campaign && self.world.host()) else { return };
        if s.person(0, local).is_none_or(|p| p.place.is_some()) {
            return;
        }
        if s.repeat.as_needed {
            let mut there = false;
            self.change(|s| there = s.seat(0, local));
            if there {
                return;
            }
        }
        let Some(s) = self.world.setup.as_ref() else { return };
        let computer = |n: &u8| s.place(*n).is_some_and(|p| p.computer.is_some());
        if let Some(n) = (1..=s.places.len() as u8).rev().find(computer) {
            return self.change(|s| {
                s.set_computer(n, None);
                _ = s.apply(0, Wish::Sit { local, place: Some(n) });
            });
        }
        if self.at.free.auto && self.at.free.waiting.is_none() && !self.others()
            && let Some(path) = self.map_for_all()
        {
            self.take_map(path);
            self.at.free.auto = true;
        }
    }

    /// Everybody at this screen is in the match; without anybody the first
    /// player is made up.
    fn join_all(&mut self) {
        if self.world.people.is_empty() {
            let name = self.tw("player-number", &[("n", "1")]);
            self.world.people.push(Local { seat: 0, name, device: Device::Mouse });
        }
        for p in self.world.people.clone() {
            if self.world.setup.as_ref().is_some_and(|s| s.person(self.world.machine, p.seat as u8).is_none()) {
                self.wish(Wish::Join { local: p.seat as u8, name: p.name, device: p.device });
            }
        }
    }

    /// Something people here want for themselves.
    pub(crate) fn wish(&mut self, w: Wish) {
        if !self.world.host() {
            return self.out(Out::Wish(w));
        }
        self.change(|s| _ = s.apply(0, w));
    }

    /// The host changes the match.
    pub(crate) fn change(&mut self, f: impl FnOnce(&mut Setup)) {
        let Some(s) = self.world.setup.as_mut().filter(|_| self.world.machine == 0) else { return };
        let before = s.clone();
        f(s);
        s.share_tribes(None);
        self.mend_repeat(&before);
        self.mend_starts(&before);
        self.mend_peace();
        self.name_rules();
        if let Some(s) = self.world.setup.as_ref().filter(|s| **s != before) {
            let s = Box::new(s.clone());
            self.out(Out::Setup(s));
        }
    }

    /// The others read which preset it is, and whether this match has something else in places. (Where people
    /// begin and how often the map is there are set for every match and shown on their own.)
    fn name_rules(&mut self) {
        let Some(s) = &self.world.setup else { return };
        // (a proposed peace time comes from the preset, too)
        let proposed = matches!(self.at.free.peace, Peace::Proposed(_));
        let of_match = |key: &str| key.starts_with("start_") || key == "repeat_map" || (proposed && key == "peace_time");
        let of_preset = |o: &&Opt| o.rule && o.presets.is_some() && !of_match(&o.key);
        let other = |p: &Preset| self.world.options.iter().filter(of_preset).any(|o| s.options.iter().any(|v| v.0 == o.key && v.1 != p.value(o)));
        let changed = self.world.presets.get(self.world.preset).is_some_and(other);
        let called = if s.campaign { Default::default() } else { self.rules_called(changed) };
        if let Some(s) = &mut self.world.setup {
            s.called = called;
        }
    }

    /// Peace at the beginning on a random map. It follows the computer players until somebody
    /// chooses another one.
    fn mend_peace(&mut self) {
        let key = "peace_time";
        let is = |s: &Setup| s.options.iter().find(|o| o.0 == key).map(|o| o.1);
        let Some((s, now)) = self.world.setup.as_ref().and_then(|s| Some((s, is(s)?))) else { return };
        match self.at.free.peace {
            Peace::Chosen => return,
            // (who has one in the preset keeps it)
            Peace::Usual if now != 0 => return,
            Peace::Proposed(p) if p != now => return self.at.free.peace = Peace::Chosen,
            _ => {}
        }
        let new = self.proposed_peace(s);
        self.at.free.peace = new.map_or(Peace::Usual, Peace::Proposed);
        let new = new.unwrap_or(0);
        self.world.setup.iter_mut().flat_map(|s| &mut s.options).filter(|o| o.0 == key).for_each(|o| o.1 = new);
    }

    fn proposed_peace(&self, s: &Setup) -> Option<i32> {
        let random = match &self.at.free.shown {
            Some(Picture::Generated(_)) => true,
            Some(Picture::Map(path)) => wusel_match::setup::random::is_name(path),
            _ => false,
        };
        let known = |key: &str| self.world.options.iter().find(|o| o.key == key);
        let wanted = known("random_peace").zip(self.world.presets.get(self.world.preset)).is_some_and(|(o, p)| p.value(o) != 0);
        let counts = known("peace_time").is_some_and(|o| self.fits_game(o, tag(s.rules())));
        let level = s.strongest().filter(|_| random && wanted && counts && !s.campaign)?;
        Some(wusel_match::options::peace_time(PEACE[usize::from(level.min(2))]))
    }

    pub(crate) fn others(&self) -> bool {
        !self.world.host() || self.world.setup.as_ref().is_some_and(|s| s.machines.len() > 1)
    }

    // ---- the map ----

    pub(crate) fn wait_for_map(&mut self, name: &str) {
        (self.at.free.waiting, self.at.free.failed) = (Some(name.into()), None);
    }

    /// Play on this map.
    pub(crate) fn take_map(&mut self, path: PathBuf) {
        let Some(m) = self.world.maps.iter().find(|m| m.path() == Some(&path)) else { return };
        let (game, name) = (m.game, self.cat(&m.name));
        self.wait_for_map(&name);
        self.at.free.shown = Some(Picture::Map(path.clone()));
        self.at.free.auto = false;
        self.world.last_map = Some(path.clone());
        self.out(Out::OpenMap { game, path, name });
    }

    /// A match without a map begins with the last one, or with one that fits.
    pub(crate) fn first_map(&mut self) {
        let f = &self.at.free;
        if !["free", "people", "starts", "repeat"].contains(&self.page()) || self.world.setup.is_some() || f.waiting.is_some() || f.failed.is_some() || !self.world.host() {
            return;
        }
        let people = self.world.people.len() as u8;
        let last = |l: &&PathBuf| self.world.maps.iter().any(|m| m.path() == Some(l) && m.players >= people);
        let last = self.world.last_map.as_ref().filter(last).cloned();
        let known = last.is_some() || self.world.maps_done;
        match last.or_else(|| self.map_for_all()) {
            Some(p) if known => {
                self.take_map(p);
                self.at.free.auto = true;
            }
            None if self.world.maps_done => self.at.free.failed = Some(self.t("free-no-maps")),
            // the list is still being read
            _ => {}
        }
    }

    /// A small map with places for everybody at this screen.
    fn map_for_all(&self) -> Option<PathBuf> {
        let people = self.world.people.len() as u8;
        let places = people.max(2)..=people.max(4);
        let fits = |g: GameId, m: &&wusel_catalog::MapEntry| {
            m.game == g && !m.single_player && places.contains(&m.players) && m.needs.is_none() && matches!(m.what, Map::File(_))
        };
        let maps = &self.world.maps;
        let of = |g: &GameId| maps.iter().filter(|m| fits(*g, m)).min_by_key(|m| (m.extent(), &m.source));
        [GameId::S4, GameId::S3, GameId::S2, GameId::Wl, GameId::S1].iter().find_map(of)?.path().map(PathBuf::from)
    }

    /// The map that was asked for is there: a setup made with
    /// `Setup::for_map` (or `set_campaign`). People, computers and rules stay.
    pub fn map_opened(&mut self, ui: &mut Ui, map: Result<Setup, String>) {
        self.at.free.waiting = None;
        match map {
            Err(why) => {
                if self.world.setup.is_none() {
                    self.at.free.failed = Some(why.clone());
                }
                self.error(ui, &why);
            }
            Ok(new) => {
                self.at.free.failed = None;
                self.forget_land();
                let fresh = self.world.setup.is_none();
                let setup = match self.world.setup.take() {
                    Some(mut old) if !old.campaign && !new.campaign => {
                        let fixed = new.places.iter().map(|p| p.tribe.filter(|_| p.fixed)).collect();
                        let before = old.repeat.clone();
                        let wishes = old.wl.or(self.at.free.wl);
                        old.set_map(new.map.clone(), fixed);
                        old.goods = new.goods;
                        // (a map of another game that is played like that has nothing special)
                        old.wl = old.wl.map(|_| new.wl.unwrap_or_default()).map(|map| wishes.map_or(map, |w| w.on(map)));
                        for (n, p) in new.places.iter().enumerate() {
                            old.places[n].team = p.team;
                            if p.closed {
                                old.set_closed(n as u8 + 1, true);
                            }
                        }
                        old.repeat_as_before(&new, &before);
                        old
                    }
                    Some(old) => {
                        // a mission has places and people of its own
                        let mut s = Setup { machines: old.machines, shared: new.campaign, ..new };
                        for p in old.people {
                            s.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device });
                        }
                        s
                    }
                    None => new,
                };
                self.world.setup = Some(setup);
                self.join_all();
                for p in self.world.people.clone() {
                    self.make_room(p.seat as u8);
                }
                let have = self.world.have();
                let alone = !self.others();
                self.change(|s| {
                    if let Some(m) = s.machines.first_mut() {
                        m.games = have;
                    }
                    if alone && !s.campaign && s.players().len() < 2 {
                        opponents(s);
                    }
                });
                if fresh {
                    self.set_rules();
                }
                if let Some(s) = self.world.setup.clone() {
                    self.out(Out::Setup(Box::new(s)));
                }
            }
        }
        self.refresh(ui);
    }

    /// The options everybody shares, from the host's preset.
    pub(crate) fn set_rules(&mut self) {
        let Some(p) = self.world.presets.get(self.world.preset) else { return };
        let rules = self.world.options.iter().filter(|o| o.rule && o.presets.is_some());
        let rules: Vec<(String, i32)> = rules.map(|o| (o.key.clone(), p.value(o))).collect();
        self.at.free.peace = Peace::Usual;
        self.change(|s| {
            s.set_options(rules);
            s.starts_as_optioned();
            s.repeat_as_optioned();
        });
    }

    /// An option for this match only.
    pub(crate) fn option_of_match(&mut self, key: &str, what: &What) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let Some(v) = self.new_value(o, what) else { return };
        if key == "peace_time" {
            self.at.free.peace = Peace::Chosen;
        }
        self.change(|s| {
            let mut all = std::mem::take(&mut s.options);
            match all.iter_mut().find(|x| x.0 == key) {
                Some(x) => x.1 = v,
                None => all.push((key.into(), v)),
            }
            s.set_options(all);
            if key.starts_with("start_") {
                s.starts_as_optioned();
            }
        });
    }

    // ---- the page ----

    pub(crate) fn door_names(&self) -> Vec<(Door, String)> {
        let can = &self.world.can;
        let there = |d: Door| match d {
            Door::Here => true,
            Door::Lan => can.lan,
            Door::Friends => can.friends,
            Door::Public => can.public,
            Door::Code => can.code,
        };
        DOORS.iter().filter(|d| there(d.0)).map(|d| (d.0, self.t(d.1))).collect()
    }

    /// The person of this machine at a place, the first if there are several.
    pub(crate) fn own_at(&self, s: &Setup, place: u8) -> Option<u8> {
        s.at(place).find(|p| p.machine == self.world.machine).map(|p| p.local)
    }

    /// The one of the original game has no name of its own.
    pub(crate) fn ai_title(&self, a: &ai::About) -> String {
        if a.original { self.t("ai-original") } else { a.name.clone() }
    }

    /// "Anna (hard, cheats)": whoever cheats is marked, also where only the
    /// host has that computer player.
    pub(crate) fn computer_name(&self, c: &Computer) -> String {
        let known = ai::find(c);
        let about = known.as_ref().map(|a| a.about());
        let name = about.map_or_else(|| c.name.clone(), |a| self.ai_title(a));
        let level = match about {
            Some(a) if a.levels.len() < 2 => None,
            Some(a) => a.levels.get(usize::from(c.level).saturating_sub(1)).map(|l| self.level_name(l)),
            None => Some(c.level.to_string()),
        };
        let more: Vec<String> = level.into_iter().chain((!c.cheats.is_empty()).then(|| self.t("cheats"))).collect();
        if more.is_empty() { name } else { format!("{name} ({})", more.join(", ")) }
    }

    /// One line per cheat, in plain words; empty if there are none.
    pub(crate) fn cheat_lines(&self, cheats: &[ai::Cheat]) -> Vec<String> {
        cheats.iter().map(|c| self.t(&format!("cheat-{}", c.name()))).collect()
    }

    pub(crate) fn level_name(&self, level: &str) -> String {
        self.known(&format!("ai-level-{}", level.replace(' ', "-")), &[]).unwrap_or_else(|| level.into())
    }

    /// What somebody plays at place `n`, with the game where there is a choice
    /// between several: most of them have Romans. Whoever has the pictures of another game's tribe
    /// is called after that one, with the tribe whose economy it has. Who lives by the rules of
    /// another game than at home is "III Vikings (IV)": those who play at home are "IV Vikings".
    pub(crate) fn tribe_at(&self, s: &Setup, n: u8) -> String {
        let tribe = s.place(n).and_then(|p| p.tribe);
        if let Some(guise) = s.place(n).and_then(|p| p.guise) {
            return format!("{} {}", crate::world::badge(crate::world::tag(guise.game)), self.disguised(guise, tribe));
        }
        let Some(t) = tribe else { return self.t("by-chance") };
        let name = self.tribe_name(t);
        let badge = |t: Tribe| crate::world::badge(crate::world::tag(t.game));
        if t.is_adopted() {
            return format!("{} {name} ({})", badge(t), badge(t.home()));
        }
        match s.all_tribes(n).iter().any(|o| o.game != t.game) {
            true => format!("{} {name}", badge(t)),
            false => name,
        }
    }

    /// The pictures of one tribe with the economy of another: "Egyptians (Trojans)".
    pub(crate) fn disguised(&self, guise: Tribe, economy: Option<Tribe>) -> String {
        let economy = economy.map_or_else(|| self.t("by-chance"), |t| self.tribe_name(t));
        format!("{} ({economy})", self.tribe_name(guise))
    }

    pub(crate) fn team_name(&self, team: u8) -> String {
        if team == 0 { self.t("team-none") } else { self.tw("team", &[("n", &team.to_string())]) }
    }

    fn free_row(&self, s: &Setup, n: u8, p: &Start) -> Person {
        let cell = |name: String, text: String, help: &str| Cell::Press { id: self.id(&name), name: text.into(), help: self.t(help).into() };
        let (host, own) = (self.world.host(), self.own_at(s, n));
        let names: Vec<&str> = s.at(n).map(|p| p.name.as_str()).collect();
        let who = if !names.is_empty() {
            names.join(" + ")
        } else if let Some(c) = &p.computer {
            self.computer_name(c)
        } else {
            self.t(if p.closed { "place-closed" } else { "place-open" })
        };
        // guests may look at a computer player too: how it cheats is no secret
        let who = if s.campaign || (!host && p.closed) {
            Cell::Name(who.into())
        } else {
            cell(format!("who:{n}"), who, "who-help")
        };
        let mine = own.is_some() || (host && p.computer.is_some() && !s.campaign);
        let (mut tribe, mut team, mut state) = (Cell::Empty, Cell::Empty, Cell::Empty);
        if s.taken(n) {
            let name = self.tribe_at(s, n);
            tribe = if mine && self.can_choose_tribe(s, n) { cell(format!("tribe:{n}"), name, "tribe-help") } else { Cell::Note(name.into()) };
            let name = self.team_name(p.team);
            team = if mine && !s.campaign { cell(format!("team:{n}"), name, "team-help") } else { Cell::Note(name.into()) };
            state = self.state_cell(s, n);
        }
        let seat = own.map(usize::from);
        Person { id: self.id(&format!("place:{n}")), seat, who: Who::Here, cells: vec![Cell::Place { number: n as usize, color: color(p.color) }, who, tribe, team, state] }
    }

    /// Ready, or what is missing: of people on other machines only the files
    /// and whether they are ready matter.
    fn state_cell(&self, s: &Setup, n: u8) -> Cell {
        let Some(p) = s.at(n).next() else { return Cell::Sign(Sign::Computer) };
        let missing: Vec<GameId> = s
            .problems()
            .into_iter()
            .filter_map(|x| match x {
                Problem::Files { machine, game } if s.at(n).any(|p| p.machine == machine) => Some(game),
                _ => None,
            })
            .collect();
        if !missing.is_empty() {
            return Cell::Note(self.tw("lacks", &[("games", &Menu::badges(&missing))]).into());
        }
        let other = |x: Problem| matches!(x, Problem::Release { machine, .. } if s.at(n).any(|p| p.machine == machine));
        if s.problems().into_iter().any(other) {
            return Cell::Note(self.t("other-release").into());
        }
        if s.machines.len() < 2 {
            return Cell::Sign(device(p.device));
        }
        if p.machine == 0 || s.at(n).all(|p| p.ready || p.machine == 0) { Cell::Sign(Sign::Check) } else { Cell::Note("…".into()) }
    }

    fn free_table(&self, s: &Setup) -> People {
        let column = |t: &str, w: Len, least: f32, drop: u8| Column {
            title: if t.is_empty() { "".into() } else { self.t(t).into() },
            w,
            least,
            align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 },
            drop,
        };
        let columns = vec![
            column("", Len::Units(56.0), 56.0, 0),
            column("col-who", Len::Fill(3.0), 190.0, 0),
            column("col-tribe", Len::Fill(2.2), 170.0, 0),
            column("col-team", Len::Fill(1.6), 140.0, 2),
            column("col-state", Len::Units(164.0), 164.0, 3),
        ];
        let mut rows: Vec<Person> = s.places.iter().enumerate().map(|(i, p)| self.free_row(s, i as u8 + 1, p)).collect();
        for p in s.people.iter().filter(|p| p.place.is_none()) {
            let id = self.id(&format!("watch:{}.{}", p.machine, p.local));
            let cells = vec![Cell::Sign(Sign::Person), Cell::Name(p.name.as_str().into()), Cell::Note(self.t("watches").into()), Cell::Empty, Cell::Empty];
            rows.push(Person { id, seat: None, who: Who::Here, cells });
        }
        People { id: self.id("places"), columns, rows }
    }

    /// The first thing in the way of the start, in words.
    pub(crate) fn in_the_way(&self) -> Option<String> {
        let f = &self.at.free;
        if let Some(why) = &f.failed {
            return Some(why.clone());
        }
        let Some(s) = self.world.setup.as_ref().filter(|_| f.waiting.is_none()) else { return Some(self.t("map-reading")) };
        let game = |g: GameId| self.t(&format!("game-{}", tag(g)));
        let problems = s.problems();
        let Some(problem) = problems.first() else { return self.wrong_start(s) };
        Some(match problem {
            Problem::Empty => self.t("problem-empty"),
            Problem::Files { machine, game: g } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-files", &[("name", name), ("game", &game(*g))])
            }
            Problem::Release { machine, game: g } => {
                let m = s.machines.iter().find(|m| m.number == *machine);
                let (name, version) = m.map_or(("?", "?"), |m| (m.name.as_str(), m.release.as_str()));
                let what = g.map_or_else(|| self.t("several-games"), game);
                self.tw("problem-release", &[("name", name), ("version", version), ("game", &what)])
            }
            Problem::Screens { machine } => {
                let name = s.machines.iter().find(|m| m.number == *machine).map_or("?", |m| m.name.as_str());
                self.tw("problem-screens", &[("name", name)])
            }
            Problem::Waiting { machine, local } => {
                let name = s.person(*machine, *local).map_or("?", |p| p.name.as_str());
                self.tw("problem-waiting", &[("name", name)])
            }
            Problem::Memory { .. } => self.memory_words(s, "repeat-memory", problem)?,
        })
    }

    fn map_item(&self) -> Item {
        let f = &self.at.free;
        let help = if self.world.host() { "free-map-help" } else { "host-decides" };
        let item = Item { help: self.t(help).into(), ..Item::new(self.id("maps"), "") };
        if let Some(name) = &f.waiting {
            return Item { note: self.t("map-reading").into(), ..super::named(item, name) };
        }
        let Some(s) = &self.world.setup else {
            return Item { note: f.failed.clone().unwrap_or_default().into(), ..super::named(item, &self.t("map-none")) };
        };
        // guests see a picture if they have the same map
        let pic = self.match_picture(s).and_then(|p| self.pic(p));
        let size = match s.repeat.sides() {
            Some((w, h)) if w > 0 => self.size(w.into(), h.into()),
            _ => self.map_here(s).map_or(String::new(), |m| self.size(m.width, m.height)),
        };
        Item {
            pic,
            badge: badge(tag(s.map.game)).into(),
            note: Menu::line(&[&self.room_line(s), &size]).into(),
            ..super::named(item, &s.title())
        }
    }

    fn free_rules(&self, s: &Setup) -> Vec<Entry> {
        let host = self.world.host();
        let entry = |name: &str, key: &str, value: Value| {
            let help = self.t(&format!("{key}-help"));
            let help = if host { help } else { format!("{help} {}", self.t("host-decides")) };
            Entry { off: !host, ..Entry::new(self.id(name), &self.t(key), &help, value) }
        };
        // (one of Widelands' only counts on maps of Settlers II)
        let counts = |o: &Opt| o.key != "mountain_stone" || s.map.game != s.rules();
        let options = |wanted: &dyn Fn(&Opt) -> bool| -> Vec<Entry> {
            let all = self.world.options.iter().filter(|o| o.lobby && self.fits_game(o, tag(s.rules())) && counts(o) && wanted(o));
            let one = |o: &Opt| {
                let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
                Entry { off: !host || o.off.is_some(), ..self.option_entry(o, value) }
            };
            all.map(one).collect()
        };
        let mut out = Vec::new();
        // whose tribes: it decides about nearly everything that follows
        if let all @ [_, _, ..] = s.all_rules() {
            let names = all.iter().map(|g| self.t(&format!("game-{}", tag(*g))).into()).collect();
            out.push(entry("tribes-of", "tribes-of", Value::Choice { names, at: all.iter().position(|g| *g == s.rules()).unwrap_or(0) }));
        }
        if s.campaign {
            let names = ["easy", "hard"].map(|l| self.level_name(l).into()).to_vec();
            out.push(entry("level-of-mission", "difficulty", Value::Choice { names, at: s.difficulty.min(1) as usize }));
        } else {
            if s.can_repeat() && (host || !s.repeat.is_once()) {
                // (a page of its own, which guests may look at, too)
                let times = format!("{} × {}", s.repeat.across, s.repeat.down);
                out.push(Entry { off: false, ..entry("repeat", "repeat", Value::Press(times.into())) });
            }
            // (a guest reads what the host calls it)
            let called = self.rules_name(&s.called);
            if host && self.world.preset_fixed.is_none() && !self.world.presets.is_empty() {
                let few = self.preset_pick();
                let mut names = few.names;
                if let (Some(n), Some(name)) = (names.get_mut(few.at), called) {
                    *n = name.into();
                }
                out.push(Entry { leads: true, ..entry("rules-preset", "rules-word", Value::Choice { names, at: few.at }) });
            } else if let Some(name) = called.filter(|_| !host) {
                out.push(Entry { leads: true, ..entry("rules-preset", "rules-word", Value::Choice { names: vec![name.into()], at: 0 }) });
            }
            if let Some(wl) = &s.wl {
                let choice = |all: Vec<u8>, names: &[&str], what: &str, at: u8| Value::Choice {
                    at: all.iter().position(|n| *n == at).unwrap_or(0),
                    names: all.iter().map(|n| self.t(&format!("wl-{what}-{}", names[usize::from(*n)].replace('_', "-"))).into()).collect(),
                };
                out.push(entry("wl-goal", "wl-goal", choice(wl.goals(), &WL_GOALS, "goal", wl.goal)));
                if let Some(e) = out.last_mut() {
                    e.help = format!("{} {}", self.t(&format!("wl-goal-{}-help", wl.goal_name().replace('_', "-"))), e.help).into();
                }
                if wl.timed() {
                    out.push(entry("wl-minutes", "wl-minutes", Value::Slider { v: wl.minutes.into(), from: 10.0, to: 600.0, step: 10.0, unit: self.t("wl-minutes-unit").into() }));
                }
                out.push(entry("wl-start", "wl-start", choice(wl.starts(), &WL_STARTS, "start", wl.start)));
                if wl.can_be_peaceful() {
                    out.push(entry("wl-peaceful", "wl-peaceful", Value::Switch(wl.peaceful)));
                }
            } else {
                let names = ["goods-few", "goods-medium", "goods-many"].map(|k| self.t(k).into()).to_vec();
                out.push(entry("goods", "goods", Value::Choice { names, at: (s.goods.clamp(1, 3) - 1) as usize }));
            }
            // (the goal of a match belongs to the first things; its time only counts for some)
            out.extend(options(&|o| o.key == "goal" || o.key == "goal_time" && s.has_timed_goal()));
            if self.world.together() || self.world.people.len() > 1 {
                out.push(entry("shared", "shared", Value::Switch(s.shared)));
            }
        }
        // how people begin has a page of its own; here is only what is behind it
        let start = |o: &Opt| o.key.starts_with("start_") && (o.key != "start_kind" || s.campaign);
        out.extend(options(&|o| !start(o) && !matches!(o.key.as_str(), "repeat_map" | "goal" | "goal_time")));
        // whoever has room for one line only says what the value is about
        if !out.iter().any(|e| e.leads)
            && let Some(e) = out.iter_mut().find(|e| matches!(e.value, Value::Choice { .. }))
        {
            e.leads = true;
        }
        out
    }

    /// How this match is won if that is not the usual way: nobody should have to open the rules to know.
    fn other_goal(&self, s: &Setup) -> Option<String> {
        if s.campaign {
            return None;
        }
        if let Some(wl) = &s.wl {
            let name = self.t(&format!("wl-goal-{}", wl.goal_name().replace('_', "-")));
            return (Some(&wl.goal) != wl.goals().first()).then(|| format!("{}: {name}", self.t("wl-goal")));
        }
        let o = self.world.options.iter().find(|o| o.key == "goal" && self.fits_game(o, tag(s.map.game)))?;
        let value = s.options.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1);
        (value != 0).then(|| format!("{}: {}", self.option_name(o), self.value_name(o, value)))
    }

    pub(crate) fn free(&self) -> Page {
        let w = &self.world;
        let title = self.t(if w.setup.as_ref().is_some_and(|s| s.campaign) { "free-mission" } else { "free" });
        let mut p = Page::new("free", "free", &title);
        if let Some(s) = &w.setup {
            p = p.with("people", Body::People(self.free_table(s)));
        } else {
            let text = self.at.free.failed.clone().unwrap_or_else(|| self.t("map-reading"));
            p = p.with("story", Body::Story { title: self.t("free").into(), text: plain(&text).into(), pic: None });
        }
        p = p.with("map", Body::Items(Items::new("free-map", vec![self.map_item()])));
        // the button is always there and says what is in the way
        let way = self.in_the_way();
        let hint = way.clone().or_else(|| self.too_large(w.setup.as_ref()?)).unwrap_or_default();
        let begin = if w.host() {
            // (a press is enough, however many are there: nobody can start before the others are ready)
            Item { note: hint.into(), ..self.main("begin", "begin", Some(Sign::Flag)) }
        } else if let Some(n) = self.release_here() {
            self.release_button("other-release", n, "join")
        } else {
            let ready = w.setup.as_ref().is_some_and(|s| s.people.iter().filter(|p| p.machine == w.machine).all(|p| p.ready));
            let item = self.main("begin", if ready { "not-ready" } else { "ready" }, (!ready).then_some(Sign::Check));
            // (what is in the way is the host's business)
            Item { note: if way.is_none() { hint.into() } else { Default::default() }, ..item }
        };
        p = p.with("act", Body::Items(Items::new("free-act", vec![begin])));
        if let Some(s) = &w.setup {
            p = p.with("rules", Body::Options(self.free_rules(s).into())).opening("rules-preset");
        }
        let doors = self.door_names();
        if w.host() && doors.len() > 1 {
            let at = doors.iter().position(|d| d.0 == w.lobby.door).unwrap_or(0);
            p = p.with("open", Body::Pick(self.pick("open", "door", doors.into_iter().map(|d| d.1).collect(), at)));
        }
        if w.together() {
            let copy = |name: &str, text: &str| Item { note: self.t("press-to-copy").into(), rank: Rank::Small, ..Item::new(self.id(name), text) };
            let mut door = Vec::new();
            if let Some(c) = &w.lobby.code {
                door.push(copy("code", &self.tw("room-code", &[("code", c)])));
            }
            if let Some(a) = &w.lobby.address {
                door.push(copy("address", &self.tw("room-address", &[("address", a)])));
            }
            if !door.is_empty() {
                p = p.with("door", self.small_items("free-door", door));
            }
            let lines: Vec<String> = w.lobby.chat.iter().map(|(n, l)| format!("*{}:* {}", plain(n), plain(l))).collect();
            let text = if lines.is_empty() { plain(&self.t("chat-empty")) } else { lines[lines.len().saturating_sub(50)..].join("\n") };
            p = p.with("chat", Body::Story { title: self.t("chat").into(), text: text.into(), pic: None });
            if w.lobby.may_chat {
                p = p.with("say", self.search("say", &self.at.free.say, "chat-hint"));
            }
        }
        let state = self.state(&w.lobby.state, "room-opening").filter(|_| w.together());
        if let Some(s) = state.or_else(|| self.host_chooses()).or_else(|| self.other_goal(w.setup.as_ref()?)) {
            p = p.note(&s);
        }
        let mut more = Vec::new();
        if self.all_open() {
            more.push(self.small("everybody", "all-places", Some(Sign::Computer)));
        }
        if self.starts_open() {
            more.push(self.small("starts", "starts", Some(Sign::Flag)));
        }
        if w.host() && w.can.generator {
            more.push(self.small("generator", "generator", Some(Sign::Dice)));
        }
        if w.can.people > 1 {
            more.push(self.small("people", "people-here", Some(Sign::Person)));
        }
        if !w.together() && (w.can.lan || w.can.public || w.can.code) {
            more.push(self.small("online", "join-others", Some(Sign::Globe)));
        }
        p.with("more", self.small_items("free-more", more))
            .with("help", Body::Explain(2))
            .first("begin")
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Extra, &self.t(if w.host() { "begin" } else { "ready" }))
    }

    pub(crate) fn on_free(&mut self, ui: &mut Ui, e: &Event, name: &str, seat: usize) {
        let host = self.world.host();
        match (&e.what, name) {
            (What::Press, "begin") if host => self.begin(ui),
            (What::Press, "begin") => {
                let me = self.world.machine;
                let own: Vec<_> = self.world.setup.iter().flat_map(|s| s.people.iter().filter(|p| p.machine == me).map(|p| (p.local, p.ready))).collect();
                let on = !own.iter().all(|p| p.1);
                for (local, _) in own {
                    self.wish(Wish::Ready { local, on });
                }
            }
            (What::Press, "maps") if host => {
                self.at.maps.for_editor = false;
                self.open(ui, "maps");
            }
            (What::Press, "other-release") => {
                if let Some(n) = self.release_here().cloned() {
                    self.to_release(ui, &n, Errand::Lobby);
                }
            }
            (What::Press, "code" | "address") => {
                let l = &self.world.lobby;
                if let Some(text) = if name == "code" { l.code.clone() } else { l.address.clone() } {
                    self.copy(ui, text);
                }
            }
            (What::Choose(n), "open") => {
                if let Some((door, _)) = self.door_names().get(*n) {
                    self.world.lobby = Lobby { door: *door, ..Lobby::default() };
                    self.out(Out::Door(*door));
                }
            }
            (What::Text(t), "say") => self.at.free.say = t.clone(),
            (What::Done, "say") => {
                let line = std::mem::take(&mut self.at.free.say);
                if !line.trim().is_empty() {
                    self.out(Out::Say(line.trim().into()));
                }
            }
            (What::Undone, "say") => self.at.free.say.clear(),
            (What::Press, "everybody") if host => self.over(ui, None, Place::Center, Over::Everybody),
            (What::Press, _) if name.starts_with("who:") => {
                if let Ok(n) = name[4..].parse() {
                    self.over(ui, None, Place::At(e.id), Over::Seat(n));
                }
            }
            (What::Press, _) if name.starts_with("tribe:") || name.starts_with("team:") => {
                self.over(ui, Some(seat), Place::At(e.id), Over::Choose(name.into(), seat));
            }
            (What::Choose(n), "rules-preset") => self.step_preset(*n),
            (What::Press, "rules-preset") => self.choose_preset(ui, false),
            (What::Choose(n), "tribes-of") => self.play_with(ui, *n),
            (What::Choose(n), "goods") => self.change(|s| s.goods = *n as u8 + 1),
            (What::Choose(n), "wl-goal") => self.change_wl(|w| w.goal = w.goals().get(*n).copied().unwrap_or(w.goal)),
            (What::Choose(n), "wl-start") => self.change_wl(|w| w.start = w.starts().get(*n).copied().unwrap_or(w.start)),
            (What::Slide(v), "wl-minutes") => self.change_wl(|w| w.minutes = v.round().clamp(0.0, 6000.0) as u16),
            (What::Switch(on), "wl-peaceful") => self.change_wl(|w| w.peaceful = *on),
            (What::Choose(n), "level-of-mission") => self.change(|s| s.difficulty = *n as u8),
            (What::Switch(on), "shared") => self.change(|s| s.set_shared(*on)),
            (w, _) if name.starts_with("opt:") => self.option_of_match(&name[4..], w),
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// The tribes of another game on this map, with their own rules: all of them.
    fn play_with(&mut self, ui: &mut Ui, choice: usize) {
        let Some(game) = self.world.setup.as_ref().and_then(|s| s.all_rules().get(choice).copied()) else { return };
        if !self.world.installed(tag(game)) {
            let name = self.t(&format!("game-{}", tag(game)));
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &name)]), self.t("files-how"));
            return self.no_files(ui, &name, text);
        }
        let wishes = self.at.free.wl;
        self.change(|s| {
            s.set_rules(game);
            if let (Some(map), Some(wishes)) = (s.wl, wishes) {
                s.wl = Some(wishes.on(map));
            }
        });
    }

    fn change_wl(&mut self, f: impl Fn(&mut WlGame)) {
        self.change(|s| {
            if let Some(w) = &mut s.wl {
                f(w);
                *w = w.fitting();
            }
        });
        // (kept while maps of other games are looked at)
        self.at.free.wl = self.world.setup.as_ref().and_then(|s| s.wl);
    }

    pub(crate) fn begin(&mut self, ui: &mut Ui) {
        if let Some(why) = self.in_the_way() {
            return ui.notify(&why, 4.0);
        }
        let random = self.chance();
        let Some(mut s) = self.world.setup.clone() else { return };
        let common = s.common_games();
        let mut choices: Vec<Tribe> = s.players().iter().flat_map(|n| s.tribes(*n)).filter(|t| common.contains(&t.game)).collect();
        choices.sort();
        choices.dedup();
        s.draw_tribes(&choices, random);
        self.out(Out::Start(Box::new(s)));
    }

    pub(crate) fn copy(&mut self, ui: &mut Ui, text: String) {
        self.out(Out::Copy(text));
        ui.notify(&self.t("copied"), 2.5);
    }
}

/// Somebody to play against: up to three computers at their middle level, on
/// the weaker side each time, first on the other one.
fn opponents(s: &mut Setup) {
    let mut free: Vec<u8> = (1..=s.places.len() as u8).filter(|n| !s.taken(*n) && s.place(*n).is_some_and(|p| !p.closed)).collect();
    let team = |s: &Setup, n: u8| s.place(n).map_or(0, |p| p.team);
    let own: Vec<u8> = s.players().iter().map(|n| team(s, *n)).collect();
    while s.players().len() < 4 {
        let there = s.players();
        let side = |n: &u8| match team(s, *n) {
            0 => (0, false),
            t => (there.iter().filter(|p| team(s, **p) == t).count(), own.contains(&t)),
        };
        let Some(n) = free.iter().copied().min_by_key(side) else { break };
        free.retain(|x| *x != n);
        if let Some(c) = s.usual_computer(n) {
            s.set_computer(n, Some(c));
        }
    }
}
