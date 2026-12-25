// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players from outside the rules: the choice, the running, the
//! savegame. No game files needed.

use std::sync::Once;
use std::sync::Arc;
use wusel_match::ai::{self, About, Ai, Brain, Cheat, Computer, Crew, Seat, Temper};
use wusel_match::setup::{Device, Map, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Order, Rulebook};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Nation};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::notes::Note;
use wusel_s2::settings::{PlayerSetup, Settings};

const HQS: [Pt; 2] = [Pt { x: 16, y: 16 }, Pt { x: 48, y: 16 }];

fn tribe(number: u8) -> Tribe {
    Tribe { game: GameId::S2, number }
}

/// Builds a row of woodcutters, one a second, and counts them. Plays Romans and Vikings.
struct Woodman(About);
struct WoodmanBrain {
    seat: Seat,
    built: u8,
}

impl Ai for Woodman {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, seat: Seat, _m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(WoodmanBrain { seat, built: memory.and_then(|m| m.first().copied()).unwrap_or(0) })
    }
}

impl Brain for WoodmanBrain {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let state = m.s2().unwrap();
        if m.tick() % 20 != 0 || self.built >= self.seat.level {
            return Vec::new();
        }
        let hq = HQS[usize::from(self.seat.player) - 1];
        let from = (0..2 * self.built).fold(state.world.next(hq, Dir::SE), |p, _| state.world.next(p, Dir::E));
        let route = vec![Dir::E; 2];
        let flag = route.iter().fold(from, |p, &d| state.world.next(p, d));
        self.built += 1;
        let at = state.world.next(flag, Dir::NW);
        vec![Command::Build { building: BuildingType::Woodcutter, at }.into(), Command::BuildRoad { from, route, boats: false }.into()]
    }
    fn memory(&self) -> Vec<u8> {
        vec![self.built]
    }
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        ai::register(Woodman(About {
            id: "woodman".into(),
            name: "Woodman".into(),
            author: "Test".into(),
            text: String::new(),
            tribes: vec![tribe(0), tribe(1)],
            levels: ["one", "two", "three"].map(String::from).to_vec(),
            cheats: vec![(3, Cheat::Sight)],
            choices: vec![Cheat::Sight, Cheat::Goods],
            original: false,
        }))
    });
}

fn woodman(level: u8) -> Computer {
    Computer::new("woodman", level)
}

fn a_match(second: Nation) -> Match {
    let ground = S2Ground::flat(Size::new(64, 32), Surface::MEADOW);
    let mut state = State::new(Land::S2(ground), &[PlayerSetup::human(Nation::Romans), PlayerSetup::human(second)], Settings::default()).unwrap();
    state.start(&HQS.map(Some)).unwrap();
    state.into()
}

fn sites(m: &Match, player: u8) -> usize {
    let s = m.s2().unwrap();
    s.world.size().points().filter(|&p| s.site_at(p).is_some_and(|b| s.site(b).typ == BuildingType::Woodcutter && s.site(b).node.player == player - 1)).count()
}

/// What a host does. The last orders are left waiting.
fn run(m: &mut Match, crew: &mut Crew, orders: &mut Vec<(u8, Order)>, ticks: u32) {
    for _ in 0..ticks {
        m.step(orders);
        *orders = crew.think(m);
    }
}

#[test]
fn it_plays_with_orders_like_people() {
    register();
    let mut m = a_match(Nation::Vikings);
    m.set_computer(2, Some(woodman(3)));
    assert_eq!((m.computer(1), m.computer(2), m.ai_level(2)), (None, Some(woodman(3)), 3));
    m.set_tempers(vec![Temper::Usual, Temper::Peaceful]);
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    run(&mut m, &mut crew, &mut orders, 40);
    assert_eq!((sites(&m, 1), sites(&m, 2)), (0, 1), "the second one is ordered, but not there yet");
    let roads = |m: &Match, after| m.s2_news(after).filter(|n| matches!(n, Note::RoadBuilt { player: 1, .. })).count();
    assert_eq!((roads(&m, 0), roads(&m, 21), roads(&m, 40)), (1, 0, 0), "whoever asks learns what has happened since");

    // a savegame: the choice is in the match, the memory beside it
    let (state, memory) = (m.to_bytes(), crew.to_bytes());
    let mut again = Match::from_bytes(&state, &Rulebook::default()).unwrap();
    assert_eq!(again.computer(2), Some(woodman(3)));
    assert_eq!([1, 2, 3].map(|n| again.temper(n)), [Temper::Usual, Temper::Peaceful, Temper::Usual]);
    let mut its_crew = Crew::from_bytes(&memory);
    // saving at once, before anybody has thought, loses nothing
    assert_eq!(its_crew.to_bytes(), memory);
    run(&mut again, &mut its_crew, &mut Vec::new(), 100);
    run(&mut m, &mut crew, &mut orders, 100);
    assert_eq!((sites(&m, 2), sites(&again, 2)), (3, 3), "the order that waited is not lost");
    run(&mut m, &mut crew, &mut orders, wusel_match::NEWS_TICKS);
    assert_eq!(roads(&m, 0), 0, "and forgets it again");
}

