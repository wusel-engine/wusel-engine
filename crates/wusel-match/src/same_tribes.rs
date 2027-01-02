// SPDX-License-Identifier: GPL-3.0-or-later

//! The option "Choice of tribes": the players of a team, or all of them, play the same one. It is
//! the one that somebody of them has chosen last; what nobody has chosen is drawn for all of them.
//! Or the other way round: each team has every tribe of the game, as far as its places go. People
//! play what they have chosen, and the computer players of their team take the others. Or chance
//! decides, every tribe once in a team before one comes twice, and whoever begins opposite has the
//! same one: computer players go by the people.

use std::collections::BTreeMap;

use crate::setup::{DARK_TRIBE, Setup, Tribe};

/// The value of the option with which each team has every tribe.
pub const EACH: i32 = 3;
/// The value with which chance decides, for all sides alike.
pub const MIRRORED: i32 = 4;

impl Setup {
    /// The option; everybody chooses in a campaign, and the settlements of a replay from which
    /// people play on are as they are.
    fn how_tribes(&self) -> i32 {
        if self.campaign || self.show.is_some() { 0 } else { wusel_options::value_in(&self.options, "same_tribes") }
    }

    /// Those who play the same tribe as each other, by the option; nothing without it.
    fn alike(&self) -> Vec<Vec<u8>> {
        let how = self.how_tribes();
        if how == MIRRORED {
            return self.opposite();
        }
        if !(1..EACH).contains(&how) {
            return Vec::new();
        }
        let teams = self.teams();
        let mut groups: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for n in self.players() {
            groups.entry(if how == 1 { teams[usize::from(n) - 1] } else { 0 }).or_default().push(n);
        }
        groups.into_values().filter(|g| g.len() > 1).collect()
    }

    /// Who begin opposite each other: the first of each team, the second of each and so on. With
    /// everybody alone that is only so for two.
    fn opposite(&self) -> Vec<Vec<u8>> {
        let mut sides: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for (n, team) in (1..).zip(self.teams()) {
            sides.entry(team).or_default().push(n);
        }
        let there = self.players();
        let turn = |i: usize| sides.values().filter_map(|s| s.get(i).copied()).filter(|n| there.contains(n)).collect();
        let turns: Vec<Vec<u8>> = (0..self.places.len()).map(turn).collect();
        let alone = turns.iter().skip(1).all(Vec::is_empty);
        if alone && there.len() != 2 {
            return Vec::new();
        }
        turns.into_iter().filter(|t| t.len() > 1).collect()
    }

    pub(crate) fn alike_with(&self, player: u8) -> Vec<u8> {
        self.alike().into_iter().find(|g| g.contains(&player)).unwrap_or_default()
    }

    /// `player` plays this now, if a map or a computer player does not stand against it.
    fn takes(&mut self, player: u8, tribe: Option<Tribe>) -> bool {
        let Some(p) = self.place(player).filter(|p| !p.fixed) else { return false };
        if p.computer.is_some() {
            let took = self.give_tribe(player, tribe);
            self.place_mut(player).into_iter().for_each(|p| p.given |= took && tribe.is_some());
            return took;
        }
        if tribe.is_some_and(|t| !self.offered().contains(&t) || !self.may_have(player, t)) {
            return false;
        }
        if let Some(p) = self.place_mut(player) {
            (p.tribe, p.guise) = (tribe, None);
        }
        true
    }

    /// Everybody who has to play the same tribe as others does. It is that of `chooser`, who has
    /// just taken one, or that of the first who has any.
    pub fn share_tribes(&mut self, chooser: Option<u8>) {
        self.one_in_each_team();
        if self.how_tribes() == MIRRORED {
            return self.mirror_tribes(chooser);
        }
        self.forget_given();
        self.spread_tribes(chooser);
        for group in self.alike() {
            // (a tribe that a team can only have once is nobody's example)
            let serves = |n: &u8| self.tribe_of(*n).is_none_or(|t| self.may_have(*n, t));
            let first = || group.iter().copied().find(|n| self.tribe_of(*n).is_some() && serves(n));
            let Some(from) = chooser.filter(|c| group.contains(c) && serves(c)).or_else(first) else { continue };
            let Some((tribe, guise)) = self.place(from).map(|p| (p.tribe, p.guise)) else { continue };
            for &n in group.iter().filter(|n| **n != from) {
                let same = self.place(n).is_some_and(|p| (p.tribe, p.guise) == (tribe, guise));
                if !same
                    && self.takes(n, tribe)
                    && let Some(p) = self.place_mut(n)
                {
                    p.guise = guise;
                }
            }
        }
        self.check_guises();
    }

