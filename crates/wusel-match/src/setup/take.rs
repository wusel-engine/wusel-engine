// SPDX-License-Identifier: GPL-3.0-or-later

//! Playing on from a moment of a replay that several people watch ([`Show::from`](super::Show)):
//! everybody takes one of the settlements as they are then, and the host says who has the others.

use super::Setup;
use crate::ai;
use crate::{Match, Part, Rulebook};
use wusel_s2::commands::Command as S2Command;
use wusel_s2::pacts::PactKind;
use wusel_s3::command::Command as S3Command;

/// Who goes on with a settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeper {
    People,
    Computer,
    /// Somebody who is still to come.
    Open,
    /// It is left to itself.
    Nobody,
    /// It has lost already.
    Lost,
}

impl Setup {
    /// From now on everybody chooses a settlement; they are as in `m`, the moment of the replay.
    /// `last`: who had what when they played on the last time.
    pub fn take_over(&mut self, m: &Match, last: Option<&Setup>) {
        let sides = m.sides();
        let Some(show) = &mut self.show else { return };
        show.from = Some(m.tick());
        show.lost = (1..=m.players()).filter(|&p| !m.plays(p) || m.defeated(p)).collect();
        let lost = show.lost.clone();
        // (two can have one settlement together)
        self.shared = true;
        for ((player, place), side) in (1..).zip(&mut self.places).zip(sides) {
            (place.team, place.color, place.closed) = (side, m.color(player), lost.contains(&player));
            place.computer = m.computer(player).or_else(|| ai::stand_in(m.tribe(player))).filter(|_| !place.closed);
        }
        self.nobody_sits();
        let Some(last) = last else { return };
        for (n, (place, old)) in (1..).zip(self.places.iter_mut().zip(&last.places)) {
            if !lost.contains(&n) {
                (place.team, place.closed, place.computer) = (old.team, old.closed, old.computer.clone());
            }
        }
        for p in &mut self.people {
            let old = last.person(p.machine, p.local).and_then(|o| o.place);
            p.place = old.filter(|n| !lost.contains(n));
        }
    }

    /// Everybody only watches again.
    pub fn take_nothing(&mut self) {
        if let Some(show) = &mut self.show {
            show.from = None;
        }
        self.nobody_sits();
    }

    /// Everybody only watches.
    pub fn nobody_sits(&mut self) {
        for p in &mut self.people {
            (p.place, p.ready) = (None, false);
        }
    }

    /// Who has a settlement when everybody plays on.
    pub fn keeper(&self, player: u8) -> Keeper {
        let lost = self.show.as_ref().is_some_and(|s| s.lost.contains(&player));
        match self.place(player) {
            None => Keeper::Lost,
            Some(_) if lost => Keeper::Lost,
            Some(_) if self.at(player).next().is_some() => Keeper::People,
            Some(p) if p.closed => Keeper::Nobody,
            Some(p) if p.computer.is_some() => Keeper::Computer,
            Some(_) => Keeper::Open,
        }
    }

    /// Host: who has a settlement that nobody here has taken. Whoever had it watches, until they
    /// take another one. Not for one that has lost.
    pub fn set_keeper(&mut self, player: u8, keeper: Keeper) -> bool {
        let Some(tribe) = self.place(player).and_then(|p| p.tribe).filter(|_| self.keeper(player) != Keeper::Lost) else { return false };
        let computer = match keeper {
            Keeper::Computer => match self.place(player).and_then(|p| p.computer.clone()).or_else(|| ai::stand_in(tribe)) {
                None => return false,
                computer => computer,
            },
            Keeper::Open | Keeper::Nobody => None,
            Keeper::People | Keeper::Lost => return false,
        };
        self.clear(player);
        if let Some(p) = self.place_mut(player) {
            (p.computer, p.closed) = (computer, keeper == Keeper::Nobody);
        }
        true
    }

    /// Everybody has a settlement and is ready.
    pub fn all_ready(&self) -> bool {
        !self.people.is_empty() && self.people.iter().all(|p| p.ready && p.place.is_some())
    }

