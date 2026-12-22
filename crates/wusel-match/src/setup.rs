//! A match being arranged: the map, who plays where with which tribe, the
//! rules. The free play screen shows it, a network lobby shares it: the host
//! holds the [`Setup`], everybody else sends [`Wish`]es and gets the whole
//! setup back after every change.
//!
//! People and tribes are counted separately: a machine can bring several
//! people (split screen), several people can play one tribe together, and
//! people without a place watch.

use crate::GameId;
use serde::{Deserialize, Serialize};

/// Most people of one machine: one screen shows no more views.
pub const MAX_LOCAL: usize = 12;
/// Colours to choose from (`wusel_formats::gfx::PLAYER_COLORS`).
pub const COLORS: u8 = wusel_formats::gfx::PLAYER_COLORS.len() as u8;
/// Names are cut to this many characters.
const NAME: usize = 32;

/// A tribe of one of the games, by its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Tribe {
    pub game: GameId,
    pub number: u8,
}

/// The map to play. Every machine finds it by name among its own files; the
/// checksum tells whether it is the same one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Map {
    pub game: GameId,
    pub name: String,
    pub checksum: u64,
}

/// A start position, the player number of the match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// `None`: drawn at random when the match starts.
    pub tribe: Option<Tribe>,
    /// The map decides about the tribe.
    pub fixed: bool,
    /// Players of the same team are allies; 0: nobody's.
    pub team: u8,
    pub color: u8,
    /// The computer plays here at this level (1–3); 0: people, if any.
    pub computer: u8,
    /// Nobody may take it.
    pub closed: bool,
}

/// A machine that takes part. The host is number 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub number: u32,
    pub name: String,
    /// The games whose files it has.
    pub games: Vec<GameId>,
    /// It has the map.
    pub map: bool,
}

/// How somebody plays (shown next to the name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Device {
    #[default]
    Mouse,
    Controller,
    Touch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub machine: u32,
    /// Which of the machine's people (0: its first).
    pub local: u8,
    pub name: String,
    pub device: Device,
    /// Player number; `None`: watches.
    pub place: Option<u8>,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Setup {
    pub map: Map,
    /// Place `i` is player `i + 1`.
    pub places: Vec<Place>,
    pub machines: Vec<Machine>,
    pub people: Vec<Person>,
    /// The options everybody shares (key, value), from the host's preset.
    pub options: Vec<(String, i32)>,
}

/// What a machine asks of the host. It speaks for its own people only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    /// Another person sits down here (gets a free place if there is one).
    Join { local: u8, name: String, device: Device },
    Leave { local: u8 },
    Sit { local: u8, place: Option<u8> },
    Ready { local: u8, on: bool },
    Tribe { local: u8, tribe: Option<Tribe> },
    Team { local: u8, team: u8 },
    Color { local: u8, color: u8 },
    /// The machine's files changed (a game or the map arrived).
    Files { games: Vec<GameId>, map: bool },
}

/// Why the match cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Nobody plays.
    Empty,
    /// This machine lacks the files of a game that is needed.
    Files { machine: u32, game: GameId },
    /// This machine does not have the map.
    Map { machine: u32 },
    /// This version cannot play a game, or this mix, yet.
    NotYet { game: GameId },
    /// Somebody is not ready.
    Waiting { machine: u32, local: u8 },
}

impl Setup {
    /// A setup for `map` with a place for each start position (its tribe if
    /// the map decides about that), and the host's machine.
    pub fn new(map: Map, places: Vec<Option<Tribe>>, host: &str, games: Vec<GameId>) -> Setup {
        let mut s = Setup { machines: vec![Machine { number: 0, name: name(host), games, map: true }], ..Default::default() };
        s.set_map(map, places);
        s
    }

    /// Another map: people keep their places as far as there are any, with
    /// tribe, team and colour.
    pub fn set_map(&mut self, map: Map, places: Vec<Option<Tribe>>) {
        let same = map == self.map;
        self.map = map;
        let old = std::mem::take(&mut self.places);
        for (i, fixed) in places.into_iter().take(wusel_game::MAX_PLAYERS).enumerate() {
            let mut p = old.get(i).cloned().unwrap_or(Place {
                tribe: None,
                fixed: false,
                team: 0,
                color: i as u8 % COLORS,
                computer: 0,
                closed: false,
            });
            if p.fixed || fixed.is_some() {
                p.tribe = fixed;
            }
            p.fixed = fixed.is_some();
            self.places.push(p);
        }
        let n = self.places.len() as u8;
        for p in &mut self.people {
            p.ready = false;
            if p.place.is_some_and(|at| at > n) {
                p.place = None;
            }
        }
        if !same {
            for m in self.machines.iter_mut().filter(|m| m.number != 0) {
                m.map = false;
            }
        }
        for i in 0..self.people.len() {
            if self.people[i].place.is_none() {
                self.people[i].place = self.free_place();
            }
        }
    }

