//! Whose pictures a player has: a tribe of one game plays by the economy and the rules of another
//! one's. Egyptians of Settlers III on the economy of Settlers IV are a place whose tribe is one of
//! Settlers IV (the *variant*: its drink, special fighters and spells) and whose guise is the
//! Egyptians.
//!
//! No rule asks for a guise, but every machine needs the files of its game ([`crate::touched`]).

use crate::GameId;
use crate::setup::{Place, Setup, Tribe};

const S3: fn(u8) -> Tribe = |number| Tribe { game: GameId::S3, number };
const S4: fn(u8) -> Tribe = |number| Tribe { game: GameId::S4, number };

/// Which tribe of the other game goes best with which, both ways: the same people, or the same
/// kind of drink. Romans and Romans, Amazons and Vikings (mead), Asians and Mayans, Egyptians and
/// Trojans, by their numbers in Settlers III and IV.
const PAIRS: [(u8, u8); 4] = [(0, 0), (3, 1), (2, 2), (1, 4)];

impl Tribe {
    /// The tribe of `game` whose economy this one usually has there.
    pub fn usual_variant(self, game: GameId) -> Option<Tribe> {
        match (self.game, game) {
            (GameId::S3, GameId::S4) => PAIRS.iter().find(|p| p.0 == self.number).map(|p| S4(p.1)),
            (GameId::S4, GameId::S3) => PAIRS.iter().find(|p| p.1 == self.number).map(|p| S3(p.0)),
            _ => None,
        }
    }

    /// Whether this tribe can have the pictures of that one.
    pub fn can_look_like(self, other: Tribe) -> bool {
        // (the Dark Tribe of Settlers IV has no counterpart)
        self.usual_variant(other.game).is_some() && other.usual_variant(self.game).is_some()
    }
}

/// The tribes whose pictures those of `game` can have.
pub fn guises(game: GameId) -> Vec<Tribe> {
    let of = |g: GameId| g.tribes().iter().map(move |&number| Tribe { game: g, number });
    GameId::ALL.into_iter().flat_map(of).filter(|t| t.usual_variant(game).is_some()).collect()
}

impl Place {
    /// Whose pictures it has: its own tribe's if nothing else is chosen.
    pub fn looks_like(&self) -> Option<Tribe> {
        self.guise.or(self.tribe.map(Tribe::home))
    }

    /// `tribe` can have this guise; without one (chance decides) some tribe of these games can.
    fn can_have(&self, guise: Tribe, playable: &[GameId]) -> bool {
        match self.tribe {
            Some(t) => t.can_look_like(guise),
            None => playable.iter().any(|&g| guise.usual_variant(g).is_some()),
        }
    }
}

impl Setup {
    /// The guises to choose for a place, each with its usual variant there.
    pub fn guises(&self, player: u8) -> Vec<(Tribe, Tribe)> {
        if self.campaign {
            return Vec::new();
        }
        let tribes = self.all_tribes(player);
        let mut found: Vec<(Tribe, Tribe)> = Vec::new();
        for &game in self.playable() {
            for guise in guises(game) {
                let usual = guise.usual_variant(game).filter(|v| tribes.contains(v));
                let variant = usual.or_else(|| tribes.iter().copied().find(|t| t.game == game && t.can_look_like(guise)));
                found.extend(variant.map(|v| (guise, v)));
            }
        }
        found
    }

    /// The variants a place can have with a guise: the tribes whose economy and rules it can play by.
    pub fn variants(&self, player: u8, guise: Tribe) -> Vec<Tribe> {
        self.all_tribes(player).into_iter().filter(|t| t.can_look_like(guise)).collect()
    }

    /// Host: the tribe of a computer player and whose pictures it has.
    pub fn give_guise(&mut self, player: u8, tribe: Option<Tribe>, guise: Option<Tribe>) -> bool {
        let same = self.place(player).is_some_and(|p| p.tribe == tribe);
        if !(same || self.give_tribe(player, tribe)) {
            return false;
        }
        if let Some(p) = self.place_mut(player) {
            (p.guise, p.given) = (guise, false);
        }
        self.check_guises();
        self.share_tribes(Some(player));
        self.place(player).is_some_and(|p| p.guise == guise)
    }