#[test]
fn seats_change_hands_while_it_runs() {
    register();
    let mut m = a_match(Nation::Japanese);
    let (mut crew, mut orders) = (Crew::default(), Vec::new());
    let takes = |player, computer| [(0, Order::Computer { player, computer })];
    // only the game itself may do it
    m.step(&[(1, Order::Computer { player: 1, computer: Some(woodman(1)) })]);
    assert_eq!(m.computer(1), None);
    m.step(&[(0, m.computer_takes(1))]);
    assert_eq!(m.computer(1), Some(woodman(2)), "the usual one at its middle level");
    run(&mut m, &mut crew, &mut orders, 60);
    assert_eq!(sites(&m, 1), 2);
    m.step(&[(0, Match::people_take(1))]);
    assert_eq!(m.computer(1), None);
    // nobody here plays Japanese: the seat stays empty, nothing breaks
    m.step(&[(0, m.computer_takes(2))]);
    assert_eq!(m.computer(2), None);
    // a computer player that this machine does not have
    m.step(&takes(1, Some(Computer::new("elsewhere", 9))));
    m.step(&takes(2, Some(Computer::new("elsewhere", 9))));
    m.step(&takes(99, Some(woodman(1))));
    run(&mut m, &mut crew, &mut orders, 60);
    assert_eq!(sites(&m, 2), 0);
}

#[test]
fn the_lobby_offers_what_fits() {
    register();
    let map = Map { game: GameId::S2, name: "Test".into(), checksum: 0 };
    let mut s = Setup::new(map, vec![None, Some(tribe(3)), Some(tribe(1)), None], "Host", vec![GameId::S2]);
    let woodmen: Vec<Computer> = (1..=3).map(woodman).collect();
    let of = |s: &Setup, place| s.computers(place).into_iter().filter(|c| c.ai == "woodman").collect::<Vec<_>>();
    assert_eq!((of(&s, 1), of(&s, 2), of(&s, 3)), (woodmen.clone(), vec![], woodmen), "the map decides about places 2 and 3");
    assert!(s.computers(1).iter().all(|c| c.ai != ai::S4_OWN), "another game's");

    assert!(!s.set_computer(2, Some(woodman(1))), "it cannot play that tribe");
    assert!(!s.set_computer(1, Some(woodman(4))) && !s.set_computer(1, Some(woodman(0))) && !s.set_computer(9, Some(woodman(1))));
    assert!(!s.set_computer(1, Some(Computer::new("nobody", 1))));
    assert!(s.set_computer(3, Some(woodman(1))) && s.set_computer(4, Some(woodman(1))));
    assert_eq!((s.tribes(1).len(), s.tribes(2), s.tribes(4)), (4, vec![tribe(3)], vec![tribe(0), tribe(1)]));
    assert!(s.set_tribe(4, Some(tribe(1))) && !s.set_tribe(4, Some(tribe(2))) && !s.set_tribe(3, None) && !s.set_tribe(1, None));

    // somebody chose a tribe and left; the computer player gets one it knows
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    s.apply(0, Wish::Tribe { local: 0, tribe: Some(tribe(2)) });
    assert!(s.set_computer(1, Some(woodman(2))));
    assert_eq!(s.places[0].tribe, None);
    for seed in 0..20 {
        let mut drawn = s.clone();
        drawn.draw_tribes(&[tribe(2), tribe(3)], seed);
        assert!(drawn.places[0].tribe.is_some_and(|t| t.number < 2));
    }
    // another map gives place 1 to a tribe nobody plays, place 3 to anybody
    s.set_map(s.map.clone(), vec![Some(tribe(2)), None, None]);
    assert_eq!((s.places[0].computer.clone(), s.places[2].computer.clone()), (None, Some(woodman(1))));
}

