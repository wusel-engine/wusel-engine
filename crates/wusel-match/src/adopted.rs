//! Tribes of one game as full tribes of another: Vikings of Settlers IV who live on the economy
//! and by the rules of Settlers III, beside its own four. They keep what makes them themselves
//! (their own numbers, drink, special fighter, war machine and spells), which the rules of the
//! *host* game know.
//!
//! Such a tribe is simply a further number of the host game: [`Tribe`] says whose rules a place
//! plays by, as for every other. [`Tribe::home`] says who they are at home: their name, and whose
//! pictures they have. So there are three ways to be a Viking of Settlers IV in a match:
//!
//! | tribe | guise | |
//! |---|---|---|
//! | Settlers IV, 1 | – | plays Settlers IV |
//! | Settlers III, 3 | Settlers IV, 1 | the Amazons of Settlers III with other pictures ([`crate::guise`]) |
//! | Settlers III, 4 | – | the Vikings of Settlers III, a tribe of their own |
//!
//! The option `more_tribes` allows them ([`Setup::offered`]). Campaigns do not have them.

use crate::GameId;
use crate::setup::{DARK_TRIBE, Setup, Tribe};

/// By their number in the host game, with who they are at home. Files and messages have the
/// numbers: never change one. (Settlers IV: 5 to 8 are for the tribes of Settlers III.)
const IN_S3: &[(u8, Tribe)] = &[
    (4, Tribe { game: GameId::S4, number: 1 }),
    (5, Tribe { game: GameId::S4, number: 2 }),
    (6, Tribe { game: GameId::S4, number: 4 }),
    (7, Tribe { game: GameId::S4, number: 0 }),
];
const IN_S4: &[(u8, Tribe)] = &[
    (5, Tribe { game: GameId::S3, number: 1 }),
    (6, Tribe { game: GameId::S3, number: 2 }),
    (7, Tribe { game: GameId::S3, number: 3 }),
    (8, Tribe { game: GameId::S3, number: 0 }),
];

impl GameId {
    /// The tribes of other games that are full tribes of this one: their number here, and who
    /// they are at home.
    pub fn adopted(self) -> &'static [(u8, Tribe)] {
        match self {
            GameId::S3 => IN_S3,
            GameId::S4 => IN_S4,
            _ => &[],
        }
    }

    /// The numbers of all tribes people can choose, those of other games last.
    pub fn all_tribes(self) -> impl Iterator<Item = u8> {
        self.tribes().iter().copied().chain(self.adopted().iter().map(|a| a.0))
    }
}

impl Tribe {
    /// Who they are at home: the tribe itself, unless another game has adopted it.
    pub fn home(self) -> Tribe {
        self.game.adopted().iter().find(|a| a.0 == self.number).map_or(self, |a| a.1)
    }

    /// Belongs to another game than the one whose rules it plays by.
    pub fn is_adopted(self) -> bool {
        self.home() != self
    }

    /// The same people as a full tribe of `game`, if they are one there.
    pub fn in_game(self, game: GameId) -> Option<Tribe> {
        let home = self.home();
        let adopted = || game.adopted().iter().find(|a| a.1 == home).map(|a| Tribe { game, number: a.0 });
        if home.game == game { Some(home) } else { adopted() }
    }
}

impl Setup {
    /// Whether [adopted](crate::adopted) tribes can be chosen.
    pub fn more_tribes(&self) -> bool {
        !self.campaign && wusel_options::value_in(&self.options, "more_tribes") != 0
    }

    /// The tribes to choose from where the map leaves it open, those of its game first. Where the
    /// options allow the Dark Tribe it follows the game's own.
    pub fn offered(&self) -> Vec<Tribe> {
        let mut all = crate::ai::tribes_of(self.playable());
        all.retain(|t| !t.is_adopted() || self.more_tribes());
        if self.map.game == GameId::S4 && !self.campaign && wusel_options::value_in(&self.options, "dark_tribe") != 0 {
            let own = all.iter().filter(|t| t.game == GameId::S4 && !t.is_adopted()).count();
            all.insert(own, DARK_TRIBE);
        }
        all
    }

    /// Host: the options of the match. Whoever has a tribe that they do not offer any more gets
    /// another one ([`Setup::check_tribes`]).
    pub fn set_options(&mut self, options: Vec<(String, i32)>) {
        self.options = options;
        self.fix_options();
        self.check_tribes();
        self.share_tribes(None);
    }

