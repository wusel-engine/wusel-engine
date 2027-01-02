// SPDX-License-Identifier: GPL-3.0-or-later

//! The usual hard computer player of Settlers IV leaves its town to another one where there is one for its tribe, without
//! anybody choosing that. Needs the files of Settlers IV.

use wusel_match::ai::{Computer, Crew, S4_OWN};
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::{GameId, Match, Rulebook, files};

const MINUTE: u32 = 60 * 14;

const ROMANS: u8 = 0;
const VIKINGS: u8 = 1;

/// Four computer players: a hard and a normal one with Romans, a hard one with Vikings, a hard one with a plan.
fn begin(goods: u8, options: &[(&str, i32)]) -> Option<Match> {
    let folder = files::folder(GameId::S4)?;
    wusel_mind::play::install();
    let book: Rulebook = std::sync::Arc::new(wusel_game::rules::Rules::load(&folder, false).unwrap()).into();
    // (the game's own maps say who has which tribe)
    let path = std::path::Path::new("RD_JSHPIIH0.s4world");
    let map = MapData::open(GameId::S4, path).unwrap();
    let mut s = Setup::for_map(&map, "RD_JSHPIIH0", "Host", vec![GameId::S4]).unwrap();
    s.goods = goods;
    s.options = options.iter().map(|(key, value)| (key.to_string(), *value)).collect();
    let seats = [(S4_OWN, 3, ROMANS), (S4_OWN, 2, ROMANS), (S4_OWN, 3, VIKINGS), ("plan-romans-full", 3, ROMANS)];
    for (n, (ai, level, number)) in (1..).zip(seats) {
        assert!(s.set_computer(n, Some(Computer::new(ai, level))));
        assert!(s.set_tribe(n, Some(Tribe { game: GameId::S4, number })));
    }
    Some(s.begin(&map, Some(path), &book, 7).unwrap())
}

/// Layers was made for random maps: on every other one the order of the Romans still builds.
#[test]
fn layers_builds_only_on_random_maps() {
    wusel_mind::play::install();
    let (romans, vikings) = ([ROMANS, VIKINGS].map(|number| Tribe { game: GameId::S4, number })).into();
    let who = |level, tribe, random| wusel_match::ai::builder(&Computer::new(S4_OWN, level), tribe, random).map(|c| c.ai);
    assert_eq!(who(3, romans, true).as_deref(), Some("layers"));
    assert_eq!(who(3, romans, false).as_deref(), Some("plan-romans"));
    assert_eq!((who(2, romans, true), who(3, vikings, true)), (None, who(3, vikings, false)));
}

#[test]
fn a_hard_roman_leaves_its_town_to_layers() {
    let Some(mut m) = begin(2, &[("sturdy_computers", 1)]) else { return };
    let ids = |m: &Match| (1..=4).map(|n| m.computer(n).map(|c| c.ai).unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(ids(&m), ["layers", S4_OWN, S4_OWN, "plan-romans-full"]);
    // it is called what somebody chose, and has the same start and the same cheats
    let (usual, builds) = (Computer::new(S4_OWN, 3), m.computer(1).unwrap());
    assert_eq!(builds.as_chosen(), usual);
    assert_eq!((builds.own_head(), &builds.cheats), (usual.own_head(), &usual.cheats));
    let chosen = m.computer(4).unwrap();
    assert_eq!(chosen.as_chosen(), chosen, "a plan that somebody chose has its own name");
    // it steers its town
    let mut crew = wusel_match::ai::Crew::default();
    for _ in 0..200 {
        let orders = crew.think(&m);
        m.step(&orders);
    }
    assert!(crew.plans(1, &m).is_some_and(|p| !p.is_empty()) && crew.plans(2, &m).is_none());
}

fn play(m: &mut Match, crew: &mut Crew, ticks: u32) {
    for _ in 0..ticks {
        let orders = crew.think(m);
        m.step(&orders);
    }
}

/// It builds a town, and a saved match goes on as if nobody had saved it.
#[test]
fn layers_plays_on_after_loading() {
    let Some(mut m) = begin(2, &[]) else { return };
    let mut crew = Crew::default();
    // (not a round number: somebody is in the middle of something)
    play(&mut m, &mut crew, 12 * MINUTE + 7);
    let g = m.s4().unwrap();
    assert!(g.ai.players[0].only_fights() && !g.ai.players[1].only_fights());
    let houses = |m: &Match| m.s4().unwrap().entities.of(1).filter(|e| e.alive && matches!(e.kind, wusel_game::entity::Kind::Building(_))).count();
    let before = houses(&m);
    assert!(before > 12, "{before} houses after twelve minutes");
    let (state, memory) = (m.to_bytes(), crew.to_bytes());
    play(&mut m, &mut crew, 5 * MINUTE);
    let load = |memory: &[u8]| {
        let mut again = Match::from_bytes(&state, &m.book()).unwrap();
        play(&mut again, &mut Crew::from_bytes(memory), 5 * MINUTE);
        again
    };
    assert_eq!(load(&memory).state_hash(), m.state_hash());
    // without its memory it looks around and builds on
    let after = houses(&load(&[]));
    assert!(after > before, "{before} houses before, {after} after");
}

/// The same once pioneers dig for gold and the heavy industry stands: by then it remembers a lot more.
#[test]
fn layers_plays_on_after_loading_later() {
    let Some(mut m) = begin(2, &[]) else { return };
    let mut crew = Crew::default();
    play(&mut m, &mut crew, 36 * MINUTE + 7);
    let (state, memory) = (m.to_bytes(), crew.to_bytes());
    play(&mut m, &mut crew, 4 * MINUTE);
    let mut again = Match::from_bytes(&state, &m.book()).unwrap();
    play(&mut again, &mut Crew::from_bytes(&memory), 4 * MINUTE);
    assert_eq!(again.state_hash(), m.state_hash());
}

#[test]
fn and_not_where_the_plan_is_not_made_for() {
    let sturdy = ("sturdy_computers", 1);
    for (goods, options) in [(1, &[sturdy][..]), (3, &[sturdy, ("goal", 3)])] {
        let Some(m) = begin(goods, options) else { return };
        assert_eq!(m.computer(1).unwrap().ai, S4_OWN, "goods {goods}, {options:?}");
    }
    // (the hard one is ours, whatever the rules say of the others)
    assert_eq!(begin(2, &[]).unwrap().computer(1).unwrap().ai, "layers");
}