    /// Guises that do not go with their tribe go. A tribe that only had its pictures from a game
    /// it can play itself now is that tribe.
    pub(crate) fn check_guises(&mut self) {
        let (playable, campaign) = (self.playable(), self.campaign);
        for p in &mut self.places {
            let can = |g: &Tribe| !campaign && p.can_have(*g, playable);
            p.guise = p.guise.filter(can);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{self, Computer};
    use crate::setup::{Device, Map, Wish};

    fn setup(game: GameId, places: usize) -> Setup {
        let mut s = Setup::new(Map { game, name: "Test".into(), checksum: 1 }, vec![None; places], "Host", GameId::ALL.to_vec());
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        s
    }

    #[test]
    fn usual_variants_go_both_ways() {
        for game in [GameId::S3, GameId::S4] {
            let all = guises(game);
            assert_eq!(all.len(), 4);
            for g in all {
                let variant = g.usual_variant(game).unwrap();
                assert_eq!(variant.usual_variant(g.game), Some(g));
                assert!(variant.can_look_like(g) && !g.can_look_like(g));
            }
        }
        assert!(!S4(3).can_look_like(S3(0)), "the Dark Tribe looks like itself");
        assert!(guises(GameId::Wl).is_empty());
    }

    #[test]
    fn people_choose_tribe_and_guise() {
        let mut s = setup(GameId::S4, 2);
        let (egyptians, trojans, romans) = (S3(1), S4(4), S4(0));
        assert!(s.guises(1).contains(&(egyptians, trojans)));
        let wish = |tribe, guise| Wish::Guise { local: 0, tribe, guise };
        assert!(s.apply(0, wish(Some(trojans), Some(egyptians))));
        assert_eq!(s.place(1).unwrap().looks_like(), Some(egyptians));
        assert_eq!((s.games(), s.touched()), (vec![GameId::S4], vec![GameId::S3, GameId::S4]), "rules of one, files of both");
        // another variant keeps the pictures, a tribe chosen as itself does not
        assert!(s.apply(0, wish(Some(romans), Some(egyptians))));
        assert_eq!(s.variants(1, egyptians).len(), 4);
        assert!(!s.apply(0, wish(Some(romans), Some(S4(1)))), "the same game");
        let of_widelands = Tribe { game: GameId::Wl, number: 0 };
        assert!(!s.apply(0, wish(Some(of_widelands), None)), "no tribe to play on this map");
        // tribes of Settlers III play here by their own rules, with either game's pictures
        assert!(s.guises(1).contains(&(trojans, egyptians)));
        assert!(s.apply(0, wish(Some(egyptians), Some(trojans))));
        assert_eq!((s.place(1).unwrap().looks_like(), s.games().contains(&GameId::S3)), (Some(trojans), true));
        assert!(s.apply(0, wish(Some(egyptians), None)));
        // by chance: one of the map's game that can look like that. Trojans' pictures only go with a tribe of Settlers III, which
        // chance never gives: they go
        for (guise, kept) in [(egyptians, Some(egyptians)), (trojans, None)] {
            assert!(s.apply(0, wish(None, Some(guise))));
            let choices = s.tribes(1);
            for seed in 0..20 {
                let mut drawn = s.clone();
                drawn.draw_tribes(&choices, seed);
                let p = drawn.place(1).unwrap();
                let tribe = p.tribe.unwrap();
                assert!(drawn.by_chance(tribe) && tribe.game == GameId::S4 && p.guise == kept, "{tribe:?} {:?}", p.guise);
            }
        }
        assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(romans) }));
        assert_eq!(s.place(1).unwrap().guise, None);
        // where the map decides about the tribe, its pictures can still be others
        s.set_map(s.map.clone(), vec![Some(romans)]);
        assert!(!s.apply(0, wish(Some(trojans), Some(egyptians))));
        assert!(s.apply(0, wish(Some(romans), Some(egyptians))));
    }

    #[test]
    fn computers_have_guises_too() {
        let mut s = setup(GameId::S4, 2);
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2))));
        assert!(s.give_guise(2, Some(S4(2)), Some(S3(2))));
        assert!(!s.give_guise(2, Some(S4(2)), Some(Tribe { game: GameId::S2, number: 0 })));
        assert!(s.give_guise(2, None, Some(S3(3))));
        assert!(s.give_tribe(2, Some(S4(1))) && s.place(2).unwrap().guise.is_none());
    }

    #[test]
    fn a_map_of_the_other_game() {
        let mut s = setup(GameId::S4, 2);
        s.apply(0, Wish::Guise { local: 0, tribe: Some(S4(4)), guise: Some(S3(1)) });
        s.set_map(Map { game: GameId::S3, ..s.map.clone() }, vec![None; 2]);
        let p = s.place(1).unwrap();
        assert_eq!((p.tribe, p.guise), (Some(S4(4)), Some(S3(1))), "Trojans play there as well");
        s.set_map(Map { game: GameId::S2, ..s.map.clone() }, vec![None; 2]);
        let p = s.place(1).unwrap();
        assert_eq!((p.tribe, p.guise), (None, None));
    }
}
