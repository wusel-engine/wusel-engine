// SPDX-License-Identifier: GPL-3.0-or-later

//! Each team can have one Dark Tribe, whoever plays it: people, computer players, and those whom chance gives a tribe.
//! Whoever is in no team is a team of their own. What a map itself says stays, and so do campaigns and the settlements of a
//! replay.
//!
//! Where its temple has no place whoever has it plays another tribe.

use crate::Match;
use crate::setup::{DARK_TRIBE, Setup, Tribe};

impl Setup {
    /// Who of `player`'s team stands against their having this tribe: somebody has it already, or would have to have it, too
    /// (the option "Choice of tribes").
    pub fn stands_against(&self, player: u8, tribe: Tribe) -> Option<u8> {
        if tribe != DARK_TRIBE || self.campaign || self.show.is_some() {
            return None;
        }
        let teams = self.teams();
        let of = |n: u8| teams.get(usize::from(n).wrapping_sub(1)).copied();
        let like = self.alike_with(player);
        let team = of(player)?;
        self.players().into_iter().find(|&n| n != player && of(n) == Some(team) && (like.contains(&n) || self.tribe_of(n) == Some(tribe)))
    }

    pub(crate) fn may_have(&self, player: u8, tribe: Tribe) -> bool {
        self.stands_against(player, tribe).is_none()
    }

    /// Somebody who has come to a team that has one already leaves their tribe to chance.
    pub(crate) fn gives_way(&mut self, player: u8) {
        if self.tribe_of(player).is_none_or(|t| self.may_have(player, t)) {
            return;
        }
        if let Some(p) = self.place_mut(player).filter(|p| !p.fixed) {
            (p.tribe, p.guise, p.given) = (None, None, false);
        }
    }

    /// The teams are others now: those of the map keep theirs first, then people, then the first computer player.
    pub(crate) fn one_in_each_team(&mut self) {
        let mut order = self.players();
        order.sort_by_key(|&n| (!self.place(n).is_some_and(|p| p.fixed), !self.has_people(n)));
        // (the last ones go first, until one is left)
        for n in order.into_iter().rev() {
            self.gives_way(n);
        }
    }

    /// In the match that has been begun somebody has the Dark Tribe where its temple has no place, however far one looks: they
    /// would have lost in the first moment. They get another tribe, the same one on every machine, and the match has to be begun
    /// again.
    pub(crate) fn without_temple(&mut self, begun: &Match, seed: u64) -> bool {
        let Some(g) = begun.s4().filter(|_| !self.campaign) else { return false };
        let none = |n: &u8| self.tribe_of(*n) == Some(DARK_TRIBE) && g.dark_full(*n) && g.dark_seats(*n).is_empty();
        let without: Vec<u8> = self.players().into_iter().filter(none).collect();
        without.into_iter().fold(false, |changed, n| self.gets_another(n, seed) || changed)
    }