    /// Tribes that cannot be chosen go: one that was adopted keeps its pictures and gets the
    /// economy that usually goes with them, everybody else a tribe by chance.
    pub(crate) fn check_tribes(&mut self) {
        let offered = self.offered();
        for p in self.places.iter_mut().filter(|p| !p.fixed) {
            let Some(tribe) = p.tribe.filter(|t| !offered.contains(t)) else { continue };
            let home = tribe.home();
            let computer = p.computer.as_ref().and_then(crate::ai::find);
            let plays = |t: &Tribe| offered.contains(t) && computer.as_ref().is_none_or(|c| c.about().plays(*t));
            p.tribe = home.usual_variant(tribe.game).filter(|v| home != tribe && plays(v));
            p.guise = p.tribe.map(|_| home);
        }
        self.check_guises();
    }

    /// The tribe of a place on another map: the same people if they can play there, best at home.
    pub(crate) fn moved(&self, tribe: Tribe) -> Option<Tribe> {
        let offered = self.offered();
        let game = self.rules();
        [Some(tribe.home()), Some(tribe), tribe.in_game(game)].into_iter().flatten().find(|t| offered.contains(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{self, About, Ai, Brain, Computer, Seat};
    use crate::setup::{Device, Map, S3_PEOPLES, Wish};
    use crate::{Match, Order};

    const S3: fn(u8) -> Tribe = |number| Tribe { game: GameId::S3, number };
    const S4: fn(u8) -> Tribe = |number| Tribe { game: GameId::S4, number };
    /// Both ways: somebody adopted, who they are at home, and whose economy usually goes with their pictures.
    const BOTH: [(Tribe, Tribe, Tribe); 2] = [
        (Tribe { game: GameId::S3, number: 4 }, Tribe { game: GameId::S4, number: 1 }, Tribe { game: GameId::S3, number: 3 }),
        (Tribe { game: GameId::S4, number: 5 }, Tribe { game: GameId::S3, number: 1 }, Tribe { game: GameId::S4, number: 4 }),
    ];

    /// Plays all tribes of Settlers III, or only its own.
    struct Dummy(About);
    struct Idle;

    impl Ai for Dummy {
        fn about(&self) -> &About {
            &self.0
        }
        fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
            Box::new(Idle)
        }
    }

    impl Brain for Idle {
        fn think(&mut self, _m: &Match) -> Vec<Order> {
            Vec::new()
        }
    }

    fn register(id: &str, tribes: Vec<Tribe>) -> Computer {
        let (id, levels) = (id.to_string(), vec!["normal".to_string()]);
        let about = About { name: id.clone(), author: id.clone(), text: id.clone(), id: id.clone(), tribes, levels, cheats: vec![], choices: vec![], original: false };
        ai::register(Dummy(about));
        Computer::new(&id, 1)
    }

    fn setup(game: GameId, more: bool) -> Setup {
        let map = Map { game, name: "Test".into(), checksum: 1 };
        let mut s = Setup::new(map, vec![None; 3], "Host", GameId::ALL.to_vec());
        s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
        s.set_options(vec![("more_tribes".into(), i32::from(more))]);
        s
    }

    #[test]
    fn numbers_are_for_ever() {
        let home = |t: Tribe| (t.home().game, t.home().number);
        let of_s3: Vec<_> = (0..8).map(|n| home(S3(n))).collect();
        let (own, other) = (GameId::S3, GameId::S4);
        assert_eq!(of_s3, [(own, 0), (own, 1), (own, 2), (own, 3), (other, 1), (other, 2), (other, 4), (other, 0)]);
        let of_s4: Vec<_> = (0..9).map(|n| home(S4(n))).collect();
        assert_eq!(of_s4[..5], [0, 1, 2, 3, 4].map(|n| (other, n)));
        assert_eq!(of_s4[5..], [1, 2, 3, 0].map(|n| (own, n)));
        // (each has its table in the rules)
        assert!(GameId::S4.adopted().iter().map(|a| a.0).eq(wusel_game::folk::all().iter().map(|f| f.tribe)));
        assert_eq!(usize::from(GameId::S3.all_tribes().max().unwrap()) + 1, S3_PEOPLES.len());
        for game in GameId::ALL {
            for &(number, home) in game.adopted() {
                let t = Tribe { game, number };
                assert!(!game.tribes().contains(&number) && t.is_adopted() && !home.is_adopted());
                assert_eq!((home.in_game(game), t.in_game(home.game), t.in_game(game)), (Some(t), Some(home), Some(t)));
                assert!(!t.can_look_like(home) && t.usual_variant(home.game).is_none(), "it has those pictures anyway");
            }
        }
        assert_eq!((S3(1).in_game(GameId::S3), S3(1).in_game(GameId::S2)), (Some(S3(1)), None));
    }

    #[test]
    fn an_option_allows_them() {
        for (adopted, home, usual) in BOTH {
            let wish = |tribe| Wish::Tribe { local: 0, tribe: Some(tribe) };
            let game = adopted.game;
            let numbers = |s: &Setup| s.tribes(1).into_iter().filter(|t| t.game == game).map(|t| t.number).collect::<Vec<_>>();
            let mut s = setup(game, false);
            // (those of the other games can take part as guests, by their own rules)
            assert_eq!(numbers(&s), game.tribes());
            assert!(!s.tribes(1).iter().any(|t| t.is_adopted()));
            assert!(!s.apply(0, wish(adopted)) && !s.apply(0, Wish::Guise { local: 0, tribe: Some(adopted), guise: None }));
            s.set_options(vec![("more_tribes".into(), 1)]);
            assert!(numbers(&s).into_iter().eq(game.all_tribes()));
            assert!(s.apply(0, wish(adopted)));
            let p = s.place(1).unwrap();
            assert_eq!((p.tribe, p.guise, p.looks_like()), (Some(adopted), None, Some(home)));
            assert_eq!(s.games(), [game], "nobody needs the files of the other game");
            assert!(s.guises(1).contains(&(home, usual)), "and the pictures alone can be had as well");
            // chance knows them too
            let all = s.tribes(1);
            let drawn = |seed| {
                let mut s = s.clone();
                s.apply(0, Wish::Tribe { local: 0, tribe: None });
                s.draw_tribes(&all, seed);
                s.place(1).unwrap().tribe.unwrap()
            };
            assert!((0..60).any(|n| drawn(n).is_adopted()) && (0..60).any(|n| !drawn(n).is_adopted()));
            // no longer allowed: the same pictures, with the economy that goes with them
            s.set_options(Vec::new());
            let p = s.place(1).unwrap();
            assert_eq!((p.tribe, p.guise), (Some(usual), Some(home)));
            s.set_options(vec![("more_tribes".into(), 1)]);
            s.campaign = true;
            assert!(!s.offered().contains(&adopted), "not in campaigns");
        }
    }

    #[test]
    fn computers_play_what_they_know() {
        for (adopted, home, usual) in BOTH {
            let game = adopted.game;
            let of = |number| Tribe { game, number };
            let every = register(&format!("adopted-every-{game:?}"), game.all_tribes().map(of).collect());
            let own = register(&format!("adopted-own-{game:?}"), game.tribes().iter().copied().map(of).collect());
            let mut s = setup(game, true);
            assert!(s.set_computer(2, Some(every)) && s.give_tribe(2, Some(adopted)));
            assert!(s.set_computer(3, Some(own)));
            assert!(!s.tribes(3).contains(&adopted) && s.all_tribes(3).contains(&adopted), "somebody else would come");
            s.set_options(Vec::new());
            assert_eq!(s.place(2).unwrap().looks_like(), Some(home));
            assert_eq!(s.place(2).unwrap().tribe, Some(usual));
        }
    }

    #[test]
    fn they_go_with_the_map() {
        for (adopted, home, _) in BOTH {
            let mut s = setup(adopted.game, true);
            assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(adopted) }));
            let to = |s: &mut Setup, game| s.set_map(Map { game, ..s.map.clone() }, vec![None; 3]);
            to(&mut s, adopted.game);
            assert_eq!(s.place(1).unwrap().tribe, Some(adopted), "another map of the same game");
            to(&mut s, home.game);
            assert_eq!(s.place(1).unwrap().tribe, Some(home), "at home");
            to(&mut s, adopted.game);
            assert_eq!(s.place(1).unwrap().tribe, Some(home), "guests keep their rules");
            s.set_options(Vec::new());
            to(&mut s, GameId::S2);
            assert_eq!(s.place(1).unwrap().tribe, None);
        }
    }
}
