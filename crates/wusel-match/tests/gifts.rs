// SPDX-License-Identifier: GPL-3.0-or-later

//! What computer players get for nothing: from the match, the same on every machine.

use std::sync::{Arc, Once};
use wusel_match::ai::{self, About, Ai, Brain, Cheat, Computer, Crew, Gift, Seat};
use wusel_match::{GameId, Match, Order, Rulebook, files};

struct Sleeper(About);
struct Asleep;

impl Ai for Sleeper {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Asleep)
    }
    fn gifts(&self) -> Vec<Gift> {
        vec![Gift { cheat: Cheat::Goods, amount: 24, seconds: 30 }]
    }
}

impl Brain for Asleep {
    fn think(&mut self, _m: &Match) -> Vec<Order> {
        Vec::new()
    }
}

fn sleeper(cheats: &[Cheat]) -> Computer {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        ai::register(Sleeper(About {
            id: "sleeper".into(),
            name: "Sleeper".into(),
            author: "Test".into(),
            text: String::new(),
            tribes: ai::tribes_of(&[GameId::S2, GameId::S3, GameId::S4]),
            levels: vec!["normal".into()],
            cheats: vec![],
            choices: Cheat::GIFTS.to_vec(),
            original: false,
        }))
    });
    let mut c = Computer::new("sleeper", 1);
    assert!(cheats.iter().all(|x| c.set_cheat(*x, true)));
    c
}

fn s2() -> Match {
    use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
    let land = S2Ground::flat(Size::new(64, 64), Surface::MEADOW);
    let players = [Nation::Romans, Nation::Vikings].map(PlayerSetup::human);
    let mut state = State::new(Land::S2(land), &players, Settings::default()).unwrap();
    state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
    state.into()
}

fn s3() -> Match {
    use wusel_s3::{geo::at, kinds::People, land::{S3Ground, Tile}, load, player::Player, state::{Options, State}};
    let land = S3Ground::new(160, 160, 2, |_| Tile::default());
    let mut players = vec![Player::new(People::Roman, 0), Player::new(People::Asian, 1)];
    (players[0].start, players[1].start) = (at(60, 40), at(110, 110));
    let mut state = State::new(land, players, Options { players_lose: false, ..Default::default() }, 1);
    for p in 0..2 {
        state.with(|w| load::start_with_tower(w, p, wusel_formats_s3::map::StartGoods::Low));
    }
    state.into()
}

fn s4() -> Option<(Match, Rulebook)> {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no files of Settlers IV");
        return None;
    };
    let rules = Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap());
    let map = wusel_formats::map::MapFile::open(&folder.join("Map/Multiplayer/Rush Puppy.map")).unwrap();
    Some((wusel_game::game::Game::from_map(&map, rules.clone()).unwrap().into(), rules.into()))
}

/// Goods, soldiers and settlers of player 2.
fn wealth(m: &Match) -> [u32; 3] {
    if let Some(g) = m.s2() {
        use wusel_s2::data::{Good, Job};
        let home = g.warehouse(g.players[1].warehouses[0]);
        return [Good::Boards, Good::Stones, Good::Fish].map(|x| home.goods(x)).iter().sum::<u32>().into_wealth(home.people(Job::Private), home.people(Job::Helper));
    }
    if let Some(g) = m.s3() {
        use wusel_s3::kinds::MovableKind as M;
        let count = |kinds: &[M]| kinds.iter().map(|k| g.clone().with(|w| w.count_movables(1, *k)).unwrap() as u32).sum();
        let (w, h) = g.size();
        let goods = g.clone().with(|w_| (0..h).flat_map(|y| (0..w).map(move |x| wusel_s3::geo::at(x, y))).map(|p| w_.stacks_at(p).map(|s| u32::from(s.1)).sum::<u32>()).sum::<u32>());
        return goods.unwrap().into_wealth(count(&[M::Swordsman1, M::Bowman1, M::Pikeman1]), count(&[M::Bearer]));
    }
    use wusel_game::entity::Kind;
    let g = m.s4().unwrap();
    let count = |f: &dyn Fn(&Kind) -> u32| g.entities.iter().filter(|e| e.alive && e.owner == 2).map(|e| f(&e.kind)).sum::<u32>();
    let settler = |k: &Kind, soldier: bool| matches!(k, Kind::Settler(s) if (wusel_game::ai::mil::weight(s.stype) > 0) == soldier) as u32;
    let goods: u32 = g.entities.iter().filter(|e| e.alive && g.world.owner_at(e.pos) == 2).map(|e| if let Kind::Pile(p) = &e.kind { u32::from(p.amount) } else { 0 }).sum();
    goods.into_wealth(count(&|k| settler(k, true)), count(&|k| settler(k, false)))
}