    fn gets_another(&mut self, player: u8, seed: u64) -> bool {
        let mut others = self.tribes(player);
        others.retain(|t| t.game == DARK_TRIBE.game && *t != DARK_TRIBE);
        let at = seed.wrapping_add(player.into()) % others.len().max(1) as u64;
        let other = others.get(at as usize).copied();
        let Some(p) = self.place_mut(player).filter(|p| !p.fixed && other.is_some()) else { return false };
        (p.tribe, p.guise) = (other, None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameId;
    use crate::ai::{self, Computer};
    use crate::same_tribes::{EACH, MIRRORED};
    use crate::setup::{Device, Map, Wish};

    const S4: fn(u8) -> Tribe = |number| Tribe { game: GameId::S4, number };

    /// Two people and as many computer players as there is room for, in two teams that take turns.
    fn setup(places: usize, how: i32) -> Setup {
        let mut s = Setup::new(Map { game: GameId::S4, name: "Test".into(), checksum: 1 }, vec![None; places], "Host", GameId::ALL.to_vec());
        s.add_machine(1, "Guest");
        for machine in 0..2 {
            assert!(s.apply(machine, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse }));
        }
        s.fill(&Computer::new(ai::S4_OWN, 2));
        s.share_teams(2);
        s.set_options(vec![("dark_tribe".into(), 1), ("same_tribes".into(), how)]);
        s
    }

    fn dark(s: &Setup) -> Vec<u8> {
        (1..=s.places.len() as u8).filter(|n| s.place(*n).unwrap().tribe == Some(DARK_TRIBE)).collect()
    }

    fn takes(s: &mut Setup, machine: u32, tribe: Tribe) -> bool {
        s.apply(machine, Wish::Tribe { local: 0, tribe: Some(tribe) })
    }

    #[test]
    fn one_in_each_team() {
        let mut s = setup(6, 0);
        assert!(takes(&mut s, 0, DARK_TRIBE));
        // (3 and 5 are of the same team, and who is there already can be named)
        assert_eq!([2, 3, 4, 5].map(|n| s.stands_against(n, DARK_TRIBE)), [None, Some(1), None, Some(1)]);
        assert!(!s.all_tribes(3).contains(&DARK_TRIBE) && !s.give_tribe(3, Some(DARK_TRIBE)));
        assert!(s.give_tribe(4, Some(DARK_TRIBE)) && !takes(&mut s, 1, DARK_TRIBE));
        assert!(!s.apply(1, Wish::Guise { local: 0, tribe: Some(DARK_TRIBE), guise: None }));
        assert_eq!(dark(&s), [1, 4]);
        // all others can be there as often as people like
        assert!(takes(&mut s, 1, S4(2)) && s.give_tribe(6, Some(S4(2))));
        // whoever comes to a team that has one leaves it to chance, also if it is a person and a computer player has it
        assert!(s.apply(0, Wish::Team { local: 0, team: 2 }));
        assert_eq!(dark(&s), [4]);
        assert!(s.apply(0, Wish::Team { local: 0, team: 1 }) && takes(&mut s, 0, DARK_TRIBE));
        // the host makes other teams: people keep it before computer players
        s.share_teams(1);
        s.share_tribes(None);
        assert_eq!(dark(&s), [1]);
        // nobody is in a team: everybody can have it
        s.share_teams(0);
        assert!(takes(&mut s, 1, DARK_TRIBE) && (3..=6).all(|n| s.give_tribe(n, Some(DARK_TRIBE))));
        s.share_tribes(None);
        assert_eq!(dark(&s), [1, 2, 3, 4, 5, 6]);
        // and where a map has one of its own, this one stays
        s.share_teams(3);
        s.places[3].fixed = true;
        s.share_tribes(None);
        assert_eq!(dark(&s), [2, 3, 4], "the teams are 1 and 4, 2 and 5, 3 and 6");
    }

    #[test]
    fn chance_gives_it_once_to_a_team() {
        for how in [0, EACH, MIRRORED] {
            let mut teams = [0; 3];
            for seed in 0..60 {
                let mut s = setup(8, how);
                let choices = s.offered();
                s.draw_tribes(&choices, seed);
                let there = dark(&s);
                assert!((1..=2).all(|team| there.iter().filter(|n| s.place(**n).unwrap().team == team).count() <= 1), "{how}: {there:?}");
                assert!(s.places.iter().all(|p| p.tribe.is_some()));
                if how == MIRRORED {
                    assert!(there.is_empty() || there.len() == 2, "{there:?}");
                }
                teams[there.len()] += 1;
            }
            // (where each team has every tribe of the map these are the other four)
            assert_eq!(teams[0] == 60, how == EACH, "{how}: {teams:?}");
        }
        // somebody has chosen it: nobody of their team gets it by chance
        for seed in 0..20 {
            let mut s = setup(8, 0);
            assert!(takes(&mut s, 0, DARK_TRIBE));
            let choices = s.offered();
            s.draw_tribes(&choices, seed);
            assert_eq!(dark(&s).iter().filter(|n| **n % 2 == 1).count(), 1);
        }
    }

    #[test]
    fn where_all_of_a_team_are_alike_nobody_has_it() {
        for how in [1, 2] {
            let mut s = setup(4, how);
            assert!(!takes(&mut s, 0, DARK_TRIBE), "{how}");
            for seed in 0..20 {
                let mut s = s.clone();
                let choices = s.offered();
                s.draw_tribes(&choices, seed);
                assert!(dark(&s).is_empty() && s.places.iter().all(|p| p.tribe.is_some()));
            }
            // it was chosen before
            let mut s = setup(4, 0);
            assert!(takes(&mut s, 0, DARK_TRIBE));
            s.set_options(vec![("dark_tribe".into(), 1), ("same_tribes".into(), how)]);
            assert!(dark(&s).is_empty());
        }
        // all alike, and nobody has an ally: then all have it
        let mut s = setup(4, 2);
        s.share_teams(0);
        assert!(takes(&mut s, 0, DARK_TRIBE));
        assert_eq!(dark(&s), [1, 2, 3, 4]);
    }

    /// Nobody draws it again there, and every machine has the same result.
    #[test]
    fn without_a_place_it_is_another_tribe() {
        for seed in 0..20 {
            let mut s = setup(4, 0);
            assert!(takes(&mut s, 0, DARK_TRIBE) && s.give_tribe(4, Some(DARK_TRIBE)));
            let mut there = s.clone();
            for n in [1, 4] {
                assert!(s.gets_another(n, seed) && there.gets_another(n, seed));
                let tribe = s.place(n).unwrap().tribe.unwrap();
                assert!(tribe.game == GameId::S4 && tribe != DARK_TRIBE && there.place(n).unwrap().tribe == Some(tribe));
            }
        }
    }

    #[test]
    fn the_host_can_leave_it_out() {
        let mut s = setup(4, 0);
        assert!(takes(&mut s, 0, DARK_TRIBE) && s.give_tribe(4, Some(DARK_TRIBE)));
        s.set_options(vec![("dark_tribe".into(), 0)]);
        assert!(dark(&s).is_empty() && !s.offered().contains(&DARK_TRIBE) && !takes(&mut s, 0, DARK_TRIBE));
        for seed in 0..20 {
            let mut s = s.clone();
            let choices = s.offered();
            s.draw_tribes(&choices, seed);
            assert!(dark(&s).is_empty());
        }
    }
}
