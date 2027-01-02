//! Tribes of one game as full tribes of another: Vikings of Settlers IV who live on the economy
//! and by the rules of Settlers III, beside its own four. They keep what makes them themselves
//! (their own numbers, drink, special fighter, war machine and spells), which the rules of the
//! *host* game know. Both games have to be installed ([`crate::touched`]).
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
//! The option `more_tribes` allows them in Settlers III, the host's choice of tribes each by itself in Settlers IV
//! ([`wusel_options::tribes`], [`Setup::offered`]). Campaigns do not have them.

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
    /// Whether the host chooses each tribe of Settlers IV and III by itself ([`wusel_options::tribes`]).
    pub fn chooses_tribes(&self) -> bool {
        self.rules() == GameId::S4 && !self.campaign && self.show.is_none()
    }

    /// The tribes to choose from where the map leaves it open, those of its game first. Where the
    /// host allows the Dark Tribe it follows the game's own.
    pub fn offered(&self) -> Vec<Tribe> {
        let mut all = crate::ai::tribes_of(self.playable());
        if self.campaign || self.rules() != GameId::S4 {
            let more = !self.campaign && wusel_options::value_in(&self.options, "more_tribes") != 0;
            all.retain(|t| !t.is_adopted() || more);
            return all;
        }
        let own = all.iter().filter(|t| t.game == GameId::S4 && !t.is_adopted()).count();
        all.insert(own, DARK_TRIBE);
        let allowed = wusel_options::tribes::allowed(&self.options);
        // (those of Settlers IV by the rules of Settlers III come with the tribes of that game)
        let three = allowed & wusel_options::tribes::OF_THREE != 0;
        all.retain(|t| if t.game == GameId::S4 { allowed & 1 << t.number != 0 } else { three || !t.is_adopted() });
        all
    }

    /// Whether chance can give this tribe to somebody. In a match of Settlers IV it draws from the game's own four alone:
    /// whoever wants another one chooses it.
    pub fn by_chance(&self, tribe: Tribe) -> bool {
        tribe != DARK_TRIBE && (self.rules() != GameId::S4 || tribe.game == GameId::S4 && !tribe.is_adopted())
    }

    /// The tribe this player had chosen until the host excluded it. They have none now.
    pub fn excluded(&self, player: u8) -> Option<Tribe> {
        self.place(player).filter(|p| p.tribe.is_none()).and_then(|p| p.excluded)
    }

    /// Whether this player has no tribe and chance has none for them, as the host excluded all it could draw.
    pub fn has_to_choose(&self, player: u8) -> bool {
        let Some(p) = self.place(player).filter(|p| p.tribe.is_none() && self.chooses_tribes()) else { return false };
        let has = |all: Vec<Tribe>| all.into_iter().any(|t| self.by_chance(t));
        match p.computer.is_some() {
            true => !self.is_foreign(player) && !has(self.all_tribes(player)),
            false => !has(self.offered()),
        }
    }

    /// Whether the computer player here only plays by the rules of other games: chance gives it a tribe of theirs.
    pub(crate) fn is_foreign(&self, player: u8) -> bool {
        let computer = self.place(player).and_then(|p| p.computer.as_ref()).and_then(crate::ai::find);
        computer.is_some_and(|a| !a.about().tribes.iter().any(|t| t.game == self.rules()))
    }

    /// Host: the options of the match. Whoever has a tribe that they do not offer any more gets
    /// another one ([`Setup::check_tribes`]).
    pub fn set_options(&mut self, options: Vec<(String, i32)>) {
        self.options = options;
        self.fix_options();
        self.check_tribes();
        self.share_tribes(None);
    }

    /// Tribes that cannot be chosen go: in Settlers III one that was adopted keeps its pictures and gets the
    /// economy that usually goes with them, everybody else a tribe by chance. What the host of a match of Settlers IV
    /// has excluded comes back if it is allowed again before somebody has chosen another one.
    pub(crate) fn check_tribes(&mut self) {
        let offered = self.offered();
        let chooses = self.chooses_tribes();
        let mut without = Vec::new();
        for (n, p) in (1..).zip(&mut self.places) {
            if p.fixed || !chooses || p.tribe.is_some() {
                p.excluded = None;
            }
            p.tribe = p.tribe.or_else(|| p.excluded.take_if(|t| offered.contains(t)));
            if p.fixed {
                continue;
            }
            let Some(tribe) = p.tribe.filter(|t| !offered.contains(t)) else { continue };
            if chooses && tribe.game == GameId::S4 {
                (p.tribe, p.guise, p.excluded) = (None, None, Some(tribe).filter(|_| !p.given));
                p.given = false;
                without.push(n);
                continue;
            }
            let home = tribe.home();
            let computer = p.computer.as_ref().and_then(crate::ai::find);
            let plays = |t: &Tribe| offered.contains(t) && computer.as_ref().is_none_or(|c| c.about().plays(*t));
            p.tribe = home.usual_variant(tribe.game).filter(|v| home != tribe && plays(v));
            p.guise = p.tribe.map(|_| home);
        }
        for p in self.people.iter_mut().filter(|p| p.place.is_some_and(|n| without.contains(&n))) {
            p.ready = false;
        }
        self.check_guises();
    }

    /// Host: for the match after this one. It begins with the four tribes of Settlers IV again, whoever had another one
    /// leaves it to chance, and nobody is told about it.
    pub fn tribes_anew(&mut self) {
        if !self.chooses_tribes() {
            return;
        }
        let mut options = std::mem::take(&mut self.options);
        options.retain(|o| o.0 != wusel_options::tribes::KEY);
        options.push((wusel_options::tribes::KEY.into(), wusel_options::tribes::OWN));
        self.set_options(options);
        self.places.iter_mut().for_each(|p| p.excluded = None);
    }

    /// Nobody is told what somebody else had at their place.
    pub(crate) fn forget_excluded(&mut self) {
        for n in 1..=self.places.len() as u8 {
            if !self.taken(n) {
                self.places[usize::from(n) - 1].excluded = None;
            }
        }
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
    use crate::setup::{Device, Map, Problem, S3_PEOPLES, Wish};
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
            assert_eq!((s.games(), s.touched()), (vec![game], vec![GameId::S3, GameId::S4]), "rules of one, files of both");
            assert!(s.guises(1).contains(&(home, usual)), "and the pictures alone can be had as well");
            // in Settlers III chance knows them too, in Settlers IV whoever wants one chooses it
            let by_chance = game == GameId::S3;
            let all = s.tribes(1);
            let drawn = |seed| {
                let mut s = s.clone();
                s.apply(0, Wish::Tribe { local: 0, tribe: None });
                s.draw_tribes(&all, seed);
                s.place(1).unwrap().tribe.unwrap()
            };
            assert!((0..60).any(|n| drawn(n).is_adopted()) == by_chance && (0..60).any(|n| !drawn(n).is_adopted()));
            // no longer allowed: the same pictures, with the economy that goes with them, or chance
            s.set_options(Vec::new());
            let p = s.place(1).unwrap();
            assert_eq!((p.tribe, p.guise), if by_chance { (Some(usual), Some(home)) } else { (None, None) });
            assert_eq!(s.excluded(1), Some(adopted).filter(|_| !by_chance));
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
            let (looks, tribe) = if game == GameId::S3 { (Some(home), Some(usual)) } else { (None, None) };
            assert_eq!(s.place(2).unwrap().looks_like(), looks);
            assert_eq!(s.place(2).unwrap().tribe, tribe);
        }
    }

    /// Up to 0.5.6056 there was a switch for the Dark Tribe and one for those of Settlers III: whoever had chosen one of them
    /// in a match that is kept still has it, and everybody can choose from the same ones.
    #[test]
    fn a_kept_match_of_an_older_release_has_its_tribes() {
        for tribe in [DARK_TRIBE, S4(5), S4(8), S4(2)] {
            let mut s = setup(GameId::S4, false);
            only(&mut s, wusel_options::tribes::ALL);
            assert!(takes(&mut s, Some(tribe)));
            let mut old = serde_json::to_value(&s).unwrap();
            old["options"] = serde_json::json!([["more_tribes", 1], ["dark_tribe", 1]]);
            let mut old: Setup = serde_json::from_value(old).unwrap();
            old.check_tribes();
            old.one_in_each_team();
            assert_eq!((old.place(1).unwrap().tribe, old.offered()), (Some(tribe), s.offered()));
        }
    }

    fn only(s: &mut Setup, tribes: i32) {
        s.set_options(vec![("tribes".into(), tribes)]);
    }

    fn takes(s: &mut Setup, tribe: Option<Tribe>) -> bool {
        s.apply(0, Wish::Tribe { local: 0, tribe })
    }

    #[test]
    fn the_host_allows_each_by_itself() {
        let own = |s: &Setup| s.offered().into_iter().filter(|t| t.game == GameId::S4).map(|t| t.number).collect::<Vec<_>>();
        let mut s = setup(GameId::S4, false);
        s.set_options(Vec::new());
        assert_eq!(own(&s), [0, 1, 2, 4], "every match begins with these");
        assert!(!s.offered().iter().any(|t| t.is_adopted()), "nor those of Settlers IV by the rules of Settlers III");
        only(&mut s, 1 << 1 | 1 << 3 | 1 << 6);
        assert_eq!(own(&s), [1, 3, 6]);
        assert!(!takes(&mut s, Some(S4(0))) && !takes(&mut s, Some(S4(5))) && takes(&mut s, Some(S4(6))));
        // (the Dark Tribe cannot be the only one)
        only(&mut s, 1 << 3);
        assert_eq!(own(&s), [0, 1, 2, 4, 3]);
        s.tribes_anew();
        assert_eq!(own(&s), [0, 1, 2, 4], "another match");
        // campaigns and other games do not know it
        only(&mut s, 1 << 1);
        s.campaign = true;
        assert_eq!(own(&s), [0, 1, 2, 4]);
        let mut three = setup(GameId::S3, false);
        only(&mut three, 1 << 1);
        assert_eq!(own(&three), [0, 1, 2, 4], "guests there");
    }

    #[test]
    fn chance_draws_from_those_of_settlers_four() {
        let all = wusel_options::tribes::ALL;
        for seed in 0..100 {
            for (tribes, drawn) in [(all, vec![0, 1, 2, 4]), (all & !0b101, vec![1, 4]), (1 << 2 | 1 << 3 | 1 << 8, vec![2])] {
                let mut s = setup(GameId::S4, false);
                s.fill(&Computer::new(ai::S4_OWN, 2));
                only(&mut s, tribes);
                let choices = s.offered();
                // (as the host draws them, and as the match itself does for computer players)
                for choices in [choices, Vec::new()] {
                    let mut s = s.clone();
                    s.draw_tribes(&choices, seed);
                    for (n, p) in s.places.iter().enumerate().filter(|(n, _)| *n > 0 || !choices.is_empty()) {
                        assert!(p.tribe.is_some_and(|t| t.game == GameId::S4 && drawn.contains(&t.number)), "{seed}: {n} has {:?} of {tribes:b}", p.tribe);
                    }
                }
            }
        }
    }

    #[test]
    fn an_excluded_tribe_is_left_to_chance() {
        let mut s = setup(GameId::S4, false);
        s.add_machine(1, "Guest");
        s.apply(1, Wish::Join { local: 0, name: "B".into(), device: Device::Mouse });
        let chosen = |s: &mut Setup| {
            only(s, wusel_options::tribes::ALL);
            assert!(s.apply(1, Wish::Tribe { local: 0, tribe: Some(S4(2)) }) && s.apply(1, Wish::Ready { local: 0, on: true }));
        };
        let without = wusel_options::tribes::ALL & !(1 << 2);
        chosen(&mut s);
        only(&mut s, without);
        assert_eq!((s.place(2).unwrap().tribe, s.excluded(2), s.excluded(1)), (None, Some(S4(2)), None));
        assert!(!s.person(1, 0).unwrap().ready, "they may want another one");
        // it comes back, unless something else was chosen
        only(&mut s, wusel_options::tribes::ALL);
        assert_eq!((s.place(2).unwrap().tribe, s.excluded(2)), (Some(S4(2)), None));
        for other in [Some(S4(5)), None] {
            only(&mut s, without);
            s.apply(1, Wish::Tribe { local: 0, tribe: other });
            only(&mut s, wusel_options::tribes::ALL);
            assert_eq!((s.place(2).unwrap().tribe, s.excluded(2)), (other, None));
            chosen(&mut s);
        }
        // whoever comes there later has nothing to do with it
        only(&mut s, without);
        s.apply(1, Wish::Leave { local: 0 });
        s.apply(1, Wish::Join { local: 0, name: "C".into(), device: Device::Mouse });
        only(&mut s, wusel_options::tribes::ALL);
        assert_eq!((s.place(2).unwrap().tribe, s.excluded(2)), (None, None));
        // what the map says stays
        s.set_map(s.map.clone(), vec![None, Some(S4(2)), None]);
        only(&mut s, without);
        assert_eq!((s.place(2).unwrap().tribe, s.excluded(2)), (Some(S4(2)), None));
    }

    /// With none of Settlers IV chance has nothing to give: everybody chooses, and the host does for computer players.
    #[test]
    fn without_chance_everybody_chooses() {
        let mut s = setup(GameId::S4, false);
        assert!(s.set_computer(2, Some(Computer::new(ai::S4_OWN, 2))));
        only(&mut s, 1 << 3 | 1 << 6);
        let waits = |s: &Setup| s.problems().into_iter().filter_map(|p| if let Problem::Tribe { player } = p { Some(player) } else { None }).collect::<Vec<_>>();
        assert_eq!(waits(&s), [1, 2]);
        assert!(takes(&mut s, Some(S4(6))) && s.give_tribe(2, Some(S4(3))));
        assert!(waits(&s).is_empty());
        only(&mut s, 1 << 0 | 1 << 6);
        assert!(s.give_tribe(2, None) && waits(&s).is_empty());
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
