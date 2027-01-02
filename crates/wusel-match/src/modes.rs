// SPDX-License-Identifier: GPL-3.0-or-later

//! The scripts of a match while it is being arranged: that of the map and the modes the host has
//! chosen ([`crate::script`]). Everybody in the lobby sees what they say about themselves; the
//! scripts lie at the host, the others get them with the match.

use crate::ai::{self, Computer};
use crate::script::head::{self, Head};
use crate::script::state::{Area, Kind, Setting};
use crate::script::{self, LONGEST, MOST, Source, Start};
use crate::setup::{Problem, Setup};
use crate::GameId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use wusel_map::doc::Document;

/// A script that takes part. Releases that differ send this to each other, too.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    /// The name of its file, without the ending. No two are the same.
    pub id: String,
    pub head: Head,
    /// What was chosen for its settings; the others have their usual values.
    pub chosen: Vec<(String, Setting)>,
    /// Only at the host.
    #[serde(skip)]
    pub text: Arc<str>,
    /// Those that are drawn in its map, by name. Only at the host.
    #[serde(skip)]
    pub areas: BTreeMap<String, Area>,
}

/// Why a match cannot begin with a mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfit {
    /// It is not made for this game that somebody plays.
    Game(GameId),
    /// There is no place left for its own player.
    Seat,
    /// This machine is the host now, but does not have it.
    Missing,
}

impl Mode {
    /// A script with its head, or what is wrong with it.
    pub fn read(kind: Kind, id: &str, text: &str) -> Result<Mode, String> {
        Self::with_areas(kind, id, text, BTreeMap::new())
    }

    fn with_areas(kind: Kind, id: &str, text: &str, there: BTreeMap<String, Area>) -> Result<Mode, String> {
        if text.len() > LONGEST {
            return Err(format!("a script cannot be longer than {} KB", LONGEST >> 10));
        }
        let head = head::read(kind, text)?;
        let mut areas = head.as_ref().map(|h| h.areas.clone()).unwrap_or_default();
        areas.extend(there.keys().cloned());
        if let Some(f) = script::check::check(text, &areas).into_iter().find(|f| f.is_error) {
            return Err(format!("line {}: {}", f.line, f.text));
        }
        Ok(Mode { id: id.into(), head: head.unwrap_or_default(), chosen: Vec::new(), text: text.into(), areas: there })
    }

    /// The script in a map of the editor, with the places that are drawn there.
    pub fn of_document(doc: &Document) -> Option<Result<Mode, String>> {
        let info = doc.info();
        let s = info.script.as_ref().filter(|s| s.is_own())?;
        let at = |x, y| match doc.ground() {
            wusel_map::doc::Game::S1 => crate::setup::first_node(doc.size(), (x, y)).into(),
            _ => [x, y],
        };
        let areas = info.places.iter().map(|p| (p.name.clone(), Area { at: at(p.x, p.y), radius: p.radius })).collect();
        let name = if info.title.trim().is_empty() { "map" } else { info.title.trim() };
        Some(Self::with_areas(Kind::Map, name, &s.source, areas))
    }

    /// The script in a map of the editor as text for a file beside a map of the game itself.
    pub fn text_beside(doc: &Document) -> Option<String> {
        let script = doc.info().script.as_ref().filter(|s| s.is_own())?;
        let areas = doc.info().places.iter().map(|p| (p.name.as_str(), Area { at: [p.x, p.y], radius: p.radius }));
        Some(script::with_areas(&script.source, areas))
    }

    /// The script that lies beside a map.
    pub fn of_map(file: &std::path::Path) -> Result<Mode, String> {
        let id = file.file_stem().unwrap_or_default().to_string_lossy();
        Mode::read(Kind::Map, &id, &script::text_of(file)?).map_err(|e| format!("{}, {e}", file.display()))
    }

    /// What counts for one of its settings.
    pub fn value(&self, key: &str) -> Option<Setting> {
        let choice = self.head.settings.iter().find(|c| c.key == key)?;
        let chosen = self.chosen.iter().find(|c| c.0 == key);
        Some(chosen.map_or(choice.usual.clone(), |c| choice.fit(&c.1)))
    }

    /// Chooses something, as near to it as possible. `false`: there is no such setting.
    pub fn set(&mut self, key: &str, value: Setting) -> bool {
        let Some(choice) = self.head.settings.iter().find(|c| c.key == key) else { return false };
        let value = choice.fit(&value);
        self.chosen.retain(|c| c.0 != key);
        if value != choice.usual {
            self.chosen.push((key.into(), value));
        }
        true
    }

