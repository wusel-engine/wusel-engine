// SPDX-License-Identifier: GPL-3.0-or-later

//! The computer players on a made-up map: meadows, a wood and a mountain at each
//! headquarters. No game files needed.

mod common;

use common::{MINUTE, Table};
use std::sync::Once;
use wusel_match::ai::{Cheat, Computer, Crew};
use wusel_match::{Match, Rulebook};
use wusel_s2::State;
use wusel_s2::data::{BuildingType as B, Nation};
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Ground, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::settings::{Exploration, PlayerSetup, Settings};

const SIZE: Size = Size { w: 112, h: 64 };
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
    let mut ground = S2Ground::flat(SIZE, Surface::MEADOW);
    for hq in HQS {
        let top = Pt::new(hq.x + 1, hq.y - 9);
        for p in std::iter::once(top).chain(SIZE.around(top, 3)) {
            ground.set_around(p, Surface::MOUNTAIN);
            ground.set_resource(p, Resource::new(ResourceKind::Coal, 7));
        }
    }
    let players = [PlayerSetup::human(Nation::Romans), PlayerSetup::human(Nation::Vikings)];
    let settings = Settings { seed, exploration: Exploration::FogOfWar, ..Settings::default() };
    let mut state = State::new(Land::S2(ground), &players, settings).unwrap();
    for hq in HQS {
        let wood = Pt::new(hq.x - 6, hq.y + 4);
        for p in SIZE.around(wood, 3).into_iter().filter(|p| (p.x + p.y) % 2 == 0) {
            state.plant_tree(p, 0, 3);
        }
    }
    state.start(&HQS.map(Some)).unwrap();
    let mut m = Match::from(state);
    for (i, computer) in computers.into_iter().enumerate() {
        m.set_computer(i as u8 + 1, Some(computer));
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