    /// What computer players had from the option is left to chance again, where it gives nothing.
    fn forget_given(&mut self) {
        let keeps = (1..=EACH).contains(&self.how_tribes()) || self.campaign || self.show.is_some();
        for p in self.places.iter_mut().filter(|p| p.given && !keeps) {
            (p.tribe, p.guise, p.given) = (None, None, false);
        }
    }

    /// Computer players get the tribe of whoever is opposite, first of all that of `chooser`, who
    /// has just taken one, then of people. People have what they choose, or what chance brings.
    fn mirror_tribes(&mut self, chooser: Option<u8>) {
        self.forget_given();
        for group in self.opposite() {
            let has = |n: &u8| self.tribe_of(*n).is_some();
            let first = || group.iter().copied().find(|n| has(n) && self.has_people(*n));
            let chose = chooser.filter(|c| group.contains(c));
            let Some(from) = chose.or_else(first).or_else(|| group.iter().copied().find(has)) else { continue };
            let Some((tribe, guise)) = self.place(from).map(|p| (p.tribe, p.guise)) else { continue };
            for &n in group.iter().filter(|n| **n != from) {
                // (somebody chose this one for the computer player there)
                let own = chose.is_none() && self.tribe_of(n).is_some();
                if !own
                    && !self.has_people(n)
                    && self.takes(n, tribe)
                    && let Some(p) = self.place_mut(n)
                {
                    p.guise = guise;
                }
            }
        }
        self.check_guises();
    }

    /// Somebody went from one place to another: the tribe they have chosen goes along, where it is
    /// not that of the others there.
    pub(crate) fn carry_tribe(&mut self, from: Option<u8>, to: Option<u8>) {
        let (Some(from), Some(to)) = (from, to) else { return };
        let own = |s: &Setup, n: u8, people: usize| s.at(n).count() == people && s.place(n).is_some_and(|p| !p.fixed);
        let alone = own(self, from, 0) && own(self, to, 1) && self.show.is_none() && !(1..=EACH).contains(&self.how_tribes());
        let Some(p) = self.place_mut(from).filter(|p| alone && p.tribe.is_some()) else { return };
        let (tribe, guise) = (p.tribe.take(), p.guise.take());
        if let Some(p) = self.place_mut(to) {
            (p.tribe, p.guise, p.given) = (tribe, guise, false);
        }
    }

    /// Before a tribe is drawn for `player`: somebody he has to be like has one already.
    pub(crate) fn takes_from_others(&mut self, player: u8) -> bool {
        let others = self.alike_with(player);
        let theirs = others.iter().filter_map(|n| self.tribe_of(*n)).find(|t| self.may_have(player, *t));
        theirs.is_some() && self.takes(player, theirs)
    }

    /// Of these tribes those that all who will be like `player` can play; all, if there are none.
    pub(crate) fn for_all_alike(&self, player: u8, choices: &mut Vec<Tribe>) {
        self.leave_out(player, choices);
        let computers = self.alike_with(player).into_iter().filter(|n| self.place(*n).is_some_and(|p| p.computer.is_some()));
        let plays: Vec<Vec<Tribe>> = computers.map(|n| self.tribes(n)).collect();
        let fits = |t: &Tribe| plays.iter().all(|p| p.contains(t));
        if choices.iter().any(fits) {
            choices.retain(fits);
        }
    }

    // ---- each team has every tribe ----

    /// The places of each team that has several, open ones, too: whoever comes finds a tribe that
    /// is missing. Nothing without the option.
    fn varied(&self) -> Vec<Vec<u8>> {
        if self.how_tribes() != EACH {
            return Vec::new();
        }
        let mut groups: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for (n, p) in (1..).zip(&self.places).filter(|(_, p)| !p.closed) {
            groups.entry(p.team).or_default().push(n);
        }
        // (0: they are in no team)
        groups.into_iter().filter(|(team, g)| *team > 0 && g.len() > 1).map(|(_, g)| g).collect()
    }