trait IntoWealth {
    fn into_wealth(self, soldiers: u32, settlers: u32) -> [u32; 3];
}

impl IntoWealth for u32 {
    fn into_wealth(self, soldiers: u32, settlers: u32) -> [u32; 3] {
        [self, soldiers, settlers]
    }
}

fn run(m: &mut Match, seconds: u32) {
    for _ in 0..seconds * 1000 / m.tick_ms() + 2 {
        m.step(&[]);
    }
}

#[test]
fn every_game_gives_them() {
    let mut matches = vec![(s2(), Rulebook::default()), (s3(), Rulebook::default())];
    matches.extend(s4());
    for (m, book) in matches {
        let game = m.games()[0];
        let with = |c: &[Cheat]| {
            let mut m = m.clone();
            m.set_computer(2, Some(sleeper(c)));
            m
        };
        let (mut plain, mut rich) = (with(&[]), with(&Cheat::GIFTS));
        // a machine that got no more than the match, in the middle of it
        run(&mut rich, 20);
        let mut there = Match::from_bytes(&rich.to_bytes(), &book).unwrap();
        assert_eq!(there.computer(2), rich.computer(2));
        run(&mut there, 165);
        run(&mut rich, 165);
        assert_eq!((there.tick(), there.state_hash()), (rich.tick(), rich.state_hash()), "{game:?}");
        run(&mut plain, 187);
        let (a, b) = (wealth(&plain), wealth(&rich));
        // six times 24 goods; the usual soldiers and settlers once
        assert!(b[0] >= a[0] + 60, "{game:?}: goods {a:?} {b:?}");
        assert_eq!(b[1], a[1] + 2, "{game:?}: soldiers {a:?} {b:?}");
        assert_eq!(b[2], a[2] + 5, "{game:?}: settlers {a:?} {b:?}");
        run(&mut rich, 60);
    }
}

#[test]
fn never_more_than_the_seat_shows() {
    let mut c = sleeper(&[Cheat::Soldiers, Cheat::Goods]);
    assert_eq!(c.gifts, [Gift { cheat: Cheat::Goods, amount: 24, seconds: 30 }, Gift::usual(Cheat::Soldiers).unwrap()]);
    assert!(c.is_possible());
    assert!(c.set_gift(Gift { cheat: Cheat::Goods, amount: 7, seconds: 60 }) && c.is_possible());
    for bad in [(Cheat::Goods, 101, 60), (Cheat::Goods, 5, 1), (Cheat::Goods, 0, 60), (Cheat::Settlers, 5, 60), (Cheat::Sight, 1, 60)] {
        assert!(!c.set_gift(Gift { cheat: bad.0, amount: bad.1, seconds: bad.2 }), "{bad:?}");
    }
    // off and on again: as the computer player wants it, not as it was chosen before
    assert!(c.set_cheat(Cheat::Goods, false) && c.gifts.len() == 1 && c.set_cheat(Cheat::Goods, true));
    assert_eq!(c.gifts[0].amount, 24);
    let hidden = Computer { cheats: vec![], ..c.clone() };
    let greedy = Computer { gifts: vec![Gift { cheat: Cheat::Goods, amount: 60_000, seconds: 0 }, c.gifts[1]], ..c.clone() };
    let missing = Computer { gifts: vec![], ..c.clone() };
    assert!(!hidden.is_possible() && !greedy.is_possible() && !missing.is_possible());
    // and if another machine says so all the same
    let (mut a, mut b) = (s2(), s2());
    a.set_computer(2, Some(hidden));
    run(&mut a, 200);
    run(&mut b, 200);
    assert_eq!(wealth(&a), wealth(&b), "what is not shown is not given");
    let mut b = s2();
    b.set_computer(2, Some(greedy));
    run(&mut b, 95);
    assert!(wealth(&b)[0] - wealth(&a)[0] <= 300, "at most 100 every 30 seconds");
}