/// Nobody sits there who cannot play: a computer player follows the map into
/// another game.
#[test]
fn a_map_of_another_game() {
    register();
    let map = |game| Map { game, name: "Test".into(), checksum: 0 };
    let mut s = Setup::new(map(GameId::S4), vec![None; 3], "Host", vec![GameId::S4, GameId::S2]);
    let own = |level| Some(Computer::new(ai::S4_OWN, level));
    assert!(s.set_computer(2, own(1)) && s.set_computer(3, own(3)));
    s.set_map(map(GameId::S2), vec![None; 3]);
    let levels = |s: &Setup| s.places.iter().map(|p| p.computer.as_ref().map(|c| (c.ai.clone(), c.level))).collect::<Vec<_>>();
    let seat = |ai: &str, level| Some((ai.to_string(), level));
    assert_eq!(levels(&s), [None, seat("woodman", 1), seat("woodman", 3)], "about as strong");
    // both could play on this map, but nobody asked for a mixed match ...
    assert!(s.set_tribe(3, Some(tribe(1))));
    s.set_map(map(GameId::S4), vec![None; 3]);
    // ... except on the last place
    assert_eq!(levels(&s), [None, seat(ai::S4_OWN, 1), seat("woodman", 3)]);
    // the tribes of the others can play on maps of Settlers III
    s.set_map(map(GameId::S3), vec![None; 3]);
    assert_eq!((levels(&s), s.places[2].tribe), (vec![None, None, seat("woodman", 3)], Some(tribe(1))));
    s.set_map(map(GameId::Wl), vec![None; 3]);
    assert_eq!((levels(&s), s.places[2].tribe), (vec![None; 3], None), "nobody here plays that game");
}

#[test]
fn seats_as_text() {
    register();
    let m = a_match(Nation::Japanese);
    assert_eq!(ai::seats_from_text("1:3, 2:1,x,1:woodman:1,1:woodman:7,2:woodman:1,3:1,", &m), [(1, woodman(3)), (1, woodman(1))]);
}

#[test]
fn cheats_are_never_hidden() {
    register();
    let map = Map { game: GameId::S2, name: "Test".into(), checksum: 0 };
    let mut s = Setup::new(map, vec![None], "Host", vec![GameId::S2]);
    let mut c = woodman(1);
    assert_eq!(c.cheats, []);
    assert!(c.set_cheat(Cheat::Goods, true) && c.set_cheat(Cheat::Sight, true) && !c.set_cheat(Cheat::Mines, true));
    assert_eq!(c.cheats, [Cheat::Sight, Cheat::Goods]);
    assert!(s.set_computer(1, Some(c.clone())));
    assert!(c.set_cheat(Cheat::Sight, false) && c.cheats == [Cheat::Goods]);
    // at its best level it always does, and says so
    let mut best = woodman(3);
    assert_eq!(best.cheats, [Cheat::Sight]);
    assert!(!best.set_cheat(Cheat::Sight, false));
    best.cheats.clear();
    assert!(!s.set_computer(1, Some(best)), "it hides one");
    assert_eq!(Computer::new(ai::S4_OWN, 1).cheats, [Cheat::Sight, Cheat::Mines], "the one of the original game");
    assert!(Cheat::ALL.into_iter().all(|c| Cheat::from_name(c.name()) == Some(c)));
}

/// Made by somebody in the game; the text is its name and how many it builds.
struct Made(About, String);

impl Ai for Made {
    fn about(&self) -> &About {
        &self.0
    }
    fn recipe(&self) -> String {
        self.1.clone()
    }
    fn begin(&self, seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        let level = self.1.split(':').nth(1).unwrap().parse().unwrap();
        Box::new(WoodmanBrain { seat: Seat { level, ..seat }, built: 0 })
    }
}

fn make(recipe: &str) -> Option<Arc<dyn Ai>> {
    let (name, count) = recipe.split_once(':')?;
    count.parse::<u8>().ok()?;
    Some(Arc::new(Made(
        About {
            id: format!("made-{name}"),
            name: name.into(),
            author: "A player".into(),
            text: String::new(),
            tribes: vec![tribe(0)],
            levels: vec!["normal".into()],
            cheats: vec![],
            choices: vec![],
            original: false,
        },
        recipe.into(),
    )))
}

#[test]
fn a_recipe_travels_with_the_seat() {
    ai::set_maker(make);
    let ai = make("Anna:2").unwrap();
    let anna = Computer::of(&*ai, 1);
    assert_eq!((anna.ai.as_str(), anna.name.as_str(), anna.level, anna.recipe.as_str()), ("made-Anna", "Anna", 1, "Anna:2"));
    assert!(anna.is_possible());
    for bad in ["Anna", "Anna:x", "Berta:2"] {
        assert!(!Computer { recipe: bad.into(), ..anna.clone() }.is_possible(), "{bad}");
    }
    assert!(!Computer { recipe: format!("Anna:2{}", " ".repeat(ai::MOST_RECIPE)), ..anna.clone() }.is_possible());
    let mut m = a_match(Nation::Vikings);
    m.set_computer(1, Some(anna.clone()));
    // on a machine that got no more than the match
    let mut there = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
    assert_eq!(there.computer(1), Some(anna));
    run(&mut there, &mut Crew::default(), &mut Vec::new(), 100);
    assert_eq!(sites(&there, 1), 2);
}
