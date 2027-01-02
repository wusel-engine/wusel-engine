// SPDX-License-Identifier: GPL-3.0-or-later

//! The lessons of Settlers II, each played to its end by orders as a player gives them, at the places
//! the lesson points at.

use std::collections::HashSet;
use wusel_match::setup::lessons::{self, COUNT, Need, Seen, Task};
use wusel_match::setup::{Device, MapData, Setup, Wish};
use wusel_match::{GameId, Match, Rulebook};
use wusel_s2::State;
use wusel_s2::buildings::warehouse::{Item, Orders};
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType as B, Good, Job, TOOLS, TOOLS_DEFAULT};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::object::Kind;
use wusel_s2::opening::connect;
use wusel_s2::path::Finder;
use wusel_s2::world::RoadLook;

const PUPIL: u8 = 0;
/// Steps between two looks at the match.
const LOOK: usize = 100;
/// One task takes no longer, in steps: a good hour at the usual speed.
const LONG: usize = 80_000;

fn lesson(number: usize) -> Match {
    let path = lessons::path(number);
    let map = MapData::open(GameId::S2, &path).unwrap();
    let mut setup = Setup::for_map(&map, "a lesson", "Host", vec![GameId::S2]).unwrap();
    setup.apply(0, Wish::Join { local: 0, name: "Pupil".into(), device: Device::Mouse });
    setup.set_mission(&map, lessons::CAMPAIGN, &number.to_string(), 0).unwrap();
    setup.begin(&map, Some(&path), &Rulebook::default(), 7).unwrap()
}

fn state(number: usize) -> State {
    lesson(number).s2().unwrap().clone()
}

fn tasks(number: usize) -> &'static [Task] {
    lessons::tasks(&number.to_string()).unwrap()
}

/// Houses or sites of this kind.
fn places(state: &State, typ: B) -> Vec<Pt> {
    let ours = |o: &wusel_s2::object::Object| match &o.kind {
        Kind::Building(b) => b.node.player == PUPIL && b.typ == typ,
        Kind::Site(s) => s.node.player == PUPIL && s.typ == typ,
        _ => false,
    };
    state.objects().filter(|(_, o)| ours(o)).map(|(_, o)| o.pos).collect()
}

fn order(state: &mut State, command: &Command) {
    let done = state.command(PUPIL, command);
    assert!(done.is_ok(), "{command:?}: {:?}", done.err());
}

/// A road between two flags, or to a place where there is none yet.
fn road(state: &mut State, from: Pt, to: Pt) -> bool {
    let Some(route) = state.way_for_road(from, to, false, 30) else { return false };
    state.command(PUPIL, &Command::BuildRoad { from, route, boats: false }).is_ok()
}

/// What somebody does who reads the task. Called once; then only time passes.
fn act(state: &mut State, task: &Task, number: usize) {
    let place = task.place(state);
    let there = |what: &str| place.unwrap_or_else(|| panic!("lesson {number}: nowhere to {what}"));
    let home = state.world.next(state.players[0].hq.unwrap(), Dir::SE);
    let build = |state: &mut State, typ: B, at: Pt| {
        order(state, &Command::Build { building: typ, at });
        let flag = state.world.next(at, Dir::SE);
        assert!(connect(state, PUPIL, flag), "lesson {number}: no road to {typ:?} at {at:?}");
    };
    match task.need {
        Need::Seen(_) | Need::Promoted | Need::Donkeys | Need::DonkeyRoad | Need::Ship => {}
        Need::Site(typ) => order(state, &Command::Build { building: typ, at: there("build") }),
        Need::Road(_) => assert!(road(state, there("begin a road"), home), "lesson {number}: no road"),
        Need::House(typ) => {
            let at = there("build");
            // (ordered by an earlier task)
            if places(state, typ).is_empty() {
                build(state, typ, at);
            }
        }
        Need::Flags(_) => {
            let all: Vec<Pt> = state.world.size().points().collect();
            for at in all {
                if state.world.owner(at) == PUPIL + 1 && Dir::ALL.iter().filter(|&&d| state.world.road(at, d) != RoadLook::None).count() == 2 {
                    let _ = state.command(PUPIL, &Command::SetFlag { at });
                }
            }
        }
        Need::Ways(_) => {
            let flags = state.objects().filter(|(_, o)| matches!(&o.kind, Kind::Flag(f) if f.node.player == PUPIL));
            let flags: Vec<Pt> = flags.map(|(_, o)| o.pos).filter(|&p| p != home).collect();
            let built = flags.into_iter().filter(|&to| road(state, home, to)).count();
            assert!(built > 0, "lesson {number}: no second road");
        }
        Need::Signs => {
            let near = there("look for ore");
            let around: Vec<Pt> = state.world.size().around(near, 3).collect();
            let flag = std::iter::once(near).chain(around).find(|&p| road(state, home, p)).expect("no road to the mountain");
            order(state, &Command::CallSpecialist { flag, job: Job::Geologist });
        }
        Need::Tools => {
            let mut priorities = TOOLS_DEFAULT;
            priorities[0] = 10;
            order(state, &Command::Tools { priorities, orders: [0; TOOLS] });
        }
        Need::Garrison => build(state, B::Guardhouse, there("build")),
        // (see `play`: it takes more than one order)
        Need::Captured => {}
        Need::Collects => {
            let at = there("collect");
            for good in [Good::Boards, Good::Stones] {
                let orders = Orders { collect: true, ..Orders::default() };
                order(state, &Command::Inventory { at, item: Item::Good(good), orders });
            }
        }
        Need::BuildsShips => order(state, &Command::ShipyardMode { at: there("choose"), ships: true }),
    }
}