    /// Whether it can be played in this game.
    pub fn plays(&self, game: GameId) -> bool {
        self.head.games.is_empty() || self.head.games.contains(&game)
    }

    fn source(&self, kind: Kind) -> Source {
        let settings = self.head.settings.iter().filter_map(|c| Some((c.key.clone(), self.value(&c.key)?))).collect();
        Source { kind, name: self.id.clone(), text: self.text.to_string(), settings }
    }
}

impl Setup {
    /// Those that take part, the map's first.
    pub fn scripts(&self) -> impl Iterator<Item = &Mode> {
        self.map_script().into_iter().chain(self.modes.iter().filter(|_| !self.campaign))
    }

    /// That of the map, which knows its places: on a map that is repeated it takes no part.
    pub fn map_script(&self) -> Option<&Mode> {
        self.script.as_ref().filter(|_| !self.campaign && self.repeat.is_once())
    }

    /// Everybody needs the same rules for scripts, too.
    pub fn scripted(&self) -> bool {
        self.scripts().next().is_some()
    }

    /// Host: the script that belongs to the map.
    pub fn set_script(&mut self, script: Option<Mode>) {
        self.script = script;
        self.scripts_changed();
    }

    /// Host: the script that is in the map or lies beside its file, if there is one.
    pub fn look_beside(&mut self, game: GameId, map: &std::path::Path) -> Result<(), String> {
        if map.extension().is_some_and(|e| e.eq_ignore_ascii_case(wusel_map::file::EXTENSION)) && !self.campaign {
            let doc = wusel_map::file::load(map).map_err(|e| e.to_string())?;
            if let Some(mode) = Mode::of_document(&doc) {
                self.set_script(Some(mode?));
                return Ok(());
            }
        }
        let file = script::beside(game, map).filter(|_| !self.campaign);
        self.set_script(file.map(|f| Mode::of_map(&f)).transpose()?);
        Ok(())
    }

    /// Host: one more mode; another one with the same name goes. `false`: there are enough.
    pub fn add_mode(&mut self, mode: Mode) -> bool {
        match self.modes.iter().position(|m| m.id == mode.id) {
            Some(n) => self.modes[n] = mode,
            None if self.modes.len() + 1 >= MOST => return false,
            None => self.modes.push(mode),
        }
        self.scripts_changed();
        true
    }

    /// Host: without this one. (The options it had fixed are for the host to set again.)
    pub fn remove_mode(&mut self, id: &str) {
        self.modes.retain(|m| m.id != id);
        self.scripts_changed();
    }

    /// Host: one of the settings of a mode, or of the map's script if none is named.
    pub fn choose(&mut self, mode: Option<&str>, key: &str, value: Setting) -> bool {
        let one = match mode {
            Some(id) => self.modes.iter_mut().find(|m| m.id == id),
            None => self.script.as_mut(),
        };
        one.is_some_and(|m| m.set(key, value))
    }

    /// Options that scripts have fixed.
    pub fn fixed_options(&self) -> Vec<(String, i32)> {
        let mut all: Vec<(String, i32)> = Vec::new();
        for (key, v) in self.scripts().flat_map(|m| &m.head.options) {
            // (the first that says something about it is right)
            if !all.iter().any(|a| a.0 == *key) {
                all.push((key.clone(), *v));
            }
        }
        all
    }

    pub(crate) fn fix_options(&mut self) {
        for (key, v) in self.fixed_options() {
            self.options.retain(|o| o.0 != key);
            self.options.push((key, v));
        }
    }

    pub(crate) fn scripts_changed(&mut self) {
        self.set_options(self.options.clone());
        self.keep_seats();
        self.people.iter_mut().for_each(|p| p.ready = false);
    }

    /// The seats that scripts want, each once.
    fn wanted_seats(&self) -> Vec<Computer> {
        let one = |(seat, name): (&str, &head::Words)| {
            let name = head::said(name, "en");
            Computer { ai: ai::SCRIPT.into(), level: 1, name, cheats: Vec::new(), recipe: seat.into(), gifts: Vec::new() }
        };
        self.seats().into_iter().map(one).collect()
    }

