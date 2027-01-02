// SPDX-License-Identifier: GPL-3.0-or-later

//! A match that was arranged another time is arranged again, on the map that is there now: all of
//! it if it is the same map, else what still fits.

use crate::ai::{self, Computer};
use crate::repeat::Repeat;
use crate::setup::{MAX_LOCAL, Machine, Person, Setup, Tribe, Wish, name};
use crate::starts::Kind;

/// Areas of teams in one match: nobody draws more.
const MOST_AREAS: usize = 1000;

impl Setup {
    /// What is worth keeping for another time: nobody from elsewhere, and where people choose their
    /// places on the land they choose anew.
    pub fn to_keep(&self) -> Setup {
        let mut s = self.clone();
        s.machines = vec![Machine::default()];
        s.people.retain(|p| p.machine == 0);
        s.people.iter_mut().for_each(|p| p.ready = false);
        s.starts.now = None;
        if s.starts.choose {
            s.places.iter_mut().for_each(|p| p.at = None);
        }
        s
    }

    /// The same land, whatever its file is called.
    pub fn is_on_the_map_of(&self, old: &Setup) -> bool {
        let same = (self.map.game, self.map.checksum) == (old.map.game, old.map.checksum);
        same && (self.map.checksum != 0 || self.map.name == old.map.name)
    }

    /// Host: as `old` was, with these options. `self` is what the map says of itself, with nobody in
    /// it yet ([`Setup::seat_as_before`]). `old` may come from anybody: nothing of it counts that could
    /// not be chosen here. Gives the tribes whose games are not here any more: chance decides instead.
    pub fn arrange_like(&mut self, old: &Setup, options: Vec<(String, i32)>) -> Vec<Tribe> {
        let mut lost = Vec::new();
        if self.campaign || old.campaign {
            return lost;
        }
        let same = self.is_on_the_map_of(old);
        let have = self.machines.first().map(|m| m.games.clone()).unwrap_or_default();
        if let Some(rules) = old.rules.filter(|g| have.contains(g)) {
            self.set_rules(rules);
        }
        self.options = options;
        self.goods = if same { crate::setup::known_goods(old.goods) } else { self.goods };
        self.shared = old.shared;
        if let (Some(map), Some(wishes)) = (self.wl, old.wl) {
            self.wl = Some(wishes.on(map));
        }
        self.repeat_like(&old.repeat);
        self.starts_as_optioned();
        let same_starts = same && self.starts.kind == old.starts.kind && self.starts.kind != Kind::Map;
        if same_starts {
            self.starts.areas = old.starts.areas.iter().take(MOST_AREAS).copied().collect();
            if old.places.len() > self.places.len() {
                self.set_places(old.places.len());
            }
        }

        let mut places = std::mem::take(&mut self.places);
        for (p, was) in places.iter_mut().zip(&old.places) {
            if !p.fixed {
                (p.tribe, p.guise) = (was.tribe, was.guise);
                if let Some(t) = was.tribe.filter(|t| !have.contains(&t.game)) {
                    lost.push(t);
                    (p.tribe, p.guise) = (None, None);
                }
                if p.tribe.is_some_and(|t| !self.playable().contains(&t.game)) {
                    (p.tribe, p.guise) = (p.tribe.and_then(|t| self.moved(t)), None);
                }
                p.guise = p.guise.filter(|g| have.contains(&g.game));
            }
            if same {
                p.team = was.team.min(crate::MOST_PLAYERS as u8);
            }
            p.at = was.at.filter(|_| same_starts && !self.starts.choose);
            p.closed = if same { was.closed } else { was.closed || p.closed };
            p.computer = was.computer.as_ref().filter(|_| !p.closed).map(as_it_is_now);
            self.check_computer(p);
            // (what nobody has chosen is as these options say)
            p.plain_start = match &p.computer {
                Some(c) if old.begins_as_usual(was) => self.begins_plain(c),
                Some(_) => was.plain_start,
                None => false,
            };
            p.most_soldiers = if p.computer.is_some() { was.most_soldiers } else { 0 };
        }
        self.places = places;
        for n in 1..=self.places.len().min(old.places.len()) as u8 {
            if let Some(was) = old.place(n) {
                self.set_color(n, was.color);
            }
        }
        self.check_tribes();
        self.share_tribes(None);
        lost.sort();
        lost.dedup();
        lost
    }

    /// As often as before, if the map can be there so often.
    fn repeat_like(&mut self, old: &Repeat) {
        self.set_repeat(old.across, old.down, old.mirrored);
        self.repeat.as_needed = old.as_needed && self.can_repeat();
    }

    /// Host: these people come in, those of this machine where they were in `old`.
    pub fn seat_as_before(&mut self, people: Vec<Person>, old: &Setup) {
        let same = self.is_on_the_map_of(old);
        let is_free = |s: &Setup, n: u8| s.place(n).is_some_and(|p| !p.closed && p.computer.is_none()) && (s.shared || s.at(n).next().is_none());
        // (whoever comes from elsewhere takes what is left)
        let (own, others): (Vec<Person>, Vec<Person>) = people.into_iter().partition(|p| p.machine == 0);
        for p in own.into_iter().chain(others) {
            let was = old.person(0, p.local).filter(|_| p.machine == 0).map(|p| p.place);
            match was {
                // (who watched there may want to play here)
                Some(place) if place.map_or(same, |n| is_free(self, n)) => self.seat_at(p, place),
                _ => _ = self.apply(p.machine, Wish::Join { local: p.local, name: p.name, device: p.device }),
            }
        }
        self.fit_repeat(0);
    }