fn play(number: usize) {
    let mut state = state(number);
    for (i, task) in tasks(number).iter().enumerate() {
        let met = |state: &State| task.need.is_met(state, |_| true);
        if !matches!(task.need, Need::Seen(_)) && !met(&state) {
            act(&mut state, task, number);
        }
        let mut steps = 0;
        while !met(&state) {
            assert!(steps < LONG, "lesson {number}, task {}: {:?} is not done", i + 1, task.need);
            // with the one house the lesson has asked for, as often as it takes
            if task.need == Need::Captured {
                let at = task.place(&state).expect("no barracks of the neighbour");
                let soldiers = state.attackers_for(&mut Finder::default(), PUPIL, at);
                if soldiers > 0 {
                    order(&mut state, &Command::Attack { at, soldiers, strong: true });
                }
            }
            for _ in 0..LOOK {
                state.step();
            }
            steps += LOOK;
        }
        println!("lesson {number}, task {}: {:?} after {steps} steps", i + 1, task.need);
    }
}

#[test]
fn looking_round() {
    play(1);
    let state = state(1);
    // what is not looked at yet is not done, and the headquarters can be pointed at
    assert!(tasks(1).iter().all(|t| !t.need.is_met(&state, |_| false)));
    let store = tasks(1).iter().find(|t| t.need == Need::Seen(Seen::Store)).unwrap();
    assert_eq!(store.place(&state), state.players[0].hq);
}

#[test]
fn wood() {
    play(2);
}

#[test]
fn stones_and_roads() {
    play(3);
}

#[test]
fn food() {
    play(4);
}

#[test]
fn mines_and_tools() {
    play(5);
}

#[test]
fn soldiers() {
    play(6);
}

#[test]
fn stores_catapults_ships() {
    play(7);
}

#[test]
fn donkeys() {
    play(8);
}

/// Collecting is an option; without it goods are taken out of the headquarters.
#[test]
fn donkeys_without_collecting() {
    let mut state = state(8);
    let [collects, .., donkey_road] = tasks(8) else { unreachable!() };
    let at = state.players[0].hq.unwrap();
    for good in [Good::Boards, Good::Stones, Good::Wood] {
        let orders = Orders { send: true, ..Orders::default() };
        order(&mut state, &Command::Inventory { at, item: Item::Good(good), orders });
    }
    assert!(collects.need.is_met(&state, |_| false));
    let busy = (0..LONG / LOOK).any(|_| {
        (0..LOOK).for_each(|_| state.step());
        donkey_road.need.is_met(&state, |_| false)
    });
    assert!(busy, "the road gets no donkey");
}

/// Nothing is done before it begins, and it always begins the same.
#[test]
fn a_lesson_begins() {
    for number in 1..=COUNT {
        let (one, other) = (state(number), state(number));
        assert_eq!(one.hash(), other.hash(), "lesson {number}");
        for task in tasks(number) {
            assert!(!task.need.is_met(&one, |_| false), "lesson {number}: {:?} is done already", task.need);
        }
        // (room for the first thing to build, or the thing itself)
        let first = &tasks(number)[0];
        assert!(matches!(first.need, Need::Seen(_)) || first.place(&one).is_some(), "lesson {number}");
        let (player, neighbours) = (&one.players[0], one.players.len() - 1);
        assert!(player.hq.is_some() && neighbours <= 1, "lesson {number}");
    }
}

#[test]
fn names_of_their_lands() {
    let names: HashSet<_> = (1..=COUNT).map(lessons::path).collect();
    assert_eq!(names.len(), COUNT);
    for number in 1..=COUNT {
        assert_eq!(lessons::number(&lessons::path(number)), Some(number));
        assert!(lessons::open(&lessons::path(number)).unwrap().is_ok(), "lesson {number}");
    }
    for name in ["lesson-0.s2lesson", "lesson-9.s2lesson", "lesson-1.wld", "1.s2lesson", "lesson-x.s2lesson"] {
        assert!(lessons::number(name.as_ref()).is_none(), "{name}");
    }
    assert!(lessons::tasks("0").is_err() && lessons::tasks("9").is_err() && lessons::tasks("x").is_err());
}