/// The computer player of Settlers IV can have them too, and only then it is more than a level.
#[test]
fn the_original_one_too() {
    let Some((mut m, book)) = s4() else { return };
    let mut own = Computer::new(ai::S4_OWN, 2);
    assert!(own.gifts.is_empty() && own.set_cheat(Cheat::Goods, true) && own.is_possible());
    m.set_computer(2, Some(own.clone()));
    assert_eq!((m.computer(2), m.guest_computer(2), m.ai_level(2)), (Some(own.clone()), None, 2));
    let mut crew = Crew::default();
    assert!(crew.think(&m).is_empty(), "the rules run it, not the crew");
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(again.computer(2), Some(own));
    again.step(&[(0, Match::people_take(2))]);
    assert_eq!((again.computer(2), again.ai_level(2)), (None, 0));
    m.set_computer(2, Some(Computer::new(ai::S4_OWN, 1)));
    assert_eq!(m.computer(2), Some(Computer::new(ai::S4_OWN, 1)));
}

/// The one that plays as the original's did is a line of its own, and stays it in a savegame.
#[test]
fn the_classic_one() {
    let old = Computer::new(ai::S4_CLASSIC, 1);
    assert_eq!((old.level_by_rules(), old.cheats.clone(), old.is_possible()), (Some(2), Computer::new(ai::S4_OWN, 2).cheats, true));
    assert_eq!([Computer::like(ai::S4_OWN, &old).level, Computer::like(ai::S4_CLASSIC, &Computer::new(ai::S4_OWN, 3)).level], [2, 1]);
    let Some((mut m, book)) = s4() else { return };
    m.set_computer(2, Some(old.clone()));
    let mut again = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!((again.computer(2), again.guest_computer(2)), (Some(old), None));
    let classic = |m: &Match| m.s4().unwrap().ai.players[1].classic;
    assert!(classic(&again));
    again.step(&[(0, Order::Computer { player: 2, computer: Some(Computer::new(ai::S4_OWN, 3)) })]);
    assert_eq!((again.computer(2), classic(&again)), (Some(Computer::new(ai::S4_OWN, 3)), false));
}

/// With "starts with more" it has goods, people and soldiers from the first moment on, by its
/// level, and only once; without it, at any level, what everybody has.
#[test]
fn a_better_start_is_a_cheat() {
    let begin = |m: &Match, level: u8, more: bool| {
        let (mut m, mut c) = (m.clone(), Computer::new(ai::S4_OWN, level));
        assert!(c.head().is_none(), "nobody has it by itself");
        assert!(!more || c.set_cheat(Cheat::Start, true) && c.is_possible());
        m.set_computer(2, Some(c.clone()));
        assert_eq!(m.computer(2), Some(c.clone()), "everybody sees it");
        m.step(&[]);
        let first = wealth(&m);
        m.step(&[]);
        assert_eq!(wealth(&m)[1..], first[1..], "once");
        (first, c.head())
    };
    let Some((m, _)) = s4() else { return };
    let mut before = [0; 3];
    for level in 1..=3 {
        let (usual, (rich, head)) = (begin(&m, level, false).0, begin(&m, level, true));
        let head = head.unwrap();
        assert_eq!([rich[1] - usual[1], rich[2] - usual[2]], [head.soldiers, head.people].map(u32::from), "level {level}");
        let goods = rich[0] - usual[0];
        assert!(goods > before[0] && goods <= head.goods.into(), "level {level}: {goods} goods");
        before = [goods, 0, 0];
    }
}