    pub(crate) fn tribe_of(&self, player: u8) -> Option<Tribe> {
        self.place(player).and_then(|p| p.tribe)
    }

    pub(crate) fn has_people(&self, player: u8) -> bool {
        self.at(player).next().is_some()
    }

    /// `chooser` has just taken a tribe: whoever had it in his team gets the one that is missing now.
    /// Teams of computer players alone that were like his follow.
    pub(crate) fn spread_tribes(&mut self, chooser: Option<u8>) {
        let mut teams = self.varied();
        let game = self.rules();
        let mut all = self.offered();
        all.retain(|t| t.game == game && !t.is_adopted() && *t != DARK_TRIBE);
        if teams.is_empty() || all.len() < 2 {
            return;
        }
        if let Some(own) = chooser.and_then(|c| teams.iter().position(|g| g.contains(&c))) {
            teams[..=own].rotate_right(1);
        } else if let Some(own) = teams.iter().position(|g| g.iter().any(|n| self.has_people(*n))) {
            teams[..=own].rotate_right(1);
        }
        let like_first = |g: &Vec<u8>| {
            let same = |(n, first): (&u8, &u8)| Some(*first) == chooser || self.tribe_of(*n) == self.tribe_of(*first);
            g.len() == teams[0].len() && !g.iter().any(|n| self.has_people(*n)) && g.iter().zip(&teams[0]).all(same)
        };
        let follows: Vec<bool> = teams.iter().map(|g| chooser.is_some_and(|c| teams[0].contains(&c)) && like_first(g)).collect();
        let mut pattern: Vec<Option<Tribe>> = Vec::new();
        for (team, follows) in teams.iter().zip(follows) {
            let now: Vec<Option<Tribe>> = team.iter().map(|n| self.tribe_of(*n)).collect();
            let wanted = if follows && !pattern.is_empty() { pattern.clone() } else { now };
            self.spread_in(team, &wanted, &pattern, &all, chooser);
            if pattern.is_empty() {
                pattern = team.iter().map(|n| self.tribe_of(*n)).collect();
            }
        }
    }

    /// One team: `wanted` as far as every tribe is there then, else those of `pattern`.
    fn spread_in(&mut self, team: &[u8], wanted: &[Option<Tribe>], pattern: &[Option<Tribe>], all: &[Tribe], chooser: Option<u8>) {
        let ours = |t: &Tribe| all.contains(t);
        let stays = |s: &Setup, n: u8| s.has_people(n) || s.place(n).is_some_and(|p| p.fixed) || chooser == Some(n);
        // (whoever plays a tribe of another game is not counted)
        let counted: Vec<usize> = (0..team.len()).filter(|i| wanted[*i].is_none_or(|t| ours(&t))).collect();
        let (stay, change): (Vec<usize>, Vec<usize>) = counted.iter().partition(|i| stays(self, team[**i]));
        // (so often each has to be there, and so many players that takes)
        let least = (counted.len() / all.len()).max(1);
        let goal = counted.len().min(least * all.len());
        let mut count = vec![0usize; all.len()];
        let at = |t: Option<Tribe>| all.iter().position(|a| Some(*a) == t);
        stay.iter().filter_map(|i| at(self.tribe_of(team[*i]))).for_each(|t| count[t] += 1);
        // (whose tribe is left to chance gets one, too)
        let mut left = change.len() + stay.iter().filter(|i| self.tribe_of(team[**i]).is_none()).count();
        let missing = |count: &[usize]| goal.saturating_sub(count.iter().map(|c| least.min(*c)).sum());
        let mut open = Vec::new();
        for i in change {
            let Some(t) = at(wanted[i]) else {
                open.push(i);
                continue;
            };
            count[t] += 1;
            if missing(&count) < left || missing(&count) == 0 {
                left -= 1;
                self.takes_new(team[i], all[t]);
            } else {
                count[t] -= 1;
                open.push(i);
            }
        }
        // (where the pattern leaves it to chance: what is left)
        open.sort_by_key(|i| pattern.get(*i).copied().flatten().is_none());
        for i in open {
            let fewest = count.iter().copied().min().unwrap_or(0);
            let like = at(pattern.get(i).copied().flatten()).filter(|t| count[*t] == fewest);
            let Some(t) = like.or_else(|| count.iter().position(|c| *c == fewest)) else { continue };
            count[t] += 1;
            self.takes_new(team[i], all[t]);
        }
    }