    /// Whoever has not chosen gets a settlement that waits for somebody, or shares one with the
    /// fewest people.
    pub fn seat_everybody(&mut self) {
        for i in 0..self.people.len() {
            if self.people[i].place.is_some() {
                continue;
            }
            let all = || 1..=self.places.len() as u8;
            let shared = || all().filter(|n| self.keeper(*n) == Keeper::People).min_by_key(|n| (self.at(*n).count(), *n));
            let computers = || all().find(|n| self.keeper(*n) == Keeper::Computer);
            self.people[i].place = all().find(|n| self.keeper(*n) == Keeper::Open).or_else(shared).or_else(computers);
        }
    }

    /// `m`, the moment of the replay, becomes the match that goes on. The settlements that wait
    /// for somebody.
    pub fn go_on(&self, m: &mut Match, book: &Rulebook) -> Result<Vec<u8>, String> {
        let mut open = Vec::new();
        for player in 1..=m.players() {
            let keeper = self.keeper(player);
            let computer = self.place(player).and_then(|p| p.computer.clone()).filter(|_| keeper == Keeper::Computer);
            if m.computer(player) != computer {
                m.set_computer(player, computer);
            }
            if keeper == Keeper::Open {
                open.push(player);
            }
        }
        if m.set_sides(&self.teams()) {
            // (what follows from the teams is found out anew, as it is by everybody who gets the state)
            *m = Match::from_bytes(&m.to_bytes(), book)?;
        }
        Ok(open)
    }
}

/// By player: the first of those who have the same number.
fn firsts(teams: &[u8]) -> Vec<u8> {
    let first = |team: &u8| teams.iter().position(|t| t == team).map_or(0, |at| at as u8 + 1);
    teams.iter().map(first).collect()
}

impl Match {
    /// By player: the first of the players on the same side.
    pub fn sides(&self) -> Vec<u8> {
        let first = |p: u8| (1..p).find(|q| self.are_allies(p, *q)).unwrap_or(p);
        (1..=self.players()).map(first).collect()
    }

    /// Before the match goes on: other teams, by player. Whether anything has changed.
    pub fn set_sides(&mut self, teams: &[u8]) -> bool {
        let (sides, before) = (firsts(teams), self.sides());
        if sides.len() != before.len() || sides == before || !self.has_free_sides() {
            return false;
        }
        let playing: Vec<u8> = (1..=self.players()).filter(|&p| self.plays(p)).collect();
        let side = |p: u8| sides[usize::from(p) - 1];
        // (each pair once)
        let pairs = playing.iter().flat_map(|&a| playing.iter().filter(move |&&b| a < b).map(move |&b| (a, b)));
        let pairs: Vec<(u8, u8, bool)> = pairs.map(|(a, b)| (a, b, side(a) == side(b))).collect();
        match &mut self.part {
            Part::S4(g) => s4_sides(g, &sides),
            Part::S2(g) => s2_sides(g, &pairs),
            Part::S3(g) => s3_sides(g, &pairs),
            Part::Wl(g) => {
                for (player, side) in (1u8..).zip(&sides) {
                    if let Some(p) = g.players.get_mut(usize::from(player)) {
                        p.team = *side;
                    }
                }
            }
            Part::Mixed(_) => return false,
        }
        true
    }

    /// Whether there can be other teams now. A mission has its own, and in a match of several games
    /// each of them would have to agree with the others.
    pub fn has_free_sides(&self) -> bool {
        match &self.part {
            Part::S4(g) => !g.script.setup.campaign && !g.script.setup.tutorial,
            Part::S2(g) => g.mission.is_none(),
            Part::S3(_) => true,
            Part::Wl(_) => self.scenario().is_empty(),
            Part::Mixed(_) => false,
        }
    }
}

fn s4_sides(g: &mut wusel_game::game::Game, sides: &[u8]) {
    for (slot, side) in g.script.setup.slots.iter_mut().zip(sides).filter(|(slot, _)| slot.team > 0) {
        slot.team = *side;
    }
    for (player, side) in g.mil.players.iter_mut().zip(sides) {
        player.alliance = *side;
    }
}

