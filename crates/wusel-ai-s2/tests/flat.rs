// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on a made-up map: meadows, a wood and two mountains at each
//! headquarters, one with coal and one with granite. No game files needed.

use crate::common;
use common::{MINUTE, THINKING, Table};
use std::sync::Once;
use wusel_ai_s2::aijh::{Mind, Style};
use wusel_match::ai::{Brain, Cheat, Computer, Crew, Seat, Temper};
use wusel_match::{Match, Order, Rulebook};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType as B, Nation};
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Ground, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::settings::{Exploration, PlayerSetup, Settings};

const SIZE: Size = Size::new(112, 64);
const HQS: [Pt; 2] = [Pt { x: 28, y: 32 }, Pt { x: 84, y: 32 }];

fn computer(level: u8, sight: bool) -> Computer {
    static ONCE: Once = Once::new();
    ONCE.call_once(wusel_ai_s2::register);
    let mut computer = Computer::new("aijh", level);
    computer.set_cheat(Cheat::Sight, sight);
    assert!(computer.is_possible());
    computer
}

fn a_match(seed: u64, computers: [Computer; 2]) -> Table {
    on_meadows(SIZE, &HQS, seed, &computers)
}

fn on_meadows(size: Size, hqs: &[Pt], seed: u64, computers: &[Computer]) -> Table {
    let mut ground = S2Ground::flat(size, Surface::MEADOW);
    for i in 0..size.count() {
        // For the wells.
        ground.set_resource(size.point(i), Resource::new(ResourceKind::Water, 7));
    }
    for hq in hqs {
        for (y, kind) in [(hq.y - 9, ResourceKind::Coal), (hq.y + 10, ResourceKind::Granite)] {
            let top = Pt::new(hq.x + 1, y);
            for p in std::iter::once(top).chain(size.around(top, 3)) {
                ground.set_around(p, Surface::MOUNTAIN);
                ground.set_resource(p, Resource::new(kind, 7));
            }
        }
    }
    let nations = [Nation::Romans, Nation::Vikings].into_iter().cycle();
    let players: Vec<_> = nations.map(PlayerSetup::human).take(hqs.len()).collect();
    let settings = Settings { seed, exploration: Exploration::FogOfWar, ..Settings::default() };
    let mut state = State::new(Land::S2(ground), &players, settings).unwrap();
    for hq in hqs {
        let wood = Pt::new(hq.x - 6, hq.y + 4);
        for p in size.around(wood, 3).into_iter().filter(|p| (p.x + p.y) % 2 == 0) {
            state.plant_tree(p, 0, 3);
        }
    }
    state.start(&hqs.iter().copied().map(Some).collect::<Vec<_>>()).unwrap();
    let mut m = Match::from(state);
    for (i, computer) in computers.iter().enumerate() {
        m.set_computer(i as u8 + 1, Some(computer.clone()));
    }
    Table::new(m)
}