    fn takes_new(&mut self, player: u8, tribe: Tribe) {
        if self.tribe_of(player) != Some(tribe) {
            self.takes(player, Some(tribe));
        }
    }

    /// Chance does not give people of one team the same tribe while there is another. With both sides
    /// alike that is so for the whole team: every tribe is there once before one is there twice.
    fn leave_out(&self, player: u8, choices: &mut Vec<Tribe>) {
        if self.how_tribes() == MIRRORED {
            let (teams, rules) = (self.teams(), self.rules());
            let of = |n: u8| teams.get(usize::from(n).wrapping_sub(1)).copied();
            let there: Vec<Tribe> = self.players().into_iter().filter(|n| *n != player && of(*n) == of(player)).filter_map(|n| self.tribe_of(n)).collect();
            let often = |t: &Tribe| there.iter().filter(|o| *o == t).count();
            // (those of other games are only drawn where no other will do)
            let own = |t: &Tribe| t.game == rules && !t.is_adopted();
            if let Some(least) = choices.iter().filter(|t| own(*t)).map(often).min() {
                choices.retain(|t| !own(t) || often(t) == least);
            }
            return;
        }
        let Some(team) = self.varied().into_iter().find(|g| g.contains(&player)) else { return };
        let there: Vec<Tribe> = team.iter().filter(|n| **n != player && self.has_people(**n)).filter_map(|n| self.tribe_of(*n)).collect();
        if choices.iter().any(|t| !there.contains(t)) {
            choices.retain(|t| !there.contains(t));
        }
        // (every tribe: those that each team can have)
        if choices.iter().any(|t| *t != DARK_TRIBE) {
            choices.retain(|t| *t != DARK_TRIBE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameId;
    use crate::ai::{self, Computer};
    use crate::setup::{Device, Map, Wish};

    const S4: fn(u8) -> Tribe = |number| Tribe { game: GameId::S4, number };

    /// Four places in two teams: a person and three computers.
    fn setup(how: i32) -> Setup {
        let mut s = Setup::new(Map { game: GameId::S4, name: "Test".into(), checksum: 1 }, vec![None; 4], "Host", GameId::ALL.to_vec());
        s.apply(0, Wish::Join { local: 0, name: "A".into(), device: Device::Mouse });
        for n in 2..=4 {
            assert!(s.set_computer(n, Some(Computer::new(ai::S4_OWN, 2))));
        }
        s.share_teams(2);
        s.set_options(vec![("same_tribes".into(), how)]);
        s
    }

    fn tribes(s: &Setup) -> Vec<Option<u8>> {
        s.places.iter().map(|p| p.tribe.map(|t| t.number)).collect()
    }

    #[test]
    fn a_choice_is_for_the_team_or_for_all() {
        for (how, after) in [
            (0, [Some(2), None, None, None]),
            (1, [Some(2), None, Some(2), None]),
            (2, [Some(2); 4]),
        ] {
            let mut s = setup(how);
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(2)) }));
            assert_eq!(tribes(&s), after, "{how}");
            // a computer player's tribe counts as much
            assert!(s.give_guise(3, Some(S4(1)), None));
            let own = if how == 0 { Some(2) } else { Some(1) };
            assert_eq!(tribes(&s)[0], own, "{how}");
        }
    }

    #[test]
    fn chance_is_the_same_for_all() {
        for seed in 0..40 {
            let mut s = setup(1);
            s.draw_tribes(&s.tribes(1), seed);
            let t = tribes(&s);
            assert!(t[0].is_some() && t[0] == t[2] && t[1].is_some() && t[1] == t[3], "{t:?}");
            let mut s = setup(2);
            s.draw_tribes(&s.tribes(1), seed);
            assert!(tribes(&s).iter().all(|t| t.is_some() && *t == tribes(&s)[0]));
        }
    }

    #[test]
    fn whoever_changes_the_team_changes_the_tribe() {
        let mut s = setup(1);
        s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(2)) });
        assert!(s.give_guise(2, Some(S4(4)), None));
        assert_eq!(tribes(&s), [Some(2), Some(4), Some(2), Some(4)]);
        s.apply(0, Wish::Team { local: 0, team: 2 });
        assert_eq!(tribes(&s)[0], tribes(&s)[1]);
    }

    /// Eight places in two teams, the first four against the others.
    fn sides() -> Setup {
        let mut s = Setup::new(Map { game: GameId::S4, name: "Test".into(), checksum: 1 }, vec![None; 8], "Host", GameId::ALL.to_vec());
        s.apply(0, Wish::Join { local: 0, name: "A".into(), device: Device::Mouse });
        s.places.iter_mut().enumerate().for_each(|(i, p)| p.team = i as u8 / 4 + 1);
        s.fill(&Computer::new(ai::S4_OWN, 2));
        s.set_options(vec![("same_tribes".into(), EACH)]);
        s
    }

    fn all_there(s: &Setup) -> bool {
        tribes(s).chunks(4).all(|t| [0, 1, 2, 4].iter().all(|n| t.contains(&Some(*n))))
    }

    #[test]
    fn each_team_has_every_tribe() {
        let mut s = sides();
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(0)) }));
        assert!(all_there(&s), "{:?}", tribes(&s));
        let first = tribes(&s);
        assert_eq!(first[..4], first[4..], "mirrored");
        // whoever had it takes the one that is free now, on the other side, too
        for t in [4, 1, 2, 1, 0] {
            let before = tribes(&s);
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(t)) }));
            let now = tribes(&s);
            assert_eq!(now[0], Some(t));
            assert!(all_there(&s) && now[..4] == now[4..], "{now:?}");
            assert_eq!(now[..4].iter().zip(&before[..4]).filter(|(a, b)| a != b).count(), 2, "{before:?} {now:?}");
        }
        // the choice for one computer player counts, and only there
        let before = tribes(&s);
        assert!(s.give_guise(6, before[7].map(S4), None));
        s.share_tribes(Some(6));
        let now = tribes(&s);
        assert!(all_there(&s) && now[..4] == before[..4] && now[5] == before[7] && now[7] == before[5], "{now:?}");
        s.share_tribes(None);
        assert_eq!(tribes(&s), now, "it stays like that");
        // a friend on the other side has a choice of their own
        s.set_computer(5, None);
        s.add_machine(1, "Guest");
        assert!(s.apply(1, Wish::Join { local: 0, name: "B".into(), device: Device::Mouse }));
        assert_eq!(s.person(1, 0).unwrap().place, Some(5));
        assert!(s.apply(1, Wish::Tribe { local: 0, tribe: Some(S4(4)) }) && all_there(&s));
        let theirs = tribes(&s)[4..].to_vec();
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(4)) }) && all_there(&s));
        assert_eq!(tribes(&s)[4..], theirs[..]);
    }

    #[test]
    fn every_tribe_also_by_chance_and_with_other_numbers() {
        let mut own = std::collections::BTreeSet::new();
        for seed in 0..60 {
            let mut s = sides();
            assert_eq!(tribes(&s)[0], None, "nobody has chosen");
            s.draw_tribes(&s.tribes(1), seed);
            let t = tribes(&s);
            assert!(all_there(&s) && t[..4] == t[4..], "{t:?}");
            own.insert(t[0]);
        }
        assert_eq!(own.len(), 4);
        // three have three different ones, six have all four
        for (places, count) in [(6, 3), (12, 4), (4, 2)] {
            let mut s = Setup::new(Map { game: GameId::S4, name: "Test".into(), checksum: 1 }, vec![None; places], "Host", GameId::ALL.to_vec());
            s.places.iter_mut().enumerate().for_each(|(i, p)| p.team = (i * 2 / places) as u8 + 1);
            s.fill(&Computer::new(ai::S4_OWN, 1));
            s.set_options(vec![("same_tribes".into(), EACH)]);
            for team in tribes(&s).chunks(places / 2) {
                let different: std::collections::BTreeSet<_> = team.iter().flatten().collect();
                assert_eq!(different.len(), count, "{team:?}");
            }
        }
        // nobody is in a team: nothing happens
        let mut s = sides();
        s.places.iter_mut().for_each(|p| (p.team, p.tribe) = (0, None));
        s.share_tribes(None);
        assert_eq!(tribes(&s), [None; 8]);
    }

    #[test]
    fn both_sides_are_alike() {
        let mut s = sides();
        s.set_options(vec![("same_tribes".into(), MIRRORED)]);
        s.share_tribes(None);
        assert_eq!(tribes(&s), [None; 8], "nobody has chosen, and what another choice gave is gone");
        let mut all = std::collections::BTreeSet::new();
        for seed in 0..40 {
            let mut s = s.clone();
            s.draw_tribes(&s.tribes(1), seed);
            let t = tribes(&s);
            assert!(t[..4] == t[4..] && all_there(&s), "{t:?}");
            all.insert(t);
        }
        // (there are 24 ways)
        assert!(all.len() > 12, "each place has its own chance: {}", all.len());
        // six in a team: two tribes are there twice, and none is missing; what somebody chose counts, too
        for seed in 0..20 {
            let mut s = Setup::new(Map { game: GameId::S4, name: "Test".into(), checksum: 1 }, vec![None; 12], "Host", GameId::ALL.to_vec());
            s.apply(0, Wish::Join { local: 0, name: "A".into(), device: Device::Mouse });
            s.places.iter_mut().enumerate().for_each(|(i, p)| p.team = i as u8 / 6 + 1);
            s.fill(&Computer::new(ai::S4_OWN, 2));
            s.set_options(vec![("same_tribes".into(), MIRRORED)]);
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(1)) }));
            s.draw_tribes(&s.tribes(1), seed);
            let t = tribes(&s);
            let often = [0, 1, 2, 4].map(|n| t[..6].iter().filter(|t| **t == Some(n)).count());
            assert!(t[..6] == t[6..] && t[0] == Some(1) && often.iter().all(|n| (1..=2).contains(n)), "{t:?}");
        }
        // opposite somebody who has chosen is the same tribe, and all others are left to chance
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(2)) }));
        assert_eq!(tribes(&s), [Some(2), None, None, None, Some(2), None, None, None]);
        // it goes along to another place, and nothing is left of it at the last one
        s.set_computer(3, None);
        assert!(s.apply(0, Wish::Sit { local: 0, place: Some(3) }));
        assert!(s.set_computer(1, Some(Computer::new(ai::S4_OWN, 2))));
        s.share_tribes(None);
        assert_eq!(tribes(&s), [None, None, Some(2), None, None, None, Some(2), None]);
        // somebody who comes over there chooses for themselves
        s.set_computer(7, None);
        s.add_machine(1, "Guest");
        assert!(s.apply(1, Wish::Join { local: 0, name: "B".into(), device: Device::Mouse }));
        assert_eq!(s.person(1, 0).unwrap().place, Some(7));
        assert!(s.apply(1, Wish::Tribe { local: 0, tribe: Some(S4(4)) }) && s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(1)) }));
        assert_eq!(tribes(&s)[2], Some(1));
        assert_eq!(tribes(&s)[6], Some(4));
        // three teams, and one of them is smaller
        s.places.iter_mut().enumerate().for_each(|(i, p)| (p.team, p.tribe) = (i as u8 / 3 + 1, None));
        s.places.iter_mut().for_each(|p| p.given = false);
        assert!(s.give_guise(1, Some(S4(0)), None));
        assert_eq!(tribes(&s), [Some(0), None, None, Some(0), None, None, None, None], "somebody plays at 7 and has not chosen");
        // everybody alone: chance has no other side, but for two it has
        s.places.iter_mut().for_each(|p| (p.team, p.tribe) = (0, None));
        assert!(s.give_guise(1, Some(S4(0)), None));
        assert_eq!(tribes(&s).iter().flatten().count(), 1);
        for n in [2, 4, 5, 6, 7, 8] {
            s.set_closed(n, true);
        }
        s.share_tribes(Some(1));
        assert_eq!((tribes(&s)[0], tribes(&s)[2]), (Some(0), None), "somebody plays at 3");
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S4(4)) }));
        assert_eq!((tribes(&s)[0], tribes(&s)[2]), (Some(4), Some(4)));
    }

    #[test]
    fn settlements_of_a_replay_keep_theirs() {
        let mut s = setup(1);
        for (n, tribe) in [(1, 2), (2, 4), (3, 1), (4, 3)] {
            s.place_mut(n).unwrap().tribe = Some(S4(tribe));
        }
        s.show = Some(Default::default());
        let before = tribes(&s);
        s.share_tribes(None);
        s.draw_tribes(&s.tribes(1), 7);
        s.place_mut(2).unwrap().team = 1;
        s.share_tribes(Some(2));
        assert_eq!(tribes(&s), before);
    }
}