    /// Every script with a player of its own has a place for it: a free one, else that of the last
    /// computer player. Those of others are free again.
    pub(crate) fn keep_seats(&mut self) {
        let wanted = self.wanted_seats();
        let is_seat = |p: &crate::setup::Place| p.computer.as_ref().is_some_and(|c| c.ai == ai::SCRIPT);
        let mut there: Vec<String> = Vec::new();
        for p in self.places.iter_mut().filter(|p| is_seat(p)) {
            let seat = p.computer.as_ref().map(|c| c.recipe.clone()).unwrap_or_default();
            if !wanted.iter().any(|c| c.recipe == seat) || there.contains(&seat) {
                p.computer = None;
            } else {
                there.push(seat);
            }
        }
        for seat in wanted.into_iter().filter(|c| !there.contains(&c.recipe)) {
            let n = self.places.len() as u8;
            let is_free = |n: &u8| self.place(*n).is_some_and(|p| !p.closed && !self.taken(*n));
            let has_computer = |n: &u8| self.place(*n).is_some_and(|p| !p.closed && p.computer.is_some() && !is_seat(p));
            let Some(at) = (1..=n).rev().find(is_free).or_else(|| (1..=n).rev().find(has_computer)) else { continue };
            if let Some(p) = self.place_mut(at) {
                // (it begins as usual, whatever was chosen for a computer player that was here)
                (p.computer, p.plain_start) = (Some(seat), false);
            }
        }
    }

    /// Whose place it is, if it belongs to a script.
    pub fn seat_of(&self, player: u8) -> Option<&str> {
        self.place(player)?.computer.as_ref().filter(|c| c.ai == ai::SCRIPT).map(|c| c.recipe.as_str())
    }

    /// The players that scripts have of their own, and what people read for them.
    pub fn seats(&self) -> Vec<(&str, &head::Words)> {
        let mut all: Vec<(&str, &head::Words)> = Vec::new();
        for h in self.scripts().map(|m| &m.head).filter(|h| !h.seat.is_empty()) {
            if !all.iter().any(|s| s.0 == h.seat) {
                all.push((&h.seat, &h.seat_name));
            }
        }
        all
    }

    /// Host: a script's own player gets this place, and whoever is there gets that one. Tribes go
    /// along where the map leaves them open; teams and colours belong to the places.
    pub fn move_seat(&mut self, seat: &str, to: u8) -> bool {
        let all = 1..=self.places.len() as u8;
        let Some(from) = all.clone().find(|n| self.seat_of(*n) == Some(seat)) else { return false };
        if from == to || !all.contains(&to) || self.campaign || self.starts.now.is_some() {
            return false;
        }
        let (a, b) = (usize::from(from) - 1, usize::from(to) - 1);
        let mut there = self.places[b].clone();
        let here = &mut self.places[a];
        std::mem::swap(&mut here.computer, &mut there.computer);
        std::mem::swap(&mut here.handicap, &mut there.handicap);
        std::mem::swap(&mut here.temper, &mut there.temper);
        std::mem::swap(&mut here.plain_start, &mut there.plain_start);
        std::mem::swap(&mut here.most_soldiers, &mut there.most_soldiers);
        if !here.fixed && !there.fixed {
            std::mem::swap(&mut here.tribe, &mut there.tribe);
            std::mem::swap(&mut here.guise, &mut there.guise);
            std::mem::swap(&mut here.given, &mut there.given);
        }
        here.closed = false;
        there.closed = false;
        let computer = here.computer.clone().filter(|c| c.ai != ai::SCRIPT);
        self.places[b] = there;
        for p in self.people.iter_mut().filter(|p| p.place == Some(to)) {
            (p.place, p.ready) = (Some(from), false);
        }
        // (somebody who cannot play what the map wants there has to go)
        if computer.is_some() && !self.set_computer(from, computer) {
            self.set_computer(from, None);
        }
        self.check_guises();
        true
    }

    pub(crate) fn mode_problems(&self) -> Vec<Problem> {
        let mut all = Vec::new();
        let mut say = |m: &Mode, why| all.push(Problem::Mode { id: m.id.clone(), why });
        let games = self.games();
        for m in self.scripts() {
            if let Some(g) = games.iter().copied().find(|g| !m.plays(*g)).or_else(|| script::not_among(&games)) {
                say(m, Unfit::Game(g));
            }
            let sits = |p: &crate::setup::Place| p.computer.as_ref().is_some_and(|c| c.ai == ai::SCRIPT && c.recipe == m.head.seat);
            if !m.head.seat.is_empty() && !self.places.iter().any(sits) {
                say(m, Unfit::Seat);
            }
        }
        all
    }

    /// Host: a script that is not on this machine. (Guests never have them.)
    pub fn missing_mode(&self) -> Option<Problem> {
        let m = self.scripts().find(|m| m.text.is_empty())?;
        Some(Problem::Mode { id: m.id.clone(), why: Unfit::Missing })
    }