    pub fn place(&self, player: u8) -> Option<&Place> {
        self.places.get((player as usize).checked_sub(1)?)
    }

    pub fn place_mut(&mut self, player: u8) -> Option<&mut Place> {
        self.places.get_mut((player as usize).checked_sub(1)?)
    }

    /// The people who play as `player`.
    pub fn at(&self, player: u8) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(move |p| p.place == Some(player))
    }

    pub fn person(&self, machine: u32, local: u8) -> Option<&Person> {
        self.people.iter().find(|p| (p.machine, p.local) == (machine, local))
    }

    fn person_mut(&mut self, machine: u32, local: u8) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| (p.machine, p.local) == (machine, local))
    }

    /// First place without people, computer or lock.
    pub fn free_place(&self) -> Option<u8> {
        (1..=self.places.len() as u8)
            .find(|&n| self.place(n).is_some_and(|p| !p.closed && p.computer == 0) && self.at(n).next().is_none())
    }

    /// Somebody plays here.
    pub fn taken(&self, player: u8) -> bool {
        self.place(player).is_some_and(|p| !p.closed && (p.computer > 0 || self.at(player).next().is_some()))
    }

    /// Players of the match, in order.
    pub fn players(&self) -> Vec<u8> {
        (1..=self.places.len() as u8).filter(|&n| self.taken(n)).collect()
    }

    /// A machine arrives. Its people follow with [`Wish::Join`].
    pub fn add_machine(&mut self, number: u32, machine: &str) {
        if !self.machines.iter().any(|m| m.number == number) {
            self.machines.push(Machine { number, name: name(machine), games: Vec::new(), map: false });
        }
    }

    /// A machine is gone, and its people with it.
    pub fn remove_machine(&mut self, number: u32) {
        self.machines.retain(|m| m.number != number);
        self.people.retain(|p| p.machine != number);
    }

    /// Do what `machine` asks, if it may. False if nothing changed.
    pub fn apply(&mut self, machine: u32, wish: Wish) -> bool {
        if !self.machines.iter().any(|m| m.number == machine) {
            return false;
        }
        let before = self.clone();
        match wish {
            Wish::Join { local, name: n, device } => {
                if (local as usize) < MAX_LOCAL && self.person(machine, local).is_none() {
                    let place = self.free_place();
                    self.people.push(Person { machine, local, name: name(&n), device, place, ready: false });
                    self.people.sort_by_key(|p| (p.machine, p.local));
                }
            }
            Wish::Leave { local } => self.people.retain(|p| (p.machine, p.local) != (machine, local)),
            Wish::Sit { local, place } => {
                let open = |n: u8| self.place(n).is_some_and(|p| !p.closed && p.computer == 0);
                if place.is_none_or(open)
                    && let Some(p) = self.person_mut(machine, local)
                    && p.place != place
                {
                    p.place = place;
                    p.ready = false;
                }
            }
            Wish::Ready { local, on } => {
                if let Some(p) = self.person_mut(machine, local) {
                    p.ready = on;
                }
            }
            Wish::Tribe { local, tribe } => {
                if let Some(p) = self.own_place(machine, local)
                    && !p.fixed
                {
                    p.tribe = tribe;
                }
            }
            Wish::Team { local, team } => {
                if let Some(p) = self.own_place(machine, local)
                    && team as usize <= wusel_game::MAX_PLAYERS
                {
                    p.team = team;
                }
            }
            Wish::Color { local, color } => {
                if let Some(player) = self.person(machine, local).and_then(|p| p.place) {
                    self.set_color(player, color);
                }
            }
            Wish::Files { mut games, map } => {
                games.sort();
                games.dedup();
                if let Some(m) = self.machines.iter_mut().find(|m| m.number == machine) {
                    m.games = games;
                    m.map = map;
                }
            }
        }
        *self != before
    }

    fn own_place(&mut self, machine: u32, local: u8) -> Option<&mut Place> {
        let at = self.person(machine, local)?.place?;
        self.place_mut(at)
    }

    /// Give `player` a colour. A colour has one owner: whoever had it takes
    /// the player's old one, unless people play there.
    pub fn set_color(&mut self, player: u8, color: u8) -> bool {
        let Some(old) = self.place(player).map(|p| p.color) else { return false };
        if color >= COLORS {
            return false;
        }
        if let Some(other) = (1..=self.places.len() as u8).find(|&n| n != player && self.places[n as usize - 1].color == color) {
            if self.at(other).next().is_some() {
                return false;
            }
            self.places[other as usize - 1].color = old;
        }
        self.places[player as usize - 1].color = color;
        true
    }

    /// Host: the computer plays here (level 1–3), or nobody (0). People who
    /// sat there watch until they choose another place.
    pub fn set_computer(&mut self, player: u8, level: u8) {
        if let Some(p) = self.place_mut(player) {
            p.computer = level.min(3);
            p.closed = false;
        }
        if level > 0 {
            self.clear(player);
        }
    }

    /// Host: nobody may play here.
    pub fn set_closed(&mut self, player: u8, closed: bool) {
        if let Some(p) = self.place_mut(player) {
            p.closed = closed;
            p.computer = 0;
        }
        if closed {
            self.clear(player);
        }
    }

    fn clear(&mut self, player: u8) {
        for p in self.people.iter_mut().filter(|p| p.place == Some(player)) {
            p.place = None;
            p.ready = false;
        }
    }

    /// The games whose files every machine needs: the map's and those of all
    /// tribes in play (every machine computes the whole match).
    pub fn games(&self) -> Vec<GameId> {
        let mut g = vec![self.map.game];
        g.extend(self.players().iter().filter_map(|&n| self.place(n)?.tribe).map(|t| t.game));
        g.sort();
        g.dedup();
        g
    }

    /// What is in the way of the start; people who only watch need not be
    /// ready, and neither does the host.
    pub fn problems(&self) -> Vec<Problem> {
        let mut v = Vec::new();
        if self.players().is_empty() {
            v.push(Problem::Empty);
        }
        let games = self.games();
        v.extend(games.iter().filter(|g| !g.playable()).map(|&game| Problem::NotYet { game }));
        for m in &self.machines {
            v.extend(games.iter().filter(|g| !m.games.contains(g)).map(|&game| Problem::Files { machine: m.number, game }));
            if !m.map {
                v.push(Problem::Map { machine: m.number });
            }
        }
        v.extend(
            self.people
                .iter()
                .filter(|p| p.machine != 0 && p.place.is_some() && !p.ready)
                .map(|p| Problem::Waiting { machine: p.machine, local: p.local }),
        );
        v
    }

    /// Draw the tribes left to chance, from `choices` (those of the games
    /// everybody has). `random` comes from the host, so do the results.
    pub fn draw_tribes(&mut self, choices: &[Tribe], mut random: u64) {
        if choices.is_empty() {
            return;
        }
        for n in self.players() {
            let p = &mut self.places[n as usize - 1];
            if p.tribe.is_none() {
                // splitmix64
                random = random.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = random;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                p.tribe = Some(choices[((z ^ (z >> 31)) % choices.len() as u64) as usize]);
            }
        }
    }

    /// The games that every machine has: what a tribe can be chosen from.
    pub fn common_games(&self) -> Vec<GameId> {
        GameId::ALL.into_iter().filter(|g| self.machines.iter().all(|m| m.games.contains(g))).collect()
    }
}