    fn seat_at(&mut self, p: Person, place: Option<u8>) {
        if usize::from(p.local) < MAX_LOCAL && self.person(p.machine, p.local).is_none() {
            self.people.push(Person { name: name(&p.name), place, ready: false, ..p });
            self.people.sort_by_key(|p| (p.machine, p.local));
        }
    }
}

/// The same computer player as this release has it.
fn as_it_is_now(c: &Computer) -> Computer {
    if c.is_possible() {
        return c.clone();
    }
    let Some(a) = ai::get(&c.ai) else { return c.clone() };
    let mut new = Computer::new(&c.ai, c.level.clamp(1, a.about().levels.len().max(1) as u8));
    // what people allowed it stays allowed
    c.cheats.iter().for_each(|x| _ = new.set_cheat(*x, true));
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameId;
    use crate::setup::{Device, Map};

    fn setup(name: &str, places: usize, have: &[GameId]) -> Setup {
        let map = Map { game: GameId::S4, name: name.into(), checksum: name.len() as u64 };
        Setup::new(map, vec![None; places], "Host", have.to_vec())
    }

    fn person(machine: u32, local: u8) -> Person {
        Person { machine, local, name: format!("P{machine}.{local}"), device: Device::Mouse, place: None, ready: true }
    }

    /// Four places: two people, a computer player, a closed one.
    fn old() -> Setup {
        let mut s = setup("Isle", 4, &GameId::ALL);
        s.seat_at(person(0, 0), Some(2));
        s.seat_at(person(0, 1), Some(4));
        assert!(s.set_computer(1, Some(Computer::new(ai::S4_OWN, 3))));
        s.set_closed(3, true);
        s.places[1].tribe = Some(Tribe { game: GameId::S4, number: 2 });
        s.places[3].tribe = Some(Tribe { game: GameId::S2, number: 1 });
        s.places[0].team = 2;
        s.goods = 3;
        s.options = vec![("open_map".into(), 1)];
        s
    }

    #[test]
    fn the_same_map() {
        let old = old();
        let mut s = setup("Isle", 4, &GameId::ALL);
        assert_eq!(s.arrange_like(&old, old.options.clone()), []);
        s.seat_as_before(vec![person(0, 0), person(0, 1)], &old);
        assert_eq!(s.to_keep(), old.to_keep());
        // somebody is not here today, and somebody else has come from another machine
        let mut s = setup("Isle", 4, &GameId::ALL);
        s.arrange_like(&old, old.options.clone());
        s.add_machine(1, "Other");
        s.seat_as_before(vec![person(1, 0), person(0, 0)], &old);
        assert_eq!(s.person(0, 0).unwrap().place, Some(2));
        assert_eq!(s.person(1, 0).unwrap().place, Some(4));
        assert!(s.places[2].closed && s.places[0].computer.is_some());
    }

    #[test]
    fn another_map_and_a_game_that_is_gone() {
        let old = old();
        let mut s = setup("Lost Lake", 2, &[GameId::S4]);
        s.goods = 1;
        let lost = s.arrange_like(&old, old.options.clone());
        s.seat_as_before(vec![person(0, 0), person(0, 1)], &old);
        // (nobody misses the tribe of a place that is not there)
        assert_eq!(lost, []);
        assert_eq!((s.places.len(), s.goods), (2, 1), "goods and teams belong to the map");
        assert_eq!(s.places[0].team, setup("Lost Lake", 2, &[GameId::S4]).places[0].team);
        assert_eq!(s.places[1].tribe, old.places[1].tribe);
        assert!(s.people.iter().any(|p| p.place == Some(2)), "{:?}", s.people);
        assert_eq!(s.options, old.options);

        let mut s = setup("Isle", 4, &[GameId::S4]);
        assert_eq!(s.arrange_like(&old, Vec::new()), [Tribe { game: GameId::S2, number: 1 }]);
        assert_eq!((s.places[3].tribe, s.places[1].tribe), (None, old.places[1].tribe), "chance decides");
    }

    #[test]
    fn whatever_somebody_sends() {
        let mut old = old();
        old.goods = 77;
        old.repeat.across = 60_000;
        old.places[0].team = 250;
        old.places[0].computer = Some(Computer { level: 99, ..Computer::new("nobody knows it", 1) });
        old.places[1].color = 255;
        for name in ["Isle", "Lost Lake"] {
            let mut s = setup(name, 4, &GameId::ALL);
            s.arrange_like(&old, Vec::new());
            s.seat_as_before(vec![person(0, 0), person(0, 0), person(0, 99)], &old);
            assert_eq!(s.people.len(), 1, "{:?}", s.people);
            assert!(crate::setup::GOODS.contains(&s.goods) && s.places.len() <= crate::MOST_PLAYERS);
            assert!(usize::from(s.places[0].team) <= crate::MOST_PLAYERS);
        }
    }
}
