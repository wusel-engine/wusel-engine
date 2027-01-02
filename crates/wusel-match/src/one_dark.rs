// SPDX-License-Identifier: GPL-3.0-or-later

//! Each team can have one Dark Tribe, whoever plays it: people or computer players. It is chosen, chance never gives it, and
//! the host has to allow it for the match ([`wusel_options::tribes`]). Whoever is in no team is a team of their own. What a map
//! itself says stays, and so do campaigns and the settlements of a replay.
//!
//! Nobody can choose it where the map has no place for its temple, as far as that is known before; else whoever has it there
//! plays another tribe.

use crate::setup::{DARK_TRIBE, MapData, Setup, Tribe};
use crate::{GameId, Match, Rulebook};

/// On larger land nobody looks before the match whether there is a place for the temple.
const MOST_NODES: u32 = 1024 * 1024;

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

    /// The map has no place for its temple where this player begins. Where people begin elsewhere nobody knows it yet.
    pub fn no_room_for(&self, player: u8, tribe: Tribe) -> bool {
        let of_map = usize::from(player).checked_sub(1).zip(Some(self.repeat.places.len()).filter(|n| *n > 0));
        let none = of_map.is_some_and(|(i, n)| self.repeat.places[i % n].no_temple);
        none && tribe == DARK_TRIBE && self.wants_temples() && !self.campaign && self.show.is_none() && !self.starts_chosen()
    }

    fn wants_temples(&self) -> bool {
        wusel_options::value_in(&self.options, "dark_full") != 0
    }

    /// Whether somebody can have the tribe here, so that the host has to know which places of the map have no room for the
    /// temple ([`Setup::know_temples`]).
    pub fn asks_for_temples(&self) -> bool {
        let (w, h) = self.repeat.size;
        let small = (1..=MOST_NODES).contains(&(u32::from(w) * u32::from(h)));
        small && self.wants_temples() && self.show.is_none() && self.offered().contains(&DARK_TRIBE)
    }

    /// Host: those places of the map, by the numbers of its players ([`Setup::look_for_temples`]).
    pub fn know_temples(&mut self, without: &[u8]) {
        self.repeat.places.iter_mut().zip(1..).for_each(|(p, n)| p.no_temple = without.contains(&n));
        self.one_in_each_team();
    }

    pub fn knows_temples(&self, without: &[u8]) -> bool {
        self.repeat.places.iter().zip(1..).all(|(p, n)| p.no_temple == without.contains(&n))
    }

    /// Which places of the map have no room for the temple. It begins the match once to see it, which takes a moment.
    pub fn look_for_temples(&self, map: &MapData, book: &Rulebook) -> Result<Vec<u8>, String> {
        let MapData::S4(land) = map else { return Ok(Vec::new()) };
        let rules = book.s4_with(self.changes_for(GameId::S4))?;
        wusel_game::dark::full::without_temple(land, &rules).map_err(|e| e.to_string())
    }

    pub(crate) fn may_have(&self, player: u8, tribe: Tribe) -> bool {
        !self.no_room_for(player, tribe) && self.stands_against(player, tribe).is_none()
    }

    /// Somebody who has come to a team that has one already, or to a place where there is no room for it, leaves their tribe to
    /// chance.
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
        others.retain(|t| t.game == DARK_TRIBE.game && *t != DARK_TRIBE && (!t.is_adopted() || self.everybody_has(*t)));
        // (chance gives one of those of Settlers III only where the host has excluded all others)
        if others.iter().any(|t| self.by_chance(*t)) {
            others.retain(|t| self.by_chance(*t));
        }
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
    fn chance_never_gives_it() {
        for (how, seed) in [0, EACH, MIRRORED].into_iter().flat_map(|how| (0..20).map(move |seed| (how, seed))) {
            let mut s = setup(8, how);
            let choices = s.offered();
            assert!(choices.contains(&DARK_TRIBE));
            let mut with = s.clone();
            s.draw_tribes(&choices, seed);
            assert!(dark(&s).is_empty() && s.places.iter().all(|p| p.tribe.is_some()), "{how}: {:?}", dark(&s));
            // somebody has chosen it: nobody gets it beside them but whoever has to be like them on the other side
            assert!(takes(&mut with, 0, DARK_TRIBE));
            with.draw_tribes(&choices, seed);
            let there = dark(&with);
            assert!(there.contains(&1) && there.len() == if how == MIRRORED { 2 } else { 1 }, "{how}: {there:?}");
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
            // (those of Settlers III are allowed, and still nobody gets one by chance)
            s.set_options(vec![("tribes".into(), wusel_options::tribes::ALL)]);
            assert!(takes(&mut s, 0, DARK_TRIBE) && s.give_tribe(4, Some(DARK_TRIBE)));
            let mut there = s.clone();
            for n in [1, 4] {
                assert!(s.gets_another(n, seed) && there.gets_another(n, seed));
                let tribe = s.place(n).unwrap().tribe.unwrap();
                assert!(s.by_chance(tribe) && there.place(n).unwrap().tribe == Some(tribe));
            }
        }
    }

    #[test]
    fn nobody_chooses_it_where_its_temple_has_no_place() {
        let mut s = setup(4, 0);
        s.set_options(vec![("dark_tribe".into(), 1), ("dark_full".into(), 1)]);
        s.know_size((256, 256));
        s.repeat.places[0].no_temple = true;
        assert!(s.no_room_for(1, DARK_TRIBE) && !s.no_room_for(1, S4(2)) && !s.no_room_for(3, DARK_TRIBE) && !s.no_room_for(0, DARK_TRIBE));
        assert!(!takes(&mut s, 0, DARK_TRIBE) && !s.tribes(1).contains(&DARK_TRIBE));
        assert!(takes(&mut s, 1, DARK_TRIBE) && s.give_tribe(3, Some(DARK_TRIBE)));
        for seed in 0..20 {
            let mut s = s.clone();
            assert!(takes(&mut s, 0, S4(1)) && s.give_tribe(3, None) && s.apply(0, Wish::Tribe { local: 0, tribe: None }));
            let choices = s.offered();
            s.draw_tribes(&choices, seed);
            assert!(!dark(&s).contains(&1));
        }
        // the map again beside itself: its places are the same there
        let mut large = s.clone();
        assert!(large.set_repeat(2, 1, false) && large.no_room_for(5, DARK_TRIBE) && !large.no_room_for(6, DARK_TRIBE));
        // the older rules, or people begin elsewhere: then they can
        let mut old = s.clone();
        old.set_options(vec![("dark_tribe".into(), 1), ("dark_full".into(), 0)]);
        assert!(old.give_tribe(3, None) && takes(&mut old, 0, DARK_TRIBE));
        old.set_options(vec![("dark_tribe".into(), 1), ("dark_full".into(), 1)]);
        assert!(!dark(&old).contains(&1), "the rule has come back");
        s.starts.kind = crate::starts::Kind::Free;
        assert!(s.give_tribe(3, None) && takes(&mut s, 0, DARK_TRIBE));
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