#[test]
fn builds_an_economy_with_few_mistakes() {
    let mut t = a_match(1, [computer(4, false), computer(4, true)]);
    t.play(12 * MINUTE);
    let state = t.m.s2().unwrap();
    for player in [1, 2] {
        let done: Vec<_> = B::ALL.into_iter().map(|b| (b, t.count(player, b))).filter(|c| c.1 != (0, 0)).collect();
        eprintln!("player {player}: {done:?}");
        for typ in [B::Woodcutter, B::Sawmill, B::Forester] {
            assert!(t.count(player, typ).0 > 0, "player {player} has no {typ:?}");
        }
        let own = &state.players[usize::from(player) - 1];
        let lonely = own.sites.iter().chain(own.usual.0.iter().flatten()).filter(|&&id| !state.is_connected(id)).count();
        assert!(lonely < 3, "player {player} has {lonely} buildings without a road");
    }
    eprintln!("{} of {} orders refused: {:?}", t.refusals(), t.ordered, t.refused);
    assert!(t.refusals() * 20 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

/// Who may not see everything has to send somebody.
#[test]
fn finds_coal_without_the_cheat() {
    let mut t = a_match(2, [computer(4, false), computer(3, false)]);
    t.play(15 * MINUTE);
    let (done, sites) = t.count(1, B::CoalMine);
    assert!(done + sites > 0, "it never found the coal");
}

/// For the debug view.
#[test]
fn it_tells_its_plans() {
    let mut t = a_match(1, [computer(4, false), computer(4, true)]);
    t.play(3 * MINUTE);
    let (plans, sites) = (t.crew.plans(1, &t.m).unwrap(), t.m.sites(1));
    assert!(plans.iter().any(|l| l.starts_with("wants: ")), "{plans:?}");
    assert!(plans.last().unwrap().ends_with(" soldiers outside"), "{plans:?}");
    assert!(sites.iter().any(|s| s.contains(" 1 (") || s.contains(" 2 (")), "{sites:?}");
}

#[test]
fn same_seed_same_match() {
    let hash = |seed| {
        let mut t = a_match(seed, [computer(4, false), computer(2, true)]);
        t.play(5 * MINUTE);
        t.m.state_hash()
    };
    let first = hash(7);
    assert_eq!(first, hash(7));
    assert_ne!(first, hash(8));
}

#[test]
fn plays_on_after_loading() {
    let mut t = a_match(3, [computer(4, false), computer(4, false)]);
    t.play(3 * MINUTE);
    let before = t.buildings(1);
    let (state, memory) = (t.m.to_bytes(), t.crew.to_bytes());
    let damaged = [&memory[..memory.len() / 2], &[0xff; 40]].concat();
    for memory in [memory, damaged, Vec::new()] {
        let m = Match::from_bytes(&state, &Rulebook::default()).unwrap();
        let mut again = Table::new(m);
        again.crew = Crew::from_bytes(&memory);
        again.play(5 * MINUTE);
        let after = again.buildings(1);
        assert!(after > before, "{before} buildings before, {after} after");
        assert!(again.refusals() * 10 < again.ordered, "{:?} of {}", again.refused, again.ordered);
    }
}

/// Military buildings bring land, and then there are neighbours.
#[test]
fn grows_and_attacks() {
    let mut t = a_match(6, [computer(4, false), computer(1, false)]);
    let start = t.land(1);
    for part in 1..=6 {
        t.play(10 * MINUTE);
        let of = |player| (t.land(player), t.buildings(player), t.times(player, "Attack"));
        eprintln!("{} minutes: land, buildings, attacks {:?} against {:?}", part * 10, of(1), of(2));
        if t.m.defeated(2) {
            break;
        }
    }
    eprintln!("{} of {} orders refused: {:?}; {:?}", t.refusals(), t.ordered, t.refused, t.given);
    assert!(t.land(1) > 2 * start, "{} after {start}", t.land(1));
    assert!(t.times(1, "Attack") > 0, "the highest level never attacked");
    assert!(t.m.defeated(2) || t.land(1) > t.land(2), "the beginner is stronger");
    assert!(t.refusals() * 20 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

/// The match above with peace for longer than it takes until the first attack.
#[test]
fn keeps_the_peace() {
    let mut t = a_match(6, [computer(4, false), computer(1, false)]);
    let mut state = t.m.s2().unwrap().clone();
    state.settings.options.peace = 45;
    t.m = Match::from(state);
    for (i, computer) in [computer(4, false), computer(1, false)].into_iter().enumerate() {
        t.m.set_computer(i as u8 + 1, Some(computer));
    }
    t.play(45 * MINUTE);
    assert_eq!((t.times(1, "Attack"), t.times(2, "Attack")), (0, 0));
    assert!(t.refusals() * 20 < t.ordered, "{} of {}: {:?}", t.refusals(), t.ordered, t.refused);
}

/// The beginner shall leave people time.
#[test]
fn weaker_levels_build_less() {
    let mut t = a_match(4, [computer(1, false), computer(4, false)]);
    t.play(8 * MINUTE);
    let all = |player| t.buildings(player) + t.m.s2().unwrap().players[usize::from(player) - 1].sites.len();
    assert!(all(1) >= 4 && all(1) < all(2), "{} against {}", all(1), all(2));
}

/// Whoever takes over a seat plays alone from then on.
#[test]
fn leaves_people_alone_when_they_take_over() {
    let mut t = a_match(5, [computer(4, false), computer(4, false)]);
    t.play(2 * MINUTE);
    t.m.set_computer(1, None);
    t.play(2);
    let sites = |t: &Table| t.m.s2().unwrap().players[0].sites.clone();
    let before = sites(&t);
    t.play(20);
    assert!(sites(&t).iter().all(|s| before.contains(s)), "nothing new without a computer player");
    assert!(t.orders.iter().all(|o| o.0 == 2));
}

/// All of them together get a thousandth of a second, a twentieth of the time there is.
#[test]
fn eight_think_fast() {
    let size = Size::new(224, 128);
    let hqs: Vec<Pt> = (0..8).map(|i| Pt::new(28 + i % 4 * 56, 32 + i / 4 * 64)).collect();
    let mut t = on_meadows(size, &hqs, 1, &vec![computer(4, false); 8]);
    let frames = 20 * MINUTE;
    t.play(frames);
    let average = t.thinking / frames;
    eprintln!("8 players think {average:?} a tick, {:?} buildings", (1..=8).map(|p| t.buildings(p)).collect::<Vec<_>>());
    assert!(average.as_micros() < THINKING, "{average:?}");
}

#[test]
fn the_peaceful_one_never_attacks() {
    let mut m = a_match(6, [computer(4, false), computer(4, false)]).m;
    m.set_tempers(vec![Temper::Peaceful, Temper::Aggressive]);
    let mut crew = Crew::default();
    let mut attacks = [0; 2];
    while m.tick() < 90 * MINUTE && attacks[1] == 0 {
        let orders = crew.think(&m);
        for (player, _) in orders.iter().filter(|o| matches!(o.1, Order::S2(Command::Attack { .. }))) {
            attacks[usize::from(*player) - 1] += 1;
        }
        m.step(&orders);
    }
    assert_eq!(attacks[0], 0);
    assert!(attacks[1] > 0, "the aggressive one attacked nobody in {} minutes", m.tick() / MINUTE);
}

/// Player-made computer players and scripts let it do the work and decide the rest.
#[test]
fn others_can_steer_it() {
    let mut m = a_match(6, [computer(4, false), computer(1, false)]).m;
    // It is nobody's seat for the others.
    m.set_computer(1, None);
    let mut others = Crew::default();
    let seat = Seat { player: 1, level: 4, sees_all: false, seed: 9, temper: Temper::Usual };
    let mut mind = Mind::new(seat, &m, None, Style::default());
    mind.steer.peace = true;
    mind.steer.buildings = vec![(B::Well, 4), (B::LookoutTower, 1)];
    let mut attacked = false;
    let is_attack = |o: &(u8, Order)| matches!(o.1, Order::S2(Command::Attack { .. }));
    for tick in 0..90 * MINUTE {
        let mut orders: Vec<_> = mind.think(&m).into_iter().map(|o| (1, o)).collect();
        assert!(!orders.iter().any(is_attack), "it was told to keep the peace");
        orders.extend(others.think(&m));
        m.step(&orders);
        if tick % MINUTE == 0 {
            mind.with_view(&m, |mind, view| {
                if let Some(&target) = mind.targets(view).first() {
                    attacked = mind.attack(view, target, 50) > 0;
                }
            });
            let orders: Vec<_> = mind.take_orders().into_iter().map(|o| (1, o)).collect();
            m.step(&orders);
        }
        if attacked {
            break;
        }
    }
    assert!(attacked, "nobody to attack in an hour and a half");
    let state = m.s2().unwrap();
    let built = [B::Well, B::LookoutTower].map(|typ| state.count_buildings(0, typ).0);
    assert!(built[0] >= 4 && built[1] == 1, "it only has {built:?} of them after {} minutes", m.tick() / MINUTE);
    let wells = mind.with_view(&m, |mind, view| mind.tear_down_some(view, B::Well, 2));
    assert_eq!(wells, Some(2));
    let gone = |o: &Order| matches!(o, Order::S2(Command::DestroyBuilding { .. }));
    assert!(mind.take_orders().iter().any(gone));
}