/// The hard one of Settlers IV begins with a little more than the middle one, unless it plays as the
/// original's; the classic one does not.
#[test]
fn the_hard_one_begins_with_more() {
    let Some((m, _)) = s4() else { return };
    let begin = |ai: &str, level: u8, sturdy: bool| {
        let mut m = m.clone();
        m.s4_mut().unwrap().tweaks.sturdy_computers = sturdy;
        m.set_computer(2, Some(Computer::new(ai, level)));
        m.step(&[]);
        wealth(&m)
    };
    let middle = begin(ai::S4_OWN, 2, true);
    for same in [begin(ai::S4_OWN, 1, true), begin(ai::S4_CLASSIC, 1, true), begin(ai::S4_OWN, 3, false)] {
        assert_eq!(same, middle);
    }
    let hard = begin(ai::S4_OWN, 3, true);
    assert_eq!([hard[1] - middle[1], hard[2] - middle[2]], [5, 5], "soldiers and people");
    assert!((12..=24).contains(&(hard[0] - middle[0])), "{} goods", hard[0] - middle[0]);
}

/// How a mind may steer the computer player of Settlers IV is decided by what its seat shows.
#[test]
fn steering_shows_its_cheats() {
    use wusel_game::ai::steer::{Steer, dial};
    use wusel_game::game::Command;
    let Some((mut m, _)) = s4() else { return };
    let steer = |fair| Order::S4(Command::SteerAi { player: 2, level: 2, steer: Steer { dials: vec![(dial::FAIR, fair)], ..Steer::default() } });
    assert_eq!([ai::issuer(2, &steer(0)), ai::issuer(1, &steer(0)), ai::issuer(1, &Order::S4(Command::Wander { player: 1, on: true }))], [0, 1, 1]);
    let fair = |m: &Match| m.s4().unwrap().ai.players.get(1).and_then(|p| p.steer.as_ref()?.dials.iter().find(|d| d.0 == dial::FAIR).copied());
    m.step(&[(0, steer(0))]);
    assert_eq!((fair(&m), m.ai_level(2)), (None, 0), "a person sits there");
    m.set_computer(2, Some(sleeper(&[])));
    m.step(&[(1, steer(0)), (2, steer(0))]);
    assert_eq!(fair(&m), None, "nobody but the game itself");
    m.step(&[(0, steer(0))]);
    assert_eq!(fair(&m), Some((dial::FAIR, 7)), "its host says it may cheat, its seat does not");
    let mut c = sleeper(&[]);
    c.cheats = vec![Cheat::Sight];
    m.set_computer(2, Some(c));
    m.step(&[(0, steer(7))]);
    assert_eq!(fair(&m), Some((dial::FAIR, 3)));
}

#[test]
fn refused_orders_can_be_seen() {
    use wusel_s2::{commands::Command, geometry::Pt};
    let mut m = s2();
    m.step(&[(2, Command::SetFlag { at: Pt::new(12, 16) }.into()), (1, Command::SetFlag { at: Pt::new(14, 16) }.into())]);
    let refused: Vec<_> = m.refused(0).cloned().collect();
    assert_eq!(refused.len(), 1);
    assert!(refused[0].player == 2 && matches!(refused[0].why, wusel_match::Why::S2(_)));
    for _ in 0..wusel_match::NEWS_TICKS {
        m.step(&[]);
    }
    assert_eq!(m.refused(0).count(), 0);
}