    /// What the scripts begin with, if there are any.
    pub(crate) fn start_of_scripts(&self, seed: u64) -> Result<Option<Start>, String> {
        if !self.scripted() {
            return Ok(None);
        }
        if let Some(m) = self.scripts().find(|m| m.text.is_empty()) {
            return Err(format!("the script \"{}\" is not here", m.id));
        }
        let scripts = self.map_script().into_iter().map(|m| m.source(Kind::Map)).chain(self.modes.iter().map(|m| m.source(Kind::Mode))).collect();
        let computer = |n: u8| self.place(n).and_then(|p| p.computer.as_ref());
        let players = self.players();
        let seats = players.iter().filter_map(|&n| computer(n).filter(|c| c.ai == ai::SCRIPT).map(|c| (c.recipe.clone(), n))).collect();
        let people = players.into_iter().filter(|&n| computer(n).is_none()).collect();
        let areas = self.map_script().map(|m| m.areas.clone()).unwrap_or_default();
        Ok(Some(Start { scripts, areas, seats, people, difficulty: self.difficulty, seed }))
    }
}

/// The modes that come along with the engine: name and script.
pub const OWN: [(&str, &str); 5] = [
    ("king-of-the-hill", include_str!("../modes/king-of-the-hill.lua")),
    ("waves", include_str!("../modes/waves.lua")),
    ("capital", include_str!("../modes/capital.lua")),
    ("only-bows", include_str!("../modes/only-bows.lua")),
    ("helping-hand", include_str!("../modes/helping-hand.lua")),
];

/// A mode that can be chosen, or what is wrong with it.
#[derive(Debug, Clone)]
pub struct Found {
    pub id: String,
    /// It comes along with the engine.
    pub is_own: bool,
    pub mode: Result<Mode, String>,
}

/// All modes: ours, then those in a folder (`*.lua`) by name. One of the same name in the folder
/// counts instead of ours.
pub fn all(folder: Option<&std::path::Path>) -> Vec<Found> {
    let mut all: Vec<Found> = OWN.iter().map(|(id, text)| Found { id: (*id).into(), is_own: true, mode: Mode::read(Kind::Mode, id, text) }).collect();
    let mut files: Vec<_> = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lua")));
    files.sort();
    for file in files {
        let id = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mode = script::text_of(&file).and_then(|t| Mode::read(Kind::Mode, &id, &t));
        let found = Found { id, is_own: false, mode };
        match all.iter_mut().find(|f| f.id == found.id) {
            Some(old) => *old = found,
            None => all.push(found),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{Device, Map, Tribe, Wish};

    #[test]
    fn a_seat_changes_places() {
        let map = Map { game: GameId::S4, name: "Test".into(), checksum: 1 };
        let mut s = Setup::new(map, vec![None; 4], "Host", GameId::ALL.to_vec());
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        let own = Computer::new(ai::S4_OWN, 3);
        assert!(s.set_computer(3, Some(own.clone())));
        let trojans = Some(Tribe { game: GameId::S4, number: 4 });
        s.places[2].tribe = trojans;
        let mode = Mode::read(Kind::Mode, "m", "mode{ name = \"M\", seat = \"bandits\" }").unwrap();
        assert!(s.add_mode(mode));
        let seat = |s: &Setup| (1..=4).find(|n| s.seat_of(*n) == Some("bandits"));
        assert_eq!(seat(&s), Some(4), "the last free one");
        assert!(!s.move_seat("bandits", 4) && !s.move_seat("bandits", 9) && !s.move_seat("others", 2));
        // a free place, a closed one
        assert!(s.move_seat("bandits", 2));
        assert_eq!((seat(&s), s.free_place()), (Some(2), Some(4)));
        s.set_closed(4, true);
        assert!(s.move_seat("bandits", 4) && !s.places[1].closed && !s.places[3].closed);
        // a computer player goes to where it was and stays what it is
        assert!(s.move_seat("bandits", 3));
        assert_eq!((seat(&s), &s.places[3].computer, s.places[3].tribe), (Some(3), &Some(own), trojans));
        // and so do people
        assert!(s.move_seat("bandits", 1));
        assert_eq!((seat(&s), s.person(0, 0).unwrap().place), (Some(1), Some(3)));
        assert_eq!(s.problems(), []);
        s.remove_mode("m");
        assert_eq!((seat(&s), s.players()), (None, vec![3, 4]));
    }
}