fn name(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control()).take(NAME).collect();
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S2: Tribe = Tribe { game: GameId::S2, number: 1 };
    const S4: Tribe = Tribe { game: GameId::S4, number: 0 };

    fn setup(places: usize) -> Setup {
        let map = Map { game: GameId::S4, name: "Test".into(), checksum: 1 };
        Setup::new(map, vec![None; places], "Host", GameId::ALL.to_vec())
    }

    fn join(s: &mut Setup, machine: u32, local: u8) -> bool {
        s.apply(machine, Wish::Join { local, name: format!("P{machine}.{local}"), device: Device::Controller })
    }

    #[test]
    fn people_and_tribes_are_separate() {
        let mut s = setup(3);
        s.add_machine(1, "Other");
        assert!(join(&mut s, 0, 0) && join(&mut s, 0, 1) && join(&mut s, 1, 0) && join(&mut s, 1, 1));
        assert!(!join(&mut s, 1, 1), "joined already");
        assert!(!join(&mut s, 7, 0), "a machine nobody knows");
        let places: Vec<_> = s.people.iter().map(|p| p.place).collect();
        assert_eq!(places, [Some(1), Some(2), Some(3), None], "the fourth person watches");
        // two people, one tribe
        assert!(s.apply(1, Wish::Sit { local: 1, place: Some(3) }));
        assert_eq!(s.at(3).count(), 2);
        assert!(s.apply(1, Wish::Tribe { local: 1, tribe: Some(S2) }));
        assert_eq!(s.place(3).unwrap().tribe, Some(S2));
        assert!(!s.apply(1, Wish::Sit { local: 1, place: Some(4) }), "no such place");
        s.remove_machine(1);
        assert_eq!(s.players(), [1, 2]);
        assert_eq!(s.people.len(), 2);
    }

    #[test]
    fn computers_and_closed_places() {
        let mut s = setup(3);
        join(&mut s, 0, 0);
        s.set_computer(1, 2);
        assert_eq!(s.person(0, 0).unwrap().place, None, "the computer took the place");
        assert!(!s.apply(0, Wish::Sit { local: 0, place: Some(1) }));
        s.set_closed(2, true);
        assert_eq!(s.free_place(), Some(3));
        assert_eq!(s.players(), [1]);
        s.set_closed(1, true);
        assert_eq!(s.problems(), [Problem::Empty]);
    }

    #[test]
    fn what_is_missing_where() {
        let mut s = setup(2);
        join(&mut s, 0, 0);
        s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4) });
        assert_eq!(s.problems(), []);
        s.add_machine(5, "Other");
        s.apply(5, Wish::Files { games: vec![GameId::S4, GameId::S4], map: false });
        assert_eq!(s.common_games(), [GameId::S4]);
        join(&mut s, 5, 0);
        s.apply(5, Wish::Tribe { local: 0, tribe: Some(S2) });
        assert_eq!(s.games(), [GameId::S4, GameId::S2]);
        let p = s.problems();
        assert!(p.contains(&Problem::Files { machine: 5, game: GameId::S2 }), "{p:?}");
        assert!(p.contains(&Problem::Map { machine: 5 }), "{p:?}");
        assert!(p.contains(&Problem::Waiting { machine: 5, local: 0 }), "{p:?}");
        // another map: nobody is known to have it
        s.apply(5, Wish::Files { games: GameId::ALL.to_vec(), map: true });
        assert!(!s.problems().iter().any(|p| matches!(p, Problem::Map { .. })));
        s.set_map(Map { name: "Other".into(), ..s.map.clone() }, vec![Some(S4)]);
        assert!(s.problems().contains(&Problem::Map { machine: 5 }));
        assert_eq!(s.person(5, 0).unwrap().place, None, "one place only");
        assert!(!s.apply(0, Wish::Tribe { local: 0, tribe: Some(S2) }), "the map decides");
    }

    #[test]
    fn a_colour_has_one_owner() {
        let mut s = setup(4);
        join(&mut s, 0, 0);
        join(&mut s, 0, 1);
        assert!(!s.apply(0, Wish::Color { local: 0, color: 1 }), "somebody's");
        assert!(s.apply(0, Wish::Color { local: 0, color: 3 }), "an empty place gives it away");
        assert!(!s.apply(0, Wish::Color { local: 0, color: COLORS }));
        let mut c: Vec<_> = s.places.iter().map(|p| p.color).collect();
        c.sort();
        assert_eq!(c, [0, 1, 2, 3]);
    }

    #[test]
    fn chance_is_the_same_everywhere() {
        let mut a = setup(20);
        for n in 1..=20 {
            a.set_computer(n, 1);
        }
        a.places[4].tribe = Some(S2);
        let mut b = a.clone();
        a.draw_tribes(&[S2, S4], 99);
        b.draw_tribes(&[S2, S4], 99);
        assert_eq!(a, b);
        assert_eq!(a.places[4].tribe, Some(S2));
        let of = |t| a.places.iter().filter(|p| p.tribe == Some(t)).count();
        assert!(of(S2) > 3 && of(S4) > 3 && of(S2) + of(S4) == 20);
    }
}