/// By the treaties of the game, that last for ever; also where the players may not make any.
fn s2_sides(g: &mut wusel_s2::State, pairs: &[(u8, u8, bool)]) {
    let locked = std::mem::replace(&mut g.settings.locked_teams, false);
    for &(a, b, friends) in pairs {
        let (a, b) = (a - 1, b - 1);
        if g.is_ally(a, b) == friends {
            continue;
        }
        for kind in PactKind::ALL {
            let id = g.now();
            let orders = match friends {
                true => [(a, S2Command::OfferPact { to: b, kind, frames: None }), (b, S2Command::AcceptPact { by: a, kind, id })],
                false => [(a, S2Command::CancelPact { with: b, kind }), (b, S2Command::CancelPact { with: a, kind })],
            };
            for (player, order) in orders {
                // (whoever has lost has no treaties any more)
                _ = g.command(player, &order);
            }
        }
    }
    g.settings.locked_teams = locked;
}

/// The same for Settlers III.
fn s3_sides(g: &mut wusel_s3::state::State, pairs: &[(u8, u8, bool)]) {
    let allowed = std::mem::replace(&mut g.options.treaties, true);
    for &(a, b, friends) in pairs {
        let (a, b) = (a - 1, b - 1);
        if g.read().is_some_and(|r| r.same_team(a, b)) == friends {
            continue;
        }
        // (an alliance ends when one of them wants it to)
        for (one, other) in [(a, b), (b, a)].into_iter().take(if friends { 2 } else { 1 }) {
            _ = g.apply(one, &S3Command::SetAlly { player: other, on: friends });
        }
    }
    g.options.treaties = allowed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameId;
    use crate::setup::{Map, Show, Tribe, Wish};

    fn room() -> Setup {
        let tribe = Some(Tribe { game: GameId::S4, number: 0 });
        let mut s = Setup::new(Map::default(), vec![tribe; 4], "Anna", vec![GameId::S4]);
        s.show = Some(Show { from: Some(1000), lost: vec![4], ..Show::default() });
        s.shared = true;
        s.add_machine(1, "Ben");
        for (machine, name) in [(0, "Anna"), (1, "Ben")] {
            s.apply(machine, Wish::Join { local: 0, name: name.into(), device: Default::default() });
        }
        s
    }

    #[test]
    fn a_settlement_has_one_keeper() {
        let mut s = room();
        assert_eq!([1, 2, 3, 4, 5].map(|p| s.keeper(p)), [Keeper::Open, Keeper::Open, Keeper::Open, Keeper::Lost, Keeper::Lost]);
        assert!(!s.all_ready(), "nobody has chosen");
        assert!(s.apply(1, Wish::Sit { local: 0, place: Some(2) }));
        assert!(s.apply(0, Wish::Sit { local: 0, place: Some(2) }), "two can have one together");
        assert_eq!(s.keeper(2), Keeper::People);
        assert!(s.set_keeper(3, Keeper::Nobody));
        assert_eq!(s.keeper(3), Keeper::Nobody);
        assert!(!s.set_keeper(4, Keeper::Open), "it is lost");
        s.apply(0, Wish::Ready { local: 0, on: true });
        assert!(!s.all_ready());
        s.apply(1, Wish::Ready { local: 0, on: true });
        assert!(s.all_ready());
        // whoever loses the place has to choose again
        assert!(s.set_keeper(2, Keeper::Open));
        assert_eq!((s.keeper(2), s.all_ready()), (Keeper::Open, false));
        // the first two that wait for somebody; the third has nobody
        s.seat_everybody();
        assert_eq!([0, 1].map(|m| s.person(m, 0).unwrap().place), [Some(1), Some(2)]);
        s.apply(1, Wish::Join { local: 1, name: "Cara".into(), device: Default::default() });
        s.seat_everybody();
        assert_eq!(s.person(1, 1).unwrap().place, Some(1), "with the fewest people");
        s.take_nothing();
        assert!(s.people.iter().all(|p| p.place.is_none()));
    }

    #[test]
    fn teams_are_named_after_their_first() {
        assert_eq!(firsts(&[7, 3, 7, 9]), [1, 2, 1, 4]);
    }
}
