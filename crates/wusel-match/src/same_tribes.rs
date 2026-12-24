// SPDX-License-Identifier: GPL-3.0-or-later

//! The option "Same tribe": the players of a team, or all of them, play the same one. It is the
//! one that somebody of them has chosen last; what nobody has chosen is drawn for all of them.

use std::collections::BTreeMap;

use crate::setup::{Setup, Tribe};

impl Setup {
    /// Those who play the same tribe as each other, by the option; nothing without it.
    fn alike(&self) -> Vec<Vec<u8>> {
        let how = wusel_options::value_in(&self.options, "same_tribes");
        // (the settlements of a replay from which people play on are as they are)
        if how == 0 || self.campaign || self.show.is_some() {
            return Vec::new();
        }
        let teams = self.teams();
        let mut groups: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for n in self.players() {
            groups.entry(if how == 1 { teams[usize::from(n) - 1] } else { 0 }).or_default().push(n);
        }
        groups.into_values().filter(|g| g.len() > 1).collect()
    }

    fn alike_with(&self, player: u8) -> Vec<u8> {
        self.alike().into_iter().find(|g| g.contains(&player)).unwrap_or_default()
    }

    /// `player` plays this now, if a map or a computer player does not stand against it.
    fn takes(&mut self, player: u8, tribe: Option<Tribe>) -> bool {
        let Some(p) = self.place(player).filter(|p| !p.fixed) else { return false };
        if p.computer.is_some() {
            return self.give_tribe(player, tribe);
        }
        if tribe.is_some_and(|t| !self.offered().contains(&t)) {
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
        for group in self.alike() {
            let first = || group.iter().copied().find(|n| self.place(*n).is_some_and(|p| p.tribe.is_some()));
            let Some(from) = chooser.filter(|c| group.contains(c)).or_else(first) else { continue };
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

    /// Before a tribe is drawn for `player`: somebody he has to be like has one already.
    pub(crate) fn takes_from_others(&mut self, player: u8) -> bool {
        let others = self.alike_with(player);
        let theirs = others.iter().find_map(|n| self.place(*n).and_then(|p| p.tribe));
        theirs.is_some() && self.takes(player, theirs)
    }

    /// Of these tribes those that all who will be like `player` can play; all, if there are none.
    pub(crate) fn for_all_alike(&self, player: u8, choices: &mut Vec<Tribe>) {
        let computers = self.alike_with(player).into_iter().filter(|n| self.place(*n).is_some_and(|p| p.computer.is_some()));
        let plays: Vec<Vec<Tribe>> = computers.map(|n| self.tribes(n)).collect();
        let fits = |t: &Tribe| plays.iter().all(|p| p.contains(t));
        if choices.iter().any(fits) {
            choices.retain(fits);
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
